<#
    SPICETIFY AUTO - BY MONOR

    Met à jour Spicetify et Marketplace, répare Spotify si besoin, puis l'ouvre.
    Ne télécharge et ne modifie que ce qui n'est pas à jour.
    Dans Opti Monor : la ligne « Spotify personnalisé » de l'onglet Outils (Spotify.ps1). Marche aussi tout seul.

    Options :
      -Check      Affiche l'état sans rien modifier
      -Force      Retélécharge Marketplace et réapplique tout
      -NoLaunch   N'ouvre pas Spotify à la fin
      -Silent     Aucune question ni pause (code de sortie 0 = OK, 1 = erreur)
      -Restore    Remet le Spotify d'origine, sans désinstaller Spicetify

    Pour Opti Monor :
      -StatusFile Écrit où il en est dans ce fichier. Comme -Silent, sauf à la première
                  utilisation : Spotify s'ouvre pour s'y connecter (code de sortie 2)
      -LogPath    Où écrire le journal
#>
[CmdletBinding()]
param(
    [switch]$Check,
    [switch]$Force,
    [switch]$NoLaunch,
    [switch]$Silent,
    [switch]$Restore,
    [string]$StatusFile,
    [string]$LogPath
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # sinon les téléchargements sont très lents sous PowerShell 5.1
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$SpotifyDir = Join-Path $env:APPDATA 'Spotify'
$SpotifyExe = Join-Path $SpotifyDir 'Spotify.exe'
$DirectDir  = Join-Path $env:LOCALAPPDATA 'spicetify'
$DataDir    = if ($env:SPICETIFY_CONFIG) { $env:SPICETIFY_CONFIG } else { Join-Path $env:APPDATA 'spicetify' }
$ConfigFile = Join-Path $DataDir 'config-xpui.ini'
$LogFile    = if ($LogPath) { $LogPath } else { Join-Path $PSScriptRoot 'SPICETIFY AUTO.log' }
if ($StatusFile) { $Silent = $true }

# ---------------------------------------------------------------- Affichage

function Write-Log([string]$Text) {
    try { Add-Content -LiteralPath $LogFile -Value "$(Get-Date -Format 'HH:mm:ss')  $Text" -Encoding UTF8 } catch { }
}

# Pour Opti Monor, avec le numéro de ce PowerShell : fermé puis rouvert entre-temps, il retrouve le travail en cours. work = en cours, done = fini, login = se connecter à Spotify, error = arrêté.
function Send-Status([string]$State, [string]$Text) {
    if (-not $StatusFile) { return }
    try { [IO.File]::WriteAllText($StatusFile, (ConvertTo-Json -InputObject @{ State = $State; Text = $Text; Pid = $PID } -Compress)) } catch { }
}

function Write-Status([string]$Name, [ValidateSet('OK', 'MAJ', 'INFO', 'ATTENTION', 'ERREUR')][string]$State, [string]$Text) {
    $color = @{ OK = 'Green'; MAJ = 'Cyan'; INFO = 'Gray'; ATTENTION = 'Yellow'; ERREUR = 'Red' }[$State]
    Write-Host ('  {0,-18}' -f $Name) -NoNewline
    Write-Host ('{0,-11}' -f $State) -ForegroundColor $color -NoNewline
    Write-Host $Text
    Write-Log "$Name [$State] $Text"
}

function Write-Work([string]$Text) {
    Write-Host "  ... $Text" -ForegroundColor DarkGray
    Write-Log $Text
    Send-Status 'work' $Text
}

# ---------------------------------------------------------------- Outils

# Lance un programme, écrit sa sortie utile dans le journal et renvoie son code retour.
# Les animations sont ignorées ; un compteur [12/306] devient un pourcentage à l'écran.
function Invoke-Tool([string]$Exe, [string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'    # sous 5.1, une simple ligne stderr serait sinon une erreur fatale
    $encoding = [Console]::OutputEncoding
    $percent = -1
    Write-Log "> $(Split-Path $Exe -Leaf) $($Arguments -join ' ')"
    try {
        try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
        $lines = @(& $Exe @Arguments 2>&1 | ForEach-Object {
            $line = ("$_" -replace '\x1B\[[0-9;?]*[A-Za-z]', '').Trim()
            if ($line -match '\[(\d+)/(\d+)\]') {
                $now = [int](100 * $Matches[1] / [Math]::Max(1, $Matches[2]))
                if ($now -ne $percent) {
                    $percent = $now
                    Write-Host "`r  ... Modification des fichiers de Spotify : $percent % " -ForegroundColor DarkGray -NoNewline
                    Send-Status 'work' "Modification des fichiers de Spotify : $percent %"
                }
            }
            elseif ($line -and $line -notmatch '^[-\\|/] ' -and $line -ne 'System.Management.Automation.RemoteException') {
                Write-Log "    $line"
                $line
            }
        })
        $code = $LASTEXITCODE
    }
    finally { try { [Console]::OutputEncoding = $encoding } catch { } }

    if ($percent -ge 0) { Write-Host '' }
    Write-Log "  code retour $code"
    [pscustomobject]@{ Code = $code; Lines = $lines }
}

function New-TempFolder {
    $path = Join-Path ([IO.Path]::GetTempPath()) "spicetify-auto-$([guid]::NewGuid().ToString('N'))"
    (New-Item -ItemType Directory -Path $path).FullName
}

function Get-LatestRelease([string]$Repo) {
    try {
        $r = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -UseBasicParsing -TimeoutSec 15
        [pscustomobject]@{ Version = [version]($r.tag_name -replace '^v', ''); Assets = $r.assets }
    }
    catch {
        Write-Log "GitHub ($Repo) : $($_.Exception.Message)"
        Get-LatestReleaseFromPage $Repo
    }
}

# L'API de GitHub répond à 60 demandes par heure et par connexion. La page « latest » n'a pas cette limite : elle mène à la dernière version.
function Get-LatestReleaseFromPage([string]$Repo) {
    try {
        $request = [Net.WebRequest]::Create("https://github.com/$Repo/releases/latest")
        $request.AllowAutoRedirect = $false; $request.Timeout = 15000; $request.UserAgent = 'SpicetifyAuto'
        $response = $request.GetResponse()
        try { $page = "$($response.Headers['Location'])" } finally { $response.Dispose() }
        if ($page -notmatch '/releases/tag/v(\d+(?:\.\d+)+)$') { throw "réponse inattendue ($page)" }
        [pscustomobject]@{ Version = [version]$Matches[1]; Assets = @(); Files = "https://github.com/$Repo/releases/download/v$($Matches[1])" }
    }
    catch {
        Write-Log "GitHub ($Repo), sans l'API : $($_.Exception.Message)"
        $null
    }
}

function Save-ReleaseAsset($Release, [string]$Name, [string]$Folder) {
    $asset = $Release.Assets | Where-Object { $_.name -eq $Name } | Select-Object -First 1
    if (-not $asset -and $Release.Files) { $asset = [pscustomobject]@{ browser_download_url = "$($Release.Files)/$Name"; digest = '' } }
    if (-not $asset) { throw "Fichier $Name introuvable sur GitHub." }

    $file = Join-Path $Folder $Name
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $file -UseBasicParsing -TimeoutSec 30   # l'attente d'une réponse, pas la durée du téléchargement

    if ($asset.digest -match '^sha256:([0-9a-fA-F]{64})$') {
        $expected = $Matches[1]
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
            throw "Téléchargement de $Name corrompu (empreinte SHA-256 incorrecte)."
        }
    }
    $file
}

function Get-ConfigValue([string]$Section, [string]$Key) {
    if (-not (Test-Path -LiteralPath $ConfigFile)) { return '' }
    $current = ''
    foreach ($line in Get-Content -LiteralPath $ConfigFile -Encoding UTF8) {
        if ($line -match '^\s*\[(.+)\]\s*$') { $current = $Matches[1] }
        elseif ($current -eq $Section -and $line -match "^\s*$([regex]::Escape($Key))\s*=\s*(.*?)\s*$") { return $Matches[1] }
    }
    ''
}

# ---------------------------------------------------------------- Spotify

function Get-SpotifyVersion {
    $prefs = Join-Path $SpotifyDir 'prefs'
    if (Test-Path -LiteralPath $prefs) {
        foreach ($line in Get-Content -LiteralPath $prefs) {
            if ($line -match '^app\.last-launched-version="(.+)"') { return $Matches[1] }
        }
    }
    ''
}

# Celui de cette session : le Spotify d'un autre compte ouvert sur ce PC ne nous regarde pas.
function Get-SpotifyProcess { $session = (Get-Process -Id $PID).SessionId; Get-Process -Name Spotify -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session } }
function Test-SpotifyRunning { [bool](Get-SpotifyProcess) }

