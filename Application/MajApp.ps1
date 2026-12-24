# Mise à jour d'Opti Monor en un clic. Chargé par Application.ps1. La nouvelle version vient de la page GitHub du projet ; elle est
# comparée à l'empreinte donnée par GitHub, puis son propre script Remplacer.ps1 prend la place de l'ancienne, fenêtre fermée.
# Profils, réglages et sauvegardes (dossier Donnees) ne bougent pas. Rien ne se fait sans un clic.

$PageOptiMonor = 'https://github.com/Monorxc/Opti-Monor/releases/latest'
$DossierApplication = (Split-Path $PSScriptRoot).TrimEnd('\')
$DossierMaj = Join-Path $Donnees 'maj'
$FichierMajFaite = Join-Path $Donnees 'maj.json'   # le résultat, écrit par Remplacer.ps1 et montré à la réouverture
# Config.psd1 tel qu'il est livré. Différent sur ce PC : l'utilisateur l'a modifié, et sa liste est gardée.
$EmpreinteListe = 'EBC5459E0F2CA1CD6B321FBC21455EC463D0413C08598E1453B272074B7BB2E7'

function Get-VersionOptiMonor {
    $exe = Join-Path $DossierApplication 'Opti Monor.exe'
    if (-not (Test-Path -LiteralPath $exe)) { return '' }
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    "$($v.FileMajorPart).$($v.FileMinorPart)$(if ($v.FileBuildPart) { ".$($v.FileBuildPart)" })"
}

# Ce qui empêche de se mettre à jour d'un clic, ou rien.
function Get-ObstacleMaj {
    if (Test-Path -LiteralPath (Join-Path $DossierApplication '.git')) { return 'Ce dossier contient le code d''Opti Monor : il se met à jour avec Git.' }
    if ("$($script:Maj.OptiMonor.Empreinte)" -notmatch '^[0-9a-f]{64}$') { return 'GitHub ne donne pas l''empreinte du fichier pour l''instant, impossible de le vérifier. Relance la recherche dans une heure.' }
    try {
        $essai = Join-Path $DossierApplication "essai-$PID.tmp"
        [IO.File]::WriteAllText($essai, ''); [IO.File]::Delete($essai)
    }
    catch { return 'Windows protège le dossier d''Opti Monor : impossible de le remplacer d''ici.' }
}

# Les nouveautés, écrites sur GitHub : « ## Nouveautés », puis une ligne « - **Titre** : explication » par nouveauté. En anglais, « ## What's new », ou le français s'il n'y a que lui.
function Get-Nouveautes([string]$Notes) {
    if ([Langue]::Traduite) { $anglais = @(Read-Nouveautes $Notes 'What''s new*'); if ($anglais) { return $anglais } }
    Read-Nouveautes $Notes 'Nouveau*'
}
function Read-Nouveautes([string]$Notes, [string]$Partie) {
    $dedans = $false
    foreach ($l in $Notes -split '\r?\n') {
        if ($l -match '^#+\s*(.+?)\s*$') { $dedans = $matches[1] -like $Partie; continue }
        if (-not $dedans -or $l -notmatch '^\s*[-*]\s+(.+)$') { continue }
        $texte = $matches[1] -replace '`' -replace '\[([^\]]+)\]\([^)]+\)', '$1'
        if ($texte -match '^\*\*(.+?)\s*:?\s*\*\*\s*:?\s*(.*)$') { @{ Nom = $matches[1]; Detail = $(if ($matches[2]) { $matches[2].Substring(0, 1).ToUpper() + $matches[2].Substring(1) }) } } else { @{ Nom = $texte -replace '\*\*' } }
    }
}

# ----------------------------------------------------------------- Montrer ------

# En bas du menu, visible depuis tous les onglets.
function Update-BoutonMaj {
    $e = Get-EtatMaj OptiMonor
    $UI.BoutonMajApp.Visibility = if ($e.Nouveau) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonMajApp.IsEnabled = -not $script:Reception
    $UI.BoutonMajApp.ToolTip = "Opti Monor $($e.Derniere) : voir les nouveautés et mettre à jour"
    $enCours = $script:Recherche -or $script:RechercheUne.Cle -eq 'OptiMonor'
    $UI.TexteVersion.Text = "Version $($e.Installee)$(if ($enCours) { ', recherche...' } elseif ($e.Derniere -and -not $e.Nouveau) { ', à jour' })"
    $UI.PlaceRafraichirApp.Child = New-Rafraichir OptiMonor 'Opti Monor' OptiMonor
    Update-Menu   # menu réduit : seulement les icônes
    Update-VersionApplication
}

function Get-ActionOptiMonor($Etat) {
    if (-not $Etat.Nouveau) { if (@(Get-Nouveautes $script:Maj.OptiMonor.Notes)) { New-Bouton 'Nouveautés' $null { Show-Nouveautes } }; return }
    New-Bouton 'Télécharger sur le site' $null { Open-SiteOptiMonor }
    $bouton = New-Bouton 'Mettre à jour' $null { Start-MajApp } -Principal
    $bouton.IsEnabled = -not $script:Reception
    $bouton
}

# La page du projet, et comment faire à la main : quand le clic unique ne marche pas, ou pour ceux qui préfèrent.
function Open-SiteOptiMonor {
    Open-Page $PageOptiMonor
    $barre = Read-Barre
    $aCouper = @(if ($barre.Actif) { 'les logos dans Batteries' }; if ($barre.Jeux) { '« Changer de profil tout seul » dans Profils' }; if ($barre.Icones) { '« Toujours visibles » dans Barre des tâches' }; if ($barre.Raccourcis) { '« Icône d''Opti Monor » dans Barre des tâches' }) -join ' et '   # leur programme tourne depuis ce dossier
    $liste = if (-not (Test-Empreinte (Join-Path $DossierApplication 'Config.psd1') $EmpreinteListe)) { ' Tu as modifié la liste du mode Jeu : garde avant une copie de Config.psd1.' }
    Set-Statut "Prends le fichier ZIP « Opti-Monor ». $(if ($aCouper) { "Coupe $aCouper, ferme" } else { 'Ferme' }) Opti Monor, puis extrais-le par-dessus l'ancien dossier.$liste"
}

function Show-Nouveautes {
    $e = Get-EtatMaj OptiMonor
    $obstacle = if ($e.Nouveau) { Get-ObstacleMaj }
    Show-Fiche @{
        Titre = $(if ($e.Nouveau) { "Opti Monor $($e.Derniere) est disponible" } else { "Nouveautés d'Opti Monor $($e.Derniere)" })
        Texte = $(if ($obstacle) { "Tu as la version $($e.Installee). $obstacle" } elseif ($e.Nouveau) { "Tu as la version $($e.Installee). L'application se ferme, se remplace et se rouvre en quelques secondes. Tes profils et tes réglages sont gardés." })
        Lignes = @(Get-Nouveautes $script:Maj.OptiMonor.Notes); Vide = $(if ($e.Nouveau) { 'Les nouveautés sont sur la page de téléchargement.' })
        Valider = $(if ($e.Nouveau -and -not $obstacle) { 'Mettre à jour' }); Action = { Start-MajApp }
        Autre = $(if ($e.Nouveau) { 'Télécharger sur le site' }); ActionAutre = { Open-SiteOptiMonor }
        Fermer = $(if ($e.Nouveau) { 'Plus tard' })
    }
}

# ---------------------------------------------------------- Mettre à jour ------

function Test-Empreinte([string]$Fichier, [string]$Empreinte) { (Test-Path -LiteralPath $Fichier) -and (Get-FileHash -LiteralPath $Fichier -Algorithm SHA256).Hash -eq $Empreinte }

function Start-MajApp {
    $m = $script:Maj.OptiMonor
    if ($script:Occupe -or $script:Essai) { return Set-Statut 'Encore un instant : un changement est en cours.' }
    if ($obstacle = Get-ObstacleMaj) { return Set-Statut "$obstacle Essaie « Télécharger sur le site »." }
    $fichier = Join-Path $DossierMaj "Opti-Monor-$($m.Version).zip"
    if (Test-Empreinte $fichier $m.Empreinte) { return Complete-MajApp $fichier }   # déjà reçu
    Start-Reception "Opti Monor $($m.Version)" $m.Fichier $fichier {
        param($recu)
        if (-not (Test-Empreinte $recu $script:Maj.OptiMonor.Empreinte)) { 'le fichier reçu n''est pas celui publié sur GitHub, il a été supprimé.' }
    } { param($recu) Complete-MajApp $recu }
}

# Un antivirus peut retirer un programme à peine déballé : mieux vaut s'arrêter là que d'installer une version à laquelle il manque un morceau.
$PauseAntivirus = 1000   # le temps qu'il lui faut, en millisecondes
function Test-PaquetComplet([string]$Fichier, [string]$Dossier) {
    Start-Sleep -Milliseconds $PauseAntivirus
    $zip = [IO.Compression.ZipFile]::OpenRead($Fichier)
    try { foreach ($e in $zip.Entries) { if ($e.Name -and -not [IO.File]::Exists((Join-Path $Dossier $e.FullName))) { throw "$($e.Name) a été retiré, sans doute par ton antivirus" } } }
    finally { $zip.Dispose() }
}

# Le fichier est le bon : on le déballe, on vérifie qu'il est complet, puis la fenêtre laisse la place à Remplacer.ps1.
function Complete-MajApp([string]$Fichier) {
    if ($script:Occupe -or $script:Essai) { return Set-Statut 'La nouvelle version est prête : clique encore sur « Mettre à jour » quand le changement en cours est fini.' }
    # Avant de lancer le remplacement : après, il attendrait une fenêtre qui ne se ferme pas.
    if (-not (Confirm-Attente 'de mettre à jour' { param($f) Complete-MajApp $f } $Fichier)) { return }
    try {
        Set-Statut 'Installation de la nouvelle version...'
        $contenu = Join-Path $DossierMaj 'contenu'
        if (Test-Path -LiteralPath $contenu) { try { Remove-Item -LiteralPath $contenu -Recurse -Force } catch { $contenu += "-$(Get-Date -Format 'HHmmss')" } }   # un essai précédent, encore tenu par un programme
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($Fichier, $contenu)
        Test-PaquetComplet $Fichier $contenu
        $exe = Get-ChildItem -LiteralPath $contenu -Filter 'Opti Monor.exe' -Recurse | Select-Object -First 1
        $remplacant = if ($exe) { Join-Path $exe.DirectoryName 'Application\Remplacer.ps1' }
        if (-not $remplacant -or -not (Test-Path -LiteralPath $remplacant) -or -not (Test-Path -LiteralPath (Join-Path $exe.DirectoryName 'Application\Application.ps1'))) { throw 'le fichier reçu est incomplet' }
        Start-Remplacement $remplacant
    }
    catch { return Set-Statut "La mise à jour n'a pas commencé : $($_.Exception.GetBaseException().Message). Essaie « Télécharger sur le site »." }
    Close-Application
}

function Start-Remplacement([string]$Script) {
    Start-Process -FilePath powershell.exe -WindowStyle Hidden -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$Script`" -Application `"$DossierApplication`" -Processus $PID -Avant `"$(Get-VersionOptiMonor)`" -Liste $EmpreinteListe -Relancer"
}
function Close-Application { $Fenetre.Close() }

# Au premier lancement après une mise à jour : dit comment elle s'est passée, une seule fois.
function Show-MajFaite {
    if (-not (Test-Path -LiteralPath $FichierMajFaite)) { return }
    $r = try { Read-Traduit (Get-Content -LiteralPath $FichierMajFaite -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { }
    Remove-Item -LiteralPath $FichierMajFaite -Force -ErrorAction SilentlyContinue
    if (-not $r) { return }
    Remove-Item -LiteralPath $DossierMaj -Recurse -Force -ErrorAction SilentlyContinue
    if (-not $r.Ok) { return Show-Fiche @{ Titre = 'La mise à jour n''a pas marché'; Texte = "$($r.Message) Rien n'a changé : tu as toujours la version $($r.Avant)."; Autre = 'Télécharger sur le site'; ActionAutre = { Open-SiteOptiMonor } } }
    if (-not $script:Maj) { Read-Maj }
    Show-Fiche @{
        Titre = "Opti Monor $(Get-VersionOptiMonor) est installé"
        Texte = "Tes profils et tes réglages sont là.$(if ($r.Liste) { ' Ta liste d''applis modifiée a été gardée ; la nouvelle est à côté, dans « Config (nouvelle liste).psd1 ».' })"
        Lignes = @(Get-Nouveautes $script:Maj.OptiMonor.Notes)
    }
}

function Connect-MajApp { $UI.BoutonMajApp.Add_Click({ Show-Nouveautes }) }
