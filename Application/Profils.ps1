# Onglet Profils : ce que chaque mode doit régler. Un profil retient la fréquence et les DPI de la souris, la résolution, la fréquence
# et le HDR des écrans, la veille, les réglages Windows et, en jeu, le lanceur dont on a besoin. Il s'applique en passant
# dans son mode, ou à la demande. Chargé par Application.ps1. Tout est dans Donnees\profils.json.
#
# En revenant en Bureautique, ce que le profil Bureautique ne règle pas reprend la valeur d'avant le jeu.
# Les réglages qui demandent un redémarrage ne suivent pas les profils.

$FichierProfils = Join-Path $Donnees 'profils.json'
$NomsModes = @{ Bureau = 'Bureautique'; Jeu = 'Jeu' }
$NePasChanger = 0             # fréquence choisie « Ne pas changer » ; $null = pas encore choisie
$Colonnes = @{}                # mode -> contrôles de sa colonne
$script:Profils = $null        # @{ Liste; Choix = @{ Jeu; Bureau }; Avant = @{ Souris; Resolutions; Ecrans; Hdr; Reglages }; Modeles }
$script:Passage = $null        # profil en cours d'application
$script:LanceurActif = ''      # dernier lanceur appliqué depuis l'ouverture

# ----------------------------------------------------------- Lire, écrire ------

# Ce que contient un profil est décrit dans Lanceur\Profils.cs.
function New-Profil([string]$Nom, [string]$Mode, [string]$Lanceur) { [Profils]::Nouveau($Nom, $Mode, $Lanceur) }

# Ecrans : leur fréquence. Resolutions : « 2560x1440 ».
$FichierAvant = Join-Path $Donnees 'avant.json'   # le même, mis de côté le temps que le dossier serve ailleurs (Test-AutrePc)
function New-Avant { @{ Souris = $null; Dpi = $null; Resolutions = @{}; Ecrans = @{}; Hdr = @{}; Alimentation = @{}; Reglages = @{} } }

function ConvertTo-Avant($Lu) {
    @{ Souris = $Lu.Souris; Dpi = $Lu.Dpi; Resolutions = ConvertTo-Table $Lu.Resolutions; Ecrans = ConvertTo-Table $Lu.Ecrans; Hdr = ConvertTo-Table $Lu.Hdr; Alimentation = ConvertTo-Table $Lu.Alimentation; Reglages = ConvertTo-Table $Lu.Reglages }
}
function Switch-Avant {
    $lu = Read-Json $FichierAvant
    $script:Profils.Avant = if ($lu) { ConvertTo-Avant $lu } else { New-Avant }
    Save-Profils
    [IO.File]::Delete($FichierAvant)
}

# Met un profil lu sur le disque au format actuel. Une ligne coupée dans l'ancien format devient « Ne pas changer ».
function Convert-Profil($Lu) { [Profils]::Convertir($Lu) }

function Read-Profils {
    $p = @{ Liste = @(); Choix = @{}; Avant = New-Avant; Modeles = @() }
    $json = Read-JsonGarde $FichierProfils
    $script:DateProfils = [IO.File]::GetLastWriteTimeUtc($FichierProfils)
    if ($json) {
        try {
            $p.Liste = @($json.Liste | Where-Object { $_.Id -and $_.Nom -and $_.Mode -in 'Jeu', 'Bureau' } | ForEach-Object { Convert-Profil $_ })
            $p.Choix = ConvertTo-Table $json.Choix
            $p.Avant = ConvertTo-Avant $json.Avant
            $p.Modeles = @(if ($json.Modeles -is [bool]) { if ($json.Modeles) { 'Epic', 'Steam', 'Riot' } } else { $json.Modeles | Where-Object { $_ } })   # avant la 2.1 : les trois d'un coup
        }
        catch {
            # Contenu qu'on ne comprend pas : gardé de côté, on repart des profils de base.
            Move-Item -LiteralPath $FichierProfils -Destination "$FichierProfils.abime" -Force
            $script:Abimes += @{ Fichier = $FichierProfils; Repris = $false }
            $p = @{ Liste = @(); Choix = @{}; Avant = New-Avant; Modeles = @() }
        }
    }
    if ($json) { Convert-NomsBase $p.Liste $json.Langue }
    $p.Langue = [Langue]::Code
    foreach ($mode in 'Bureau', 'Jeu') { if (-not @($p.Liste | Where-Object { $_.Mode -eq $mode })) { $p.Liste += New-Profil $NomsModes[$mode] $mode } }
    # Fortnite, Steam et Riot Games : ajoutés quand leur lanceur est installé, et une seule fois, pour pouvoir les supprimer.
    foreach ($l in Get-Lanceurs | Where-Object { $_.Profil -and $_.Id -notin $p.Modeles -and (Test-TraceLanceur $_.Id) }) {
        if (-not @($p.Liste | Where-Object { $_.Mode -eq 'Jeu' -and $_.Nom -eq $l.Profil })) { $p.Liste += New-Profil $l.Profil 'Jeu' $l.Id }
        $p.Modeles += $l.Id
    }
    foreach ($mode in 'Bureau', 'Jeu') {
        if ($p.Choix[$mode] -notin @($p.Liste | Where-Object { $_.Mode -eq $mode }).Id) { $p.Choix[$mode] = @($p.Liste | Where-Object { $_.Mode -eq $mode })[0].Id }
    }
    $p
}

# Le profil de base porte le nom de son mode : il suit la langue de l'application, seulement si elle a changé depuis. $Langue : celle où la liste a été enregistrée.
function Convert-NomsBase($Liste, [string]$Langue) {
    if (-not $Langue) { $Langue = 'fr' }   # avant la 1.11
    if ($Langue -eq [Langue]::Code) { return }
    foreach ($mode in 'Bureau', 'Jeu') {
        $autre = @{ Bureau = 'Bureautique;Desktop'; Jeu = 'Jeu;Gaming' }[$mode] -split ';' | Where-Object { $_ -ne $NomsModes[$mode] }
        $base = @($Liste | Where-Object { $_.Mode -eq $mode -and $_.Nom -eq $autre })
        if ($base.Count -eq 1 -and $NomsModes[$mode] -notin @($Liste | Where-Object { $_.Mode -eq $mode } | ForEach-Object { $_.Nom })) { $base[0].Nom = $NomsModes[$mode] }
    }
}

function Save-Profils {
    Write-Json $FichierProfils $script:Profils -Garder
    $script:DateProfils = [IO.File]::GetLastWriteTimeUtc($FichierProfils)
    Save-Veille   # le profil de chaque jeu a pu changer (Automatique.ps1)
}

# Un changement fait sans fenêtre (Automatique.ps1) a pu noter ou remettre des valeurs pendant que cette fenêtre s'ouvrait.
function Update-Avant {
    if ([IO.File]::Exists($FichierProfils) -and [IO.File]::GetLastWriteTimeUtc($FichierProfils) -ne $script:DateProfils) { $script:Profils.Avant = (Read-Profils).Avant }
}

function Get-ProfilsMode([string]$Mode) { @($script:Profils.Liste | Where-Object { $_.Mode -eq $Mode }) }
function Get-ProfilChoisi([string]$Mode) { $script:Profils.Liste | Where-Object { $_.Id -eq $script:Profils.Choix[$Mode] } | Select-Object -First 1 }
function Get-ModeActuel { if ($script:EnJeu) { 'Jeu' } else { 'Bureau' } }

# Jamais encore enregistré : la souris au maximum en jeu (moins sur un petit processeur), à 1000 Hz en bureautique.
function Set-SourisParDefaut {
    if (-not $script:Souris) { return }
    $change = $false
    foreach ($profil in $script:Profils.Liste | Where-Object { -not $_.Date -and $null -eq $_.Souris.Frequence }) {
        $plafond = if ($profil.Mode -eq 'Jeu') { Get-PlafondSouris } else { 1000 }
        $choix = $script:Souris.Frequences | Where-Object { $_ -le $plafond } | Select-Object -Last 1
        if ($choix) { $profil.Souris.Frequence = $choix; $change = $true }
    }
    if ($change) { Save-Profils }
}

# Réglages Windows qu'un profil peut retenir, dans l'état du PC. Un changement pas encore appliqué ne compte pas.
function Get-ReglagesActuels {
    $etats = @{}
    foreach ($c in $Rangees.Values) { if ((Test-ReglageProfil $c.Reglage) -and $c.Lu -in 'Active', 'Desactive') { $etats[$c.Reglage.Id] = $c.Lu } }
    $etats
}

# Met l'état actuel du PC dans le profil. Ce qui est illisible (souris éteinte, écran débranché) garde l'ancienne valeur.
function Save-DansProfil($Profil) {
    Update-Souris
    Show-Ecrans
    if ($script:Souris) { $Profil.Souris.Frequence = $script:Souris.Frequence; if ($script:Souris.Dpi) { $Profil.Souris.Dpi = $script:Souris.Dpi } }
    $debranches = @($Profil.Ecrans.Liste | Where-Object { -not $Cartes[$_.Id] })
    # La résolution n'est retenue que si elle a été choisie : la plupart du temps c'est celle de la dalle, et le profil n'a pas à s'en occuper.
    $reglees = @($Profil.Ecrans.Liste | Where-Object { $_.Resolution } | ForEach-Object { $_.Id })
    $Profil.Ecrans.Liste = @(
        foreach ($c in $Cartes.Values) { $taille = Get-ResolutionEcran $c.Ecran; [pscustomobject]@{ Id = $c.Ecran.Id; Titre = $c.Titre; Resolution = $(if ($c.Ecran.Id -in $reglees -or ($c.Ecran.Native -and $taille -ne $c.Ecran.Native)) { $taille }); Frequence = $c.Ecran.Frequence; Hdr = $(if ($c.Ecran.HdrPossible) { [bool]$c.Ecran.Hdr }) } }
        $debranches
    )
    $script:Alimentation = $null
    $alimentation = Get-Alimentation
    foreach ($cle in $NomsAlimentation.Keys) { if ($alimentation[$cle]) { $Profil.Alimentation[$cle] = $alimentation[$cle] } }
    $Profil.Reglages.Etats = Get-ReglagesActuels
    $Profil.Date = (Get-Date).ToString('s')
    Save-Profils
}

