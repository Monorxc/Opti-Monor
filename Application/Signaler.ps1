# L'onglet « Opti Monor » : la version, et de quoi signaler un problème. Chargé par Application.ps1.
# Le message est préparé ici, montré en entier, puis copié. Rien ne part tout seul : c'est la personne qui le colle où elle veut.
# Le nom d'utilisateur, celui du PC, les dossiers personnels, les adresses et les numéros de série en sont retirés.

$PageProjet = 'https://github.com/Monorxc/Opti-Monor'
$FichierErreurs = Join-Path $Donnees 'erreurs.txt'      # voir Write-Erreur dans Application.ps1
$FichierEssaiRig = Join-Path $Donnees 'essai-rig.txt'   # voir Rig.cs
$ProgrammesMonor = 'Opti Monor.exe', 'Batteries.exe', 'TrayCompact.exe', 'Carte.exe', 'Energie.exe', 'Fps.exe', 'Lecture.exe', 'Systeme.exe'
$ErreursGardees = 6
$LignesApplication = @{}
$script:Message = $null   # les deux champs de la fenêtre, tant qu'elle est ouverte

# --------------------------------------------------- Rien de personnel ------

# Le nom d'un compte ou d'un PC en deux lettres (« PC ») est un mot de tous les jours : il ne se retire que dans les dossiers.
function Hide-Personnel([string]$Texte, [string]$Compte = [Environment]::UserName, [string]$Machine = [Environment]::MachineName, [string]$Dossier = $DossierApplication, [string]$Profil = [Environment]::GetFolderPath('UserProfile')) {
    $t = $Texte
    foreach ($m in @($Dossier, '[Opti Monor]'), @($Profil, 'C:\Users\(nom)')) { if ($m[0].Length -gt 3) { $t = $t -ireplace [regex]::Escape($m[0]), $m[1] -ireplace [regex]::Escape($m[0].Replace('\', '/')), $m[1] } }
    $t = $t -ireplace '\b([a-z]:[\\/]+Users[\\/]+)(?!\((?:nom|name)\)|Public\b|Default\b)[^\\/"''<>|:*?\r\n]+', '$1(nom)'
    $t = $t -ireplace '(OneDrive) - [^\\/"''<>|:*?\r\n]+', '$1'
    $t = $t -ireplace '[\w.+-]+@[\w-]+(\.[\w-]+)+', '(adresse e-mail)'
    $t = $t -ireplace '\bS-1-(5-21|12-1)(-\d+)+', '(compte)'
    $t = $t -ireplace '\b([0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b', '(adresse)'
    $t = $t -ireplace '((?:USB|HID|BTHENUM|BTHLEDEVICE|USBSTOR|DISPLAY)[\\#][^\\#\s"'']+[\\#])[^\s"''|]+', '$1(numéro)'
    foreach ($m in @($Compte, '(nom)'), @($Machine, '(PC)')) { if ($m[0].Length -gt 2) { $t = $t -ireplace "(?<!\w)$([regex]::Escape($m[0]))(?!\w)", $m[1] } }
    $t
}

# ------------------------------------------------------ Ce qui est arrivé ------

# Les dernières erreurs notées par l'application, de la plus récente à la plus ancienne. Une erreur qui se répète n'est écrite qu'une fois.
function Read-Erreurs {
    if (-not [IO.File]::Exists($FichierErreurs)) { return }
    $vues = [ordered]@{}
    $blocs = @([IO.File]::ReadAllText($FichierErreurs) -split '(?m)^(?=\d\d/\d\d/\d{4} \d\d:\d\d:\d\d\r?$)' | Where-Object { $_.Trim() })
    [array]::Reverse($blocs)
    foreach ($b in $blocs) {
        $l = @($b.Trim() -split '\r?\n')
        $texte = @($l | Select-Object -Skip 1 | Where-Object { $_.Trim() }) -join "`n"
        if ($vues[$texte]) { $vues[$texte].Fois++ } elseif ($texte -and $vues.Count -lt $ErreursGardees) { $vues[$texte] = @{ Date = $l[0]; Texte = $texte; Fois = 1 } }
    }
    @($vues.Values)
}

# Ce que Windows a noté depuis deux semaines : un de nos programmes arrêté net ou figé, ou l'explorateur (la barre des tâches).
function Read-Plantages {
    $filtre = @{ LogName = 'Application'; ProviderName = 'Application Error', 'Application Hang', '.NET Runtime'; StartTime = [datetime]::Now.AddDays(-14) }
    try { $evenements = @(Get-WinEvent -FilterHashtable $filtre -MaxEvents 300 -ErrorAction Stop) } catch { return }   # rien de noté
    $gardes = 0
    foreach ($e in $evenements) {
        if ($gardes -ge $ErreursGardees) { break }
        $v = @($e.Properties | ForEach-Object { "$($_.Value)" })
        $texte = if ($e.ProviderName -eq '.NET Runtime') {
            if ("$($v[0])" -match '^[^:\r\n]+:\s*([^\r\n]+)' -and $matches[1].Trim() -in $ProgrammesMonor) { (@("$($v[0])" -split '\r?\n' | Where-Object { $_.Trim() }) | Select-Object -First 9) -join "`n" }
        }
        elseif ($v[0] -in $ProgrammesMonor -or $v[0] -eq 'explorer.exe') {
            if ($e.ProviderName -eq 'Application Hang') { "$($v[0]) $($v[1]) ne répondait plus" } else { "$($v[0]) $($v[1]) s'est arrêté : $($v[3]) $($v[4]), code $($v[6])" }
        }
        if ($texte) { $gardes++; [pscustomobject]@{ Date = $e.TimeCreated.ToString('dd/MM/yyyy HH:mm:ss'); Texte = $texte } }
    }
}

# ------------------------------------------------------------- Le message ------

function Format-OuiNon($Vrai) { if ($Vrai) { 'oui' } else { 'non' } }

# L'état de l'application, en quelques lignes. Une partie qui ne répond pas est laissée de côté.
function Get-LignesEtat {
    $barre = Read-Barre
    $echelle = try { [Windows.PresentationSource]::FromVisual($Fenetre).CompositionTarget.TransformToDevice.M11 } catch { 1 }
    "Mode $($NomsModes[(Get-ModeActuel)]), lancé en administrateur : $(Format-OuiNon ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))"
    "Fenêtre de $([int]$Fenetre.ActualWidth) × $([int]$Fenetre.ActualHeight), affichage Windows à $([int](100 * $echelle)) %"
    "Logos des batteries : $(Format-OuiNon $barre.Actif), profil tout seul : $(Format-OuiNon $barre.Jeux), icônes toujours visibles : $(Format-OuiNon $barre.Icones), icône d'Opti Monor : $(Format-OuiNon (Test-Raccourcis $barre)), programme en marche : $(Format-OuiNon (Get-Process -Name Batteries -ErrorAction SilentlyContinue))"
    "Taille de la barre des tâches (TrayCompact) : $(if (Test-TrayCompact) { 'en marche' } elseif ([IO.File]::Exists((Join-Path $DossierBarre 'TrayCompact.exe'))) { 'arrêté' } else { 'pas installé' })"
    $origine = (Read-Suivi).Origine
    $changes = @($Rangees.Values | Where-Object { $origine[$_.Reglage.Id] } | ForEach-Object { "$($_.Reglage.Nom) ($(Format-EtatReglage $_.Lu))" })
    if ($changes) { "Réglages de Windows déjà changés ici : $($changes -join ', ')" }
}

function New-Rapport($Plantages) {
    $partie = { param($titre, $lignes) $l = @($lignes | Where-Object { $_ }); if ($l) { "`n[$titre]"; $l } }
    $essayer = { param($quoi) try { & $quoi } catch { "(illisible : $($_.Exception.Message))" } }
    $texte = @(
        "Opti Monor $(Get-VersionOptiMonor), le $(Get-Date -Format 'dd/MM/yyyy à HH:mm')"
        & $partie 'PC' (& $essayer { if (-not $Cartes.Count) { Show-Ecrans }; if ($script:MaterielPc) { Get-LignesPc | ForEach-Object { "$($_.Nom) - $($_.Detail)" } } else { Get-VersionWindows } })
        & $partie 'Opti Monor' (& $essayer { Get-LignesEtat })
        & $partie 'Erreurs de l''application' (& $essayer { Read-Erreurs | ForEach-Object { "$($_.Date)$(if ($_.Fois -gt 1) { " ($($_.Fois) fois)" })`n$($_.Texte)" } })
        & $partie 'Notés par Windows' ($Plantages | ForEach-Object { "$($_.Date) - $($_.Texte)" })
        & $partie 'Essai du casque RIG' (& $essayer { if ([IO.File]::Exists($FichierEssaiRig)) { $essai = [IO.File]::ReadAllText($FichierEssaiRig).Trim(); $essai.Substring(0, [math]::Min(6000, $essai.Length)) } })
    ) -join "`n"
    (Hide-Personnel $texte) -replace '\r?\n', "`r`n"
}

# ------------------------------------------------------------- La fenêtre ------

function New-ChampLong([string]$Nom, [string]$Texte, [double]$Hauteur) {
    $champ = [Windows.Controls.TextBox]@{ Text = $Texte; Height = $Hauteur; AcceptsReturn = $true; TextWrapping = 'Wrap'; VerticalScrollBarVisibility = 'Auto'; VerticalContentAlignment = 'Stretch'; Padding = '10,8' }
    [Windows.Automation.AutomationProperties]::SetName($champ, $Nom)
    $champ
}

function Start-Signaler {
    $LignesApplication.Souci.Droite.Children[0].IsEnabled = $false
    Set-Statut 'Je rassemble ce qu''il faut...'
    Read-Apart Read-Plantages {
        param($lecture)
        $LignesApplication.Souci.Droite.Children[0].IsEnabled = $true
        Set-Statut ''
        if ($UI.OngletApplication.IsChecked -and $UI.Fiche.Visibility -ne 'Visible') { Show-Signaler $lecture.Lu }   # parti ailleurs entre-temps : rien ne s'ouvre par-dessus
    }
}

function Show-Signaler($Plantages) {
    $script:Message = @{ Histoire = New-ChampLong 'Ce qui s''est passé' '' 84; Rapport = New-ChampLong 'Le message préparé' (New-Rapport $Plantages) 230 }
    Show-Fiche @{
        Titre = 'Signaler un problème'
        Texte = 'Raconte ce qui s''est passé. Dessous, ce qui aidera à comprendre : ton nom, celui du PC et tes dossiers en sont retirés, et tu peux effacer ce que tu veux. Rien ne part tout seul : le message est copié, tu le colles où tu veux.'
        Valider = 'Copier et ouvrir GitHub'; Action = { Copy-Message $true }
        Autre = 'Copier'; ActionAutre = { Copy-Message $false }
    }
    foreach ($m in @('Ce que tu faisais, et ce qui ne va pas', $script:Message.Histoire), @('Ce qui sera copié avec', $script:Message.Rapport)) {
        [void]$UI.LignesFiche.Children.Add([Windows.Controls.TextBlock]@{ Text = $m[0]; FontWeight = 'SemiBold'; Margin = '0,16,0,8' })
        [void]$UI.LignesFiche.Children.Add($m[1])
    }
    [void]$script:Message.Histoire.Focus()
}

function Get-Message {
    $histoire = $script:Message.Histoire.Text.Trim(); $rapport = $script:Message.Rapport.Text.Trim()
    # Les trois accents graves : GitHub et Discord montrent alors le rapport tel quel.
    @($(if ($histoire) { $histoire } else { '(ce que je faisais, et ce qui ne va pas)' }); if ($rapport) { "``````text`r`n$($rapport -replace '`{3,}', "'''")`r`n``````" }) -join "`r`n`r`n"
}

function Copy-Message([bool]$Ouvrir) {
    try { Set-PressePapiers (Get-Message) }
    catch { $UI.Fiche.Visibility = 'Visible'; return Set-Statut 'Le message n''a pas pu être copié : une autre appli utilise le presse-papiers. Réessaie.' }
    if ($Ouvrir) { Open-Page "$PageProjet/issues/new"; Set-Statut 'Message copié. Sur la page qui s''ouvre, donne un titre et colle-le avec Ctrl + V. Il faut un compte GitHub.' }
    else { Set-Statut 'Message copié : colle-le avec Ctrl + V, sur Discord ou ailleurs.' }
}

# --------------------------------------------------------------- L'onglet ------

function Update-VersionApplication {
    if (-not $LignesApplication.Count) { return }
    $e = Get-EtatMaj OptiMonor
    $LignesApplication.Version.Titre.Text = "Version $($e.Installee)"
    Set-Detail $LignesApplication.Version $(if ($e.Nouveau) { "La version $($e.Derniere) est disponible." } elseif ($e.Derniere) { 'C''est la dernière.' } else { 'La dernière version n''a pas encore été cherchée.' }) -Alerte:([bool]$e.Nouveau)
    Set-Actions $LignesApplication.Version @(Get-ActionOptiMonor $e)
}

function Show-Application { Update-VersionApplication; Open-Liens }

function Connect-Application {
    $LignesApplication.Version = New-Ligne 'Version' '' @() -Horizontal
    $LignesApplication.Projet = New-Ligne 'La page du projet' 'Sur GitHub : le mode d''emploi, le code et toutes les versions.' (New-Bouton 'Ouvrir' $null { Open-Page $PageProjet })
    $LignesApplication.Souci = New-Ligne 'Signaler un problème' 'Prépare un message avec ta version, ton matériel et les dernières erreurs, sans ton nom ni tes dossiers. Tu le relis avant de l''envoyer.' (New-Bouton 'Préparer' $null { Start-Signaler } -Principal)
    $LignesApplication.Connus = New-Ligne 'Problèmes déjà signalés' 'Quelqu''un a peut-être déjà le même, avec la solution.' (New-Bouton 'Voir' $null { Open-Page "$PageProjet/issues?q=is%3Aissue" })
    foreach ($cle in 'Version', 'Projet') { [void]$UI.ListeVersion.Children.Add($LignesApplication[$cle].Bloc) }
    foreach ($cle in 'Souci', 'Connus') { [void]$UI.ListeSouci.Children.Add($LignesApplication[$cle].Bloc) }
}
