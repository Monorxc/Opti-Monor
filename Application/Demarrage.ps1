# Onglet Applis, vue « Au démarrage » : ce qui se lance avec Windows. Chargé par Application.ps1.
# Rien n'est supprimé : Opti Monor coupe et remet une entrée comme le Gestionnaire des tâches, donc on peut toujours changer d'avis.
# Relancé en administrateur pour ce qui vaut pour tous les comptes, et pour ouvrir un service :
#   Demarrage.ps1 -EntreeSource LM|Tache|Service -EntreeNom "SecurityHealth" -EntreeEtat Actif|Coupe|Lancer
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
    Service   = @{ Admin = $true }
}
# Les services coupés ici passent en démarrage « Manuel » : leur logiciel peut encore les ouvrir. Windows n'en garde pas de trace, donc leurs noms sont notés.
$FichierServices = Join-Path $PSScriptRoot 'Donnees\services.json'

# ------------------------------------------------------------------ Lire ------

# Verrou : pourquoi on ne peut pas la changer. Affichage : le nom que Windows donne à un service. Aussi : une tâche qui sert encore à d'autres moments.
# Ouvert : en marche en ce moment, lu seulement pour ce qui est coupé.
function New-EntreeDemarrage([string]$Source, [string]$Nom, [string]$Commande, [bool]$Actif, [string]$Verrou, [string]$Affichage, [bool]$Aussi) {
    [pscustomobject]@{ Cle = "$Source|$Nom"; Source = $Source; Nom = $Nom; Commande = $Commande; Actif = $Actif; Verrou = $Verrou; Affichage = $Affichage; Aussi = $Aussi; Ouvert = $false }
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
        foreach ($n in $cle.GetValueNames()) { if ($n) { New-EntreeDemarrage $s $n "$($cle.GetValue($n))" (Test-EntreeActive $SourcesDemarrage[$s].Etats $n) } }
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
            New-EntreeDemarrage $s $f.Name $commande (Test-EntreeActive $d.Etats $f.Name)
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
            New-EntreeDemarrage Store "$($paquet.PSChildName)\$nom" '' ($etat -in 2, 4) $(if ($etat -in 3, 4) { 'Géré par une organisation' })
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
            $quand = @($t.Definition.Triggers | Where-Object { $_.Enabled } | ForEach-Object { $_.Type -in 8, 9 })   # 8 = au démarrage, 9 = à l'ouverture de session
            if ($quand -notcontains $true) { continue }
            $action = @($t.Definition.Actions | Where-Object { $_.Type -eq 0 })[0]
            if ($action) { New-EntreeDemarrage Tache $t.Path "`"$("$($action.Path)".Trim('"'))`" $($action.Arguments)" ([bool]$t.Enabled) -Aussi ($quand -contains $false) }
        }
    }
}
# Le fichier d'un service : sa DLL s'il partage un programme de Windows, sinon son programme. Un service 32 bits croit être dans System32.
function Get-FichierService($Cle) {
    $f = try { "$($Cle.OpenSubKey('Parameters').GetValue('ServiceDll'))" } catch { }
    if (-not $f) { $f = Get-ProgrammeCommande "$($Cle.GetValue('ImagePath'))" }
    $f = $f -replace '^\\[\\?]\?\\' -replace '^\\SystemRoot(?=\\)', $env:SystemRoot -replace '^(?=system32\\)', "$env:SystemRoot\"
    $f32 = $f -replace '\\System32\\', '\SysWOW64\'
    if ($f32 -ne $f -and -not [IO.File]::Exists($f) -and [IO.File]::Exists($f32)) { $f32 } else { $f }
}
# Une appli du Store peut protéger son service : même un administrateur n'a alors pas le droit « DC », celui de changer son démarrage.
$ServicesFermes = @{}
$ProtegeParWindows = 'Protégé par Windows'
function Test-ServiceFerme([string]$Nom) {
    if (-not $ServicesFermes.ContainsKey($Nom)) { $ServicesFermes[$Nom] = [ServicesWindows]::Ferme($Nom) }
    $ServicesFermes[$Nom]
}
# Services d'autres logiciels qui partent avec Windows, ou coupés. Ceux de Windows ne sont pas montrés : les utiles se règlent dans l'onglet Réglages.
$ServicesDeWindows = '\\Windows (?:Defender|Media Player|NT|Mail)|\\Microsoft Update Health Tools\\|\\System32\\OpenSSH\\'
# $Tous : même ceux qui ne partent pas avec Windows, pour la vue « Services » (Services.ps1).
function Get-EntreesServices([switch]$Tous) {
    Add-Type -AssemblyName System.ServiceProcess
    $coupes = @(Read-ServicesCoupes)
    $racine = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('SYSTEM\CurrentControlSet\Services')
    foreach ($n in $racine.GetSubKeyNames()) {
        try { $cle = $racine.OpenSubKey($n) } catch { continue }   # réservé à Windows
        $type = [int]$cle.GetValue('Type'); $depart = $cle.GetValue('Start')
        if (-not ($type -band 0x30) -or $type -band 0x80 -or -not ($depart -in 2, 4 -or ($depart -eq 3 -and ($Tous -or $n -in $coupes)))) { continue }   # ni pilote, ni copie propre à une session
        $fichier = Get-FichierService $cle
        if (-not $fichier) { continue }
        $editeur = try { [Diagnostics.FileVersionInfo]::GetVersionInfo($fichier).CompanyName } catch { }
        if (($editeur -like '*Microsoft*' -and $fichier -like "$env:SystemRoot\*") -or $fichier -match $ServicesDeWindows) { continue }
        $verrou = if ($cle.GetValue('LaunchProtected')) { 'Géré par ton antivirus' } elseif ($type -band 0x200 -and (Test-ServiceFerme $n)) { $ProtegeParWindows }
        $affichage = try { [ServiceProcess.ServiceController]::new($n).DisplayName } catch { $n }
        New-EntreeDemarrage Service $n "`"$fichier`"" ($depart -eq 2) $verrou $affichage
    }
}
function Read-ServicesCoupes { (Read-JsonGarde $FichierServices).Coupes | Where-Object { $_ } }
function Save-ServiceCoupe([string]$Nom) { Write-Json $FichierServices @{ Coupes = @(@(Read-ServicesCoupes) + $Nom | Sort-Object -Unique) } -Garder }