function Stop-Spotify {
    if (-not (Test-SpotifyRunning)) { return }
    Write-Work 'Fermeture de Spotify'
    Get-SpotifyProcess | Stop-Process -Force -ErrorAction SilentlyContinue
    for ($i = 0; $i -lt 40 -and (Test-SpotifyRunning); $i++) { Start-Sleep -Milliseconds 250 }
    if (Test-SpotifyRunning) { throw 'Impossible de fermer Spotify. Ferme-le à la main puis relance.' }
}

function Install-Spotify {
    $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
    if ($winget) {
        Write-Work 'Installation de Spotify avec WinGet (1 à 2 minutes)'
        $null = Invoke-Tool $winget.Source @('install', '--id', 'Spotify.Spotify', '--exact', '--source', 'winget', '--silent',
            '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity')
        if (Test-Path -LiteralPath $SpotifyExe) { return }
        Write-Work 'WinGet a échoué, passage au site officiel'
    }

    Write-Work "Installation de Spotify avec l'installateur officiel (1 à 2 minutes)"
    $temp = New-TempFolder
    try {
        $setup = Join-Path $temp 'SpotifySetup.exe'
        Invoke-WebRequest -Uri 'https://download.scdn.co/SpotifySetup.exe' -OutFile $setup -UseBasicParsing -TimeoutSec 30
        $signature = Get-AuthenticodeSignature -LiteralPath $setup
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Spotify AB') {
            throw "L'installateur téléchargé n'est pas signé par Spotify, installation annulée."
        }
        Start-Process -FilePath $setup -ArgumentList '/silent' -Wait
    }
    finally { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue }

    if (-not (Test-Path -LiteralPath $SpotifyExe)) { throw "Spotify n'a pas pu être installé." }
}

