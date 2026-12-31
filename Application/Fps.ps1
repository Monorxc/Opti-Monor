# Onglet FPS : mesure les images par seconde dans un jeu, puis compare deux mesures et montre ce qui a changé entre les deux.
# Lanceur\Fps.exe les compte avec le suivi de Windows, comme PresentMon : rien n'est lu ni ajouté dans le jeu. Chargé par Application.ps1.

$FichierFps = Join-Path $Donnees 'fps.json'
$DureeMesure = 60; $AttenteMesure = 10   # secondes
$MesuresGardees = 60
$NouvelleMesure = 'Lance ton jeu, clique sur « Mesurer », puis retourne dans le jeu. Un son annonce le début, 10 secondes plus tard ; deux sons annoncent la fin, une minute après.'

$script:Mesure = $null               # celle en cours
$script:Mesures = $null              # celles déjà faites, la plus récente en premier. Leur date sert d'identifiant.
$script:Comparees = @{ Avant = ''; Apres = '' }
$LignesFps = [ordered]@{}

# ------------- Contact avec le compteur : les tests le remplacent ------

# Windows réserve ce suivi aux administrateurs et au groupe « Utilisateurs du journal de performances ».
function Test-MesureLibre { try { [void](Invoke-Programme Fps 'peut' 'Le suivi de Windows'); $true } catch { $false } }
# Il parle dans $Tube, et s'arrête de lui-même quand l'application le ferme.
function Start-Compteur([string]$Tube, [bool]$Admin) {
    $exe = Join-Path $PSScriptRoot 'Lanceur\Fps.exe'
    $options = @{ FilePath = 'powershell.exe'; WindowStyle = 'Hidden'; PassThru = $true; ArgumentList = "-NoProfile -ExecutionPolicy Bypass -Command `"& '$($exe -replace "'", "''")' mesurer $Tube $PID $DureeMesure $AttenteMesure`"" }
    try { $processus = if ($Admin) { Start-Autorise $options } else { Start-Process @options } } catch { return }
    try { [void]$processus.Handle } catch { }   # garde l'accès au processus après sa fin
    $processus
}

# ---------------------------------------------------------------- Mesurer ------

function Start-Mesure {
    $libre = Test-MesureLibre
    if (-not $libre) { Set-Statut 'Windows demande ton autorisation : compter les images lui est réservé.' }
    $nom = "OptiMonor.Fps.$([guid]::NewGuid().ToString('N'))"
    $tube = [IO.Pipes.NamedPipeServerStream]::new($nom, 'In', 1, 'Byte', 'Asynchronous', 4096, 0)   # sans tampon, le compteur attendrait que la fenêtre lise
    $connexion = $tube.WaitForConnectionAsync()
    $processus = Start-Compteur $nom (-not $libre)
    if (-not $processus) { $tube.Dispose(); return Set-Statut 'Autorisation refusée : rien n''a été mesuré.' }
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(150) }
    $minuteur.Add_Tick({ Read-Compteur })
    $script:Mesure = @{ Tube = $tube; Connexion = $connexion; Lecteur = $null; Ligne = $null; Processus = $processus; Minuteur = $minuteur; Limite = [datetime]::Now.AddSeconds(20); Etape = 'Attente'; Jeu = ''; Reste = 0 }
    Set-Statut ''
    Update-LigneMesure
    $minuteur.Start()
}

function Stop-Mesure([string]$Texte) {
    if (-not $script:Mesure) { return }
    $script:Mesure.Minuteur.Stop()
    $script:Mesure.Tube.Dispose()
    $script:Mesure = $null
    Update-LigneMesure
    Set-Statut $Texte
}

function Read-Compteur {
    $m = $script:Mesure
    if (-not $m) { return }
    if (-not $m.Lecteur) {
        if (-not $m.Connexion.IsCompleted) { if ($m.Processus.HasExited -or [datetime]::Now -gt $m.Limite) { Stop-Mesure 'Le compteur d''images n''a pas démarré. Réessaie.' }; return }
        $m.Lecteur = [IO.StreamReader]::new($m.Tube)
        $m.Ligne = $m.Lecteur.ReadLineAsync()
    }
    while ($script:Mesure -and $m.Ligne.IsCompleted) {
        $ligne = if ($m.Ligne.Status -eq 'RanToCompletion') { $m.Ligne.Result }
        if ($null -eq $ligne) { return Stop-Mesure 'La mesure s''est arrêtée toute seule. Réessaie.' }
        Read-LigneCompteur ($ligne -split "`t")
        if ($script:Mesure) { $m.Ligne = $m.Lecteur.ReadLineAsync() }
    }
}