# Le seul point de contact avec Windows en lecture : les tests le remplacent. Une source illisible n'empêche pas de voir les autres.
function Read-Demarrage { foreach ($lire in ${function:Get-EntreesRegistre}, ${function:Get-EntreesDossiers}, ${function:Get-EntreesStore}, ${function:Get-EntreesTaches}, ${function:Get-EntreesServices}) { try { & $lire } catch { Write-Erreur $_ } } }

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
    if ($Source -eq 'Service') { return Set-Service -Name $Nom -StartupType $(if ($Actif) { 'Automatic' } else { 'Manual' }) -ErrorAction Stop }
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

# Ouvre un service pour cette fois. Désactivé, il refuserait : il est permis un instant, puis remis comme il était.
function Start-ServiceCoupe([string]$Nom) {
    $desactive = (Get-Service -Name $Nom).StartType -eq 'Disabled'
    if ($desactive) { Set-Service -Name $Nom -StartupType Manual }
    try { Start-Service -Name $Nom } finally { if ($desactive) { Set-Service -Name $Nom -StartupType Disabled } }
}

if ($MyInvocation.InvocationName -ne '.') {
    $ErrorActionPreference = 'Stop'
    try { if ($EntreeEtat -eq 'Lancer') { Start-ServiceCoupe $EntreeNom } else { Set-EntreeDemarrage $EntreeSource $EntreeNom ($EntreeEtat -eq 'Actif') }; exit 0 } catch { exit 1 }
}

# -------------------------------------------------- Noms clairs et avis ------