function Initialize-Spotify {
    if (-not (Test-Path -LiteralPath $SpotifyExe)) {
        if (Get-AppxPackage -Name 'SpotifyAB.SpotifyMusic' -ErrorAction SilentlyContinue) {
            throw 'Spotify vient du Microsoft Store, une version que Spicetify gère mal. Désinstalle-la puis relance : la version classique sera installée.'
        }
        if ($Check) { Write-Status 'Spotify' 'MAJ' 'absent, sera installé'; return $false }
        Install-Spotify
    }

    # Spicetify a besoin que Spotify ait été ouvert et connecté au moins une fois.
    if (-not (Get-SpotifyVersion)) {
        if ($Check) { Write-Status 'Spotify' 'INFO' 'installé, mais jamais ouvert'; return $false }
        if ($StatusFile) { Start-Process -FilePath $SpotifyExe; $script:ExitCode = 2; return $false }
        if ($Silent) { throw 'Ouvre Spotify et connecte-toi une première fois avant le mode silencieux.' }
        Start-Process -FilePath $SpotifyExe
        Write-Host ''
        Write-Host '  Première utilisation : connecte-toi à Spotify et laisse-le ouvert une minute.' -ForegroundColor Yellow
        $null = Read-Host '  Appuie ensuite sur Entrée ici'
        Stop-Spotify
        if (-not (Get-SpotifyVersion)) { throw "Spotify n'a pas terminé son premier démarrage. Ouvre-le, connecte-toi, puis relance." }
    }

    Write-Status 'Spotify' 'OK' ((Get-SpotifyVersion) -replace '\.g[0-9a-f]+$', '')
    $true
}