function Read-LigneCompteur([string[]]$v) {
    $m = $script:Mesure
    switch ($v[0]) {
        'Attente' { $m.Reste = [int]$v[1]; $m.Etape = if ($m.Reste) { 'Vu' } else { 'Attente' } }
        'Jeu' { $m.Etape = 'Vu'; $m.Reste = $AttenteMesure; $m.Jeu = Get-NomMesure $v[1] }
        'Mesure' { $m.Etape = 'Mesure'; $m.Reste = [int]$v[1] }
        'Resultat' { return Complete-Mesure $v }
        'Arret' {
            return Stop-Mesure $(switch ($v[1]) {
                    'attente' { 'Aucun jeu vu au premier plan : la mesure est annulée. Clique sur « Mesurer », puis retourne dans ton jeu.' }
                    'quitte' { "Tu as quitté $($m.Jeu) avant la fin : cette mesure n'est pas gardée." }
                    default { "$($m.Jeu) n'a presque pas affiché d'images pendant la mesure : elle n'est pas gardée." }
                })
        }
        'Erreur' { return Stop-Mesure $(if ($v[1] -eq 'acces') { 'Windows refuse de compter les images, même avec ton autorisation.' } else { "Windows n'a pas pu compter les images : $($v[1])" }) }
    }
    Update-LigneMesure
}

function Get-NomMesure([string]$Exe) {
    $jeu = (Get-ChoixJeux).Trouves | Where-Object { Test-MotifJeu $Exe $_.Motif } | Select-Object -First 1
    if ($jeu) { return $jeu.Nom }
    try { Get-NomJeu $Exe } catch { [IO.Path]::GetFileNameWithoutExtension($Exe) }
}

# Tout ce qu'Opti Monor sait lire et qui peut jouer sur les FPS, en clair. Ce qui ne répond pas est laissé de côté.
function Read-ReglagesMesure {
    $liste = [Collections.Generic.List[object]]::new()
    $noter = { param($nom, $valeur) if ($valeur) { $liste.Add([pscustomobject]@{ Nom = "$nom"; Valeur = "$valeur" }) } }
    & $noter 'Mode' $NomsModes[(Get-ModeActuel)]
    foreach ($partie in @(
            { Show-Ecrans; foreach ($c in Get-EcransOrdonnes) { $e = $c.Ecran; & $noter $c.Titre "$($e.Largeur) × $($e.Hauteur), $($e.Frequence) Hz$(if ($e.HdrPossible) { ", $(Format-Hdr $e.Hdr)" })" } }
            { $s = Read-Souris; if ($s) { & $noter 'Souris' "$($s.Frequence) Hz" } }
            {
                Update-Alimentation; $a = Get-Alimentation
                if ($a.Portable) { & $noter 'Courant' $(if ($a.Secteur -eq '1') { 'sur secteur' } else { 'sur batterie' }) }
                & $noter 'Mode d''alimentation' (Format-Alimentation Mode $a.Mode)
                & $noter 'Plan d''alimentation' ($a.Plans | Where-Object { $_.Actif } | Select-Object -First 1).Nom
            }
            { Update-Etats; foreach ($c in $Rangees.Values) { if ($c.Lu -in 'Active', 'Desactive', 'Partiel') { & $noter $c.Reglage.Nom (Format-EtatReglage $c.Lu) } } }
            {
                $carte = Get-CarteGraphique
                & $noter 'Carte graphique' $carte.Nom
                & $noter 'Pilote graphique' $carte.Version
                if ($ReglagesCarte[$carte.Marque]) { foreach ($o in Read-OptionsCarte $carte.Marque) { $r = $ReglagesCarte[$carte.Marque][$o.Cle]; if ($r -and $o.Possible) { & $noter $r.Nom (Format-OptionCarte $r $o) } } }
            }
            { foreach ($g in Read-Peripheriques | Group-Object { $_.Nom }) { & $noter $g.Name (@($g.Group | ForEach-Object { Format-EtatReglage $_.Etat } | Sort-Object) -join ', ') } }
        )) { try { & $partie } catch { } }
    $liste
}