# ------------------------------------------------------------- Comparer ------

# Ce qu'un profil contient, ligne par ligne : clé -> @{ Nom; Texte }
function Get-ContenuProfil($Profil) {
    $contenu = [ordered]@{}
    if ($Profil.Souris.Frequence) { $contenu.Souris = @{ Nom = 'Souris'; Texte = "$($Profil.Souris.Frequence) Hz" } }
    if ($Profil.Souris.Dpi) { $contenu.Dpi = @{ Nom = 'DPI de la souris'; Texte = "$($Profil.Souris.Dpi) DPI" } }
    foreach ($e in $Profil.Ecrans.Liste) {
        if ($e.Resolution) { $contenu["Taille $($e.Id)"] = @{ Nom = "$($e.Titre), résolution"; Texte = Format-Resolution $e.Resolution } }
        if ($e.Frequence) { $contenu["Hz $($e.Id)"] = @{ Nom = $e.Titre; Texte = "$($e.Frequence) Hz" } }
        if ($null -ne $e.Hdr) { $contenu["Hdr $($e.Id)"] = @{ Nom = "$($e.Titre), HDR"; Texte = Format-Hdr $e.Hdr } }
    }
    foreach ($cle in $NomsAlimentation.Keys) { if ($Profil.Alimentation[$cle]) { $contenu["Alimentation $cle"] = @{ Nom = $NomsAlimentation[$cle]; Texte = Format-Alimentation $cle $Profil.Alimentation[$cle] } } }
    foreach ($id in $Rangees.Keys) { if ($Profil.Reglages.Etats[$id]) { $contenu["Reglage $id"] = @{ Nom = $Rangees[$id].Reglage.Nom; Texte = Format-EtatReglage $Profil.Reglages.Etats[$id] } } }
    $contenu
}

# Lignes « avant → après » entre deux contenus.
function Compare-Contenus($Avant, $Apres) {
    foreach ($cle in $Apres.Keys) {
        $ancien = if ($Avant[$cle]) { $Avant[$cle].Texte } else { 'rien' }
        if ($ancien -ne $Apres[$cle].Texte) { @{ Nom = $Apres[$cle].Nom; Avant = $ancien; Apres = $Apres[$cle].Texte } }
    }
}

# Ce que le PC doit devenir : le profil, complété en Bureautique par les valeurs d'avant le jeu.
function Get-Cible($Profil) {
    $cible = New-Avant
    if ($Profil.Mode -eq 'Bureau') {
        $avant = $script:Profils.Avant
        $cible = @{ Souris = $avant.Souris; Dpi = $avant.Dpi; Resolutions = $avant.Resolutions.Clone(); Ecrans = $avant.Ecrans.Clone(); Hdr = $avant.Hdr.Clone(); Alimentation = $avant.Alimentation.Clone(); Reglages = $avant.Reglages.Clone() }
    }
    if ($Profil.Souris.Frequence) { $cible.Souris = $Profil.Souris.Frequence }
    if ($Profil.Souris.Dpi) { $cible.Dpi = $Profil.Souris.Dpi }
    foreach ($e in $Profil.Ecrans.Liste) {
        if ($e.Resolution) { $cible.Resolutions[$e.Id] = $e.Resolution }
        if ($e.Frequence) { $cible.Ecrans[$e.Id] = $e.Frequence }
        if ($null -ne $e.Hdr) { $cible.Hdr[$e.Id] = [bool]$e.Hdr }
    }
    foreach ($cle in $Profil.Alimentation.Keys) { $cible.Alimentation[$cle] = $Profil.Alimentation[$cle] }
    if ($Profil.Reglages.Inclus) { foreach ($id in $Profil.Reglages.Etats.Keys) { $cible.Reglages[$id] = $Profil.Reglages.Etats[$id] } }
    $cible
}

# Windows nomme souvent 59 ou 60 Hz, 143 ou 144 Hz le même vrai mode.
function Test-MemeFrequence([int]$Une, [int]$Autre) { [math]::Abs($Une - $Autre) -le 1 }

function Test-CibleEcrans($Cible) { [bool]($Cible.Ecrans.Count -or $Cible.Resolutions.Count -or $Cible.Hdr.Count) }

# Ce que le profil changerait maintenant, sans rien toucher.
function Get-Apercu($Profil) {
    Update-Etats
    Update-Souris
    Set-SourisParDefaut
    $cible = Get-Cible $Profil
    if (Test-CibleEcrans $cible) { Show-Ecrans }
    if ($cible.Souris -and $script:Souris -and $cible.Souris -ne $script:Souris.Frequence) { @{ Nom = 'Souris'; Avant = "$($script:Souris.Frequence) Hz"; Apres = "$($cible.Souris) Hz" } }
    if ($cible.Dpi -and $script:Souris.Dpi -and $cible.Dpi -ne $script:Souris.Dpi) { @{ Nom = 'DPI de la souris'; Avant = "$($script:Souris.Dpi) DPI"; Apres = "$($cible.Dpi) DPI" } }
    foreach ($c in $Cartes.Values) {
        $id = $c.Ecran.Id
        if ($cible.Hdr.ContainsKey($id) -and $c.Ecran.HdrPossible -and $cible.Hdr[$id] -ne [bool]$c.Ecran.Hdr) { @{ Nom = "$($c.Titre), HDR"; Avant = Format-Hdr $c.Ecran.Hdr; Apres = Format-Hdr $cible.Hdr[$id] } }
        if ($cible.Resolutions[$id] -and $cible.Resolutions[$id] -ne (Get-ResolutionEcran $c.Ecran)) { @{ Nom = Get-NomPartie $c Resolution; Avant = Format-Resolution (Get-ResolutionEcran $c.Ecran); Apres = Format-Resolution $cible.Resolutions[$id] } }
        if ($cible.Ecrans[$id] -and -not (Test-MemeFrequence $cible.Ecrans[$id] $c.Ecran.Frequence)) { @{ Nom = $c.Titre; Avant = "$($c.Ecran.Frequence) Hz"; Apres = "$($cible.Ecrans[$id]) Hz" } }
    }
    if ($cible.Alimentation.Count) { $script:Alimentation = $null; Get-EcartsAlimentation $cible.Alimentation }
    foreach ($d in Get-DemandesReglages $cible.Reglages) { @{ Nom = $Rangees[$d.Id].Reglage.Nom; Avant = Format-EtatReglage $Rangees[$d.Id].Lu; Apres = Format-EtatReglage $d.Voulu } }
    if ($Profil.Lanceur -and $Profil.Lanceur -ne $script:LanceurActif) { @{ Partie = 'Services'; Nom = 'Services des lanceurs de jeux'; Avant = Get-NomLanceur $script:LanceurActif; Apres = Get-NomLanceur $Profil.Lanceur } }
}

function Get-DemandesReglages($Cible) {
    foreach ($id in $Rangees.Keys) {
        $c = $Rangees[$id]
        if ($Cible[$id] -and (Test-ReglageProfil $c.Reglage) -and $c.Lu -in 'Active', 'Desactive', 'Partiel' -and $c.Lu -ne $Cible[$id]) { @{ Id = $id; Voulu = $Cible[$id] } }
    }
}

# ------------------------------------------------------------- Lanceurs ------
# Get-PlanLanceur et Get-ServicesLanceurs viennent de ModeJeu.ps1.

function Get-Lanceurs {
    if ($null -eq $script:Lanceurs) {
        # Une erreur de saisie dans Config.psd1 ne doit pas empêcher l'application de s'ouvrir.
        $script:ConfigLanceurs = try { Import-PowerShellDataFile -LiteralPath $FichierConfig -ErrorAction Stop } catch { @{} }
        $script:Lanceurs = @($script:ConfigLanceurs.Lanceurs | Where-Object { $_ })
    }
    $script:Lanceurs
}
# Ce que propose le menu d'un profil : les lanceurs installés sur ce PC, et celui que le profil a déjà.
function Get-OptionsLanceur([string]$Choisi) { @(@{ Texte = 'Tous les lanceurs'; Valeur = '' }) + @(Get-Lanceurs | Where-Object { $_.Id -eq $Choisi -or (Test-LanceurPresent $_) } | ForEach-Object { @{ Texte = $_.Nom; Valeur = $_.Id } }) }
function Get-NomLanceur([string]$Id) { if ($Id) { ($script:Lanceurs | Where-Object { $_.Id -eq $Id }).Nom } else { 'Tous les lanceurs' } }
function Read-PlanLanceur([string]$Id) { [void](Get-Lanceurs); Get-PlanLanceur $script:ConfigLanceurs $Id }