# ---------------------------------------------------------------- Spicetify CLI

function Find-Spicetify {
    $found = Get-Command spicetify.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.Source }
    $direct = Join-Path $DirectDir 'spicetify.exe'
    if (Test-Path -LiteralPath $direct) { return $direct }
    ''
}

# Une copie doit être mise à jour par l'outil qui l'a installée.
function Get-CliManager([string]$Exe) {
    switch -Regex ($Exe) {
        '\\chocolatey\\' { return 'Chocolatey' }
        '\\scoop\\'      { return 'Scoop' }
        '\\WinGet\\'     { return 'WinGet' }
        default          { return 'GitHub' }
    }
}

function Get-CliVersion([string]$Exe) {
    $text = (Invoke-Tool $Exe @('--version')).Lines | Select-Object -First 1
    $version = $text -as [version]
    if (-not $version) { throw "Spicetify ne répond pas correctement ($Exe)." }
    $version
}

function Add-UserPath([string]$Folder) {
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $Folder) {
        [Environment]::SetEnvironmentVariable('Path', (@("$path".TrimEnd(';'), $Folder) -ne '' -join ';'), 'User')
    }
}

# Folder : là où se trouve déjà la copie à mettre à jour. Les anciennes versions se rangeaient ailleurs que les nouvelles.
function Install-CliFromGitHub($Release, [string]$Folder = $DirectDir) {
    $arch = switch ($env:PROCESSOR_ARCHITECTURE) { 'ARM64' { 'arm64' } 'AMD64' { 'x64' } default { 'x32' } }
    $temp = New-TempFolder
    try {
        $zip = Save-ReleaseAsset $Release "spicetify-$($Release.Version)-windows-$arch.zip" $temp
        Expand-Archive -LiteralPath $zip -DestinationPath $Folder -Force
    }
    finally { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue }
    Add-UserPath $Folder
    Join-Path $Folder 'spicetify.exe'
}

function Update-CliFromChocolatey([string]$Exe, [version]$Current) {
    $choco = Join-Path (Split-Path $Exe) 'choco.exe'
    $line = (Invoke-Tool $choco @('search', 'spicetify-cli', '--exact', '-r')).Lines | Where-Object { $_ -match '^spicetify-cli\|' } | Select-Object -First 1
    $available = ("$line" -split '\|')[1] -as [version]
    if (-not $available -or $available -le $Current) {
        Write-Work "Nouvelle version pas encore disponible sur Chocolatey"
        $script:KeptReason = 'Chocolatey, qui a installé le tien, ne l''a pas encore. Réessaie dans quelques jours'
        return
    }
    Write-Work "Accepte la demande administrateur de Windows (Chocolatey)"
    try {
        $p = Start-Process -FilePath $choco -ArgumentList 'upgrade spicetify-cli -y' -Verb RunAs -Wait -PassThru
        Write-Log "choco upgrade spicetify-cli (code $($p.ExitCode))"
    }
    catch { Write-Work 'Demande administrateur refusée'; $script:KeptReason = 'l''autorisation de Windows a été refusée' }
}

