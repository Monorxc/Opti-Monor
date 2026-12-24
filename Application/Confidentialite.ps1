# Onglet Confidentialité : ce que Windows et les applis envoient ou retiennent. Les réglages de Windows sont dans Reglages.psd1
# (groupes avec Onglet = 'OngletConfidentialite') et suivent « Appliquer les paramètres », comme ceux de l'onglet Réglages.
# Ceux des applis sont dans Applis.psd1 (Confidentialite) et changent tout de suite, comme dans l'onglet Applis.
# Chargé par Application.ps1, et par le PowerShell à part qui cherche les modules de rapport (Fluide.ps1).

$LignesRapporteurs = [ordered]@{}
$script:Rapporteurs = $null   # les applis avec un module de rapport, cherchées une fois par ouverture d'Opti Monor

# Un fichier livré avec une appli, dont le seul rôle est d'envoyer un rapport quand elle plante.
$ModulesRapport = [ordered]@{
    '^crashpad_(handler|wer)|^crashpad\.' = 'Crashpad'
    'sentry'                              = 'Sentry'
    '^bssndrpt|^bugsplat'                 = 'BugSplat'
    '^UnityCrashHandler'                  = 'Unity'
    '^CrashReportClient'                  = 'Unreal Engine'
    'crash_?(report|sender|handler|dump)' = 'module à elle'
}

# ------------------------------------------------ Chercher (à part, lecture seule) ------