# Nom affiché -> en marche ou non, pour comparer avant et après.
function Read-EtatsLanceurs {
    [void](Get-Lanceurs)
    $etats = @{}
    foreach ($s in Get-ServicesLanceurs $script:ConfigLanceurs) { $etats[$s.Affichage] = $s.EnMarche }
    $etats
}

# -------------------------------------------------------------- Appliquer ------

# Retient une seule fois la valeur d'avant le jeu : passer d'un profil Jeu à un autre ne l'écrase pas.
function Save-Avant($Cible) {
    $avant = $script:Profils.Avant
    if ($Cible.Souris -and $script:Souris -and -not $avant.Souris) { $avant.Souris = $script:Souris.Frequence }
    if ($Cible.Dpi -and $script:Souris.Dpi -and -not $avant.Dpi) { $avant.Dpi = $script:Souris.Dpi }
    # Changer le HDR ou la résolution peut faire baisser la fréquence : elle est notée aussi. Un écran que le jeu a déjà changé lui-même n'est pas touché, donc pas noté.
    $hdr = @($Cible.Hdr.Keys | Where-Object { $e = $Cartes[$_].Ecran; $e.HdrPossible -and -not $e.Temporaire -and [bool]$e.Hdr -ne $Cible.Hdr[$_] })
    foreach ($id in $Cible.Resolutions.Keys) { $e = $Cartes[$id].Ecran; if ($e -and -not $e.Temporaire -and -not $avant.Resolutions[$id]) { $avant.Resolutions[$id] = Get-ResolutionEcran $e } }
    foreach ($id in @($Cible.Ecrans.Keys) + @($Cible.Resolutions.Keys) + $hdr) { $e = $Cartes[$id].Ecran; if ($e -and -not $e.Temporaire -and -not $avant.Ecrans[$id]) { $avant.Ecrans[$id] = $e.Frequence } }
    foreach ($id in $hdr) { if (-not $avant.Hdr.ContainsKey($id)) { $avant.Hdr[$id] = [bool]$Cartes[$id].Ecran.Hdr } }
    if ($Cible.Alimentation.Count) {
        $a = Get-Alimentation
        if ($Cible.Alimentation.Mode -and $a.Mode -and -not $avant.Alimentation.Mode) { $avant.Alimentation.Secteur = $a.Secteur }
        foreach ($cle in $Cible.Alimentation.Keys) { if ($a[$cle] -and -not $avant.Alimentation[$cle]) { $avant.Alimentation[$cle] = $a[$cle] } }
    }
    foreach ($id in $Cible.Reglages.Keys) { if ($Rangees[$id].Lu -in 'Active', 'Desactive' -and -not $avant.Reglages[$id]) { $avant.Reglages[$id] = $Rangees[$id].Lu } }
    Save-Profils
}

# Des réglages du profil Jeu sont encore en place, et peuvent être remis tout de suite : une souris éteinte ou un écran débranché attend son retour.
function Test-Avant {
    $a = $script:Profils.Avant
    $ecrans = @(@($a.Resolutions.Keys) + @($a.Ecrans.Keys) + @($a.Hdr.Keys) | Where-Object { $_ -and $Cartes[[string]$_] })
    [bool]((($a.Souris -or $a.Dpi) -and $script:Souris) -or $ecrans.Count -or $a.Alimentation.Count -or $a.Reglages.Count)
}

# De retour en Bureautique : chaque valeur d'avant le jeu a fini de servir une fois remise. Celles qui n'ont pas pu l'être attendent le prochain essai.
function Clear-Avant($Passage) {
    $avant = $script:Profils.Avant
    $reste = @($Passage.ARefaire) + @($Passage.Laisses | ForEach-Object { "Reglages $($_.Id)" })
    if ('Alimentation Mode' -in $reste) { $reste += 'Alimentation Secteur' }
    foreach ($cle in 'Souris', 'Dpi') { if ($cle -notin $reste) { $avant.$cle = $null } }
    foreach ($partie in 'Resolutions', 'Ecrans', 'Hdr', 'Alimentation', 'Reglages') { foreach ($id in @($avant[$partie].Keys)) { if ("$partie $id" -notin $reste) { $avant[$partie].Remove($id) } } }
    Save-Profils
}

# $Partie : l'onglet de la fenêtre avant → après où montrer la ligne.
function Add-Passage([string]$Nom, [string]$Avant, [string]$Apres, [string]$Souci, [string]$Partie = 'Reglages') { $script:Passage.Lignes += @{ Partie = $Partie; Nom = $Nom; Avant = $Avant; Apres = $Apres; Souci = $Souci } }

# À remettre une autre fois : « Souris », « Dpi », « Resolutions <id> », « Ecrans <id> », « Hdr <id> », « Alimentation <clé> » ou « Reglages <id> ». Voir Clear-Avant.
function Add-ARefaire([string[]]$Cles) { $script:Passage.ARefaire += $Cles }

# La partie Alimentation d'un profil.
function Set-AlimentationProfil($Profil, $Cible) {
    $a = Get-Alimentation
    if (-not $script:Alimentation) { Add-ARefaire @($Cible.Keys | ForEach-Object { "Alimentation $_" }); return Add-Passage 'Alimentation' '' '' 'Windows n''a pas répondu : rien n''a été changé.' }
    # Un portable a un mode pour le secteur et un pour la batterie, et Windows ne laisse changer que celui du moment.
    if ($Profil.Mode -eq 'Bureau' -and $Cible.Secteur -and $Cible.Secteur -ne $a.Secteur) {
        Add-Passage $NomsAlimentation.Mode '' '' "$(if ($Cible.Secteur -eq '1') { 'Rebranche' } else { 'Débranche' }) le PC, puis applique encore ce profil : le jeu a été lancé $(if ($Cible.Secteur -eq '1') { 'sur secteur' } else { 'sur batterie' }), et ce mode-là n'est pas encore remis."
        Add-ARefaire 'Alimentation Mode'
        if (-not $Profil.Alimentation.Mode) { $Cible.Remove('Mode') }
    }
    $ecarts = @(Get-EcartsAlimentation $Cible)
    if (-not $ecarts) { return }
    $valeurs = @{}
    foreach ($e in $ecarts) { $valeurs[$e.Id] = $e.Valeur }
    try { Set-Alimentation $valeurs } catch { Add-Passage 'Alimentation' '' '' $_.Exception.GetBaseException().Message; Add-ARefaire @($ecarts | ForEach-Object { "Alimentation $($_.Id)" }); $ecarts = @() }
    $script:Alimentation = $null
    $a = Get-Alimentation
    foreach ($e in $ecarts) { if ($a[$e.Id] -eq $e.Valeur) { Add-Passage $e.Nom $e.Avant $e.Apres '' } else { Add-Passage $e.Nom '' '' 'Windows n''a pas gardé ce changement.'; Add-ARefaire "Alimentation $($e.Id)" } }
    if ($UI.OngletAlimentation.IsChecked) { Show-Alimentation }
}

# $Debut : phrase affichée avant le bilan du profil. $Bilan : ce que ModeJeu.ps1 vient de faire, si le mode a changé.
# $Jeu : le jeu qui vient de s'ouvrir ou de se fermer. Rien ne s'affiche alors par-dessus lui, pas même une demande d'autorisation.
function Start-Profil($Profil, [string]$Debut, $Bilan, [string]$Jeu) {
    if ($script:Occupe -or $script:Essai) { return }
    Update-Avant
    Update-Etats
    Update-Souris
    Set-SourisParDefaut   # premier usage : la souris n'avait pas encore été lue
    $cible = Get-Cible $Profil
    $laisses = @(if ($Jeu) { Remove-ReglagesAdmin $cible })
    if (Test-CibleEcrans $cible) { Show-Ecrans }
    if ($cible.Alimentation.Count) { $script:Alimentation = $null }   # à relire : elle a pu être changée dans Windows
    $script:ProfilModifie = $null
    Start-Cible $Profil $cible @{ Debut = $Debut; Bilan = $Bilan; Jeu = $Jeu; Laisses = $laisses }
}

# Fait ce que demande $Cible (voir Get-Cible), une partie après l'autre. $Suivi : ce que Complete-Profil devra savoir,
# ou Parametres et Demandes pour « Appliquer les paramètres » (Vue.ps1).
function Start-Cible($Profil, $Cible, $Suivi) {
    if ($Profil.Mode -eq 'Jeu') { Save-Avant $Cible }
    $script:Passage = @{ Profil = $Profil; Cible = $Cible; Heure = [datetime]::Now; Lignes = @(); ARefaire = @(); AFaire = [Collections.Queue]::new() } + $Suivi
    $Jeu = $Suivi.Jeu
    # Le HDR d'abord : l'activer peut changer les fréquences acceptées par l'écran.
    foreach ($id in $cible.Hdr.Keys) { $script:Passage.AFaire.Enqueue(@{ Id = $id; Hdr = $true; Valeur = $cible.Hdr[$id] }) }
    # Puis la résolution et la fréquence d'un écran, en une seule fois.
    foreach ($id in @($cible.Ecrans.Keys) + @($cible.Resolutions.Keys | Where-Object { -not $cible.Ecrans.ContainsKey($_) })) { $script:Passage.AFaire.Enqueue(@{ Id = $id; Hdr = $false; Valeur = [int]$cible.Ecrans[$id]; Taille = "$($cible.Resolutions[$id])" }) }

    if ($cible.Souris -or $cible.Dpi) { Set-SourisProfil $cible $Jeu }
    if ($cible.Alimentation.Count) { Set-AlimentationProfil $Profil $cible.Alimentation }
    Start-EcranProfil
}