# Le jeu est encore devant : les réglages lus maintenant sont ceux de la mesure.
function Complete-Mesure([string[]]$v) {
    $jeu = $script:Mesure.Jeu
    $reglages = @(Read-ReglagesMesure)
    $principal = $Cartes.Values | Where-Object { $_.Ecran.Principal } | Select-Object -First 1
    $m = [pscustomobject]@{
        Date = (Get-Date).ToString('yyyy-MM-ddTHH:mm:ss.fff', [Globalization.CultureInfo]::InvariantCulture); Jeu = $jeu; Note = ''
        Moyenne = [math]::Round([double]$v[1], 2); Un = [math]::Round([double]$v[2], 2); Dixieme = [math]::Round([double]$v[3], 2)
        Images = [int]$v[4]; Incertitude = [math]::Round([double]$v[5], 2); Ecran = [int]$principal.Ecran.Frequence; Reglages = $reglages; Langue = [Langue]::Code
    }
    $precedente = Get-Mesures | Where-Object { $_.Jeu -eq $jeu } | Select-Object -First 1
    $script:Mesures = @($m) + @(Get-Mesures) | Select-Object -First $MesuresGardees
    $script:Comparees = @{ Avant = "$($precedente.Date)"; Apres = $m.Date }
    Save-Mesures
    Stop-Mesure "$jeu : $(Format-Fps $m.Moyenne) FPS en moyenne, $(Format-Fps $m.Un) dans les moments les plus lents."
    Update-Fps
}

function Get-Mesures { if ($null -eq $script:Mesures) { $script:Mesures = @((Read-JsonGarde $FichierFps).Mesures | Where-Object { ($_.Date -as [datetime]) -and $_.Moyenne }) }; $script:Mesures }
function Save-Mesures { Write-Json $FichierFps @{ Mesures = @(Get-Mesures) } -Garder }

# --------------------------------------------------------------- Comparer ------

function Format-Fps([double]$n) { if ($n -ge 100) { '{0:0}' -f $n } else { '{0:0.#}' -f $n } }
function Format-EcartFps([double]$p) { "$(if ($p -gt 0) { '+' })$(if ([math]::Abs($p) -ge 10) { '{0:0}' -f $p } else { '{0:0.#}' -f $p }) %" }
function Format-DateMesure($m) { ([datetime]$m.Date).ToString('d MMM à HH:mm') }

# Deux mesures sans rien changer diffèrent déjà un peu : sous 3 %, ou sous ce que les mesures elles-mêmes varient, l'écart ne prouve rien.
function Compare-Mesures($Avant, $Apres) {
    $r = @{ Moyenne = 100 * ($Apres.Moyenne - $Avant.Moyenne) / $Avant.Moyenne; Un = 100 * ($Apres.Un - $Avant.Un) / $Avant.Un; Dixieme = 100 * ($Apres.Dixieme - $Avant.Dixieme) / $Avant.Dixieme }
    $r.Seuil = [math]::Max([double]3, 2 * [math]::Sqrt([math]::Pow($Avant.Incertitude, 2) + [math]::Pow($Apres.Incertitude, 2)))
    $r.Sens = if ($Avant.Jeu -ne $Apres.Jeu -or [math]::Abs($r.Moyenne) -lt $r.Seuil) { 0 } else { [math]::Sign($r.Moyenne) }
    # Les réglages sont notés en clair, dans la langue du moment. Avant la 1.11 : en français.
    $pareille = "$($Avant.Langue)".Replace('fr', '') -eq "$($Apres.Langue)".Replace('fr', '')
    $ancien = @{}; if ($pareille) { foreach ($x in $Avant.Reglages) { $ancien[$x.Nom] = $x.Valeur } }
    $r.Changes = @(foreach ($x in $Apres.Reglages) { if ($ancien.ContainsKey($x.Nom) -and $ancien[$x.Nom] -cne $x.Valeur) { @{ Nom = [Langue]::Lire($x.Nom); Avant = [Langue]::Lire($ancien[$x.Nom]); Apres = [Langue]::Lire($x.Valeur) } } })

    $r.Titre = if ($Avant.Jeu -ne $Apres.Jeu) { 'Deux jeux différents' } elseif (-not $r.Sens) { 'Pas de différence nette' } elseif ($r.Sens -gt 0) { 'Plus fluide' } else { 'Moins fluide' }
    $r.Texte = if ($Avant.Jeu -ne $Apres.Jeu) { 'L''écart vient des jeux, pas de tes réglages. Choisis deux mesures du même jeu.' }
    elseif (-not $r.Sens) { "Sous $([math]::Ceiling($r.Seuil)) %, l'écart peut venir du hasard : l'endroit du jeu, les autres joueurs." }
    elseif ($r.Changes.Count -gt 1) { "$($r.Changes.Count) réglages ont changé entre les deux : pour savoir lequel compte, change-en un seul à la fois." }
    elseif ($r.Changes.Count) { 'Un seul réglage a changé entre les deux. Refais la mesure une fois pour en être sûr.' }
    elseif (-not $pareille) { 'Ces deux mesures n''ont pas été faites dans la même langue : leurs réglages ne se comparent pas.' }
    else { 'Aucun réglage lu par Opti Monor n''a changé : l''écart vient du jeu, du BIOS ou d''un autre logiciel.' }
    # À moins de 2 % de la fréquence de l'écran, des deux côtés : quelque chose bloque les FPS.
    if ($Avant.Jeu -eq $Apres.Jeu -and @($Avant, $Apres | Where-Object { $_.Ecran -and [math]::Abs($_.Moyenne - $_.Ecran) / $_.Ecran -lt 0.02 }).Count -eq 2) {
        $r.Texte = "Tes FPS sont bloqués à $($Apres.Ecran), la fréquence de ton écran : une limite cache la différence. Enlève-la le temps de mesurer (limite de FPS du jeu et synchronisation verticale)."
    }
    $r
}

