# Vérifie l'onglet FPS avec un faux PC et un faux compteur d'images, puis les calculs du vrai compteur. Aucun jeu n'est lancé ni touché.
#   powershell -STA -File Tests-Fps.ps1
#   powershell -STA -File Tests-Fps.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorFps-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
function Wait-Fenetre([scriptblock]$Condition = { $false }, [double]$Secondes = 5) {
    $limite = [datetime]::Now.AddSeconds($Secondes)
    while ([datetime]::Now -lt $limite) {
        $Fenetre.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 20
    }
}
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.4
    $racine = $Fenetre.Content
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
    $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
    $image.Render($fond); $image.Render($racine)
    $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
    $flux = [IO.File]::Create((Join-Path $Captures "$Nom.png")); $png.Save($flux); $flux.Close()
}

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }   # jamais le vrai moteur en administrateur
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }
    $Donnees = $Temp

    # ---- Faux PC ----
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](1000, 8000) }
    function Test-GHub { $true }
    function Read-Souris { $script:FausseSouris.PSObject.Copy() }
    $script:FausseAlim = @{ Plans = @(@{ Id = 'p1'; Actif = $true; Nom = 'Utilisation normale' }); Mode = @($ModesPuissance.Keys)[1]; Ecran = '600'; Veille = '1800'; Portable = $false; Secteur = '1' }
    function Read-Alimentation { $script:FausseAlim.Clone() }
    $script:Faux = @([pscustomobject]@{ Id = 'P'; Peripherique = '\\.\P'; Nom = 'Modèle P'; Largeur = 2560; Hauteur = 1440; Frequence = 240; Frequences = [int[]](60, 240); Principal = $true; X = 0; Y = 0; HdrPossible = $true; Hdr = $false })
    function Read-Ecrans { $script:Faux }
    $script:FauxEtats = @{}; foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Active' }
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Read-Etat { }
    function Get-CarteGraphique { [pscustomobject]@{ Marque = 'AMD'; Nom = 'Radeon TEST'; Memoire = 24GB; Version = $script:FauxPilote } }
    $script:FauxPilote = '26.10.1'; $script:FausseLimite = 0; $script:PanneCarte = $false
    function Read-OptionsCarte { if ($script:PanneCarte) { throw 'panne' }; [pscustomobject]@{ Cle = 'AntiLag'; Possible = $true; Valeur = 1; Min = 0; Max = 1 }; [pscustomobject]@{ Cle = 'LimiteFps'; Possible = $true; Valeur = $script:FausseLimite; Min = 30; Max = 1000 }; [pscustomobject]@{ Cle = 'Boost'; Possible = $false; Valeur = 0; Min = 0; Max = 1 } }
    function Read-LignesPeripheriques { "A`tHDA\1`tMicro virtuel`t0`tx`tx`t0`t0`t"; "A`tHDA\2`tSon HDMI`t22`tx`tx`t1`t0`t"; "A`tHDA\3`tSon HDMI`t0`tx`tx`t0`t0`t" }
    function Update-Jeux { }
    $script:ChoixJeux = @{ Trouves = @([pscustomobject]@{ Cle = 'f'; Nom = 'Fortnite'; Lanceur = 'Epic'; Motif = 'C:\Jeux\Fortnite\*' }); Choix = @{}; Ajoutes = @() }

    # Le faux compteur : le test écrit lui-même dans le tube, comme Fps.exe.
    $script:Libre = $true; $script:Refus = $false; $script:Demandes = @(); $script:Fini = $false
    function Test-MesureLibre { $script:Libre }
    function Start-Compteur([string]$Tube, [bool]$Admin) {
        $script:Demandes += "admin=$Admin"
        if ($script:Refus) { return }
        $script:Client = [IO.Pipes.NamedPipeClientStream]::new('.', $Tube, 'Out'); $script:Client.Connect(3000)
        $script:Plume = [IO.StreamWriter]::new($script:Client); $script:Plume.AutoFlush = $true
        [pscustomobject]@{ HasExited = $false }
    }
    # Attend que l'application ait lu toutes les lignes, ou que la mesure soit finie : une durée fixe serait trop courte sur un PC chargé.
    $lireLigne = ${function:Read-LigneCompteur}
    function Read-LigneCompteur([string[]]$v) { & $lireLigne $v; $script:Lues++ }
    $dire = { param([string[]]$lignes) $script:Lues = 0; foreach ($l in $lignes) { $script:Plume.WriteLine(($l -replace '\|', "`t")) }; Wait-Fenetre { $script:Lues -ge $lignes.Count -or -not $script:Mesure } }
    $ligneMesure = { "$($LignesFps.Mesure.Titre.Text) / $($LignesFps.Mesure.Bouton.Content)" }

    Update-Etats; Update-Souris; Show-Ecrans
    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    $UI.OngletFps.IsChecked = $true; Wait-Fenetre -Secondes 0.2

    Write-Host "`nAucune mesure"
    Test-Egal 'une seule chose à faire' "$(& $ligneMesure) $($UI.CadreComparer.Visibility) $($UI.TitreMesures.Visibility)" 'Nouvelle mesure / Mesurer Collapsed Collapsed'
    Save-Image '1-vide'

    Write-Host "`nMesurer"
    $script:Refus = $true; $script:Libre = $false
    Invoke-Clic $LignesFps.Mesure.Bouton
    Test-Egal 'autorisation demandée puis refusée' "$($script:Demandes) $($null -eq $script:Mesure) $($UI.Statut.Text)" 'admin=True True Autorisation refusée : rien n''a été mesuré.'
    $script:Refus = $false; $script:Libre = $true; $script:Demandes = @()
    Invoke-Clic $LignesFps.Mesure.Bouton
    & $dire 'Attente|0'
    Test-Egal 'sans autorisation si Windows le permet' "$($script:Demandes) $(& $ligneMesure)" 'admin=False Retourne dans ton jeu / Annuler'
    & $dire 'Jeu|C:\Jeux\Fortnite\Binaries\Fortnite-Win64-Shipping.exe', 'Attente|7'
    Test-Egal 'le jeu est reconnu' (& $ligneMesure) 'Fortnite : la mesure commence dans 7 s / Annuler'
    & $dire 'Attente|0'
    Test-Egal 'il n''est plus devant' (& $ligneMesure) 'Retourne dans ton jeu / Annuler'
    & $dire 'Jeu|C:\Jeux\Fortnite\Binaries\Fortnite-Win64-Shipping.exe', 'Mesure|60', 'Mesure|43'
    Test-Egal 'le temps qui reste' (& $ligneMesure) 'Fortnite : encore 43 s / Annuler'
    Save-Image '2-en-cours'
    & $dire 'Arret|quitte'
    Test-Egal 'jeu quitté : rien n''est gardé' "$(& $ligneMesure) $(@(Get-Mesures).Count) $($UI.Statut.Text)" 'Nouvelle mesure / Mesurer 0 Tu as quitté Fortnite avant la fin : cette mesure n''est pas gardée.'
    Invoke-Clic $LignesFps.Mesure.Bouton; & $dire 'Attente|0'; Invoke-Clic $LignesFps.Mesure.Bouton
    Test-Egal 'annuler ferme le tube : le compteur s''arrête' "$($UI.Statut.Text) $(try { $script:Plume.WriteLine('Attente'); 'encore ouvert' } catch { 'fermé' })" 'Mesure annulée. fermé'
    Invoke-Clic $LignesFps.Mesure.Bouton; & $dire 'Attente|0'; $script:Client.Dispose(); Wait-Fenetre { -not $script:Mesure }
    Test-Egal 'compteur arrêté tout seul' "$($UI.Statut.Text) $($null -eq $script:Mesure)" 'La mesure s''est arrêtée toute seule. Réessaie. True'
    foreach ($cas in @('Arret|attente', 'Aucun jeu vu au premier plan : la mesure est annulée. Clique sur « Mesurer », puis retourne dans ton jeu.'), @('Erreur|acces', 'Windows refuse de compter les images, même avec ton autorisation.'), @('Erreur|Le disque', 'Windows n''a pas pu compter les images : Le disque')) {
        Invoke-Clic $LignesFps.Mesure.Bouton; & $dire $cas[0]; Test-Egal "message : $($cas[0])" $UI.Statut.Text $cas[1]
    }
    $mesurer = { param($resultat, $exe = 'C:\Jeux\Fortnite\Binaries\Fortnite-Win64-Shipping.exe') Invoke-Clic $LignesFps.Mesure.Bouton; & $dire "Jeu|$exe", 'Mesure|1', $resultat; Wait-Fenetre { -not $script:Mesure } }
    $fil = [Threading.Thread]::CurrentThread; $culture = $fil.CurrentCulture; $autre = $culture.Clone(); $autre.DateTimeFormat.TimeSeparator = 'h'; $fil.CurrentCulture = $autre
    & $mesurer 'Resultat|187.4231|120.5|80.25|11245|0.8|x'
    $fil.CurrentCulture = $culture
    $m = @(Get-Mesures)[0]
    Test-Egal 'heure réglée à la façon « 22h15 » dans Windows : la mesure se relit' "$($m.Date -match '^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}$')" 'True'
    Test-Egal 'première mesure gardée' "$($m.Jeu) $($m.Moyenne) $($m.Un) $($m.Dixieme) $($m.Images) $($m.Ecran) / $($UI.Statut.Text)" 'Fortnite 187.42 120.5 80.25 11245 240 / Fortnite : 187 FPS en moyenne, 121 dans les moments les plus lents.'
    Test-Egal 'une seule : rien à comparer' "$($UI.CadreComparer.Visibility) $($UI.TitreMesures.Visibility) $($UI.ListeMesures.Children.Count)" 'Collapsed Visible 1'
    $lire = { param($nom) ($m.Reglages | Where-Object { $_.Nom -eq $nom }).Valeur }
    Test-Egal 'les réglages du moment sont retenus' "$(& $lire 'Mode') | $(& $lire 'First screen') | $(& $lire 'Souris') | $(& $lire 'Mode d''alimentation') | $(& $lire 'Plan d''alimentation') | $(& $lire 'Pilote graphique') | $(& $lire 'Radeon Anti-Lag') | $(& $lire 'Limite de FPS') | $(& $lire 'Mode Jeu de Windows') | $(& $lire 'Son HDMI') | $(& $lire 'Radeon Boost')" 'Bureautique | 2560 × 1440, 240 Hz, HDR désactivé | 1000 Hz | équilibré | Utilisation normale | 26.10.1 | activé | Aucune limite | activé | activé, désactivé | '

    Write-Host "`nComparer"
    $script:FauxEtats.ModeJeuWindows = 'Desactive'
    & $mesurer 'Resultat|205.1|133.2|82.1|12306|0.9|x'
    $vu = { "$($UI.GrandAvant.Text) $($UI.GrandApres.Text) $($UI.EcartFps.Text) $($UI.VerdictFps.Text)" }
    $lignes = { @($UI.ListeEcarts.Children | ForEach-Object { if ($_.Tag -eq 'Groupe') { "[$($_.Text)]" } else { "$($_.FindName('Nom').Text)$(if ($_.FindName('Apres').Text) { " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" })" } }) -join ' | ' }
    Test-Egal 'avant et après, tout seul' "$($UI.CadreComparer.Visibility) $(& $vu)" 'Visible 187 205 +9,4 % Plus fluide'
    Test-Egal 'le détail et ce qui a changé' (& $lignes) 'Moments les plus lents : 121 FPS → 133 FPS (+11 %) | Plus grosses saccades : 80,3 FPS → 82,1 FPS (+2,3 %) | [Ce qui a changé entre les deux] | Mode Jeu de Windows : activé → désactivé'
    Test-Egal 'conseil avec un seul changement' $UI.TexteVerdict.Text 'Un seul réglage a changé entre les deux. Refais la mesure une fois pour en être sûr.'
    Save-Image '3-comparer'
    $script:FausseSouris.Frequence = 8000; $script:FausseLimite = 144; $script:PanneCarte = $false; $script:FauxPilote = '26.12.1'
    & $mesurer 'Resultat|140.2|110|70|8412|0.5|x'
    Test-Egal 'plusieurs changements : on ne sait pas lequel' "$(& $vu) / $($UI.TexteVerdict.Text)" '205 140 -32 % Moins fluide / 3 réglages ont changé entre les deux : pour savoir lequel compte, change-en un seul à la fois.'
    & $mesurer 'Resultat|143|109|72|8580|0.6|x'
    Test-Egal 'petit écart : le hasard' "$(& $vu) / $($UI.TexteVerdict.Text) / $((& $lignes) -replace '.*\] \| ')" '140 143 +2 % Pas de différence nette / Sous 3 %, l''écart peut venir du hasard : l''endroit du jeu, les autres joueurs. / Rien de ce qu''Opti Monor sait lire.'
    & $mesurer 'Resultat|155|109|72|9300|6|x'
    Test-Egal 'mesure instable : il faut un plus gros écart' "$(& $vu) / $($UI.TexteVerdict.Text)" '143 155 +8,4 % Pas de différence nette / Sous 13 %, l''écart peut venir du hasard : l''endroit du jeu, les autres joueurs.'
    & $mesurer 'Resultat|171|109|72|10260|0.5|x'; & $mesurer 'Resultat|200|109|72|12000|0.5|x'
    Test-Egal 'écart sans réglage changé' $UI.TexteVerdict.Text 'Aucun réglage lu par Opti Monor n''a changé : l''écart vient du jeu, du BIOS ou d''un autre logiciel.'
    & $mesurer 'Resultat|239.6|200|150|14376|0.1|x'; & $mesurer 'Resultat|240.1|210|160|14406|0.1|x'
    Test-Egal 'FPS bloqués par l''écran' $UI.TexteVerdict.Text 'Tes FPS sont bloqués à 240, la fréquence de ton écran : une limite cache la différence. Enlève-la le temps de mesurer (limite de FPS du jeu et synchronisation verticale).'
    Write-Host "`nD'autres jeux, les menus, les notes"
    [IO.File]::WriteAllText("$Temp\Mon_Jeu-Win64-Shipping.exe", 'x')
    & $mesurer 'Resultat|58.94|45.05|30|3536|1|x' "$Temp\Mon_Jeu-Win64-Shipping.exe"
    Test-Egal 'jeu inconnu : nommé d''après son programme, comparé à rien du même jeu' "$(@(Get-Mesures)[0].Jeu) $($UI.VerdictFps.Text) / $($UI.TexteVerdict.Text)" 'Mon Jeu Deux jeux différents / L''écart vient des jeux, pas de tes réglages. Choisis deux mesures du même jeu.'
    Test-Egal 'les menus donnent le jeu quand il y en a plusieurs' "$(@($LignesFps.MenuAvant.Items | ForEach-Object { ($_.Content -split ',')[0] } | Sort-Object -Unique) -join ' ') $($LignesFps.MenuAvant.Items.Count)" 'Fortnite Mon Jeu 10'
    $LignesFps.MenuAvant.SelectedIndex = 9; $LignesFps.MenuApres.SelectedIndex = 8
    Test-Egal 'choisies à la main' (& $vu) '187 205 +9,4 % Plus fluide'
    $premiere = @(Get-Mesures)[-1]
    $liens = $UI.ListeMesures.Children[9].FindName('Droite').Children
    Test-Egal 'la liste, la plus récente en premier' "$($UI.ListeMesures.Children[0].FindName('Titre').Text) $($liens[0].Text) $($liens[1].Content) $($liens[2].Content)" 'Mon Jeu 187 FPS Ajouter une note Supprimer'
    Invoke-Clic $liens[1]
    Test-Egal 'fenêtre de la note' "$($UI.TitreFiche.Text -replace ', .*') / $($UI.ValiderFiche.Content)" 'Note pour Fortnite / Enregistrer'
    $script:NoteMesure.Champ.Text = ' ombres au minimum '
    Save-Image '4-note'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'la note est gardée et visible' "$($premiere.Note) / $(($LignesFps.MenuAvant.SelectedItem.Content -split ', ')[1]) / $(($UI.ListeMesures.Children[9].FindName('Detail').Text -split '\. ')[0]) / $($UI.ListeMesures.Children[9].FindName('Droite').Children[1].Content)" 'ombres au minimum / ombres au minimum / ombres au minimum / Changer la note'
    $script:Mesures = $null
    Test-Egal 'tout est relu du fichier' "$(@(Get-Mesures).Count) $(@(Get-Mesures)[-1].Note) $(@(@(Get-Mesures)[-1].Reglages).Count -gt 20)" '10 ombres au minimum True'
    Update-Fps
    Invoke-Clic $UI.ListeMesures.Children[8].FindName('Droite').Children[2]
    Test-Egal 'supprimer une mesure comparée' "$(@(Get-Mesures).Count) $($UI.ListeMesures.Children.Count) $($UI.GrandAvant.Text) $($UI.GrandApres.Text) $($UI.Statut.Text -replace ' du .*')" '9 9 187 58,9 Mesure de Fortnite'
    Save-Image '5-liste'
    foreach ($i in 1..70) { $script:Mesures = @([pscustomobject]@{ Date = '2026-01-01T00:{0:00}:{1:00}' -f [math]::Floor($i / 60), ($i % 60); Jeu = 'x'; Moyenne = 1 }) + @(Get-Mesures) }
    & $mesurer 'Resultat|100|90|80|6000|1|x'
    Test-Egal 'pas plus de 60 gardées' @(Get-Mesures).Count 60
    $script:PanneCarte = $true
    Test-Egal 'un pilote muet n''empêche pas le reste' "$(@(Read-ReglagesMesure | Where-Object { $_.Nom -in 'Pilote graphique', 'Micro virtuel', 'Radeon Anti-Lag' }).Nom -join ', ')" 'Pilote graphique, Micro virtuel'
    [IO.File]::WriteAllText($FichierFps, '{ "Mesures": [ { "Date": "hier", "Jeu": "x", "Moyenne": 1 }, { "Date": "2026-01-01T00:00:00", "Jeu": "y", "Moyenne": 1 } ] }'); $script:Mesures = $null
    Test-Egal 'date illisible : mesure laissée de côté' @(Get-Mesures).Jeu 'y'
    [IO.File]::WriteAllText($FichierFps, '{ abîmé'); $script:Mesures = $null
    Test-Egal 'fichier abîmé : la version d''avant est reprise' "$(@(Get-Mesures).Count -gt 0) $(Test-Path "$FichierFps.abime")" 'True True'
    foreach ($f in $FichierFps, "$FichierFps.bak") { [IO.File]::WriteAllText($f, '{ abîmé') }; $script:Mesures = $null
    Test-Egal 'les deux abîmés : liste vide' @(Get-Mesures).Count 0
    $script:Mesures = @([pscustomobject]@{ Date = '2026-01-01T00:00:00'; Jeu = 'x'; Note = ''; Moyenne = 100; Un = 50; Dixieme = 20; Incertitude = 1; Ecran = 240; Reglages = @() }, [pscustomobject]@{ Date = '2026-01-01T00:01:00'; Jeu = 'x'; Note = ''; Moyenne = 50; Un = 25; Dixieme = 10; Incertitude = 1; Ecran = 240; Reglages = @() })
    Update-Fps; Test-Egal 'mesures sans réglages' (& $vu) '50 100 +100 % Plus fluide'

    Write-Host "`nLes calculs du compteur (Lanceur\Fps.cs)"
    $programme = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'Lanceur\Fps.exe')))
    $resumer = $programme.GetType('Calcul').GetMethod('Resumer')
    $calcul = { param($ecarts) $t = [Collections.Generic.List[long]]::new(); $x = [long]133000000000000000; $t.Add($x); foreach ($e in $ecarts) { $x += [long]($e * 10000); $t.Add($x) }; $r = $resumer.Invoke($null, @(, $t)); if ($r) { @($r | ForEach-Object { [math]::Round($_, 2) }) -join ' ' } else { 'rien' } }
    Test-Egal 'régulier : 100 FPS partout' (& $calcul (@(10) * 1200)) '100 100 100 0,08'
    # 1000 images : 990 à 10 ms, 9 à 20 ms, 1 à 60 ms. Moyenne : 1000 / 10,14 s. 1 % : (9 x 20 + 60) / 10 = 24 ms. 0,1 % : 60 ms.
    Test-Egal 'saccades : moyenne, 1 % et 0,1 %' ((& $calcul (@(10) * 500 + @(20) * 9 + @(60) + @(10) * 490)) -replace ' [\d,]+$') '98,62 41,67 16,67'
    Test-Egal 'rythme qui change en route : incertitude' ([double]((& $calcul (@(10) * 600 + @(20) * 300)) -split ' ')[3] -gt 10) 'True'
    Test-Egal 'trop peu d''images' (& $calcul (@(10) * 50)) 'rien'

    if (& { . ([scriptblock]::Create("function Test-MesureLibre { try { [void](Invoke-Programme Fps 'peut' 'x'); `$true } catch { `$false } }")); Test-MesureLibre }) {
        Write-Host "`nLe vrai compteur, sans jeu"
        $nom = "OptiMonor.Fps.Test$PID"; $tube = [IO.Pipes.NamedPipeServerStream]::new($nom, 'In', 1, 'Byte', 'Asynchronous'); $connexion = $tube.WaitForConnectionAsync()
        $p = Start-Process -FilePath (Join-Path $PSScriptRoot 'Lanceur\Fps.exe') -ArgumentList "mesurer $nom $PID 5 600" -WindowStyle Hidden -PassThru; [void]$p.Handle
        Test-Egal 'il se présente' "$($connexion.Wait(5000)) $(([IO.StreamReader]::new($tube).ReadLine() -split "`t")[0])" 'True Attente'
        $tube.Dispose(); $chrono = [Diagnostics.Stopwatch]::StartNew()
        Test-Egal 'il s''arrête quand l''application ferme le tube' "$($p.WaitForExit(6000)) $($p.ExitCode)" 'True 3'
        Test-Egal 'Windows ne suit plus rien' @(& logman.exe query -ets 2>$null | Where-Object { $_ -match 'Opti Monor' }).Count 0
    }

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