# Renvoie le chemin et la version à utiliser pour la suite.
function Update-Cli($Latest) {
    $exe = Find-Spicetify

    if (-not $exe) {
        if ($Check) { Write-Status 'Spicetify CLI' 'MAJ' 'absent, sera installé'; return $null }
        if (-not $Latest) { throw "Spicetify n'est pas installé et GitHub est injoignable. Vérifie ta connexion Internet." }
        Write-Work "Installation de Spicetify $($Latest.Version)"
        $exe = Install-CliFromGitHub $Latest
        $version = Get-CliVersion $exe
        Write-Status 'Spicetify CLI' 'MAJ' "$version installé"
        return [pscustomobject]@{ Exe = $exe; Version = $version }
    }

    $version = Get-CliVersion $exe
    $manager = Get-CliManager $exe

    if (-not $Latest) {
        Write-Status 'Spicetify CLI' 'ATTENTION' "$version (GitHub injoignable, mise à jour non vérifiée)"
        $script:Offline = $true
    }
    elseif ($version -ge $Latest.Version) {
        Write-Status 'Spicetify CLI' 'OK' "$version, à jour"
    }
    elseif ($Check) {
        Write-Status 'Spicetify CLI' 'MAJ' "$version -> $($Latest.Version) disponible"
    }
    else {
        Write-Work "Mise à jour de Spicetify $version -> $($Latest.Version) via $manager"
        $before = $version
        $script:KeptReason = if ($manager -eq 'GitHub') { 'le téléchargement n''a pas marché. Réessaie plus tard' } else { "$manager, qui a installé le tien, ne l'a pas encore ou n'a pas pu l'installer. Réessaie dans quelques jours" }
        try {
            switch ($manager) {
                'Chocolatey' { Update-CliFromChocolatey $exe $version }
                'Scoop'      { $null = Invoke-Tool 'scoop.cmd' @('update'); $null = Invoke-Tool 'scoop.cmd' @('update', 'spicetify-cli') }
                'WinGet'     { $null = Invoke-Tool 'winget.exe' @('upgrade', '--id', 'Spicetify.Spicetify', '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity') }
                'GitHub'     { $null = Install-CliFromGitHub $Latest (Split-Path $exe) }
            }
        }
        catch { Write-Log "Mise à jour CLI : $($_.Exception.Message)" }

        $version = Get-CliVersion $exe
        if ($version -gt $before) { Write-Status 'Spicetify CLI' 'MAJ' "$before -> $version" }
        else {
            Write-Status 'Spicetify CLI' 'ATTENTION' "$version conservé ($($Latest.Version) non installé)"
            $script:Kept += "Spicetify $($Latest.Version) n'est pas installé : $($script:KeptReason)"
        }
    }
    [pscustomobject]@{ Exe = $exe; Version = $version }
}

# ---------------------------------------------------------------- Marketplace

function Get-MarketplaceVersion {
    $file = Join-Path $DataDir 'CustomApps\marketplace\extension.js'
    if (-not (Test-Path -LiteralPath $file)) { return $null }
    if ([IO.File]::ReadAllText($file) -match 'window\.Marketplace=\{[^}]*version:"(\d+\.\d+\.\d+)"') { [version]$Matches[1] } else { [version]'0.0.0' }
}

# La copie en place n'est remplacée qu'une fois la nouvelle téléchargée et vérifiée.
function Install-Marketplace($Release) {
    $target = Join-Path $DataDir 'CustomApps\marketplace'
    $new = "$target.new"
    $old = "$target.old"
    $temp = New-TempFolder
    try {
        $zip = Save-ReleaseAsset $Release 'marketplace.zip' $temp
        Expand-Archive -LiteralPath $zip -DestinationPath $temp -Force
        $source = Join-Path $temp 'marketplace-dist'
        foreach ($name in 'index.js', 'extension.js', 'manifest.json') {
            if (-not (Test-Path -LiteralPath (Join-Path $source $name))) { throw "Archive Marketplace incomplète ($name manquant)." }
        }

        foreach ($path in $new, $old) { if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force } }
        $null = New-Item -ItemType Directory -Path (Split-Path $target) -Force
        Copy-Item -LiteralPath $source -Destination $new -Recurse

        if (Test-Path -LiteralPath $target) { Move-Item -LiteralPath $target -Destination $old }
        try { Move-Item -LiteralPath $new -Destination $target }
        catch {
            if (Test-Path -LiteralPath $old) { Move-Item -LiteralPath $old -Destination $target }
            throw
        }
        if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force }
    }
    finally { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue }
}

