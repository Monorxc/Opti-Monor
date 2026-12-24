# Vérifie « Spotify personnalisé » : SpicetifyAuto.ps1 sur un faux Spotify, puis ses lignes dans les onglets Outils et Mises à jour.
# Tout se passe dans un dossier de test : le vrai Spotify n'est ni lu, ni fermé, ni modifié, et rien n'est téléchargé.
#   powershell -STA -File Tests-Spotify.ps1
#   powershell -STA -File Tests-Spotify.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorSpotify-$PID"
$CleTest = "HKCU:\Software\OptiMonorTestSpotify-$PID"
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
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre -Secondes 0.05 }
function Invoke-Interrupteur($Bouton) { $Bouton.IsChecked = -not $Bouton.IsChecked; Invoke-Clic $Bouton }   # un vrai clic bascule d'abord le bouton
function Save-Image([string]$Nom, [string]$Page) {
    if (-not $Captures) { return }
    foreach ($bas in $false, $true) {
        if ($Page) { if ($bas) { $UI[$Page].ScrollToBottom() } else { $UI[$Page].ScrollToTop() } } elseif ($bas) { return }
        Wait-Fenetre -Secondes 0.4
        $racine = $Fenetre.Content
        $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
        $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
        $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
        $image.Render($fond); $image.Render($racine)
        $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
        $flux = [IO.File]::Create((Join-Path $Captures "$Nom$(if ($bas) { '-bas' }).png")); $png.Save($flux); $flux.Close()
    }
}
# Les boutons d'une ligne : « Site, Installer ».
function Get-Boutons($Ligne) { @($Ligne.Droite.Children | ForEach-Object { "$($_.Content -replace [char]0xE72C, '(o)' -replace [char]0xED1A, '(x)')$(if (-not $_.IsEnabled) { ' (gris)' })" }) -join ', ' }
function Get-Bouton($Ligne, [string]$Texte) { $Ligne.Droite.Children | Where-Object { $_.Content -eq $Texte } | Select-Object -First 1 }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils', 'Outils') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    $script:Maj = $null; $script:OutilsPresents = $null
    # Rien de ce qui est réel ne doit bouger ni s'ouvrir.
    foreach ($f in 'Set-Alimentation', 'Start-Sommeil', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Open-Outil', 'Show-Dossier', 'Checkpoint-Computer', 'Enable-ComputerRestore') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    $script:Demandes = @()
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) { $script:Demandes += "$(if ($Admin) { 'admin ' })$($Arguments -replace '-File "[^"]*\\', '-File "')"; $script:Suite = $Ensuite; $script:Accepte }
    $script:Accepte = $true
    $script:Fonds = @()
    function Start-Fond([string]$Script, [string]$Arguments, [scriptblock]$Ensuite, [int]$Secondes) { $script:Fonds += "$Script $Arguments"; $script:SuiteFond = $Ensuite; 'en cours' }
    function Read-Souris { }
    function Read-Batteries { }
    $script:PagesOuvertes = @()
    function Open-Page([string]$Adresse) { $script:PagesOuvertes += $Adresse }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()

    # -------------------------------------------------- SpicetifyAuto.ps1 ------
    # Dans un bloc à part : ses fonctions et ses variables ne se mélangent pas à celles de l'application.
    Write-Host 'Le script, sur un faux Spotify'
    $gardeEnv = $env:APPDATA, $env:LOCALAPPDATA, $env:SPICETIFY_CONFIG, $env:Path
    & {
        $env:APPDATA = "$Temp\Roaming"; $env:LOCALAPPDATA = "$Temp\Local"; $env:SPICETIFY_CONFIG = ''; $env:Path = "$env:SystemRoot\System32"
        $suivi = "$Temp\suivi.json"
        . (Join-Path $PSScriptRoot 'SpicetifyAuto.ps1') -StatusFile $suivi -LogPath "$Temp\journal.log"
        $ErrorActionPreference = 'Stop'
        function Write-Host { }
        $dire = { param($nom, $obtenu, $attendu) Microsoft.PowerShell.Utility\Write-Host ('  [' + $(if ("$obtenu" -ceq "$attendu") { 'OK' } else { $script:Echecs++; 'KO' }) + "] $nom$(if ("$obtenu" -cne "$attendu") { " : obtenu '$obtenu', attendu '$attendu'" })") }
        # Rien de vrai : ni programme ouvert ou fermé, ni téléchargement, ni installation.
        $script:actes = @()
        function Start-Process([string]$FilePath) { $script:actes += "ouvrir $([IO.Path]::GetFileName($FilePath))" }
        function Test-SpotifyRunning { $script:ouvert }
        function Stop-Spotify { if ($script:ouvert) { $script:actes += 'fermer'; $script:ouvert = $false } }
        function Install-Spotify { $script:actes += 'installer Spotify'; New-Faux }
        function Get-AppxPackage { if ($script:store) { 'oui' } }
        # GitHub saturé : la version vient de la page « latest », et le fichier garde sa vraie adresse.
        $vraiRelease = ${function:Get-LatestRelease}
        function Invoke-RestMethod { throw '403' }; function Get-LatestReleaseFromPage([string]$Repo) { [pscustomobject]@{ Version = [version]'2.47.0'; Assets = @(); Files = "https://github.com/$Repo/releases/download/v2.47.0" } }
        function Invoke-WebRequest([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing, [int]$TimeoutSec) { $script:pris = $Uri; [IO.File]::WriteAllText($OutFile, 'x') }
        $f = Save-ReleaseAsset (& $vraiRelease 'spicetify/cli') 'spicetify-2.47.0-windows-x64.zip' $Temp
        & $dire 'GitHub saturé : téléchargé quand même' "$($script:pris) $([IO.File]::Exists($f))" 'https://github.com/spicetify/cli/releases/download/v2.47.0/spicetify-2.47.0-windows-x64.zip True'
        & $dire 'un fichier absent de la version est refusé' $(try { Save-ReleaseAsset ([pscustomobject]@{ Assets = @([pscustomobject]@{ name = 'autre.zip' }) }) 'marketplace.zip' $Temp } catch { $_.Exception.Message }) 'Fichier marketplace.zip introuvable sur GitHub.'
        function Invoke-WebRequest { throw 'interdit' }
        # Une vieille copie rangée ailleurs : mise à jour là où elle est, sinon c'est toujours elle qui sert.
        $script:essais = $Temp   # Install-CliFromGitHub a sa propre variable $temp
        [void](New-Item -ItemType Directory -Force "$Temp\neuf", "$Temp\spicetify-cli"); '2.47.0' | Set-Content "$Temp\neuf\spicetify.exe"; '2.40.0' | Set-Content "$Temp\spicetify-cli\spicetify.exe"
        function Save-ReleaseAsset($Release, [string]$Name, [string]$Folder) { Compress-Archive "$script:essais\neuf\*" "$Folder\$Name"; "$Folder\$Name" }
        function Find-Spicetify { "$script:essais\spicetify-cli\spicetify.exe" }; function Get-CliVersion([string]$Exe) { [version](Get-Content $Exe) }; function Add-UserPath([string]$Folder) { $script:chemin = $Folder }
        $script:Kept = @(); $c = Update-Cli ([pscustomobject]@{ Version = [version]'2.47.0' })
        & $dire 'vieille copie rangée ailleurs : mise à jour sur place' "$($c.Version) $($script:chemin -eq "$Temp\spicetify-cli") $(Test-Path "$env:LOCALAPPDATA\spicetify") $($script:Kept.Count)" '2.47.0 True False 0'
        function Get-LatestRelease([string]$Repo) { if (-not $script:coupe) { [pscustomobject]@{ Version = [version]$(if ($Repo -like '*cli') { '2.47.0' } else { '1.0.13' }); Assets = @() } } }
        function Find-Spicetify { $script:cli }
        function Get-CliVersion { [version]$script:versionCli }
        function Get-CliManager { 'GitHub' }
        function Install-CliFromGitHub($Release) { $script:actes += "Spicetify $($Release.Version)"; $script:versionCli = "$($Release.Version)"; $script:cli = 'spicetify.exe'; 'spicetify.exe' }
        function Install-Marketplace($Release) { $script:actes += "Marketplace $($Release.Version)"; $d = "$env:APPDATA\spicetify\CustomApps\marketplace"; [void](New-Item -ItemType Directory -Force $d); [IO.File]::WriteAllText("$d\extension.js", "window.Marketplace={a:1,version:`"$($Release.Version)`"}") }
        function Enable-Marketplace { $false }
        # Ce que Spicetify fait aux fichiers : des .spa deviennent des dossiers, et l'inverse.
        function Invoke-Tool([string]$Exe, [string[]]$Arguments) {
            $script:actes += "$($Arguments -join ' ')"
            $apps = "$env:APPDATA\Spotify\Apps"; Remove-Item "$apps\*" -Recurse -Force
            if ($script:refus) { [void](New-Item -ItemType File "$apps\xpui.spa"); return [pscustomobject]@{ Code = 1; Lines = @('fatal  Spotify inconnu') } }
            if ($Arguments[-1] -eq 'apply') { [void](New-Item -ItemType Directory "$apps\xpui"); Set-Sauvegarde (Get-SpotifyVersion) $script:versionCli } else { [void](New-Item -ItemType File "$apps\xpui.spa") }
            [pscustomobject]@{ Code = 0; Lines = @() }
        }
        function Set-Sauvegarde($Version, $Avec) { [void](New-Item -ItemType Directory -Force "$env:APPDATA\spicetify"); "[Backup]`r`nversion = $Version`r`nwith    = $Avec" | Set-Content "$env:APPDATA\spicetify\config-xpui.ini" -Encoding UTF8 }
        function Set-VersionFausse($Version) { "app.last-launched-version=`"$Version`"" | Set-Content "$env:APPDATA\Spotify\prefs" -Encoding UTF8 }
        function New-Faux { [void](New-Item -ItemType Directory -Force "$env:APPDATA\Spotify\Apps"); [void](New-Item -ItemType File -Force "$env:APPDATA\Spotify\Spotify.exe", "$env:APPDATA\Spotify\Apps\xpui.spa") }
        $lancer = { param([switch]$Retour, [switch]$SansOuvrir) $Restore = $Retour; $NoLaunch = $SansOuvrir; $script:actes = @(); Invoke-SpicetifyAuto; $fin = [IO.File]::ReadAllText($suivi) | ConvertFrom-Json; "$ExitCode $($fin.State) [$($script:actes -join ', ')]$(if ($fin.State -in 'error', 'kept') { " $($fin.Text)" })" }
        $lire = { $s = Get-SpicetifyState; "$($s.Spotify)|$([bool]$s.Exe)|$($s.Store)|$($s.Cli)|$($s.Marketplace)|$($s.Apps)|$($s.BackupVersion)|$($s.BackupWith)" }
        $script:cli = ''; $script:versionCli = '2.46.0'

        & $dire 'PC vide' (& $lire) '|False|False|||||'
        $script:store = $true
        & $dire 'Spotify du Microsoft Store : refusé, et dit' "$(& $lire) / $(& $lancer)" '|False|True||||| / 1 error [] Spotify vient du Microsoft Store, une version que Spicetify gère mal. Désinstalle-la puis relance : la version classique sera installée.'
        $script:store = $false
        & $dire 'Spotify absent : installé, puis ouvert pour s''y connecter' (& $lancer) '2 login [installer Spotify, ouvrir Spotify.exe]'
        Set-VersionFausse '1.3.14.3042.gabc'; $script:ouvert = $true
        & $dire 'la suite : tout est ajouté' (& $lancer) '0 done [Spicetify 2.47.0, Marketplace 1.0.13, fermer, -n backup apply, ouvrir Spotify.exe]'
        & $dire 'le suivi dit quel PowerShell travaille' (([IO.File]::ReadAllText($suivi) | ConvertFrom-Json).Pid -eq $PID) 'True'
        & $dire 'ce qui est sur le PC' (& $lire) '1.3.14.3042.gabc|True|False|2.47.0|1.0.13|Modifie|1.3.14.3042.gabc|2.47.0'
        & $dire 'tout est à jour : rien ne bouge' (& $lancer -SansOuvrir) '0 done []'
        $script:versionCli = '2.46.0'; Set-Sauvegarde '1.3.14.3042.gabc' '2.46.0'
        & $dire 'Spicetify ancien : mis à jour et réappliqué' (& $lancer -SansOuvrir) '0 done [Spicetify 2.47.0, -n restore backup apply]'
        Remove-Item "$env:APPDATA\Spotify\Apps\*" -Recurse; New-Faux; Set-VersionFausse '1.3.15.1.gdef'
        & $dire 'Spotify s''est mis à jour : remis' (& $lancer -SansOuvrir) '0 done [-n backup apply]'
        $script:ouvert = $true
        & $dire 'retour au Spotify normal' "$(& $lancer -Retour) / $(& $lire)" '0 done [fermer, -n restore, ouvrir Spotify.exe] / 1.3.15.1.gdef|True|False|2.47.0|1.0.13|Origine|1.3.15.1.gdef|2.47.0'
        $script:ouvert = $false
        & $dire 'déjà normal : rien à faire' (& $lancer -Retour) '0 done []'
        & $dire 'fermé avant : pas rouvert' "$(& $lancer -SansOuvrir) / $(& $lancer -Retour)" '0 done [-n backup apply] / 0 done [-n restore]'
        [void](& $lancer -SansOuvrir); Set-VersionFausse '1.3.16.1.gfff'
        & $dire 'sauvegarde d''une autre version : pas touché' (& $lancer -Retour) '1 error [] La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify : il redeviendra normal.'
        Remove-Item "$env:APPDATA\Spotify\Apps\*" -Recurse; New-Faux; $script:refus = $true
        & $dire 'Spicetify n''y arrive pas : c''est dit' (& $lancer -SansOuvrir) '1 error [-n backup apply] Spicetify n''a pas pu modifier Spotify. fatal  Spotify inconnu'
        $script:refus = $false; $script:coupe = $true
        & $dire 'sans Internet : ce qui est là suffit' (& $lancer -SansOuvrir) '0 done [-n backup apply]'
        & $dire 'sans Internet, et rien à remettre : c''est dit' (& $lancer -SansOuvrir) '0 kept [] GitHub est injoignable, rien n''a changé. Vérifie ta connexion Internet'
        # L'outil qui a installé Spicetify n'a pas encore la nouvelle version : l'ancienne reste, et c'est dit.
        $script:coupe = $false; $script:versionCli = '2.46.0'; Set-Sauvegarde (Get-SpotifyVersion) '2.46.0'
        function Get-CliManager { $script:gerant }; $vraiOutil = ${function:Invoke-Tool}
        function Invoke-Tool([string]$Exe, [string[]]$Arguments) { $script:actes += "$([IO.Path]::GetFileName($Exe)) $($Arguments[0])"; [pscustomobject]@{ Code = 0; Lines = @('spicetify-cli|2.46.0') } }
        $tard = @(foreach ($g in 'Chocolatey', 'WinGet', 'Scoop') { $script:gerant = $g; $script:cli = 'C:\x\spicetify.exe'; & $lancer -SansOuvrir })
        & $dire 'Chocolatey en retard' $tard[0] '0 kept [choco.exe search] Spicetify 2.47.0 n''est pas installé : Chocolatey, qui a installé le tien, ne l''a pas encore. Réessaie dans quelques jours'
        & $dire 'winget et Scoop aussi' ($tard[1, 2] -join ' / ') '0 kept [winget.exe upgrade] Spicetify 2.47.0 n''est pas installé : WinGet, qui a installé le tien, ne l''a pas encore ou n''a pas pu l''installer. Réessaie dans quelques jours / 0 kept [scoop.cmd update, scoop.cmd update] Spicetify 2.47.0 n''est pas installé : Scoop, qui a installé le tien, ne l''a pas encore ou n''a pas pu l''installer. Réessaie dans quelques jours'
        $script:gerant = 'Chocolatey'
        function Invoke-Tool { [pscustomobject]@{ Code = 0; Lines = @('spicetify-cli|2.47.0') } }; function Start-Process { throw 'refusé' }
        & $dire 'autorisation refusée' (& $lancer -SansOuvrir) '0 kept [] Spicetify 2.47.0 n''est pas installé : l''autorisation de Windows a été refusée'
        Set-Item function:Invoke-Tool $vraiOutil; $script:gerant = 'GitHub'
        function Install-Marketplace { throw 'coupé' }; $script:versionCli = '2.47.0'; Set-Sauvegarde (Get-SpotifyVersion) '2.47.0'; [IO.File]::WriteAllText("$env:APPDATA\spicetify\CustomApps\marketplace\extension.js", 'window.Marketplace={a:1,version:"1.0.12"}')
        & $dire 'boutique pas mise à jour' (& $lancer -SansOuvrir) '0 kept [] Marketplace 1.0.13 n''a pas pu être installé, l''ancienne version est gardée. Réessaie plus tard'
        $script:coupe = $true
        Rename-Item "$env:APPDATA\spicetify\CustomApps\marketplace" 'ailleurs'
        & $dire 'sans la boutique : pas annoncé comme prêt' (& $lancer -SansOuvrir) '0 error [] Spicetify est en place, mais sa boutique Marketplace n''a pas pu être téléchargée. Réessaie plus tard'
        $script:cli = ''
        & $dire 'sans Internet et sans Spicetify : c''est dit' (& $lancer -SansOuvrir) '1 error [] Spicetify n''est pas installé et GitHub est injoignable. Vérifie ta connexion Internet.'
        & $dire 'le journal est à l''endroit demandé' "$(Test-Path "$Temp\journal.log") $(Test-Path (Join-Path $PSScriptRoot 'SPICETIFY AUTO.log'))" 'True False'
    }
    $env:APPDATA, $env:LOCALAPPDATA, $env:SPICETIFY_CONFIG, $env:Path = $gardeEnv

    # -------------------------------------------------------- Onglet Outils ------
    Write-Host "`nDans l'onglet Outils"
    $script:Carte = [pscustomobject]@{ Marque = 'AMD'; Nom = 'RX'; Version = '1' }
    $FichierSpotify = Join-Path $Temp 'spotify.json'
    function Test-Winget { $true }; function Test-LogosActifs { $false }; function Get-ExeRevo { }; function Get-VersionExe { }
    function Test-SpotifyOuvert { [bool]$script:SpotifyLance }; function Test-Admin { [bool]$script:Eleve }
    function Get-Process { throw 'interdit pendant les tests' }
    $dernier = '{"Date":"2026-12-24T10:00:00","Spicetify":{"Version":"2.46.7","Marketplace":"1.0.12"},"Winget":{"Liste":[{"Id":"Spicetify.Spicetify","Nom":"Spicetify","Version":"2.45.1","Derniere":"2.46.7"}]}}'
    $dernier | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; Read-Maj
    $pret = @{ Spotify = '1.3.14.3042.gfdd7'; Exe = 'C:\x\Spotify.exe'; Store = $false; Cli = '2.46.7'; Marketplace = '1.0.12'; Apps = 'Modifie'; BackupVersion = '1.3.14.3042.gfdd7'; BackupWith = '2.46.7' }
    $script:Eleve = $false; $script:SpotifyLance = $false
    function Set-Etat($Change = @{}, [switch]$Rien) { $s = $pret.Clone(); foreach ($k in $Change.Keys) { $s[$k] = $Change[$k] }; $script:Inventaire = $null; $script:OutilsPresents = [pscustomobject]$(if ($Rien) { @{} } else { @{ Spicetify = [pscustomobject]$s } }); Update-Recherche; Wait-Fenetre -Secondes 0.05 }
    $UI.OngletOutils.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    $ligne = $LignesOutils.Spicetify
    $dit = { "$($ligne.Etat.Text) [$(Get-Boutons $ligne)]" }
    Test-Egal 'PC en train d''être lu : rien d''affirmé' "$(& $dit)" ' []'
    $absent = @{ Spotify = ''; Exe = ''; Cli = ''; Marketplace = ''; Apps = ''; BackupVersion = ''; BackupWith = '' }
    Set-Etat $absent
    Test-Egal 'rien sur le PC' (& $dit) ' [Site, Installer]'
    Save-Image '1-absent' 'PageOutils'
    Set-Etat -Rien
    Test-Egal 'lecture d''une ancienne version de l''application : proposé aussi' (& $dit) ' [Site, Installer]'
    Set-Etat @{ Cli = ''; Marketplace = ''; Apps = 'Origine'; BackupVersion = '' }
    Test-Egal 'Spotify seul' (& $dit) 'Spotify 1.3.14.3042 est là, sans personnalisation. [Site, Installer, Ouvrir]'
    Set-Etat (@{ Store = $true } + $absent)
    Test-Egal 'Spotify du Microsoft Store' ((& $dit) -like 'Tu as le Spotify du Microsoft Store*?Désinstaller des applis?') 'True'
    Set-Etat
    Test-Egal 'tout est là' (& $dit) 'Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. [Revenir au Spotify normal, Ouvrir]'
    Test-Egal 'rangé avec ce qui est sur le PC' ("$($UI.ListeOutils.Children[0].Text)") 'Sur ton PC (1)'
    Save-Image '2-pret' 'PageOutils'
    Set-Etat @{ Cli = '2.45.0'; Marketplace = '1.0.11' }
    Test-Egal 'versions plus récentes' (& $dit) 'Spotify 1.3.14.3042, Spicetify 2.45.0, Marketplace 1.0.11. Spicetify 2.46.7 et Marketplace 1.0.12 disponibles. [Revenir au Spotify normal, Mettre à jour, Ouvrir]'
    Set-Etat @{ Apps = 'Origine' }
    Test-Egal 'enlevé exprès' (& $dit) 'Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. Spotify est dans sa version normale, tes thèmes et extensions sont gardés. [Remettre, Ouvrir]'
    Set-Etat @{ Apps = 'Origine'; Spotify = '1.3.15.9.ga1' }
    Test-Egal 'Spotify s''est mis à jour' (& $dit) 'Spotify s''est mis à jour en 1.3.15.9 et a perdu sa personnalisation. Tes thèmes et extensions sont gardés. [Remettre, Ouvrir]'
    Set-Etat @{ Marketplace = '' }
    Test-Egal 'sans la boutique' (& $dit) 'Spotify 1.3.14.3042, Spicetify 2.46.7. L''installation n''est pas finie. [Revenir au Spotify normal, Finir l''installation, Ouvrir]'

    Write-Host "`nInstaller"
    $script:Fonds = @(); Set-Etat $absent
    $lignes = { ($UI.LignesFiche.Children | ForEach-Object { "$($_.FindName('Nom').Text) : $(@($_.FindName('Detail').Text, $_.FindName('Avant').Text, $_.FindName('Apres').Text | Where-Object { $_ }) -join ' > ')" }) -join ' | ' }
    Invoke-Clic (Get-Bouton $ligne 'Installer')
    Test-Egal 'd''abord ce qui sera installé, et rien ne part' "$($UI.TitreFiche.Text) $(& $lignes) / $($UI.TexteFiche.Text -like 'Spicetify ajoute*pas fait par Spotify*') $($UI.TexteFiche.Text -like '*se fermer*') / $($script:Fonds.Count)" 'Installer Spotify personnalisé ? Spotify : Pas sur ce PC : la version officielle sera installée, puis tu t''y connecteras. | Spicetify : Pris sur sa page GitHub officielle. | Marketplace : Pris sur sa page GitHub officielle. / True False / 0'
    Save-Image '3-installer'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler : rien' $script:Fonds.Count '0'
    Invoke-Clic (Get-Bouton $ligne 'Installer'); Invoke-Clic $UI.ValiderFiche
    Test-Egal 'lancé à part' "$($script:Fonds.Count) $($script:Fonds[0] -like 'SpicetifyAuto.ps1 -StatusFile "*spotify.json" -LogPath "*spotify.log"') / $($UI.Statut.Text) / $(& $dit)" '1 True / Spotify personnalisé : c''est parti. Tu peux continuer à te servir d''Opti Monor. / Je regarde ce qu''il y a à faire... [Site, Installer (gris)]'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"work","Text":"Application dans Spotify (spicetify backup apply)"}'); Update-SuiviSpotify
    Test-Egal 'sans la commande' $ligne.Etat.Text 'Application dans Spotify...'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"work","Text":"Modification des fichiers de Spotify : 42 %"}'); Set-Statut 'autre chose'
    Wait-Fenetre { $ligne.Etat.Text -like '*42*' } 3
    Test-Egal 'où il en est, sans effacer un autre message' "$($ligne.Etat.Text) / $($UI.Statut.Text)" 'Modification des fichiers de Spotify : 42 %... / autre chose'
    Start-Spotify
    Test-Egal 'un seul à la fois' $script:Fonds.Count '1'
    function Invoke-Winget { throw 'interdit pendant les tests' }
    Start-Winget @{ Id = 'x.y'; Nom = 'Autre' }; $refus = $UI.Statut.Text; $UI.NettoyerTemp.IsChecked = $true; Start-Nettoyage
    Test-Egal 'ni winget ni nettoyage en même temps' "$refus / $($UI.Statut.Text)" 'Spotify personnalisé d''abord : une installation à la fois. / Une installation est en cours : attends sa fin, elle se sert du dossier temporaire.'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"login","Text":"x"}'); & $script:SuiteFond $false
    Test-Egal 'première connexion' "$($UI.Statut.Text) / $($script:Fonds[-1] -like 'Outils.ps1 -Chercher*') $($MinuteurSpotify.IsEnabled) $([bool]$script:SpotifyEnCours)" 'Spotify personnalisé : Spotify est ouvert. Connecte-toi, attends une minute, puis clique encore sur « Installer » : il restera à ajouter la boutique. / True False False'
    foreach ($cas in @('{"State":"done"}', 'c''est prêt. La boutique Marketplace est dans le menu de Spotify.'), @('{"State":"error","Text":"Spotify n''a pas pu être installé."}', 'Spotify n''a pas pu être installé.'), @('{"State":"kept","Text":"Spicetify 2 n''est pas installé"}', 'Spicetify 2 n''est pas installé.'), @('{"State":"work","Text":"y"}', 'le travail s''est arrêté avant la fin. Réessaie.')) {
        Set-Etat; Start-Spotify; [IO.File]::WriteAllText($FichierSpotify, $cas[0]); & $script:SuiteFond $true
        Test-Egal 'à la fin' $UI.Statut.Text "Spotify personnalisé : $($cas[1])"
    }
    # Opti Monor fermé puis rouvert pendant le travail.
    function Test-ProcessusOuvert([int]$Numero) { $Numero -eq 4242 -and $script:Vivant }
    $script:Vivant = $false; [IO.File]::WriteAllText($FichierSpotify, '{"State":"work","Text":"z","Pid":4242}'); Resume-Spotify
    Test-Egal 'travail coupé : rien à suivre' "$([bool]$script:SpotifyEnCours) $([bool]$script:Installation)" 'False False'
    $script:Vivant = $true; Resume-Spotify
    Test-Egal 'travail encore en cours : retrouvé' "$($ligne.Etat.Text) $(@($ligne.Droite.Children | Where-Object { $_.IsEnabled }).Count) $($script:Installation.Nom)" 'z... 0 Spotify personnalisé'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"done","Pid":4242}'); $script:Vivant = $false; Wait-Fenetre { -not $script:SpotifyEnCours } 3
    Test-Egal '... et sa fin aussi' "$($UI.Statut.Text) $([bool]$script:Installation) $($MinuteurSpotify.IsEnabled)" 'Spotify personnalisé : c''est prêt. La boutique Marketplace est dans le menu de Spotify. False False'
    Resume-Spotify; Test-Egal 'déjà fini : rien' ([bool]$script:SpotifyEnCours) 'False'
    $script:Fonds = @(); $script:Eleve = $true; Start-Spotify; $script:Eleve = $false
    Test-Egal 'ouvert en administrateur : refusé, et dit' "$($script:Fonds.Count) $($UI.Statut.Text)" '0 Opti Monor est ouvert en administrateur, et Spotify ne le supporte pas. Ferme-le, rouvre-le normalement, puis réessaie.'

    Write-Host "`nRevenir en arrière"
    Set-Etat; $script:SpotifyLance = $true
    Invoke-Clic (Get-Bouton $ligne 'Revenir au Spotify normal')
    Test-Egal 'demandé d''abord' "$($UI.TitreFiche.Text) $($UI.TexteFiche.Text) $(& $lignes) $($script:Fonds.Count)" 'Revenir au Spotify normal ? Spotify va se fermer, puis se rouvrir. Tes thèmes et extensions restent rangés : « Remettre » les ramènera. Spotify : personnalisé > version normale 0'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'Spotify ouvert : il sera rouvert' ($script:Fonds[0] -like 'SpicetifyAuto.ps1 -Restore -StatusFile*') 'True'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"done"}'); & $script:SuiteFond $true
    Test-Egal 'c''est dit' $UI.Statut.Text 'Spotify personnalisé : il est revenu à sa version normale.'
    $script:SpotifyLance = $false; $script:Fonds = @(); Set-Etat @{ Apps = 'Origine' }
    Invoke-Clic (Get-Bouton $ligne 'Remettre'); $titre = "$($UI.TitreFiche.Text) $(& $lignes)"; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'remettre, Spotify fermé : pas ouvert pour rien' "$titre / $($script:Fonds[0] -like 'SpicetifyAuto.ps1 -NoLaunch -StatusFile*')" 'Remettre la personnalisation ? Spotify : version normale > personnalisé / True'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"done"}'); & $script:SuiteFond $true

    # ------------------------------------------------- Onglet Mises à jour ------
    Write-Host "`nDans l'onglet Mises à jour"
    Set-Etat; $UI.OngletMaj.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    $m = $LignesMaj; $fleche = [string][char]0xE72C
    $ditMaj = { "$($UI.OngletMaj.Content) / $($m.Spicetify.Detail.Text) [$(Get-Boutons $m.Spicetify)]" }
    Test-Egal 'à jour, et la copie de winget n''est pas montrée en double' "$(& $ditMaj) $([bool]$m.'winget:Spicetify.Spicetify')" 'Mises à jour / Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12, à jour. [(o)] False'
    Set-Etat @{ Cli = '2.45.0' }
    Test-Egal 'nouvelle version' (& $ditMaj) 'Mises à jour (1) / Spotify 1.3.14.3042, Spicetify 2.45.0, Marketplace 1.0.12. Spicetify 2.46.7 disponible. [(x), (o), Mettre à jour]'
    Test-Egal 'dans « Tout mettre à jour »' ((Get-ChoixMaj | ForEach-Object { "$($_.Nom) $($_.Avant) > $($_.Apres) $($_.Coche)" }) -join ', ') 'Spotify personnalisé 2.45.0 > 2.46.7 True'
    Save-Image '4-maj' 'PageMaj'
    $script:Fonds = @(); Invoke-ToutMaj; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'il part comme les autres' "$($script:Fonds.Count) $($script:Fonds[0] -like 'SpicetifyAuto.ps1*') $($UI.BoutonToutMaj.Content)" '1 True Arrêter (1 sur 1)'
    [IO.File]::WriteAllText($FichierSpotify, '{"State":"done"}'); & $script:SuiteFond $true
    Test-Egal 'et le compte rendu le dit' "$($UI.TitreFiche.Text) $(& $lignes) $($UI.TexteFiche.Text)" 'Mises à jour Spotify personnalisé : 2.45.0 > 2.46.7 Tout est fait.'
    Close-Fiche
    Set-Etat @{ Apps = 'Origine'; Spotify = '1.3.15.9.ga1' }
    Test-Egal 'Spotify s''est mis à jour : compté' "$(& $ditMaj) $((Get-ChoixMaj | ForEach-Object { "$($_.Avant) > $($_.Apres)" }))" 'Mises à jour (1) / Spotify s''est mis à jour en 1.3.15.9 et a perdu sa personnalisation. Tes thèmes et extensions sont gardés. [(x), (o), Remettre] normal > personnalisé'
    Set-Etat @{ Apps = 'Origine' }
    Test-Egal 'enlevé exprès : plus rien à dire' "$($UI.OngletMaj.Content) $([bool]$m.Spicetify.Bloc.Parent)" 'Mises à jour False'
    Set-Etat; $script:Fonds = @(); Invoke-Clic (Get-Bouton $m.Spicetify $fleche)
    Test-Egal 'la flèche ronde : lui seul' "$(($script:Fonds | ForEach-Object { ($_ -split ' -Vers')[0] }) -join ', ') / $($m.Spicetify.Detail.Text)" 'MisesAJour.ps1 -Rechercher -Seulement Spicetify, Outils.ps1 -Chercher / Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. Recherche en cours...'
    $demande = $script:RechercheUne; $script:RechercheUne = $null; Complete-RechercheUne $demande $true
    Test-Egal 'rien de nouveau' $UI.Statut.Text 'Spotify personnalisé : Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12, à jour.'
    '{"Spicetify":{"Version":"2.46.7","Marketplace":"1.0.12","Erreur":"le site ne répond pas"}}' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; Complete-RechercheUne $demande $true
    Test-Egal 'site muet' "$($UI.Statut.Text) / $($m.Spicetify.Detail.Text)" 'Spotify personnalisé : recherche impossible : le site ne répond pas. / Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. Recherche impossible : le site ne répond pas.'

    Write-Host "`nLa recherche"
    function Get-Page { throw 'interdit' }
    function Get-Redirection([string]$Adresse) { if ($Adresse -eq 'https://github.com/spicetify/cli/releases/latest') { 'https://github.com/spicetify/cli/releases/tag/v2.47.1' } elseif ($Adresse -eq 'https://github.com/spicetify/marketplace/releases/latest') { 'https://github.com/spicetify/marketplace/releases/tag/v1.0.14' } else { throw 'interdit' } }
    $d = Get-DernierSpicetify; Test-Egal 'les deux versions' "$($d.Version) $($d.Marketplace)" '2.47.1 1.0.14'
    $garde = $env:SPICETIFY_CONFIG; $env:SPICETIFY_CONFIG = "$Temp\absent"; $a = Search-MisesAJour Spicetify
    $env:SPICETIFY_CONFIG = $Temp; $b = Search-MisesAJour Spicetify; $env:SPICETIFY_CONFIG = $garde
    Test-Egal 'demandée seulement si Spicetify est sur le PC' "$($a.Contains('Spicetify')) $($b.Spicetify.Version)" 'False 2.47.1'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    if ($gardeEnv) { $env:APPDATA, $env:LOCALAPPDATA, $env:SPICETIFY_CONFIG, $env:Path = $gardeEnv }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $CleTest) { Remove-Item -LiteralPath $CleTest -Recurse -Force }
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