function Get-CatalogueDemarrage([string]$Partie = 'Programmes') { if (-not $script:CatalogueDemarrage) { $script:CatalogueDemarrage = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Demarrage.psd1') }; $script:CatalogueDemarrage[$Partie] }

# Le programme qui se lance vraiment, et ses arguments.
function Split-Commande([string]$Commande) {
    $texte = [Environment]::ExpandEnvironmentVariables($Commande)
    if ($texte -match '(?s)^\s*"([^"]+)"(.*)$' -or $texte -match '(?s)^\s*(.+?\.(?:exe|cmd|bat|com|vbs))(\s.*)?$') { @{ Programme = $matches[1]; Arguments = "$($matches[2])".Trim() } }
}
function Get-ProgrammeCommande([string]$Commande) { (Split-Commande $Commande).Programme }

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

# Dans le doute, le fichier est là : un dossier protégé n'est pas un dossier vide, et un disque débranché reviendra.
function Test-FichierAbsent([string]$Fichier) { try { [void][IO.File]::GetAttributes($Fichier); $false } catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { [IO.Directory]::Exists([IO.Path]::GetPathRoot($Fichier)) } catch { $false } }

# Ce que la ligne dit : @{ Nom; Avis; Texte; Souci }
function Get-FicheDemarrage($Entree) {
    $connu = Get-CatalogueDemarrage $(if ($Entree.Source -eq 'Service') { 'Services' } else { 'Programmes' }) | Where-Object { "$($Entree.Nom) $($Entree.Affichage) $($Entree.Commande)" -match $_.Motif } | Select-Object -First 1
    $programme = Get-FichierLance $Entree.Commande
    $complet = $programme -match '^([a-z]:|\\)\\'
    $existe = -not $complet -or -not (Test-FichierAbsent $programme)
    $nom = $connu.Nom
    if (-not $nom) {
        $nom = switch ($Entree.Source) {
            'Store' { ($Entree.Nom -split '\\')[0] -replace '_[a-z0-9]+$' -replace '^.*\.' }
            'Tache' { ($Entree.Nom -split '\\')[-1] }
            'Service' { $Entree.Affichage }
            { $_ -like 'Dossier*' } { [IO.Path]::GetFileNameWithoutExtension($Entree.Nom) }
            default { try { "$([Diagnostics.FileVersionInfo]::GetVersionInfo($programme).FileDescription)".Trim() } catch { } }
        }
    }
    if (-not $nom) { $nom = $Entree.Nom }
    $texte = $connu.Texte
    if (-not $texte) { $texte = switch ($Entree.Source) { 'Store' { 'Appli du Microsoft Store.' } default { if ($complet) { $programme } else { $Entree.Commande.Trim() } } } }
    if ($Entree.Source -eq 'Tache') { $texte = "$texte$(if ($texte -match '[.!?]$') { ' ' } else { "`n" })$(if ($Entree.Aussi) { 'Cette tâche planifiée sert aussi à d''autres moments, souvent pour des mises à jour : la couper arrête tout.' } else { 'Lancé par une tâche planifiée.' })" }   # à la ligne après un chemin
    @{
        Nom   = $nom
        Avis  = $(if (-not $existe) { 'Inutile' } elseif (-not $Entree.Aussi -or $connu.Avis -ne 'Inutile') { $connu.Avis })
        Texte = $texte
        Suite = $connu.Suite
        Absent = -not $existe
        Souci = $(if (-not $existe) { 'Le programme n''existe plus : c''est un reste, tu peux le couper.' } elseif ($programme -like "$env:USERPROFILE\Downloads\*") { 'Rangé dans Téléchargements : si tu fais le ménage, il ne se lancera plus.' })
    }
}

# Deux services d'un même logiciel portent parfois le même nom clair : celui de Windows les distingue, ou leur nom interne si Windows aussi leur
# donne le même. Pareil pour une appli du Store qui se lance en plusieurs parties.
function Add-NomWindows($Elements) {
    foreach ($groupe in $Elements | Where-Object { $_.Entree.Source -in 'Service', 'Store' } | Group-Object { "$($_.Entree.Source) $($_.Fiche.Nom)" } | Where-Object { $_.Count -gt 1 }) {
        $memes = @($groupe.Group | ForEach-Object { $_.Entree.Affichage } | Select-Object -Unique).Count -lt $groupe.Count
        foreach ($s in $groupe.Group) {
            $s.Fiche.Texte += if ($s.Entree.Source -eq 'Store') { " Partie « $(($s.Entree.Nom -split '\\')[-1] -replace '(?<=.)(Startup)?(Task)?$') »." } else { " Service « $(if ($memes) { $s.Entree.Nom } else { $s.Entree.Affichage }) »." }
        }
    }
}

# ---------------------------------------------------- En marche, et lancer ------

# $Programmes : ceux qui tournent, @{ Nom; Chemin }. Le chemin manque quand l'appli se protège, comme un anti-triche.
function Read-Programmes { foreach ($p in Get-Process) { @{ Nom = "$($p.ProcessName).exe"; Chemin = $(try { $p.Path } catch { }) } } }

function Test-EntreeOuverte($Entree, $Programmes) {
    if ($Entree.Source -eq 'Service') { return (Get-Service -Name $Entree.Nom -ErrorAction SilentlyContinue).Status -in 'Running', 'StartPending' }
    if ($Entree.Source -eq 'Store') {
        $nom, $editeur = ($Entree.Nom -split '\\')[0] -split '_'
        return [bool]($Programmes | Where-Object { $_.Chemin -like "*\WindowsApps\$($nom)_*__$editeur\*" })
    }
    $fichier = Get-FichierLance $Entree.Commande
    if (-not $fichier) { return $false }
    $nom = Split-Path $fichier -Leaf; $dossier = Split-Path $fichier
    if ($Entree.Commande -match '--processStart\s+"?([^"\s]+)') { $nom = $matches[1]; $fichier = "$dossier\*\$nom" }   # Discord passe par Update.exe --processStart Discord.exe
    [bool]($Programmes | Where-Object { $_.Nom -eq $nom -and (-not $_.Chemin -or $_.Chemin -eq $fichier -or $_.Chemin -like $fichier) })
}

# Ce qu'il faut ouvrir pour lancer une entrée à la main, comme Windows l'aurait fait. Rien quand on ne sait pas.
function Get-Lancement($Entree) {
    if ($Entree.Source -like 'Dossier*') { return @{ Programme = Join-Path $SourcesDemarrage[$Entree.Source].Dossier $Entree.Nom } }
    if ($Entree.Source -eq 'Store') { return @{ Famille = ($Entree.Nom -split '\\')[0] } }
    Split-Commande $Entree.Commande
}
function Test-Lancable($Element) { -not $Element.Entree.Actif -and -not $Element.Entree.Verrou -and -not $Element.Fiche.Absent -and [bool](Get-Lancement $Element.Entree) }

# -------------------------------------------------------------- Affichage ------

$LignesDemarrage = [ordered]@{}; $LignesServices = [ordered]@{}; $LignesCoupees = [ordered]@{}
$script:ElementsDemarrage = @()   # ce que la dernière lecture a trouvé : @{ Cle; Entree; Fiche }
$script:NumeroLecture = 0

function Read-ElementsDemarrage {
    $programmes = @(Read-Programmes)
    $elements = @(Read-Demarrage | ForEach-Object {
            if (-not $_.Actif) { $_.Ouvert = Test-EntreeOuverte $_ $programmes }
            @{ Cle = $_.Cle; Entree = $_; Fiche = Get-FicheDemarrage $_ }
        })
    Add-NomWindows $elements
    $elements | Sort-Object { $_.Fiche.Nom }
}

# Tout lire prend une à deux secondes : c'est fait à part, sans figer la fenêtre. Les tests remplacent cette fonction.
function Start-LectureDemarrage([scriptblock]$Ensuite, $Suivi) {
    Start-Lecture {
        param($dossier)
        $ErrorActionPreference = 'Stop'; $script:Erreurs = @()
        ${function:Write-Erreur} = { param($e) $script:Erreurs += @{ Erreur = $e } }   # notées ensuite par l'application
        foreach ($f in 'Moteur', 'Demarrage') { . $(if ('Chargeur' -as [type]) { [Chargeur]::Script("$dossier\$f.ps1") } else { "$dossier\$f.ps1" }) }
        Read-ElementsDemarrage
        $script:Erreurs
    } $PSScriptRoot $Ensuite $Suivi
}

function New-RangeeDemarrage($Element) {
    $c = New-Rangee $Element.Fiche.Nom '' $Element.Cle { param($cle, $actif) Invoke-Demarrage $cle $actif }
    $grille = $c.Bloc.Child
    # « Lancer », juste avant l'interrupteur : visible seulement si l'entrée est coupée et que rien ne tourne.
    $grille.ColumnDefinitions.Insert(2, [Windows.Controls.ColumnDefinition]@{ Width = 'Auto' })
    [Windows.Controls.Grid]::SetColumn($c.Bascule, 3)
    $c.Pourquoi = New-Bouton 'Pourquoi ?' $Element.Cle { param($cle) Show-Protege ($script:ElementsDemarrage | Where-Object { $_.Cle -eq $cle } | Select-Object -First 1) }
    [Windows.Automation.AutomationProperties]::SetName($c.Pourquoi, "Pourquoi $($Element.Fiche.Nom) ne peut pas être coupé")
    [Windows.Controls.Grid]::SetColumn($c.Pourquoi, 3)
    [void]$grille.Children.Add($c.Pourquoi)
    $c.Lancer = New-Bouton 'Lancer' $Element.Cle { param($cle) Start-EntreeCoupee $cle }
    $c.Lancer.Margin = '0,0,16,0'
    [Windows.Automation.AutomationProperties]::SetName($c.Lancer, "Lancer $($Element.Fiche.Nom)")
    [Windows.Controls.Grid]::SetColumn($c.Lancer, 2)
    [void]$grille.Children.Add($c.Lancer)
    $c
}
function Update-RangeeDemarrage($Rangee, $Element) {
    $e = $Element.Entree; $f = $Element.Fiche
    $Rangee.Description.Text = "$($f.Texte)$(if ($f.Souci) { "`n$($f.Souci)" })"
    $Rangee.Description.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($f.Souci) { 'Alerte' } else { 'Discret' }))
    Set-Texte $Rangee.Etat $(if ($e.Verrou) { $e.Verrou } elseif ($e.Actif) { 'Se lance' } else { 'Coupé' })
    Set-Texte $Rangee.Conseil $(if ($e.Ouvert) { 'Ouvert en ce moment' } else { switch ($f.Avis) { 'Garder' { 'Conseillé : garder' } 'Inutile' { 'Conseillé : couper' } default { 'Selon ton usage' } } })
    $Rangee.Lancer.Visibility = if (-not $e.Ouvert -and (Test-Lancable $Element)) { 'Visible' } else { 'Collapsed' }
    Set-Bascule $Rangee.Bascule $e.Actif
    # Un interrupteur grisé ne dit pas pourquoi : à sa place, un bouton qui l'explique.
    $Rangee.Bascule.Visibility = if ($e.Verrou) { 'Collapsed' } else { 'Visible' }
    $Rangee.Pourquoi.Visibility = if ($e.Verrou) { 'Visible' } else { 'Collapsed' }
}

# Relit tout, puis montre. Seule la dernière lecture demandée compte.
function Update-Demarrage([scriptblock]$Ensuite) {
    if (-not $script:ElementsDemarrage) { $UI.TexteDemarrage.Text = 'Lecture de ce qui se lance avec Windows…' }
    $script:NumeroLecture++
    Start-LectureDemarrage {
        param($trouve, $suivi)
        foreach ($e in $trouve) { if ($e.Erreur) { Write-Erreur $e.Erreur } }
        if ($suivi.Numero -ne $script:NumeroLecture) { return }
        $script:ElementsDemarrage = @($trouve | Where-Object { $_.Cle })
        Show-ElementsDemarrage
        if ($suivi.Ensuite) { & $suivi.Ensuite }
    } @{ Numero = $script:NumeroLecture; Ensuite = $Ensuite }
}

function Show-ElementsDemarrage {
    $elements = $script:ElementsDemarrage
    $services = @($elements | Where-Object { $_.Entree.Actif -and $_.Entree.Source -eq 'Service' })
    $actifs = @($elements | Where-Object { $_.Entree.Actif -and $_.Entree.Source -ne 'Service' })
    $coupes = @($elements | Where-Object { -not $_.Entree.Actif })
    Sync-Lignes $UI.ListeDemarrage $LignesDemarrage $actifs ${function:New-RangeeDemarrage} ${function:Update-RangeeDemarrage}
    Sync-Lignes $UI.ListeServices $LignesServices $services ${function:New-RangeeDemarrage} ${function:Update-RangeeDemarrage}
    Sync-Lignes $UI.ListeCoupes $LignesCoupees $coupes ${function:New-RangeeDemarrage} ${function:Update-RangeeDemarrage}
    foreach ($nom in 'TitreCoupes', 'TexteCoupes') { $UI[$nom].Visibility = if ($coupes) { 'Visible' } else { 'Collapsed' } }
    foreach ($nom in 'TitreServices', 'TexteServices') { $UI[$nom].Visibility = if ($services) { 'Visible' } else { 'Collapsed' } }
    $UI.TitreServices.Text = "Services d'autres logiciels ($($services.Count))"
    $inutiles = @(@($actifs) + $services | Where-Object { $_.Fiche.Avis -eq 'Inutile' }).Count
    $n = $actifs.Count; $s = $services.Count
    $UI.TexteDemarrage.Text = "$(if ($n -and $s) { "$n programme$(if ($n -gt 1) { 's' }) et $s service$(if ($s -gt 1) { 's' }) se lancent" } elseif ($n -gt 1) { "$n programmes se lancent" } elseif ($n) { 'Un programme se lance' } else { 'Aucun programme ne se lance' }) avec Windows$(if ($inutiles -gt 1) { ", dont $inutiles à couper sans risque" } elseif ($inutiles) { ', dont un à couper sans risque' })."
}

# « Pourquoi ? » : ce service ne se change pas d'ici, même en administrateur. $Element : @{ Entree; Fiche }.
function Show-Protege($Element) {
    if (-not $Element -or $script:Occupe) { return }
    $e = $Element.Entree; $nom = $Element.Fiche.Nom
    $script:ServiceProtege = @{ Nom = $e.Nom; Affiche = $nom }
    if ($e.Verrou -eq 'Géré par une organisation') {
        return Show-Fiche @{ Titre = "$nom est géré par une organisation"; Texte = 'Un réglage d''entreprise ou d''école décide à la place de ce PC. Seule la personne qui s''en occupe peut le changer.' }
    }
    if ($e.Verrou -ne $ProtegeParWindows) {
        return Show-Fiche @{
            Titre  = "$nom se règle dans ton antivirus"
            Texte  = 'Un antivirus protège ses services : personne d''autre que lui ne peut les couper, pas même un administrateur. Sinon, le premier virus venu le ferait. Pour l''arrêter, passe par ses propres réglages.'
        }
    }
    $ouvert = Test-ServiceEnMarche $e.Nom
    Show-Fiche @{
        Titre  = "Pourquoi $nom ne se coupe pas ici"
        Texte  = "Ce service vient d'une appli du Microsoft Store. Windows garde ces services sous clé : même en administrateur, leur démarrage ne peut pas être changé, ni par Opti Monor, ni par le Gestionnaire des tâches. Pour ne plus l'avoir du tout, il faut désinstaller son appli."
        Lignes = @(@{ Nom = $nom; Detail = $Element.Fiche.Texte; Controle = New-Valeur $(if ($ouvert) { 'en marche' } else { 'arrêté' }) })
        Valider = if ($ouvert) { 'L''arrêter pour cette fois' }; Action = { Stop-ServiceProtege }
        Autre = 'Ouvrir les applis installées'; ActionAutre = { Open-Lancement 'ms-settings:appsfeatures' }
    }
}
# L'arrêter est permis à tout le monde. Il repartira avec Windows, ou quand son appli en aura besoin.
function Stop-ServiceProtege {
    $s = $script:ServiceProtege
    Read-Apart Stop-ServiceUnMoment { param($lecture)
        $s = $script:ServiceProtege
        Set-Statut $(if ($lecture.Erreur) { "$($s.Affiche) n'a pas pu être arrêté : $($lecture.Erreur.TrimEnd('.'))." } elseif ($lecture.Lu[0]) { "$($s.Affiche) est arrêté, jusqu'au prochain démarrage de Windows ou de son appli." } else { "$($s.Affiche) s'est relancé tout seul : son appli s'en sert en ce moment." })
        Switch-Vue
    } @($s.Nom)
}
function Invoke-Demarrage([string]$Cle, [bool]$Actif) {
    $element = $script:ElementsDemarrage | Where-Object { $_.Cle -eq $Cle } | Select-Object -First 1
    if (-not $element -or $script:Occupe) { return Show-ElementsDemarrage }
    $e = $element.Entree; $nom = $element.Fiche.Nom
    $script:FinDemarrage = @{ Cle = $Cle; Actif = $Actif; Nom = $nom; Logos = $e.Nom -eq "\$NomDemarrage" }
    if ($e.Nom -eq "\$NomDemarrage") { Set-DemarrageLogos $Actif; return Complete-Demarrage }   # nos logos : même choix que dans l'onglet Batteries
    if (-not $SourcesDemarrage[$e.Source].Admin) {
        try { Set-EntreeDemarrage $e.Source $e.Nom $Actif } catch { Write-Erreur $_ }
        return Complete-Demarrage
    }
    if ($e.Source -eq 'Service' -and -not $Actif) { Save-ServiceCoupe $e.Nom }   # avant : sans ce nom, il ne serait plus dans aucune liste
    $etat = if ($Actif) { 'Actif' } else { 'Coupe' }
    $lance = Start-Tache -Admin "$nom : changement en cours..." "-File `"$(Join-Path $PSScriptRoot 'Demarrage.ps1')`" -EntreeSource $($e.Source) -EntreeNom `"$($e.Nom)`" -EntreeEtat $etat" { param($p) Complete-Demarrage }
    Show-ElementsDemarrage   # la ligne montre toujours l'état réel, même en attendant l'autorisation ou après un refus
    if (-not $lance) { Set-Statut "Autorisation refusée : rien n'a changé pour $nom." }
}
function Complete-Demarrage {
    Update-Demarrage {
        $f = $script:FinDemarrage
        $element = $script:ElementsDemarrage | Where-Object { $_.Cle -eq $f.Cle } | Select-Object -First 1
        $e = $element.Entree
        $barre = if ($f.Logos) { Read-Barre }
        $besoins = @(if ($barre.Jeux) { 'le profil qui change tout seul' }; if ($barre.Icones) { 'les icônes toujours visibles' }; if ($barre.Raccourcis) { 'l''icône d''Opti Monor' }) -join ', '
        Set-Statut $(if ($f.Logos -and -not $f.Actif -and -not $e) { 'Les logos ne s''afficheront plus au démarrage. Pour les remettre : onglet Batteries.' }
            elseif ($f.Logos -and -not $f.Actif -and $e.Actif -and $besoins) { "Les logos ne s'afficheront plus au démarrage. Leur programme se lance encore, pour $besoins." }
            elseif (-not $e -or $e.Actif -ne $f.Actif) { "$($f.Nom) : le changement n'a pas été pris en compte." }
            elseif ($f.Actif) { "$($f.Nom) se lancera avec Windows." }
            else { "$($f.Nom) ne se lancera plus avec Windows$(if ($e.Source -eq 'Service') { ', à partir du prochain redémarrage' }). $(if (Test-Lancable $element) { 'Pour l''ouvrir quand tu en as besoin : « Lancer », dans « Coupés ».' } else { 'Tu peux le remettre ici quand tu veux.' })" })
    }
}

# --- Le seul point de contact avec Windows pour lancer : les tests le remplacent ---
function Open-Lancement([string]$Programme, [string]$Arguments) {
    $options = @{ FilePath = $Programme }
    if ($Arguments) { $options.ArgumentList = $Arguments }
    $dossier = Split-Path $Programme -ErrorAction SilentlyContinue
    if ($dossier -and (Test-Path -LiteralPath $dossier)) { $options.WorkingDirectory = [WildcardPattern]::Escape($dossier) }
    Start-Process @options
}
# L'identifiant d'une appli du Store dans le menu Démarrer : long à trouver, donc à part.
function Start-LectureStore([string]$Famille, [scriptblock]$Ensuite) { Start-Lecture { param($famille) (Get-StartApps | Where-Object { $_.AppID -like "$famille!*" } | Select-Object -First 1).AppID } $Famille $Ensuite }

# « Lancer » : ouvre maintenant ce qui ne part plus avec Windows. Son démarrage reste coupé.
function Start-EntreeCoupee([string]$Cle) {
    $element = $script:ElementsDemarrage | Where-Object { $_.Cle -eq $Cle } | Select-Object -First 1
    if (-not $element -or $script:Occupe) { return }
    $e = $element.Entree; $nom = $element.Fiche.Nom
    $script:FinLancement = @{ Cle = $Cle; Nom = $nom; Suite = $element.Fiche.Suite }
    if ($e.Source -eq 'Service') {
        $lance = Start-Tache -Admin "$nom s'ouvre..." "-File `"$(Join-Path $PSScriptRoot 'Demarrage.ps1')`" -EntreeSource Service -EntreeNom `"$($e.Nom)`" -EntreeEtat Lancer" { param($p) Complete-Lancement }
        if (-not $lance) { Set-Statut "Autorisation refusée : $nom n'est pas lancé." }
        return
    }
    $l = Get-Lancement $e
    if ($l.Famille) {
        Set-Statut "$nom s'ouvre..."
        return Start-LectureStore $l.Famille {
            param($trouve)
            if (@($trouve)[0]) { Invoke-Lancement @{ Programme = "shell:AppsFolder\$(@($trouve)[0])" } } else { Set-Statut "$($script:FinLancement.Nom) ne peut pas s'ouvrir d'ici : passe par le menu Démarrer." }
        }
    }
    Invoke-Lancement $l
}
function Invoke-Lancement($Lancement) {
    try { Open-Lancement $Lancement.Programme $Lancement.Arguments }
    catch { return Set-Statut "$($script:FinLancement.Nom) ne s'est pas ouvert : $($_.Exception.GetBaseException().Message.TrimEnd('.'))." }
    Set-Statut "$($script:FinLancement.Nom) s'ouvre..."
    # Le temps qu'il apparaisse, puis on regarde s'il tourne vraiment.
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds($AttenteLancement) }
    $minuteur.Add_Tick({ param($source) $source.Stop(); Complete-Lancement })
    $minuteur.Start()
}
function Complete-Lancement {
    Update-Demarrage {
        $f = $script:FinLancement
        $e = ($script:ElementsDemarrage | Where-Object { $_.Cle -eq $f.Cle } | Select-Object -First 1).Entree
        Set-Statut $(if ($e.Ouvert) { "$($f.Nom) est ouvert, pour cette fois : il ne part toujours pas avec Windows. $($f.Suite)".Trim() }
            elseif ($e.Source -eq 'Service') { "$($f.Nom) n'a pas voulu s'ouvrir. $($f.Suite)".Trim() }
            else { "$($f.Nom) a été lancé. $($f.Suite)".Trim() })
    }
}
$AttenteLancement = 2   # secondes