# Active Marketplace dans Spicetify, sans jamais remplacer un thème déjà en place.
function Enable-Marketplace([string]$Exe) {
    if ((Get-ConfigValue 'AdditionalOptions' 'custom_apps') -split '\|' -contains 'marketplace') { return $false }

    $null = Invoke-Tool $Exe @('config', 'custom_apps', 'marketplace', 'inject_css', '1', 'replace_colors', '1')
    if ((Invoke-Tool $Exe @('path', '-s')).Code -ne 0) {
        $theme = Join-Path $DataDir 'Themes\marketplace'
        $null = New-Item -ItemType Directory -Path $theme -Force
        Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/spicetify/marketplace/main/resources/color.ini' -OutFile (Join-Path $theme 'color.ini') -UseBasicParsing -TimeoutSec 30
        $null = Invoke-Tool $Exe @('config', 'current_theme', 'marketplace')
    }
    $true
}

# Renvoie $true si Spotify doit être réappliqué.
function Update-Marketplace([string]$Exe, $Latest) {
    $version = Get-MarketplaceVersion
    $changed = $false

    if (-not $Latest) {
        if (-not $version) { Write-Status 'Marketplace' 'ATTENTION' 'absent, GitHub injoignable'; return $false }
        Write-Status 'Marketplace' 'ATTENTION' "$version (GitHub injoignable, mise à jour non vérifiée)"
    }
    elseif ($version -and $version -ge $Latest.Version -and -not $Force) {
        Write-Status 'Marketplace' 'OK' "$version, à jour"
    }
    elseif ($Check) {
        $from = if ($version) { "$version -> " } else { 'absent, ' }
        Write-Status 'Marketplace' 'MAJ' "$from$($Latest.Version) disponible"
        return $true
    }
    else {
        Write-Work "Téléchargement de Marketplace $($Latest.Version)"
        try {
            Install-Marketplace $Latest
            $changed = $true
            Write-Status 'Marketplace' 'MAJ' "$($Latest.Version) installé"
        }
        catch {
            Write-Log "Marketplace : $($_.Exception.Message)"
            if (-not (Get-MarketplaceVersion)) { throw "Marketplace n'a pas pu être installé : $($_.Exception.Message)" }
            Write-Status 'Marketplace' 'ATTENTION' "$version conservé : $($_.Exception.Message)"
            $script:Kept += "Marketplace $($Latest.Version) n'a pas pu être installé, l'ancienne version est gardée. Réessaie plus tard"
        }
    }

    if (-not $Check -and (Enable-Marketplace $Exe)) { $changed = $true }
    $changed
}

# ---------------------------------------------------------------- Application dans Spotify

# Même lecture que Spicetify : des .spa = fichiers d'origine, des dossiers = fichiers modifiés.
function Get-AppsState([string]$AppsDir) {
    $spa = @(Get-ChildItem -LiteralPath $AppsDir -Filter *.spa -File -ErrorAction SilentlyContinue).Count
    $dir = @(Get-ChildItem -LiteralPath $AppsDir -Directory -ErrorAction SilentlyContinue).Count
    if ($spa -and $dir) { 'Mixte' } elseif ($spa) { 'Origine' } elseif ($dir) { 'Modifie' } else { 'Vide' }
}

# Choisit les commandes Spicetify selon la situation. Aucune commande = déjà en place.
function Get-ApplyPlan([string]$State, [string]$SpotifyVersion, [string]$BackupVersion, [string]$BackupWith, [string]$CliVersion, [bool]$Reapply) {
    if ($State -eq 'Vide') { throw 'Les fichiers de Spotify sont incomplets. Réinstalle Spotify puis relance.' }

    # Spotify neuf ou qui vient de se mettre à jour
    if ($State -ne 'Modifie') { return 'backup', 'apply' }

    # Spicetify a changé de version : "apply" seul serait refusé
    $plan = if ($BackupWith -ne $CliVersion) { 'restore', 'backup', 'apply' } elseif ($Reapply) { 'apply' }

    # Spicetify refuse de travailler avec une sauvegarde d'une autre version de Spotify
    if ($plan -and $BackupVersion -ne $SpotifyVersion) {
        throw 'La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify puis relance.'
    }
    $plan
}