function Get-DossiersInstalles {
    foreach ($racine in 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall') {
        foreach ($cle in Get-ChildItem -LiteralPath $racine -ErrorAction SilentlyContinue) {
            $nom = "$($cle.GetValue('DisplayName'))".Trim()
            if (-not $nom -or $cle.GetValue('SystemComponent') -eq 1) { continue }
            $dossier = "$($cle.GetValue('InstallLocation'))".Trim('" ')
            if (-not $dossier) { $icone = "$($cle.GetValue('DisplayIcon'))".Trim('" ') -replace '",?-?\d*$|,-?\d+$'; if ($icone -match '^[A-Za-z]:\\.+\.exe$') { $dossier = Split-Path $icone } }
            $dossier = $dossier.Replace('/', '\').TrimEnd('\')
            # Ni un disque entier, ni Windows, ni un dossier qui contient toutes les applis.
            if ($dossier -notmatch '^[A-Za-z]:\\.+' -or $dossier -like "$env:SystemRoot*" -or $dossier -in $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramData, $env:LOCALAPPDATA, $env:APPDATA) { continue }
            @{ Nom = $nom; Dossier = $dossier }
        }
    }
}

# Le module trouvé dans ce dossier, ou rien. Trois niveaux suffisent, et un très gros dossier ne doit pas faire attendre.
# $Autres : les dossiers des autres applis. Les jeux de Steam sont dans celui de Steam, mais ne sont pas Steam.
function Find-ModuleRapport([string]$Dossier, $Autres = @(), [int]$Niveaux = 3, [int]$Maximum = 600) {
    $file = [Collections.Generic.Queue[object]]::new(); $file.Enqueue(@($Dossier, 0)); $vus = 0
    while ($file.Count -and $vus -lt $Maximum) {
        $chemin, $niveau = $file.Dequeue(); $vus++
        try {
            foreach ($f in [IO.Directory]::EnumerateFiles($chemin)) {
                $nom = [IO.Path]::GetFileName($f)
                if ($nom -notmatch 'crash|sentry|bssndrpt|bugsplat' -or $nom -notmatch '\.(exe|dll)$') { continue }
                foreach ($m in $ModulesRapport.Keys) { if ($nom -match $m) { return $ModulesRapport[$m] } }
            }
            if ($niveau -lt $Niveaux) { foreach ($d in [IO.Directory]::EnumerateDirectories($chemin)) { if ($d -notin $Autres) { $file.Enqueue(@($d, ($niveau + 1))) } } }
        }
        catch { }   # un dossier protégé : les autres suffisent
    }
}

function Find-Rapporteurs {
    $trouves = @{}
    $applis = @(Get-DossiersInstalles)
    foreach ($a in $applis) {
        if ($trouves[$a.Nom]) { continue }
        $module = Find-ModuleRapport $a.Dossier @($applis | Where-Object { $_.Dossier -like "$([Management.Automation.WildcardPattern]::Escape($a.Dossier))\*" } | ForEach-Object { $_.Dossier })
        if ($module) { $trouves[$a.Nom] = @{ Cle = $a.Nom; Nom = $a.Nom; Module = $module } }
    }
    $trouves.Values | Sort-Object { $_.Nom }
}

# --------------------------------------------------------------- Affichage ------

function Get-RangeesConfidentialite { foreach ($c in $Rangees.Values) { if ($c.Reglage.Onglet -eq 'OngletConfidentialite') { $c } } }

function Show-Confidentialite {
    Add-Applis
    foreach ($id in $LignesConfidentialite.Keys) { Update-RangeeAppli $LignesConfidentialite[$id] 'Confidentialite' }
    Update-PiedConfidentialite
    if ($null -ne $script:Rapporteurs) { return Show-Rapporteurs }
    if (Test-EnLecture 'Find-Rapporteurs') { return }
    $UI.TexteRapporteurs.Text = 'Je regarde dans les dossiers de tes applis...'
    Read-Apart Find-Rapporteurs { param($lecture)
        if ($lecture.Erreur) { return $UI.TexteRapporteurs.Text = "Impossible de regarder dans tes applis : $($lecture.Erreur)" }
        $script:Rapporteurs = @($lecture.Lu)
        Show-Rapporteurs
    }
}

# Une appli déjà réglée plus haut n'est pas montrée deux fois.
function Show-Rapporteurs {
    $connus = @($LignesConfidentialite.Values | ForEach-Object { $_.Programme.Nom })
    $autres = @($script:Rapporteurs | Where-Object { $_ -and $_.Nom -notin $connus })
    $creer = { param($r) $l = New-Ligne $r.Nom $(if ($r.Module -eq 'module à elle') { 'Module trouvé : le sien.' } else { "Module trouvé : celui $(if ($r.Module -match '^[AEIOUYÉ]') { "d'$($r.Module)" } else { "de $($r.Module)" })." }); $l }
    Sync-Lignes $UI.ListeRapporteurs $LignesRapporteurs $autres $creer { }
    $UI.CadreRapporteurs.Visibility = if ($autres) { 'Visible' } else { 'Collapsed' }
    $UI.TexteRapporteurs.Text = if ($autres) { 'Ces applis contiennent un module qui peut envoyer un rapport quand elles plantent. Opti Monor ne peut pas dire s''il est actif : regarde dans leurs paramètres. Ne supprime pas ces fichiers, l''appli pourrait ne plus s''ouvrir.' } else { 'Aucune autre appli avec un module de rapport connu.' }
}

# Un programme qui n'est pas sur ce PC n'a pas de ligne, et un groupe sans ligne n'a pas de titre.
function Hide-Absents {
    foreach ($c in Get-RangeesConfidentialite) { if ($c.Reglage.Presence) { $c.Bloc.Visibility = if ($c.Lu -eq 'Absent') { 'Collapsed' } else { 'Visible' } } }
    $titre = $null
    foreach ($e in $UI.ListeConfidentialite.Children) {
        if ($e -is [Windows.Controls.Border]) { $e.Visibility = $titre.Visibility = if (@($e.Child.Children | Where-Object { $_.Visibility -eq 'Visible' })) { 'Visible' } else { 'Collapsed' } } else { $titre = $e }
    }
}

# En haut de la page : ce qui est encore activé. Appelé à chaque changement (Update-Pied) : rien n'est relu ici.
function Update-PiedConfidentialite {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($n in 'ListeConfidentialite', 'ListeConfApplis') { $UI[$n].IsEnabled = $libre }
    if (-not $Filtres.OngletConfidentialite.Champ.Text) { Hide-Absents }   # sinon, c'est le champ de la page qui choisit ce qui se voit
    if (-not $UI.OngletConfidentialite.IsChecked) { return }
    $actif = { param($c) $c.Lu -in 'Active', 'Partiel' }
    $windows = @(Get-RangeesConfidentialite | Where-Object { $_.Lu -notin 'Absent', $null })
    $applis = @($LignesConfidentialite.Values | Where-Object { $_.Programme.Confidentialite.Format -and $_.Lu -notin 'Absent', $null })
    $guides = @($LignesConfidentialite.Values | Where-Object { -not $_.Programme.Confidentialite.Format }).Count
    $w = @($windows | Where-Object { & $actif $_ }).Count; $a = @($applis | Where-Object { & $actif $_ }).Count
    $total = $w + $a
    $illisibles = @($windows + $applis | Where-Object { $_.Lu -eq 'Inconnu' }).Count
    $UI.TitreConfidentialite.Text = if ($total -gt 1) { "$total réglages sont encore activés" } elseif ($total) { '1 réglage est encore activé' } elseif ($illisibles) { 'Tout ce qui se lit ici est coupé' } else { 'Tout ce qui se coupe ici est coupé' }
    $phrases = @(
        "Windows : $w sur $($windows.Count)"
        if ($applis) { "Tes applis : $a sur $($applis.Count)" }
        if ($illisibles -gt 1) { "$illisibles réglages n'ont pas pu être lus" } elseif ($illisibles) { 'Un réglage n''a pas pu être lu' }
    ) -join '. '
    $UI.DetailConfidentialite.Text = "$phrases.$(if ($guides -gt 1) { " Et $guides applis à vérifier toi-même." } elseif ($guides) { ' Et une appli à vérifier toi-même.' })"
    $UI.IconeConfidentialite.Text = if ($total -or $illisibles) { [string][char]0xE7BA } else { [string][char]0xE73E }
    $UI.IconeConfidentialite.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($total -or $illisibles) { 'Alerte' } else { 'Accent' }))
    $UI.BoutonToutCouper.Visibility = if ($w -and (Test-VueActive)) { 'Visible' } else { 'Collapsed' }   # ces réglages valent pour tout le PC, pas pour un profil
    $UI.BoutonToutCouper.IsEnabled = $libre
}

# Prépare tout, puis montre ce que ça change : rien n'est fait avant l'accord.
function Invoke-ToutCouper {
    foreach ($c in Get-RangeesConfidentialite) { if ($c.Lu -in 'Active', 'Partiel') { Set-Voulu $c 'Desactive' } }
    Update-Pied
    Invoke-Parametres
}

function Connect-Confidentialite { $UI.BoutonToutCouper.Add_Click({ Invoke-ToutCouper }) }
