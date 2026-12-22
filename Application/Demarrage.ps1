# Onglet Applis, vue « Au démarrage » : ce qui se lance avec Windows. Chargé par Application.ps1.
# Rien n'est supprimé : Opti Monor coupe et remet une entrée comme le Gestionnaire des tâches, donc on peut toujours changer d'avis.
# Relancé en administrateur pour ce qui vaut pour tous les comptes :
#   Demarrage.ps1 -EntreeSource LM -EntreeNom "SecurityHealth" -EntreeEtat Actif|Coupe
param([string]$EntreeSource, [string]$EntreeNom, [string]$EntreeEtat)

$Approuves = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved'
$SourcesDemarrage = [ordered]@{
    CU        = @{ Cle = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; Etats = "HKCU:\$Approuves\Run" }
    LM        = @{ Cle = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run'; Etats = "HKLM:\$Approuves\Run"; Admin = $true }
    LM32      = @{ Cle = 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; Etats = "HKLM:\$Approuves\Run32"; Admin = $true }
    DossierCU = @{ Dossier = [Environment]::GetFolderPath('Startup'); Etats = "HKCU:\$Approuves\StartupFolder" }
    DossierLM = @{ Dossier = [Environment]::GetFolderPath('CommonStartup'); Etats = "HKLM:\$Approuves\StartupFolder"; Admin = $true }
    Store     = @{ Cle = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData' }
    Tache     = @{ Admin = $true }
}

# ------------------------------------------------------------------ Lire ------

function New-EntreeDemarrage([string]$Source, [string]$Nom, [string]$Commande, [bool]$Actif, [bool]$Verrouille) {
    [pscustomobject]@{ Cle = "$Source|$Nom"; Source = $Source; Nom = $Nom; Commande = $Commande; Actif = $Actif; Verrouille = $Verrouille }
}

# Windows note ses choix à part, sur 12 octets : le premier est pair quand l'entrée est active, impair quand elle est coupée.
function Test-EntreeActive([string]$Etats, [string]$Nom) {
    $octets = (Get-Item -LiteralPath $Etats -ErrorAction SilentlyContinue | ForEach-Object { $_.GetValue($Nom) })
    -not ($octets -and ($octets[0] -band 1))
}

function Get-EntreesRegistre {
    foreach ($s in 'CU', 'LM', 'LM32') {
        $cle = Get-Item -LiteralPath $SourcesDemarrage[$s].Cle -ErrorAction SilentlyContinue
        if (-not $cle) { continue }
        foreach ($n in $cle.GetValueNames()) { if ($n) { New-EntreeDemarrage $s $n "$($cle.GetValue($n))" (Test-EntreeActive $SourcesDemarrage[$s].Etats $n) $false } }
    }
}
function Get-EntreesDossiers {
    $raccourcis = $null
    foreach ($s in 'DossierCU', 'DossierLM') {
        $d = $SourcesDemarrage[$s]
        if (-not $d.Dossier -or -not (Test-Path -LiteralPath $d.Dossier)) { continue }
        foreach ($f in Get-ChildItem -LiteralPath $d.Dossier -File | Where-Object { $_.Name -ne 'desktop.ini' }) {
            $commande = "`"$($f.FullName)`""
            if ($f.Extension -eq '.lnk') {
                try { if (-not $raccourcis) { $raccourcis = New-Object -ComObject WScript.Shell }; $l = $raccourcis.CreateShortcut($f.FullName); if ($l.TargetPath) { $commande = "`"$($l.TargetPath)`" $($l.Arguments)" } } catch { }
            }
            New-EntreeDemarrage $s $f.Name $commande (Test-EntreeActive $d.Etats $f.Name) $false
        }
    }
}
# Applis du Store. État : 0 jamais activée, 1 coupée, 2 active, 3 et 4 décidé par une organisation.
function Get-EntreesStore {
    foreach ($paquet in Get-ChildItem -LiteralPath $SourcesDemarrage.Store.Cle -ErrorAction SilentlyContinue) {
        foreach ($nom in $paquet.GetSubKeyNames()) {
            $tache = $paquet.OpenSubKey($nom)
            if ($tache.GetValueNames() -notcontains 'State' -or $tache.GetValueNames() -notcontains 'UserEnabledStartupOnce') { continue }
            $etat = [int]$tache.GetValue('State')
            New-EntreeDemarrage Store "$($paquet.PSChildName)\$nom" '' ($etat -in 2, 4) ($etat -in 3, 4)
        }
    }
}
# Tâches planifiées qui partent à l'ouverture de session ou au démarrage du PC. Celles de Windows ne sont pas montrées.
function Get-EntreesTaches {
    $service = New-Object -ComObject Schedule.Service
    $service.Connect()
    $pile = [Collections.Generic.Stack[object]]::new(); $pile.Push($service.GetFolder('\'))
    while ($pile.Count) {
        $dossier = $pile.Pop()
        foreach ($d in $dossier.GetFolders(0)) { if ($d.Path -ne '\Microsoft') { $pile.Push($d) } }
        foreach ($t in $dossier.GetTasks(1)) {
            if (-not @($t.Definition.Triggers | Where-Object { $_.Type -in 8, 9 -and $_.Enabled }).Count) { continue }   # 8 = au démarrage, 9 = à l'ouverture de session
            $action = @($t.Definition.Actions | Where-Object { $_.Type -eq 0 })[0]
            if ($action) { New-EntreeDemarrage Tache $t.Path "`"$("$($action.Path)".Trim('"'))`" $($action.Arguments)" ([bool]$t.Enabled) $false }
        }
    }
}
# Le seul point de contact avec Windows en lecture : les tests le remplacent. Une source illisible n'empêche pas de voir les autres.
function Read-Demarrage { foreach ($lire in ${function:Get-EntreesRegistre}, ${function:Get-EntreesDossiers}, ${function:Get-EntreesStore}, ${function:Get-EntreesTaches}) { try { & $lire } catch { Write-Erreur $_ } } }

# --------------------------------------------------------------- Changer ------

# Comme le Gestionnaire des tâches : l'entrée reste en place, seul son état change.
function Set-EntreeDemarrage([string]$Source, [string]$Nom, [bool]$Actif) {
    $s = $SourcesDemarrage[$Source]
    if (-not $s) { throw "source inconnue : $Source" }
    if ($Source -eq 'Tache') {
        $service = New-Object -ComObject Schedule.Service
        $service.Connect()
        $service.GetFolder('\').GetTask($Nom).Enabled = $Actif
        return
    }
    if ($Source -eq 'Store') {
        $cle = Join-Path $s.Cle $Nom
        if (-not (Test-Path -LiteralPath $cle)) { throw 'cette appli n''est plus là' }
        New-ItemProperty -LiteralPath $cle -Name State -Value $(if ($Actif) { 2 } else { 1 }) -PropertyType DWord -Force | Out-Null
        if ($Actif) { New-ItemProperty -LiteralPath $cle -Name UserEnabledStartupOnce -Value 1 -PropertyType DWord -Force | Out-Null }
        return
    }
    $octets = [byte[]]::new(12)
    $avant = (Get-Item -LiteralPath $s.Etats -ErrorAction SilentlyContinue | ForEach-Object { $_.GetValue($Nom) })
    $octets[0] = if ($avant) { $avant[0] -band 0xFE } else { 2 }
    if (-not $Actif) { $octets[0] = $octets[0] -bor 1; [BitConverter]::GetBytes([datetime]::Now.ToFileTime()).CopyTo($octets, 4) }   # puis la date
    if (-not (Test-Path -LiteralPath $s.Etats)) { New-Item -Path $s.Etats -Force | Out-Null }
    New-ItemProperty -LiteralPath $s.Etats -Name $Nom -Value $octets -PropertyType Binary -Force | Out-Null
}

if ($MyInvocation.InvocationName -ne '.') {
    $ErrorActionPreference = 'Stop'
    try { Set-EntreeDemarrage $EntreeSource $EntreeNom ($EntreeEtat -eq 'Actif'); exit 0 } catch { exit 1 }
}

# -------------------------------------------------- Noms clairs et avis ------

function Get-CatalogueDemarrage { if (-not $script:CatalogueDemarrage) { $script:CatalogueDemarrage = @((Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Demarrage.psd1')).Programmes) }; $script:CatalogueDemarrage }

# Le programme qui se lance vraiment. Discord passe par Update.exe --processStart Discord.exe.
function Get-ProgrammeCommande([string]$Commande) {
    $texte = [Environment]::ExpandEnvironmentVariables($Commande)
    if ($texte -match '^\s*"([^"]+)"' -or $texte -match '^\s*(.+?\.(?:exe|cmd|bat|com|vbs))(?=\s|$)') { $matches[1] }
}

# Quand PowerShell, cmd ou un autre lanceur ne fait qu'ouvrir un script, c'est le script qui compte.
$LanceursScripts = 'conhost', 'powershell', 'pwsh', 'cmd', 'wscript', 'cscript', 'mshta', 'rundll32', 'python', 'pythonw', 'py', 'pyw'
function Get-FichierLance([string]$Commande) {
    $programme = Get-ProgrammeCommande $Commande
    if (($programme -replace '^.*\\' -replace '\.[^.]*$') -notin $LanceursScripts) { return $programme }
    $types = '\.(?:ps1|vbs|js|cmd|bat|hta|pyw?|dll|exe)'
    $script = [regex]::Matches([Environment]::ExpandEnvironmentVariables($Commande), "`"([a-z]:\\[^`"<>|]+$types)`"|([a-z]:\\[^\s`"<>|]+$types)", 'IgnoreCase') |
        ForEach-Object { $_.Groups[1].Value + $_.Groups[2].Value } | Where-Object { ($_ -replace '^.*\\' -replace '\.[^.]*$') -notin $LanceursScripts } | Select-Object -First 1
    if ($script) { $script } else { $programme }
}

# Ce que la ligne dit : @{ Nom; Avis; Texte; Souci }
function Get-FicheDemarrage($Entree) {
    $connu = Get-CatalogueDemarrage | Where-Object { "$($Entree.Nom) $($Entree.Commande)" -match $_.Motif } | Select-Object -First 1
    $programme = Get-FichierLance $Entree.Commande
    $complet = $programme -match '^([a-z]:|\\)\\'
    $existe = -not $complet -or [IO.File]::Exists($programme)
    $nom = $connu.Nom
    if (-not $nom) {
        $nom = switch ($Entree.Source) {
            'Store' { ($Entree.Nom -split '\\')[0] -replace '_[a-z0-9]+$' -replace '^.*\.' }
            'Tache' { ($Entree.Nom -split '\\')[-1] }
            { $_ -like 'Dossier*' } { [IO.Path]::GetFileNameWithoutExtension($Entree.Nom) }
            default { try { "$([Diagnostics.FileVersionInfo]::GetVersionInfo($programme).FileDescription)".Trim() } catch { } }
        }
    }
    if (-not $nom) { $nom = $Entree.Nom }
    $texte = $connu.Texte
    if (-not $texte) { $texte = switch ($Entree.Source) { 'Store' { 'Appli du Microsoft Store.' } default { if ($complet) { $programme } else { $Entree.Commande.Trim() } } } }
    if ($Entree.Source -eq 'Tache') { $texte += ' Lancé par une tâche planifiée.' }
    @{
        Nom   = $nom
        Avis  = $(if ($existe) { $connu.Avis } else { 'Inutile' })
        Texte = $texte
        Souci = $(if (-not $existe) { 'Le programme n''existe plus : c''est un reste, tu peux le couper.' } elseif ($programme -like "$env:USERPROFILE\Downloads\*") { 'Rangé dans Téléchargements : si tu fais le ménage, il ne se lancera plus.' })
    }
}

# -------------------------------------------------------------- Affichage ------

$LignesDemarrage = [ordered]@{}; $LignesCoupees = [ordered]@{}
$script:EntreesDemarrage = @()

function New-RangeeDemarrage($Element) {
    $c = New-Rangee $Element.Fiche.Nom '' $Element.Cle { param($cle, $actif) Invoke-Demarrage $cle $actif }
    $c.Bloc.Child.ColumnDefinitions[1].Width = [Windows.GridLength]::new(150)
    $c
}
function Update-RangeeDemarrage($Rangee, $Element) {
    $e = $Element.Entree; $f = $Element.Fiche
    $Rangee.Description.Text = "$($f.Texte)$(if ($f.Souci) { "`n$($f.Souci)" })"
    $Rangee.Description.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($f.Souci) { 'Alerte' } else { 'Discret' }))
    Set-Texte $Rangee.Etat $(if ($e.Verrouille) { 'Géré par une organisation' } elseif ($e.Actif) { 'Se lance' } else { 'Coupé' })
    Set-Texte $Rangee.Conseil $(switch ($f.Avis) { 'Garder' { 'Conseillé : garder' } 'Inutile' { 'Conseillé : couper' } default { 'Selon ton usage' } })
    Set-Bascule $Rangee.Bascule $e.Actif
    $Rangee.Bascule.IsEnabled = -not $e.Verrouille
}

function Update-Demarrage {
    $script:EntreesDemarrage = @(Read-Demarrage)
    $elements = @($script:EntreesDemarrage | ForEach-Object { @{ Cle = $_.Cle; Entree = $_; Fiche = Get-FicheDemarrage $_ } } | Sort-Object { $_.Fiche.Nom })
    $actifs = @($elements | Where-Object { $_.Entree.Actif })
    $coupes = @($elements | Where-Object { -not $_.Entree.Actif })
    Sync-Lignes $UI.ListeDemarrage $LignesDemarrage $actifs ${function:New-RangeeDemarrage} ${function:Update-RangeeDemarrage}
    Sync-Lignes $UI.ListeCoupes $LignesCoupees $coupes ${function:New-RangeeDemarrage} ${function:Update-RangeeDemarrage}
    $UI.TitreCoupes.Visibility = if ($coupes) { 'Visible' } else { 'Collapsed' }
    $inutiles = @($actifs | Where-Object { $_.Fiche.Avis -eq 'Inutile' }).Count
    $n = $actifs.Count
    $UI.TexteDemarrage.Text = "$(if ($n -gt 1) { "$n programmes se lancent" } elseif ($n) { 'Un programme se lance' } else { 'Aucun programme ne se lance' }) avec Windows$(if ($inutiles -gt 1) { ", dont $inutiles à couper sans risque" } elseif ($inutiles) { ', dont un à couper sans risque' })."
}

function Invoke-Demarrage([string]$Cle, [bool]$Actif) {
    $e = $script:EntreesDemarrage | Where-Object { $_.Cle -eq $Cle } | Select-Object -First 1
    if (-not $e -or $script:Occupe) { return Update-Demarrage }
    $nom = (Get-FicheDemarrage $e).Nom
    $script:FinDemarrage = @{ Cle = $Cle; Actif = $Actif; Nom = $nom }
    if (-not $SourcesDemarrage[$e.Source].Admin) {
        try { Set-EntreeDemarrage $e.Source $e.Nom $Actif } catch { Write-Erreur $_ }
        return Complete-Demarrage
    }
    $etat = if ($Actif) { 'Actif' } else { 'Coupe' }
    $lance = Start-Tache -Admin "$nom : changement en cours..." "-File `"$(Join-Path $PSScriptRoot 'Demarrage.ps1')`" -EntreeSource $($e.Source) -EntreeNom `"$($e.Nom)`" -EntreeEtat $etat" { param($p) Complete-Demarrage }
    Update-Demarrage   # la ligne montre toujours l'état réel, même en attendant l'autorisation ou après un refus
    if (-not $lance) { Set-Statut "Autorisation refusée : rien n'a changé pour $nom." }
}
function Complete-Demarrage {
    $f = $script:FinDemarrage
    Update-Demarrage
    $e = $script:EntreesDemarrage | Where-Object { $_.Cle -eq $f.Cle } | Select-Object -First 1
    Set-Statut $(if (-not $e -or $e.Actif -ne $f.Actif) { "$($f.Nom) : le changement n'a pas été pris en compte." } elseif ($f.Actif) { "$($f.Nom) se lancera avec Windows." } else { "$($f.Nom) ne se lancera plus avec Windows. Tu peux le remettre ici quand tu veux." })
}