function Get-CurrentPlan([string]$CliVersion, [bool]$Reapply) {
    Get-ApplyPlan -State (Get-AppsState (Join-Path $SpotifyDir 'Apps')) -SpotifyVersion (Get-SpotifyVersion) `
        -BackupVersion (Get-ConfigValue 'Backup' 'version') -BackupWith (Get-ConfigValue 'Backup' 'with') `
        -CliVersion $CliVersion -Reapply $Reapply
}

function Update-Customization($Cli, [bool]$Reapply) {
    $plan = @(Get-CurrentPlan "$($Cli.Version)" $Reapply)

    if (-not $plan) { Write-Status 'Personnalisation' 'OK' 'déjà en place'; return }
    if ($Check) { Write-Status 'Personnalisation' 'MAJ' "à appliquer (spicetify $($plan -join ' '))"; return }

    Stop-Spotify
    Write-Work "Application dans Spotify (spicetify $($plan -join ' '))"
    $result = Invoke-Tool $Cli.Exe (@('-n') + $plan)

    # On vérifie le résultat réel, pas seulement le code retour.
    if ($result.Code -ne 0 -or @(Get-CurrentPlan "$($Cli.Version)" $false)) {
        $detail = $result.Lines | Select-Object -Last 1
        throw "Spicetify n'a pas pu modifier Spotify. $detail"
    }
    Write-Status 'Personnalisation' 'MAJ' 'appliquée'
    $script:Applied = $true
}

# Remet les fichiers d'origine de Spotify. Le thème et les extensions restent rangés, pour pouvoir les remettre.
function Restore-Spotify {
    $exe = Find-Spicetify
    if (-not $exe) { throw "Spicetify n'est pas installé." }
    if ((Get-AppsState (Join-Path $SpotifyDir 'Apps')) -eq 'Origine') { Write-Status 'Personnalisation' 'OK' 'Spotify est déjà dans sa version normale'; return }
    if ((Get-ConfigValue 'Backup' 'version') -ne (Get-SpotifyVersion)) { throw 'La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify : il redeviendra normal.' }

    Stop-Spotify
    Write-Work 'Remise en place du Spotify normal'
    $result = Invoke-Tool $exe @('-n', 'restore')
    if ($result.Code -ne 0 -or (Get-AppsState (Join-Path $SpotifyDir 'Apps')) -ne 'Origine') { throw "Spicetify n'a pas pu remettre Spotify. $($result.Lines | Select-Object -Last 1)" }
    Write-Status 'Personnalisation' 'MAJ' 'enlevée, Spotify est dans sa version normale'
}

# Pour Opti Monor : ce qui est sur le PC, sans Internet et sans rien modifier.
function Get-SpicetifyState {
    $exe = Find-Spicetify
    $spotify = Test-Path -LiteralPath $SpotifyExe
    [pscustomobject]@{
        Spotify       = if ($spotify) { Get-SpotifyVersion } else { '' }
        Exe           = if ($spotify) { $SpotifyExe } else { '' }
        Store         = -not $spotify -and [bool](Get-AppxPackage -Name 'SpotifyAB.SpotifyMusic' -ErrorAction SilentlyContinue)
        Cli           = if ($exe) { "$(Get-CliVersion $exe)" } else { '' }
        Marketplace   = "$(Get-MarketplaceVersion)"
        Apps          = if ($spotify) { Get-AppsState (Join-Path $SpotifyDir 'Apps') } else { '' }
        BackupVersion = Get-ConfigValue 'Backup' 'version'
        BackupWith    = Get-ConfigValue 'Backup' 'with'
    }
}