# La fréquence et les DPI de la souris.
function Set-SourisProfil($Cible, [string]$Jeu) {
    $cles = @('Souris', 'Dpi' | Where-Object { $Cible.$_ })
    if (-not $script:Souris) {
        if ($script:EtatSouris -ne 'SansGHub') { Add-ARefaire $cles }
        if ($script:EtatSouris -ne 'SansGHub' -or -not $Jeu) { Add-Passage 'Souris' '' '' $UI.TexteSansSouris.Text }   # sans G HUB, inutile de le redire à chaque jeu
    }
    elseif ($script:Souris.Integree) { Add-Passage 'Souris' '' '' 'Mode mémoire intégrée : désactive-le dans G HUB.'; Add-ARefaire $cles }
    elseif ($cible.Souris -and $cible.Souris -notin $script:Souris.Frequences) { Add-Passage 'Souris' '' '' "$($cible.Souris) Hz n'existe pas sur $($script:Souris.Nom)." }
    elseif ($cible.Souris -and $cible.Souris -ne $script:Souris.Frequence) {
        $ancienne = $script:Souris.Frequence
        try {
            $remarque = Set-FrequenceSouris $script:Souris $cible.Souris
            Add-Passage 'Souris' "$ancienne Hz" "$($cible.Souris) Hz" $remarque
        }
        catch { Add-Passage 'Souris' '' '' $_.Exception.GetBaseException().Message; Add-ARefaire 'Souris' }
        Update-Souris
    }
    if (-not $Cible.Dpi -or -not $script:Souris.Dpi -or $script:Souris.Integree) { return }
    $dpi = Get-DpiProche $script:Souris $Cible.Dpi   # le profil a pu être réglé avec une autre souris
    $anciens = $script:Souris.Dpi
    if ($dpi -eq $anciens) { return }
    try { Set-DpiSouris $script:Souris $dpi; Add-Passage 'DPI de la souris' "$anciens DPI" "$dpi DPI" '' }
    catch { Add-Passage 'DPI de la souris' '' '' $_.Exception.GetBaseException().Message; Add-ARefaire 'Dpi' }
    Update-Souris
}

# Un écran après l'autre, sans essai : ces réglages marchaient au moment de l'enregistrement.
function Start-EcranProfil {
    while ($script:Passage.AFaire.Count) {
        $d = $script:Passage.AFaire.Dequeue()
        $c = $Cartes[$d.Id]
        $cle = @(if ($d.Hdr) { "Hdr $($d.Id)" } else { if ($d.Taille) { "Resolutions $($d.Id)" }; if ($d.Valeur) { "Ecrans $($d.Id)" } })
        if (-not $c) { Add-ARefaire $cle; continue }   # débranché : à remettre quand il reviendra
        if ($script:Passage.Jeu -and $c.Ecran.Temporaire) {
            # Plein écran exclusif : changer la fréquence rendrait la résolution du jeu définitive, et pourrait le faire quitter le plein écran.
            Add-ARefaire $cle
            if (-not @($script:Passage.Lignes | Where-Object { $_.Nom -eq $c.Titre })) { Add-Passage $c.Titre '' '' 'Le jeu règle lui-même cet écran : rien n''y a été changé.' }
            continue
        }
        $suite = { param($erreur)
            $e = $script:Passage.Ecran
            if ($erreur) { Add-Passage $e.Nom '' '' $erreur; Add-ARefaire $e.Cle } else { Add-Passage $e.Nom $e.Avant $e.Apres ''; if ($e.Aussi) { Add-Passage $e.Aussi.Nom $e.Aussi.Avant $e.Aussi.Apres '' } }
            Update-Ecrans   # le HDR ou la résolution ont pu changer la fréquence ou la liste proposée
            Start-EcranProfil
        }
        if ($d.Hdr) {
            if (-not $c.Ecran.HdrPossible -or [bool]$c.Ecran.Hdr -eq $d.Valeur) { continue }
            $script:Passage.Ecran = @{ Nom = "$($c.Titre), HDR"; Avant = Format-Hdr $c.Ecran.Hdr; Apres = Format-Hdr $d.Valeur; Cle = $cle }
            return Start-ChangementHdr $d.Id $c.Ecran.Peripherique $d.Valeur $suite
        }
        $ici = Get-ResolutionEcran $c.Ecran
        $taille = if ($d.Taille -ne $ici) { $d.Taille }
        $proposees = Get-FrequencesResolution $c.Ecran $(if ($taille) { $taille } else { $ici })
        if ($taille -and -not $proposees) { Add-Passage (Get-NomPartie $c Resolution) '' '' "$(Format-Resolution $taille) n'est plus proposé par cet écran."; $taille = $null; $proposees = $c.Ecran.Frequences }
        if (-not $taille -and (-not $d.Valeur -or (Test-MemeFrequence $c.Ecran.Frequence $d.Valeur))) { continue }
        $voulue = if ($d.Valeur) { $d.Valeur } else { $c.Ecran.Frequence }
        $frequence = Get-FrequenceVoisine $proposees $voulue
        if (-not $taille -and -not (Test-MemeFrequence $frequence $voulue)) { Add-Passage $c.Titre '' '' "$voulue Hz n'est pas proposé à cette résolution."; continue }
        $hz = @{ Nom = $c.Titre; Avant = "$($c.Ecran.Frequence) Hz"; Apres = "$frequence Hz" }
        $script:Passage.Ecran = if ($taille) { @{ Nom = Get-NomPartie $c Resolution; Avant = Format-Resolution $ici; Apres = Format-Resolution $taille; Aussi = $(if (-not (Test-MemeFrequence $frequence $c.Ecran.Frequence)) { $hz }) } } else { $hz }
        $script:Passage.Ecran.Cle = $cle
        # Choisies à l'instant, et jamais vues sur cet écran : elles s'essaient. La résolution de la dalle à la fréquence habituelle est déjà connue pour marcher.
        $connue = $frequence -eq $script:Habituelles[$d.Id] -and (-not $taille -or $taille -eq $c.Ecran.Native)
        if ($script:Passage.Parametres -and -not $connue) { return Start-Essai $d.Id $frequence $suite $taille }
        return Start-Changement $d.Id $c.Ecran.Peripherique $frequence $true $suite -Taille $taille
    }
    Start-ReglagesProfil
}

function Start-ReglagesProfil {
    $demandes = @(if ($script:Passage.Parametres) { $script:Passage.Demandes } else { Get-DemandesReglages $script:Passage.Cible.Reglages })
    if (-not $demandes) { return Start-LanceurProfil }
    $script:Passage.AvantReglages = @{}
    foreach ($d in $demandes) { $script:Passage.AvantReglages[$d.Id] = $Rangees[$d.Id].Lu }
    Start-Changements $demandes {
        param($resultats)
        foreach ($r in $resultats) {
            $nom = $Rangees[$r.Id].Reglage.Nom
            if ($r.Ok) { Add-Passage $nom (Format-EtatReglage $script:Passage.AvantReglages[$r.Id]) (Format-EtatReglage $r.Voulu) $(if ($r.Message) { $r.Message } elseif ($Rangees[$r.Id].Attente) { 'Au prochain redémarrage.' }) } else { Add-Passage $nom '' '' $r.Message }
        }
        $script:Passage.Effets = @(Compare-Effets $script:EffetsPrevus $resultats)
        $faits = @($resultats | Where-Object { $_.Ok } | ForEach-Object { $_.Id })
        Add-ARefaire @($script:Passage.AvantReglages.Keys | Where-Object { $_ -notin $faits } | ForEach-Object { "Reglages $_" })
        Start-LanceurProfil
    }
}

# Ne demande les droits administrateur que s'il y a vraiment un service à arrêter ou à lancer.
function Start-LanceurProfil {
    if ($script:Passage.Parametres) { return Complete-Profil }
    $lanceur = $script:Passage.Profil.Lanceur
    if ($script:Passage.Profil.Mode -ne 'Jeu') { $script:LanceurActif = ''; return Complete-Profil }
    if (-not $lanceur -or $script:Passage.Jeu) { return Complete-Profil }
    $script:Passage.AvantLanceurs = Read-EtatsLanceurs
    $plan = Read-PlanLanceur $lanceur
    $script:Passage.AlertesLanceur = $plan.Alertes
    if (-not $plan.Arreter -and -not $plan.Demarrer) { return Complete-LanceurProfil }
    $lance = Start-Tache -Admin "Services pour $($plan.Nom)..." "-File `"$ScriptModeJeu`" -Action Lanceur -Lanceur `"$lanceur`" -SansPause" { param($p) Complete-LanceurProfil }
    if (-not $lance) { Add-Passage "Services pour $($plan.Nom)" '' '' 'Autorisation administrateur refusée.' Services; Complete-Profil }
}

function Complete-LanceurProfil {
    $avant = $script:Passage.AvantLanceurs
    $apres = Read-EtatsLanceurs
    $mots = @{ $true = 'en marche'; $false = 'arrêté' }
    foreach ($nom in $apres.Keys | Sort-Object) { if ($avant.ContainsKey($nom) -and $avant[$nom] -ne $apres[$nom]) { Add-Passage $nom $mots[[bool]$avant[$nom]] $mots[[bool]$apres[$nom]] '' Services } }
    foreach ($a in $script:Passage.AlertesLanceur) { Add-Passage (Get-NomLanceur $script:Passage.Profil.Lanceur) '' '' $a Services }
    $script:LanceurActif = $script:Passage.Profil.Lanceur
    Complete-Profil
}