# ------------------------------------------------------------------- Page ------

function Update-LigneMesure {
    $l = $LignesFps.Mesure; $m = $script:Mesure
    if (-not $l) { return }
    $l.Titre.Text = if (-not $m) { 'Nouvelle mesure' } else { switch ($m.Etape) { 'Attente' { 'Retourne dans ton jeu' } 'Vu' { "$($m.Jeu) : la mesure commence dans $($m.Reste) s" } 'Mesure' { "$($m.Jeu) : encore $($m.Reste) s" } } }
    Set-Detail $l $(if (-not $m) { $NouvelleMesure } else { switch ($m.Etape) { 'Attente' { 'La mesure commencera 10 secondes après, au premier son.' } 'Vu' { 'Va à l''endroit du jeu que tu veux mesurer.' } 'Mesure' { 'Continue à jouer. Si tu quittes le jeu, la mesure s''arrête.' } } })
    $l.Bouton.Content = if ($m) { 'Annuler' } else { 'Mesurer' }
    $l.Bouton.Style = $Fenetre.FindResource($(if ($m) { [Windows.Controls.Button] } else { 'Principal' }))
}

# Les deux menus proposent toutes les mesures ; le nom du jeu n'y est que s'il y en a plusieurs.
function Update-Comparaison {
    $mesures = @(Get-Mesures)
    foreach ($nom in 'TitreComparer', 'CadreComparer') { $UI[$nom].Visibility = if ($mesures.Count -gt 1) { 'Visible' } else { 'Collapsed' } }
    if ($mesures.Count -lt 2) { return }
    $choisie = { param($date, $sinon) $m = $mesures | Where-Object { $_.Date -eq $date } | Select-Object -First 1; if ($m) { $m } else { $sinon } }
    $apres = & $choisie $script:Comparees.Apres $mesures[0]
    $rang = [array]::IndexOf($mesures, $apres)
    $sinon = @($mesures | Select-Object -Skip ($rang + 1) | Where-Object { $_.Jeu -eq $apres.Jeu }) + @($mesures | Where-Object { $_ -ne $apres }) | Select-Object -First 1
    $avant = & $choisie $script:Comparees.Avant $sinon
    $plusieurs = @($mesures | Group-Object Jeu).Count -gt 1
    $options = @($mesures | ForEach-Object { @{ Texte = "$(if ($plusieurs) { "$($_.Jeu), " })$(if ($_.Note) { "$($_.Note), " })$(Format-DateMesure $_)"; Valeur = $_.Date } })
    foreach ($c in @{ Nom = 'Avant'; Mesure = $avant }, @{ Nom = 'Apres'; Mesure = $apres }) {
        Set-Choix $LignesFps["Menu$($c.Nom)"] $options $c.Mesure.Date
        $UI["Grand$($c.Nom)"].Text = Format-Fps $c.Mesure.Moyenne
    }
    $r = Compare-Mesures $avant $apres
    $UI.EcartFps.Text = Format-EcartFps $r.Moyenne
    $UI.EcartFps.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($r.Sens -gt 0) { 'Charge' } elseif ($r.Sens) { 'Critique' } else { 'Discret' }))
    $UI.VerdictFps.Text = $r.Titre
    $UI.TexteVerdict.Text = $r.Texte
    $UI.ListeEcarts.Children.Clear()
    $lignes = @(
        @{ Nom = 'Moments les plus lents'; Detail = 'Les 1 % d''images les plus longues à arriver (« 1 % low ») : les ralentissements que tu sens.'; Avant = "$(Format-Fps $avant.Un) FPS"; Apres = "$(Format-Fps $apres.Un) FPS ($(Format-EcartFps $r.Un))" }
        @{ Nom = 'Plus grosses saccades'; Detail = 'Les 0,1 % les plus longues (« 0,1 % low »). Varie beaucoup d''une mesure à l''autre.'; Avant = "$(Format-Fps $avant.Dixieme) FPS"; Apres = "$(Format-Fps $apres.Dixieme) FPS ($(Format-EcartFps $r.Dixieme))" }
        @{ Groupe = 'Ce qui a changé entre les deux' }
    ) + $(if ($r.Changes) { $r.Changes } else { @{ Nom = 'Rien de ce qu''Opti Monor sait lire.' } })
    foreach ($l in $lignes) { [void]$UI.ListeEcarts.Children.Add((New-LigneFiche $l)) }
}