# ---------------------------------------------------------------- Programme principal

function Invoke-SpicetifyAuto {
    try { Set-Content -LiteralPath $LogFile -Value "SPICETIFY AUTO - $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')" -Encoding UTF8 } catch { }

    Write-Host ''
    Write-Host '  SPICETIFY AUTO' -ForegroundColor Green -NoNewline
    Write-Host '  by Monor' -ForegroundColor DarkGray
    Write-Host "  $('-' * 60)" -ForegroundColor DarkGray

    $wasRunning = Test-SpotifyRunning
    $script:ExitCode = 0
    $script:Offline = $script:Applied = $false
    $script:Kept = @()   # ce qui aurait dû être mis à jour, et pourquoi ça ne l'a pas été
    try {
        $me = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
        if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
            throw 'Lance ce fichier normalement, sans "Exécuter en tant qu''administrateur".'
        }

        if ($Restore) {
            Restore-Spotify
            if ($wasRunning -and -not $NoLaunch -and -not (Test-SpotifyRunning)) { Start-Process -FilePath $SpotifyExe }
            Send-Status 'done' 'Spotify est revenu à sa version normale'
            Write-Host '  Terminé.' -ForegroundColor Green
            return
        }

        $ready = Initialize-Spotify
        if ($script:ExitCode -eq 2) { Send-Status 'login' 'Connecte-toi à Spotify'; return }
        $cli = Update-Cli (Get-LatestRelease 'spicetify/cli')
        $latestMarketplace = Get-LatestRelease 'spicetify/marketplace'

        if ($cli) {
            $changed = Update-Marketplace $cli.Exe $latestMarketplace
            if ($ready) { Update-Customization $cli ($changed -or $Force) }
        }

        if ($Check) {
            $copies = @(Get-Command spicetify.exe -CommandType Application -All -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -Unique)
            if ($copies.Count -gt 1) {
                Write-Status 'Doublons' 'INFO' "$($copies.Count) copies de Spicetify, seule la première est utilisée :"
                foreach ($copy in $copies) { Write-Host "      $copy" -ForegroundColor DarkGray }
            }
        }

        Write-Host "  $('-' * 60)" -ForegroundColor DarkGray
        if ($Check) { Write-Host "  Vérification terminée, rien n'a été modifié." -ForegroundColor Green }
        else {
            if (-not $NoLaunch -and -not (Test-SpotifyRunning)) { Start-Process -FilePath $SpotifyExe }
            if (-not (Get-MarketplaceVersion)) { Send-Status 'error' 'Spicetify est en place, mais sa boutique Marketplace n''a pas pu être téléchargée. Réessaie plus tard' }
            elseif ($script:Kept) { Send-Status 'kept' ($script:Kept -join '. ') }
            elseif ($script:Offline -and -not $script:Applied) { Send-Status 'kept' 'GitHub est injoignable, rien n''a changé. Vérifie ta connexion Internet' }
            else { Send-Status 'done' 'Terminé' }
            Write-Host '  Terminé. Bonne écoute !' -ForegroundColor Green
        }
    }
    catch {
        Write-Host ''
        Write-Status 'Arrêt' 'ERREUR' $_.Exception.Message
        Write-Log $_.ScriptStackTrace
        Send-Status 'error' $_.Exception.Message
        Write-Host "  Détails dans : $LogFile" -ForegroundColor DarkGray
        if ($wasRunning -and -not $NoLaunch -and -not (Test-SpotifyRunning) -and (Test-Path -LiteralPath $SpotifyExe)) { Start-Process -FilePath $SpotifyExe }
        $script:ExitCode = 1
    }
    finally { Write-Host '' }

    if (-not $Silent) { $null = Read-Host '  Appuie sur Entrée pour fermer' }
}

# Chargé avec ". .\SPICETIFY AUTO.ps1" (tests) : on ne lance rien.
if ($MyInvocation.InvocationName -ne '.') {
    Invoke-SpicetifyAuto
    exit $script:ExitCode
}