function Complete-Profil {
    $p = $script:Passage
    $script:Passage = $null
    if ($p.Parametres) { return Complete-Parametres $p }
    $rates = @($p.Lignes | Where-Object { -not $_.Apres })
    $faits = @($p.Lignes | Where-Object { $_.Apres })
    if ($p.Profil.Mode -eq 'Bureau') { Clear-Avant $p }
    $bilan = if ($faits.Count -gt 1) { "$($faits.Count) modifications" } elseif ($faits) { '1 modification' } elseif ($rates) { 'rien n''a pu être changé' } else { 'tout est déjà en place' }
    if ($p.Jeu) { Complete-Automatique $p $faits $rates }   # avant Update-Mode : la partie est peut-être finie
    Update-Mode
    Set-Statut "$($p.Debut) Profil « $($p.Profil.Nom) » : $bilan.".Trim()
    Update-Profils
    if ($UI.OngletAccueil.IsChecked) { Update-Tuiles }
    if ($p.Jeu) { return Update-LignesAutomatique }
    $contenu = @{
        Titre   = "Profil « $($p.Profil.Nom) » appliqué"
        Texte   = $p.Debut
        Vide    = 'Rien à changer : tout est déjà en place.'
        Lignes  = $p.Lignes
        Onglets = @(Get-OngletsApres $p.Bilan $p.Lignes $p.Effets)
    }
    if ($p.Bilan) { Save-Dernier $contenu }
    Show-Fiche $contenu
}

# ----------------------------------------------------------------- Onglet ------

$ModeleColonne = @'
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <TextBlock x:Name="Titre" FontFamily="Bahnschrift, Segoe UI" FontSize="20" Margin="0,0,0,10"/>
  <WrapPanel x:Name="Choix" Margin="0,0,-8,4"/>
  <DockPanel x:Name="Saisie" Margin="0,0,0,12" Visibility="Collapsed">
    <Button x:Name="AnnulerNom" DockPanel.Dock="Right" Content="Annuler" Margin="8,0,0,0"/>
    <Button x:Name="ValiderNom" DockPanel.Dock="Right" Style="{DynamicResource Principal}" Content="Créer" Margin="8,0,0,0"/>
    <TextBox x:Name="Nom" MaxLength="30"/>
  </DockPanel>
  <Border Background="{DynamicResource Panneau}" BorderBrush="{DynamicResource Trait}" BorderThickness="1" CornerRadius="12" Padding="20,16,20,18">
    <StackPanel>
      <TextBlock x:Name="NomProfil" FontWeight="SemiBold" FontSize="16" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="Date" FontSize="13" Foreground="{DynamicResource Discret}" Margin="0,2,0,8"/>
      <StackPanel x:Name="Lignes"/>
      <Button x:Name="Enregistrer" Content="Enregistrer mes réglages actuels" Margin="0,14,0,0"/>
      <Button x:Name="Appliquer" Style="{DynamicResource Principal}" Content="Appliquer maintenant" Margin="0,8,0,0"/>
      <StackPanel Orientation="Horizontal" Margin="0,8,0,0">
        <Button x:Name="Renommer" Style="{DynamicResource Lien}" Content="Renommer" Margin="0,0,20,0"/>
        <Button x:Name="Partager" Style="{DynamicResource Lien}" Content="Partager" Margin="0,0,20,0"/>
        <Button x:Name="Supprimer" Style="{DynamicResource Lien}" Content="Supprimer"/>
      </StackPanel>
    </StackPanel>
  </Border>
</StackPanel>
'@

function Add-Colonne([string]$Mode, $Hote) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleColonne)
    $k = @{ Bloc = $bloc; Mode = $Mode; Renomme = $false; Lignes = [ordered]@{}; Structure = '' }
    foreach ($nom in 'Choix', 'Saisie', 'Nom', 'ValiderNom', 'AnnulerNom', 'NomProfil', 'Date', 'Enregistrer', 'Appliquer', 'Renommer', 'Partager', 'Supprimer') {
        $k[$nom] = $bloc.FindName($nom)
        if ($k[$nom] -is [Windows.Controls.Control]) { $k[$nom].Tag = $Mode }
    }
    $k.Hote = $bloc.FindName('Lignes')
    $bloc.FindName('Titre').Text = $NomsModes[$Mode]
    # La colonne garde la couleur de son mode, quel que soit le mode en cours : voir Set-Couleurs.
    [Windows.Automation.AutomationProperties]::SetName($k.Nom, "Nom du profil $($NomsModes[$Mode])")

    $k.Enregistrer.Add_Click({ param($source) Invoke-Enregistrer $source.Tag })
    $k.Appliquer.Add_Click({ param($source) Invoke-ProfilColonne $source.Tag })
    $k.Renommer.Add_Click({ param($source) Show-Saisie $source.Tag $true })
    $k.Partager.Add_Click({ param($source) Show-Partage $source.Tag })
    $k.Supprimer.Add_Click({ param($source) Remove-Profil $source.Tag })
    $k.ValiderNom.Add_Click({ param($source) Complete-Saisie $source.Tag })
    $k.AnnulerNom.Add_Click({ param($source) Hide-Saisie $source.Tag })
    $k.Nom.Add_KeyDown({ param($source, $e)
            if ($e.Key -eq 'Return') { $e.Handled = $true; Complete-Saisie $source.Tag }
            elseif ($e.Key -eq 'Escape') { $e.Handled = $true; Hide-Saisie $source.Tag }
        })
    $Colonnes[$Mode] = $k
    [void]$Hote.Children.Add($bloc)
}

# Le profil que montre une colonne : celui qui est affiché s'il est de ce mode, sinon celui que ce mode utilise.
function Get-ProfilColonne([string]$Mode) { $p = Get-ProfilVu; if ($p.Mode -eq $Mode) { $p } else { Get-ProfilChoisi $Mode } }

# « Appliquer maintenant » : le profil montré devient aussi celui de son mode.
function Invoke-ProfilColonne([string]$Mode) {
    if ($script:Occupe -or $script:Essai -or -not (Confirm-Attente 'd''appliquer ce profil' { param($m) Invoke-ProfilColonne $m } $Mode)) { return }
    $profil = Get-ProfilColonne $Mode
    if ($script:Profils.Choix[$Mode] -ne $profil.Id) { $script:Profils.Choix[$Mode] = $profil.Id; Save-Profils }
    $script:ProfilVu = $null
    Update-Vue
    Start-Profil $profil ''
}

# $Valeur = $null : le profil n'y touchera plus.
function Set-ValeurProfil($Profil, $Cible, $Valeur) {
    if ($null -eq $Valeur -and $Cible.Partie -in 'Souris', 'Frequence') { $Valeur = $NePasChanger }
    switch ($Cible.Partie) {
        'Souris' { $Profil.Souris.Frequence = $Valeur }
        'Dpi' { $Profil.Souris.Dpi = $Valeur }
        'Lanceur' { $Profil.Lanceur = "$Valeur" }
        'Alimentation' { if ("$Valeur") { $Profil.Alimentation[$Cible.Id] = "$Valeur" } else { $Profil.Alimentation.Remove($Cible.Id) } }
        'Reglages' { $Profil.Reglages.Inclus = $Valeur }
        'Reglage' {   # un seul réglage Windows
            if ($null -eq $Valeur) { $Profil.Reglages.Etats.Remove($Cible.Id); break }
            if (-not $Profil.Reglages.Inclus) { $Profil.Reglages.Inclus = $true; $Profil.Reglages.Etats = @{} }   # le profil n'en suivait aucun : les anciens ne doivent pas revenir avec lui
            $Profil.Reglages.Etats[$Cible.Id] = $Valeur
        }
        default {   # Resolution, Frequence ou Hdr d'un écran
            $e = $Profil.Ecrans.Liste | Where-Object { $_.Id -eq $Cible.Id } | Select-Object -First 1
            if (-not $e) {
                $e = [pscustomobject]@{ Id = $Cible.Id; Titre = $Cible.Titre; Resolution = $null; Frequence = $NePasChanger; Hdr = $null }
                $Profil.Ecrans.Liste = @($Profil.Ecrans.Liste) + $e
            }
            $e.($Cible.Partie) = if ("$Valeur") { $Valeur }   # « Ne pas changer » vaut 0 pour une fréquence, rien pour le reste
        }
    }
}