function Update-Fps {
    Update-LigneMesure
    Update-Comparaison
    $mesures = @(Get-Mesures)
    $UI.TitreMesures.Visibility = if ($mesures) { 'Visible' } else { 'Collapsed' }
    $UI.ListeMesures.Children.Clear()
    foreach ($m in $mesures) {
        $valeur = [Windows.Controls.TextBlock]@{ Text = "$(Format-Fps $m.Moyenne) FPS"; FontWeight = 'SemiBold'; VerticalAlignment = 'Center' }
        $note = New-Bouton $(if ($m.Note) { 'Changer la note' } else { 'Ajouter une note' }) $m { param($m) Show-NoteMesure $m }
        $oter = New-Bouton 'Supprimer' $m { param($m) Remove-Mesure $m }
        foreach ($b in $note, $oter) { $b.Style = $Fenetre.FindResource('Lien') }
        $ligne = New-Ligne $m.Jeu "$(if ($m.Note) { "$($m.Note). " })$(Format-DateMesure $m), $(Format-Fps $m.Un) FPS dans les moments les plus lents." @($valeur, $note, $oter) -Horizontal
        foreach ($b in $note, $oter) { $b.Margin = '18,0,0,0' }
        [void]$UI.ListeMesures.Children.Add($ligne.Bloc)
    }
}

function Remove-Mesure($m) {
    $script:Mesures = @(Get-Mesures | Where-Object { $_.Date -ne $m.Date })
    Save-Mesures; Update-Fps
    Set-Statut "Mesure de $($m.Jeu) du $(Format-DateMesure $m) supprimée."
}

# Pour ce qu'Opti Monor ne peut pas lire : un réglage du jeu, du BIOS, un undervolt.
function Show-NoteMesure($m) {
    $champ = [Windows.Controls.TextBox]@{ Text = $m.Note; Width = 300; MaxLength = 40 }
    [Windows.Automation.AutomationProperties]::SetName($champ, 'Note de la mesure')
    $script:NoteMesure = @{ Mesure = $m; Champ = $champ }
    Show-Fiche @{
        Titre = "Note pour $($m.Jeu), $(Format-DateMesure $m)"; Texte = 'Écris ce qu''Opti Monor ne peut pas voir : un réglage du jeu, du BIOS, un undervolt. Exemple : « ombres au minimum ».'
        Lignes = @(@{ Nom = 'Note'; Controle = $champ }); Valider = 'Enregistrer'; Fermer = 'Annuler'
        Action = { $script:NoteMesure.Mesure.Note = $script:NoteMesure.Champ.Text.Trim(); Save-Mesures; Update-Fps }
    }
    [void]$champ.Focus(); $champ.SelectAll()
}

function Show-Fps { Update-Fps }

function Update-PiedFps { if ($LignesFps.Mesure) { $LignesFps.Mesure.Bouton.IsEnabled = [bool]$script:Mesure -or (-not $script:Occupe -and -not $script:Essai) } }

function Connect-Fps {
    $bouton = New-Bouton 'Mesurer' $null { if ($script:Mesure) { Stop-Mesure 'Mesure annulée.' } else { Start-Mesure } }
    $LignesFps.Mesure = New-Ligne 'Nouvelle mesure' $NouvelleMesure $bouton
    $LignesFps.Mesure.Bouton = $bouton
    [void]$UI.ListeMesure.Children.Add($LignesFps.Mesure.Bloc)
    foreach ($c in @{ Nom = 'Avant'; Titre = 'Mesure d''avant' }, @{ Nom = 'Apres'; Titre = 'Mesure d''après' }) {
        $menu = New-Choix $c.Titre @(@{ Texte = ''; Valeur = '' }) '' $c.Nom { param($nom, $date) $script:Comparees[$nom] = $date; Update-Comparaison }
        $menu.Width = [double]::NaN
        $LignesFps["Menu$($c.Nom)"] = $menu
        $UI["Place$($c.Nom)"].Child = $menu
    }
}