# Un choix dans un menu : enregistré tout de suite dans le profil, appliqué au prochain passage ou sur demande.
function Set-PartieProfil($Cible, $Valeur) {
    $profil = Get-ProfilColonne $Cible.Mode
    if ($profil.Id -eq (Get-ProfilVu).Id) { $ChoixEnAttente.Remove("$($Cible.Partie) $($Cible.Id)".Trim()) }   # il remplace ce qui attendait dans un autre onglet
    Set-ValeurProfil $profil $Cible $Valeur
    Save-Profils
    $actif = $profil.Id -eq (Get-ProfilActif).Id
    if ($actif) { $script:ProfilModifie = if (@(Get-Apercu $profil)) { $profil.Id } }   # « Appliquer les paramètres » apparaît en bas
    Set-Statut $(if (-not $actif) { "Enregistré dans « $($profil.Nom) »$(if ($profil.Mode -ne (Get-ModeActuel)) { " : s'appliquera en passant en mode $($NomsModes[$Cible.Mode])" })." })
    Update-Vue
}

function Select-Profil([string]$Mode, [string]$Id) {
    if ($script:Occupe -or $script:Essai) { return Update-Profils }
    $change = $script:Profils.Choix[$Mode] -ne $Id
    if (-not $change -and (Test-VueActive)) { return Update-Profils }   # déjà choisi, et déjà affiché
    if ($Mode -eq (Get-ModeActuel) -or -not (Test-VueActive)) {   # sinon ce que montrent les autres onglets ne bouge pas
        if (-not (Confirm-Attente 'de changer de profil' { param($q) Select-Profil $q.Mode $q.Id } @{ Mode = $Mode; Id = $Id })) { return Update-Profils }
        $script:ProfilVu = $null   # ils suivent de nouveau le profil actif
    }
    $script:Profils.Choix[$Mode] = $Id
    Save-Profils
    Update-Vue
    if (-not $change) { return }
    $profil = Get-ProfilChoisi $Mode
    $lignes = @(Get-Apercu $profil)
    $effets = @(Get-EffetsProfil $profil)
    $onglets = @(if ($effets) { Get-OngletsApres $null $lignes $effets })
    Update-Profils
    if ($Mode -eq (Get-ModeActuel)) {
        Set-Statut "Profil « $($profil.Nom) » choisi."
        Show-Fiche @{
            Titre = "Passer au profil « $($profil.Nom) »"; Texte = 'Voici ce qui va changer sur ton PC.'; Lignes = $lignes; Onglets = $onglets
            Valider = $(if ($lignes) { 'Appliquer maintenant' }); Action = { Start-Profil (Get-ProfilChoisi (Get-ModeActuel)) '' }; Fermer = $(if ($lignes) { 'Plus tard' } else { 'Fermer' })
            Vide = 'Rien : tout est déjà en place.'
        }
    }
    else {
        Set-Statut "Profil « $($profil.Nom) » choisi : il s'appliquera en passant en mode $($NomsModes[$Mode])."
        Show-Fiche @{ Titre = "Profil « $($profil.Nom) » choisi"; Texte = "Il s'appliquera quand tu passeras en mode $($NomsModes[$Mode]). Voici ce qu'il changera."; Lignes = $lignes; Onglets = $onglets; Vide = 'Rien par rapport à maintenant.' }
    }
}

function Invoke-Enregistrer([string]$Mode) {
    if ($script:Occupe -or $script:Essai) { return }
    $profil = Get-ProfilColonne $Mode
    $avant = Get-ContenuProfil $profil
    [void](Save-DansProfil $profil)
    if ($script:ProfilModifie -eq $profil.Id) { $script:ProfilModifie = $null }   # il contient maintenant l'état du PC
    Update-Vue
    $attente = @(Get-ChangementsAttente).Count
    Set-Statut "Réglages actuels enregistrés dans « $($profil.Nom) »."
    Show-Fiche @{
        Titre  = "Enregistré dans « $($profil.Nom) »"
        Texte  = "Ce que le profil retient, avant et après.$(if ($attente) { ' Les changements pas encore appliqués ne sont pas compris.' })"
        Lignes = @(Compare-Contenus $avant (Get-ContenuProfil $profil))
        Vide   = 'Rien de nouveau : il contenait déjà ces réglages.'
    }
}

function Remove-Profil([string]$Mode) {
    $profil = Get-ProfilColonne $Mode
    if ((Get-ProfilsMode $Mode).Count -lt 2 -or -not (Confirm-Choix "Supprimer le profil « $($profil.Nom) » ?")) { return }
    if ($profil.Id -eq (Get-ProfilVu).Id) { Clear-EnAttente; $script:ProfilVu = $null }
    $script:Profils.Liste = @($script:Profils.Liste | Where-Object { $_.Id -ne $profil.Id })
    if ($script:Profils.Choix[$Mode] -eq $profil.Id) { $script:Profils.Choix[$Mode] = (Get-ProfilsMode $Mode)[0].Id }
    Save-Profils
    Update-Vue
    Set-Statut "Profil « $($profil.Nom) » supprimé."
}

# La même ligne sert à créer et à renommer.
function Show-Saisie([string]$Mode, [bool]$Renomme) {
    $k = $Colonnes[$Mode]
    $k.Renomme = $Renomme
    $k.Nom.Text = if ($Renomme) { (Get-ProfilColonne $Mode).Nom } else { '' }
    $k.ValiderNom.Content = if ($Renomme) { 'Renommer' } else { 'Créer' }
    $k.Saisie.Visibility = 'Visible'
    [void]$k.Nom.Focus()
    $k.Nom.SelectAll()
    Set-Statut $(if ($Renomme) { '' } elseif ($Mode -eq 'Jeu') { 'Donne un nom au profil, par exemple celui du jeu. Il partira de tes réglages actuels.' } else { 'Donne un nom au profil. Il partira de tes réglages actuels.' })
}

function Hide-Saisie([string]$Mode) { $Colonnes[$Mode].Saisie.Visibility = 'Collapsed'; Set-Statut '' }

# Ce qui empêche d'utiliser ce nom, ou rien. $Sauf : le profil qu'on renomme.
function Get-ErreurNom([string]$Nom, [string]$Mode, [string]$Sauf) {
    if (-not $Nom) { return 'Donne un nom au profil.' }
    if (@(Get-ProfilsMode $Mode | Where-Object { $_.Nom -eq $Nom -and $_.Id -ne $Sauf })) { "Un profil « $Nom » existe déjà." }
}

# Un nouveau profil part de l'état actuel du PC.
function Add-Profil([string]$Nom, [string]$Mode) {
    $profil = New-Profil $Nom $Mode
    $script:Profils.Liste += $profil
    [void](Save-DansProfil $profil)
    $profil
}

function Complete-Saisie([string]$Mode) {
    if ($script:Occupe -or $script:Essai) { return }
    $k = $Colonnes[$Mode]
    $nom = $k.Nom.Text.Trim()
    $erreur = Get-ErreurNom $nom $Mode $(if ($k.Renomme) { (Get-ProfilColonne $Mode).Id })
    if ($erreur) { return Set-Statut $erreur }
    Hide-Saisie $Mode
    if ($k.Renomme) {
        (Get-ProfilColonne $Mode).Nom = $nom
        Save-Profils
        Set-Statut "Profil renommé en « $nom »."
    }
    else {
        $script:Profils.Choix[$Mode] = (Add-Profil $nom $Mode).Id
        if (-not @(Get-ChangementsAttente)) { $script:ProfilVu = $script:Profils.Choix[$Mode] }   # les autres onglets le montrent, prêt à être réglé
        Save-Profils
        Set-Statut "Profil « $nom » créé avec tes réglages actuels."
    }
    Update-Vue
}

# ------------------------------------ Sauvegarder un changement déjà fait ------

# Un changement : @{ Partie; Id; Titre; Valeur } pour Set-ValeurProfil, et @{ Nom; Avant; Apres } pour l'afficher.
# Set-Statut les propose dans le bandeau du bas, Show-Fiche dans la petite fenêtre.

function Add-AuProfil($Profil, $Changements) {
    foreach ($c in $Changements) { Set-ValeurProfil $Profil $c $c.Valeur }
    $Profil.Date = (Get-Date).ToString('s')
    Save-Profils
    Update-Profils
}

function Format-NomProfil($Profil) { if ($Profil.Nom -eq $NomsModes[$Profil.Mode]) { $Profil.Nom } else { "$($Profil.Nom) ($($NomsModes[$Profil.Mode]))" } }

# La liste de tous les profils : l'actuel en premier, puis ceux de son mode, puis les autres. $Garde : celui qui a déjà ces changements.
function Show-Sauver($Changements, [string]$Id, [string]$Garde) {
    $script:ASauver = @($Changements | Where-Object { $_ })
    if ($Garde) { $script:DejaGardes = @($Garde) } elseif (-not $Id) { $script:DejaGardes = @() }   # $Id : un profil vient d'être créé, la liste est la même
    $UI.SauverFiche.Visibility = if ($script:ASauver) { 'Visible' } else { 'Collapsed' }
    if (-not $script:ASauver) { return }
    $actuel = Get-ModeActuel; $actif = Get-ProfilActif
    $modes = @($actuel) + @('Jeu', 'Bureau' | Where-Object { $_ -ne $actuel })
    $proposes = @($actif) + @($modes | ForEach-Object { Get-ProfilsMode $_ } | Where-Object { $_.Id -ne $actif.Id })
    if (-not $Id) { $Id = $actif.Id }
    Set-Choix $UI.ListeSauver @($proposes | ForEach-Object { @{ Texte = $(if ($_.Id -eq $actif.Id) { "$($_.Nom) (actuel)" } else { Format-NomProfil $_ }); Valeur = $_.Id } }) $Id
    Set-Choix $UI.ModeSauver @($modes | ForEach-Object { @{ Texte = "Mode $($NomsModes[$_])"; Valeur = $_ } }) $actuel
    Switch-SaisieSauver $false
}

function Switch-SaisieSauver([bool]$Ouverte) {
    $UI.SaisieSauver.Visibility = if ($Ouverte) { 'Visible' } else { 'Collapsed' }
    $UI.ChoixSauver.Visibility = if ($Ouverte) { 'Collapsed' } else { 'Visible' }
    $UI.NomSauver.Text = ''
    if ($Ouverte) { Set-Texte $UI.TexteSauver 'Donne-lui un nom, par exemple celui du jeu. Il partira de tes réglages actuels.' } else { Update-TexteSauver }
    [void]$(if ($Ouverte) { $UI.NomSauver } else { $UI.ListeSauver }).Focus()
}

function Get-ProfilSauver { $script:Profils.Liste | Where-Object { $_.Id -eq $UI.ListeSauver.SelectedItem.Tag } | Select-Object -First 1 }

# Le profil choisi dans la liste a-t-il déjà ce changement ? Alors il n'y a rien à sauvegarder.
function Update-TexteSauver {
    $profil = Get-ProfilSauver
    $deja = $profil -and $profil.Id -in $script:DejaGardes
    $UI.BoutonSauver.IsEnabled = -not $deja
    Set-Texte $UI.TexteSauver $(if ($deja) { "Déjà gardé dans « $($profil.Nom) »$(if ($profil.Id -eq (Get-ProfilActif).Id) { ', ton profil actuel' }). Choisis-en un autre pour l'y ajouter aussi." })
}

function Save-Changements {
    if ($script:Occupe -or $script:Essai) { return }
    $profil = Get-ProfilSauver
    if (-not $profil) { return }
    Add-AuProfil $profil $script:ASauver
    $script:DejaGardes += $profil.Id; Update-TexteSauver
    Set-Texte $UI.TexteSauver "Sauvegardé dans « $($profil.Nom) »."
}

function Add-ProfilSauver {
    if ($script:Occupe -or $script:Essai) { return }
    $nom = $UI.NomSauver.Text.Trim()
    $mode = $UI.ModeSauver.SelectedItem.Tag
    $erreur = Get-ErreurNom $nom $mode
    if ($erreur) { return Set-Texte $UI.TexteSauver $erreur }
    $profil = Add-Profil $nom $mode
    Update-Profils
    Show-Sauver $script:ASauver $profil.Id
    Set-Texte $UI.TexteSauver "Profil « $nom » créé avec tes réglages actuels. Pour l'utiliser, choisis-le à l'accueil."
}

function Connect-Sauver {
    foreach ($nom in 'ListeSauver', 'ModeSauver') { $UI[$nom].Tag = @{ Options = '' } }
    $UI.ListeSauver.Add_SelectionChanged({ Update-TexteSauver })
    $UI.BoutonSauver.Add_Click({ Save-Changements })
    $UI.PlusSauver.Add_Click({ Switch-SaisieSauver $true })
    $UI.AnnulerSauver.Add_Click({ Switch-SaisieSauver $false })
    $UI.CreerSauver.Add_Click({ Add-ProfilSauver })
    $UI.NomSauver.Add_KeyDown({ param($source, $e) if ($e.Key -eq 'Return') { $e.Handled = $true; Add-ProfilSauver } })
    $UI.SauverPied.Add_Click({
            Show-Fiche @{ Titre = 'Sauvegarder dans un profil'; Texte = 'Le profil choisi remettra ce réglage à chaque passage dans son mode.'; Lignes = $script:Changements; Sauver = $script:Changements; Garde = (Get-ProfilActif).Id }
        })
}

function Format-Date([string]$Date) {
    if (-not $Date) { return 'Profil de départ, à personnaliser' }
    $lue = [datetime]::MinValue   # illisible : le reste du profil s'affiche quand même
    if ([datetime]::TryParse($Date, [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$lue)) { 'Enregistré le {0:dd/MM/yyyy à HH:mm}' -f $lue } else { 'Enregistré' }
}

function Format-Reglages($Etats) {
    if (-not $Etats.Count) { return 'Choisis-les dans l''onglet Réglages, puis « Enregistrer mes réglages actuels ».' }
    $actuels = Get-ReglagesActuels
    $ecarts = @($Rangees.Keys | Where-Object { $Etats[$_] -and $actuels[$_] -and $Etats[$_] -ne $actuels[$_] } | ForEach-Object { "$($Rangees[$_].Reglage.Nom) $(Format-EtatReglage $Etats[$_])" })
    if ($ecarts) { "Changera : $($ecarts -join ', ')." } else { 'Identiques à l''état actuel.' }
}

# Écrans à montrer dans un profil : ceux qui sont branchés, puis ceux qu'il retient mais qui ne le sont pas.
function Get-EcransProfil($Profil) {
    foreach ($c in $Cartes.Values) { @{ Id = $c.Ecran.Id; Titre = $c.Titre; Nom = $c.Ecran.Nom; Ecran = $c.Ecran; Frequences = $c.Ecran.Frequences; HdrPossible = $c.Ecran.HdrPossible } }
    foreach ($e in $Profil.Ecrans.Liste) { if (-not $Cartes[$e.Id]) { @{ Id = $e.Id; Titre = 'Écran débranché'; Nom = "« $($e.Titre) » quand il était branché"; Frequences = @($e.Frequence | Where-Object { $_ }); HdrPossible = $null -ne $e.Hdr } } }
}

function Get-OptionsTaille($Ecran, [string]$Retenue) { @{ Texte = 'Résolution inchangée'; Valeur = '' }; if ($Ecran) { Get-OptionsResolution $Ecran $Retenue } elseif ($Retenue) { @{ Texte = Format-Resolution $Retenue; Valeur = $Retenue } } }
function Get-OptionsHz($Frequences) { @{ Texte = 'Ne pas changer'; Valeur = $NePasChanger }; foreach ($f in $Frequences) { @{ Texte = "$f Hz"; Valeur = $f } } }

# Recrée les lignes d'une colonne. Seulement si les écrans ou la souris ont changé : sinon le menu ouvert se fermerait.
function New-LignesColonne($k, $Ecrans) {
    $k.Hote.Children.Clear()
    $k.Lignes.Clear()
    $agir = { param($cible, $valeur) Set-PartieProfil $cible $valeur }
    $mode = $k.Mode
    $suffixe = "profil $($NomsModes[$mode])"

    $menu = New-Choix "Fréquence de la souris, $suffixe" (Get-OptionsHz) $NePasChanger @{ Mode = $mode; Partie = 'Souris' } $agir
    $dpi = New-Choix "DPI de la souris, $suffixe" @(@{ Texte = '...'; Valeur = $NePasChanger }) $NePasChanger @{ Mode = $mode; Partie = 'Dpi' } $agir
    $k.Lignes.Souris = New-Ligne 'Souris' '' @($menu, $dpi)
    $k.Lignes.Souris.Menu = $menu; $k.Lignes.Souris.Dpi = $dpi
    foreach ($e in $Ecrans) {
        $menu = New-Choix "Fréquence, $($e.Titre), $suffixe" (Get-OptionsHz) $NePasChanger @{ Mode = $mode; Partie = 'Frequence'; Id = $e.Id; Titre = $e.Titre } $agir
        $hdr = if ($e.HdrPossible) {
            New-Choix "HDR, $($e.Titre), $suffixe" @(@{ Texte = 'HDR : ne pas changer'; Valeur = $null }, @{ Texte = 'HDR activé'; Valeur = $true }, @{ Texte = 'HDR désactivé'; Valeur = $false }) $null @{ Mode = $mode; Partie = 'Hdr'; Id = $e.Id; Titre = $e.Titre } $agir
        }
        $taille = New-Choix "Résolution, $($e.Titre), $suffixe" (Get-OptionsTaille) '' @{ Mode = $mode; Partie = 'Resolution'; Id = $e.Id; Titre = $e.Titre } $agir
        $ligne = New-Ligne $e.Titre $e.Nom @($taille, $menu, $hdr)
        $ligne.Taille = $taille; $ligne.Menu = $menu; $ligne.Hdr = $hdr; $ligne.Ecran = $e
        $k.Lignes["Ecran $($e.Id)"] = $ligne
    }
    $menus = @(foreach ($cle in $NomsAlimentation.Keys) { New-Choix "$($NomsAlimentation[$cle]), $suffixe" @(@{ Texte = '...'; Valeur = '' }) '' @{ Mode = $mode; Partie = 'Alimentation'; Id = $cle } $agir })
    $k.Lignes.Alimentation = New-Ligne 'Alimentation' '' $menus
    $k.Lignes.Alimentation.Menus = $menus
    if ($mode -eq 'Jeu' -and @(Get-Lanceurs).Count) {
        $menu = New-Choix "Lanceur de jeux, $suffixe" (Get-OptionsLanceur) '' @{ Mode = $mode; Partie = 'Lanceur' } $agir
        $k.Lignes.Lanceur = New-Ligne 'Lanceur de jeux' '' $menu
        $k.Lignes.Lanceur.Menu = $menu
    }
    $k.Lignes.Applis = New-Ligne 'Applis et tâches' ''
    $menu = New-Choix "Réglages Windows, $suffixe" @(@{ Texte = 'Ne pas changer'; Valeur = $false }) $false @{ Mode = $mode; Partie = 'Reglages' } $agir
    $k.Lignes.Reglages = New-Ligne 'Réglages Windows' '' $menu
    $k.Lignes.Reglages.Menu = $menu
    foreach ($l in $k.Lignes.Values) { [void]$k.Hote.Children.Add($l.Bloc) }
}

function Update-Profils {
    if (-not $script:Profils) { return }
    Set-SourisParDefaut
    foreach ($mode in $Colonnes.Keys) {
        $UI["Profil$mode"].Text = Format-ResumeProfil (Get-ProfilChoisi $mode)
        if ($UI.OngletProfils.IsChecked) { Update-Colonne $Colonnes[$mode] (Get-ProfilColonne $mode) }
    }
    Update-MenusProfil
    Update-ChoixVue
}

# Les choix d'applis, de tâches et de services faits en changeant de mode.
function Format-ApplisProfil($Profil) {
    $verbes = [ordered]@{ Fermer = 'Ferme'; Garder = 'Garde ouvert'; Rouvrir = 'Rouvre'; Laisser = 'Laisse fermé' }
    @(
        foreach ($choix in $verbes.Keys) { $noms = @(foreach ($partie in $Profil.Applis, $Profil.Taches) { $partie.Keys | Where-Object { $partie[$_] -eq $choix } | Sort-Object }); if ($noms) { "$($verbes[$choix]) : $(@($noms | ForEach-Object { [Langue]::Lire($_) }) -join ', ')." } }
        if ($Profil.Services.Count) { "Laisse en marche : $(@($Profil.Services.Values | Sort-Object) -join ', ')." }
    ) -join ' '
}

# Ce que le profil règle, en une phrase, pour la page d'accueil.
function Format-ResumeProfil($Profil) {
    $parties = @(
        if ($Profil.Souris.Frequence) { "souris $($Profil.Souris.Frequence) Hz" }
        if ($Profil.Souris.Dpi) { "$($Profil.Souris.Dpi) DPI" }
        foreach ($e in $Profil.Ecrans.Liste) {
            if ((-not $e.Resolution -and -not $e.Frequence -and $null -eq $e.Hdr) -or ($Cartes.Count -and -not $Cartes[$e.Id])) { continue }   # rien, ou écran débranché
            "$(if ($Cartes[$e.Id]) { $Cartes[$e.Id].Titre } else { $e.Titre })$(if ($e.Resolution) { " $(Format-Resolution $e.Resolution)" })$(if ($e.Frequence) { " $($e.Frequence) Hz" })$(if ($e.Hdr) { ' avec HDR' } elseif ($null -ne $e.Hdr) { ' sans HDR' })"
        }
        if ($Profil.Alimentation.Count) { 'alimentation' }
        if ($Profil.Reglages.Inclus -and $Profil.Reglages.Etats.Count) { "$($Profil.Reglages.Etats.Count) réglages Windows" }
        if ($Profil.Lanceur) { "services de $(Get-NomLanceur $Profil.Lanceur) seulement" }
    )
    if ($parties) { "Règle : $($parties -join ', ')." } else { 'Ne règle rien pour l''instant.' }
}

function Update-Colonne($k, $Profil) {
    $mode = $k.Mode
    $k.Choix.Children.Clear()
    foreach ($p in Get-ProfilsMode $mode) {
        $utilise = $p.Id -ne $Profil.Id -and $p.Id -eq $script:Profils.Choix[$mode]   # un autre profil que celui de ce mode est montré
        $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = "$($p.Nom)$(if ($utilise) { ' (choisi)' })"; IsChecked = $p.Id -eq $Profil.Id; Tag = @{ Mode = $mode; Id = $p.Id }; MaxWidth = 220; Style = $Fenetre.FindResource('Frequence') }
        $bouton.Add_Click({ param($source) Select-Profil $source.Tag.Mode $source.Tag.Id })
        [void]$k.Choix.Children.Add($bouton)
    }
    $nouveau = [Windows.Controls.Button]@{ Content = '+ Nouveau'; Tag = $mode; Height = 36; Margin = '0,0,8,8' }
    $nouveau.Add_Click({ param($source) Show-Saisie $source.Tag $false })
    [void]$k.Choix.Children.Add($nouveau)

    $k.NomProfil.Text = $Profil.Nom
    $k.Date.Text = Format-Date $Profil.Date
    $ecrans = @(Get-EcransProfil $Profil)
    $structure = ($ecrans | ForEach-Object { "$($_.Id) $($_.Titre) $($_.Nom) $($_.HdrPossible)" }) -join '|'
    if ($k.Structure -ne $structure -or -not $k.Lignes.Count) { New-LignesColonne $k $ecrans; $k.Structure = $structure }

    $voulue = if ($null -eq $Profil.Souris.Frequence) { $NePasChanger } else { $Profil.Souris.Frequence }
    $frequences = if ($script:Souris) { $script:Souris.Frequences } else { $voulue | Where-Object { $_ } }
    Set-Choix $k.Lignes.Souris.Menu (Get-OptionsHz $frequences) $voulue
    $dpi = if ($Profil.Souris.Dpi) { $Profil.Souris.Dpi } else { $NePasChanger }
    Set-Choix $k.Lignes.Souris.Dpi (@(@{ Texte = 'DPI : ne pas changer'; Valeur = $NePasChanger }) + @(Get-ChoixDpi @($dpi, $script:Souris.Dpi) | ForEach-Object { @{ Texte = "$_ DPI"; Valeur = $_ } })) $dpi
    $k.Lignes.Souris.Dpi.Visibility = if ($script:Souris.Dpi -or $dpi) { 'Visible' } else { 'Collapsed' }
    Set-Detail $k.Lignes.Souris $(if ($script:Souris) { $script:Souris.Nom } else { 'Souris Logitech non détectée' })
    foreach ($e in $ecrans) {
        $retenu = $Profil.Ecrans.Liste | Where-Object { $_.Id -eq $e.Id } | Select-Object -First 1
        $ligne = $k.Lignes["Ecran $($e.Id)"]
        Set-Choix $ligne.Taille (Get-OptionsTaille $e.Ecran $retenu.Resolution) "$($retenu.Resolution)"
        $proposees = if ($retenu.Resolution -and $e.Ecran) { Get-FrequencesResolution $e.Ecran $retenu.Resolution }
        Set-Choix $ligne.Menu (Get-OptionsHz $(if ($proposees) { $proposees } else { $e.Frequences })) $(if ($retenu.Frequence) { $retenu.Frequence } else { $NePasChanger })
        if ($ligne.Hdr) { Set-Choix $ligne.Hdr @(@{ Texte = 'HDR : ne pas changer'; Valeur = $null }, @{ Texte = 'HDR activé'; Valeur = $true }, @{ Texte = 'HDR désactivé'; Valeur = $false }) $retenu.Hdr }
    }
    $menus = $k.Lignes.Alimentation.Menus
    $portable = (Get-Alimentation).Portable
    Set-Choix $menus[0] (@(@{ Texte = 'Écran : ne pas changer'; Valeur = '' }) + @(Get-OptionsDuree 'Écran : ' $Profil.Alimentation.Ecran $portable)) "$($Profil.Alimentation.Ecran)"
    Set-Choix $menus[1] (@(@{ Texte = 'Veille : ne pas changer'; Valeur = '' }) + @(Get-OptionsDuree 'Veille : ' $Profil.Alimentation.Veille $portable)) "$($Profil.Alimentation.Veille)"
    Set-Choix $menus[2] (@(@{ Texte = 'Mode : ne pas changer'; Valeur = '' }) + @(Get-OptionsMode 'Mode : ' $Profil.Alimentation.Mode)) "$($Profil.Alimentation.Mode)"
    Set-Detail $k.Lignes.Alimentation 'Délai avant d''éteindre l''écran, puis avant la mise en veille.'
    if ($k.Lignes.Lanceur) {
        Set-Choix $k.Lignes.Lanceur.Menu (Get-OptionsLanceur $Profil.Lanceur) $Profil.Lanceur
        Set-Detail $k.Lignes.Lanceur $(if ($Profil.Lanceur) { 'Les services des autres lanceurs sont arrêtés.' } else { 'Aucun service de lanceur n''est arrêté.' })
    }
    Set-Detail $k.Lignes.Applis (Format-ApplisProfil $Profil)
    $k.Lignes.Applis.Bloc.Visibility = if ($k.Lignes.Applis.Detail.Text) { 'Visible' } else { 'Collapsed' }
    $nombre = $Profil.Reglages.Etats.Count
    $options = @(@{ Texte = 'Ne pas changer'; Valeur = $false }) + @(if ($nombre) { @{ Texte = $(if ($nombre -gt 1) { "Les $nombre enregistrés" } else { 'Celui enregistré' }); Valeur = $true } })
    Set-Choix $k.Lignes.Reglages.Menu $options ([bool]($nombre -and $Profil.Reglages.Inclus))
    $k.Lignes.Reglages.Menu.IsEnabled = [bool]$nombre
    Set-Detail $k.Lignes.Reglages $(if ($nombre -and -not $Profil.Reglages.Inclus) { '' } else { Format-Reglages $Profil.Reglages.Etats })
    $k.Supprimer.Visibility = if ((Get-ProfilsMode $mode).Count -gt 1) { 'Visible' } else { 'Collapsed' }
}

# Les menus d'une colonne, avant la première visite de l'onglet.
function Initialize-Colonne([string]$Mode) { if ($script:Souris -and $Cartes.Count -and -not $Colonnes[$Mode].Choix.Children.Count) { Update-Colonne $Colonnes[$Mode] (Get-ProfilColonne $Mode) } }

function Show-Profils {
    if (-not $script:Souris) { Update-Souris }
    if (-not $Cartes.Count) { Show-Ecrans }   # pour proposer les fréquences de chaque écran
    Update-Profils
    Show-Automatique
}

function Update-PiedProfils { foreach ($nom in 'ListeProfils', 'BoutonImporter', 'ListeAutomatique') { $UI[$nom].IsEnabled = -not $script:Occupe -and -not $script:Essai } }

function Connect-Profils {
    $script:Profils = Read-Profils
    foreach ($mode in 'Bureau', 'Jeu') { Add-Colonne $mode $UI.ListeProfils }
    $Colonnes.Bureau.Bloc.Margin = '0,14,14,0'
    $Colonnes.Jeu.Bloc.Margin = '14,14,0,0'
}
