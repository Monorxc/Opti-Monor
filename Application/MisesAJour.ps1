# Recherche des mises à jour : pilote AMD ou NVIDIA, Revo Uninstaller, Battery Hub, Windows, et les autres logiciels avec winget.
# Chargé par Application.ps1, et relancé à part pour ne pas figer la fenêtre pendant que les sites répondent :
#   -Rechercher -Vers <fichier.json>    écrit ce qui a été trouvé
# Ce script lit seulement des pages : il ne télécharge et n'installe rien. Rien n'est envoyé aux sites, à part
# le modèle de la carte graphique à AMD et à NVIDIA.
param([switch]$Rechercher, [string]$Vers)

$SiteRevo = 'https://www.revouninstaller.com/version-history/'
$SiteBatteryHub = 'https://github.com/battery-hub/battery-hub/releases/latest'
$ApiBatteryHub = 'https://api.github.com/repos/battery-hub/battery-hub/releases/latest'
$SiteAmd = 'https://www.amd.com/en/support/downloads/drivers.html'

# ---------------------------------------------------------- Ce qui est installé ------

function Get-ExeRevo {
    foreach ($dossier in $env:ProgramFiles, ${env:ProgramFiles(x86)}) {
        $f = "$dossier\VS Revo Group\Revo Uninstaller\RevoUnin.exe"
        if (Test-Path -LiteralPath $f) { return $f }
    }
}
function Get-ExeBatteryHub {
    foreach ($dossier in "$env:LOCALAPPDATA\Programs\battery-hub", "$env:LOCALAPPDATA\Programs\Battery Hub") {
        $f = "$dossier\Battery Hub.exe"
        if (Test-Path -LiteralPath $f) { return $f }
    }
}
function Get-VersionExe([string]$Fichier) { if ($Fichier) { ([Diagnostics.FileVersionInfo]::GetVersionInfo($Fichier).ProductVersion.Trim() -split '[ +-]')[0] } }

# La mémoire de la carte : la plupart des pilotes notent un nombre, certains les octets bruts.
function ConvertTo-Memoire($Valeur) { if ($Valeur -isnot [byte[]]) { [long]$Valeur } elseif ($Valeur.Length -ge 8) { [BitConverter]::ToInt64($Valeur, 0) } else { 0 } }

# La carte graphique de jeu : une carte dédiée passe avant le circuit intégré au processeur.
function Get-CarteGraphique {
    $cles = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' -ErrorAction SilentlyContinue
    $cartes = @(foreach ($cle in $cles) {
            if (-not $cle.DriverDesc -or $cle.MatchingDeviceId -notlike 'PCI\*') { continue }
            $marque = if ($cle.MatchingDeviceId -match 'VEN_10DE') { 'NVIDIA' } elseif ($cle.MatchingDeviceId -match 'VEN_1002') { 'AMD' } else { 'Autre' }
            [pscustomobject]@{ Marque = $marque; Nom = $cle.DriverDesc; Memoire = ConvertTo-Memoire $cle.'HardwareInformation.qwMemorySize'; Version = Get-VersionPilote $marque $cle }
        })
    $cartes | Sort-Object @{ Expression = { $_.Marque -ne 'Autre' }; Descending = $true }, @{ Expression = { $_.Memoire }; Descending = $true } | Select-Object -First 1
}

# AMD : numéro du logiciel (26.12.1). NVIDIA : les cinq derniers chiffres de la version Windows (32.0.15.6094 = 560.94).
function Get-VersionPilote([string]$Marque, $Cle) {
    if ($Marque -eq 'AMD') { return "$($Cle.RadeonSoftwareVersion)" }
    $chiffres = "$($Cle.DriverVersion)" -replace '\D'
    if ($Marque -eq 'NVIDIA' -and $chiffres.Length -ge 5) { return $chiffres.Substring($chiffres.Length - 5, 3) + '.' + $chiffres.Substring($chiffres.Length - 2) }
    "$($Cle.DriverVersion)"
}

function Get-CarteMere {
    # Le registre répond tout de suite ; Win32_BaseBoard et les autres mettraient une seconde.
    $b = Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS' -ErrorAction SilentlyContinue
    $intel = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -ErrorAction SilentlyContinue).VendorIdentifier -eq 'GenuineIntel'
    $date = [datetime]::MinValue
    $lue = [datetime]::TryParseExact("$($b.BIOSReleaseDate)", 'MM/dd/yyyy', [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$date)
    [pscustomobject]@{ Marque = "$($b.BaseBoardManufacturer)".Trim(); Modele = "$($b.BaseBoardProduct)".Trim(); Bios = "$($b.BIOSVersion)".Trim(); Date = $(if ($lue) { $date }); Intel = $intel }
}

# Page officielle des BIOS de cette carte mère. ASRock, MSI et Gigabyte refusent la lecture par un programme :
# l'application ouvre la bonne page, et c'est à l'utilisateur de comparer.
function Get-PageBios($Carte) {
    $modele = $Carte.Modele
    if ($Carte.Marque -like '*ASRock*') { return "https://www.asrock.com/mb/$(if ($Carte.Intel) { 'Intel' } else { 'AMD' })/$([uri]::EscapeDataString(($modele -replace '/')))/index.asp#BIOS" }
    if ($Carte.Marque -like '*ASUS*') { return "https://www.asus.com/supportonly/$([uri]::EscapeDataString($modele))/helpdesk_bios/" }
    if ($Carte.Marque -like '*Micro-Star*' -or $Carte.Marque -like '*MSI*') { return "https://www.msi.com/Motherboard/$([uri]::EscapeDataString((($modele -replace '\s*\(.*\)').Trim() -replace '\s+', '-')))/support#bios" }
    if ($Carte.Marque -like '*Gigabyte*') { return "https://www.gigabyte.com/Search?kw=$([uri]::EscapeDataString($modele))" }
    "https://www.google.com/search?q=$([uri]::EscapeDataString("$($Carte.Marque) $modele BIOS"))"
}

# ----------------------------------------------------------------- Comparer ------

function ConvertTo-Version([string]$Texte) {
    $m = [regex]::Match($Texte, '\d+(\.\d+){1,3}')
    if ($m.Success) { [version]$m.Value }
}
# $null si l'une des deux versions est inconnue. 2.7.2.0 et 2.7.2 comptent comme identiques.
function Test-PlusRecent([string]$Derniere, [string]$Installee) {
    $a = ConvertTo-Version $Derniere
    $b = ConvertTo-Version $Installee
    if (-not $a -or -not $b) { return $null }
    foreach ($champ in 'Major', 'Minor', 'Build', 'Revision') {
        $x = [math]::Max(0, $a.$champ); $y = [math]::Max(0, $b.$champ)
        if ($x -ne $y) { return $x -gt $y }
    }
    $false
}

# ----------------------------------------------------------------- Chercher ------

# Seul point de contact avec Internet : les tests le remplacent.
function Get-Page([string]$Adresse) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    (Invoke-WebRequest -Uri $Adresse -UseBasicParsing -TimeoutSec 20 -UserAgent 'OptiMonor/1.0').Content
}

function Get-DernierAmd($Carte) {
    # Une page par carte ; le pilote est le même pour toutes les RX 5000 et plus, d'où la page de secours.
    $pages = @()
    if ($Carte.Nom -match 'RX\s*(\d)(\d{3})\s*(.*)$') {
        $modele = ("$($matches[1])$($matches[2]) $($matches[3])".Trim() -replace '\s+', '-').ToLower()
        $pages += "$SiteAmd/graphics/radeon-rx/radeon-rx-$($matches[1])000-series/amd-radeon-rx-$modele.html"
    }
    if ($Carte.Nom -match 'RX\s*\d{4}|Radeon\(TM\) Graphics|Radeon \d{3}M') { $pages += "$SiteAmd/graphics/radeon-rx/radeon-rx-7000-series/amd-radeon-rx-7900-xtx.html" }
    foreach ($page in $pages) {
        try { $texte = Get-Page $page } catch { continue }
        $m = [regex]::Match($texte, 'Adrenalin\s+(\d+\.\d+(?:\.\d+)?)[^<]{0,20}Recommended')
        if (-not $m.Success) { $m = [regex]::Match($texte, 'Adrenalin\s+(\d+\.\d+(?:\.\d+)?)') }
        if ($m.Success) { return @{ Version = $m.Groups[1].Value; Page = $page } }
    }
    throw 'le site d''AMD n''a pas donné de version pour cette carte'
}

function Get-DernierNvidia($Carte) {
    $nom = ($Carte.Nom -replace '^NVIDIA\s+').Trim()
    $liste = [xml](Get-Page 'https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3')
    $produit = $liste.LookupValueSearch.LookupValues.LookupValue | Where-Object { ("$($_.Name)" -replace '^NVIDIA\s+').Trim() -eq $nom } | Select-Object -Last 1
    if (-not $produit) { throw "NVIDIA ne connaît pas « $nom »" }
    $adresse = 'https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup' +
    "&psid=$($produit.ParentID)&pfid=$($produit.Value)&osID=135&languageCode=1036&isWHQL=1&dch=1&sort1=0&numberOfResults=1"
    $info = @((Get-Page $adresse | ConvertFrom-Json).IDS)[0].downloadInfo
    if (-not $info.Version) { throw 'NVIDIA n''a pas donné de version pour cette carte' }
    @{ Version = "$($info.Version)"; Page = $(if ($info.DetailsURL) { [uri]::UnescapeDataString($info.DetailsURL) } else { 'https://www.nvidia.com/fr-fr/drivers/' }) }
}

function Get-DernierRevo {
    $texte = (Get-Page $SiteRevo) -replace '<[^>]+>', ' ' -replace '\s+', ' '
    $m = [regex]::Match($texte, 'Revo Uninstaller Freeware Version (\d+(?:\.\d+)+)')
    if (-not $m.Success) { throw 'le site de Revo n''a pas donné de version' }
    @{ Version = $m.Groups[1].Value; Page = 'https://www.revouninstaller.com/revo-uninstaller-free-download/' }
}

function Get-DernierBatteryHub {
    $r = Get-Page $ApiBatteryHub | ConvertFrom-Json
    if (-not $r.tag_name) { throw 'GitHub n''a pas donné de version' }
    @{ Version = "$($r.tag_name)".TrimStart('v'); Page = $SiteBatteryHub }
}

# winget répond par un tableau, dans la langue de Windows. Chaque ligne se lit par la fin :
# le nom, l'identifiant (toujours avec un point), la version installée, la version disponible.
function ConvertFrom-TableWinget([string[]]$Lignes) {
    $dedans = $false
    foreach ($l in $Lignes) {
        if ($l -match '^-{20,}\s*$') { $dedans = $true; continue }
        if ($dedans -and $l -match '^(?<Nom>.+?)\s+(?<Id>[^\s.]+(?:\.[^\s.]+)+)\s+(?<Avant>(?:[<>] )?\S+)\s+(?<Apres>\S+)\s*$' -and $matches.Id -notlike '*…') {
            [pscustomobject]@{ Id = $matches.Id; Nom = $matches.Nom; Version = $matches.Avant -replace '^[<>] ', 'avant '; Derniere = $matches.Apres }
        }
    }
}
# Index = la date de la liste de winget. Elle ne se rafraîchit plus quand Windows Update est bloqué.
function Get-MajWinget {
    if (-not (Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue)) { throw 'winget n''est pas sur ce PC' }
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    $liste = @(ConvertFrom-TableWinget @(winget.exe upgrade --source winget --accept-source-agreements --disable-interactivity))
    $code = '{0:X8}' -f $LASTEXITCODE
    if (-not $liste -and $code -notin '00000000', '8A150014', '8A15002B') { throw "winget n'a pas répondu, code $code" }   # les deux derniers : rien à mettre à jour
    $paquet = Get-AppxPackage -Name Microsoft.Winget.Source | Sort-Object { [version]$_.Version } | Select-Object -Last 1
    @{ Liste = $liste; Index = $(if ("$($paquet.Version)" -match '^(\d{4})\.(\d{1,2})(\d{2})\.') { '{0}-{1:00}-{2}' -f $matches[1], [int]$matches[2], $matches[3] }) }
}

function Get-DerniereWindows {
    $date = (New-Object -ComObject Microsoft.Update.AutoUpdate).Results.LastInstallationSuccessDate
    @{ Installee = $(if ($date) { $date.ToString('s') }) }
}

function Search-MisesAJour {
    $carte = Get-CarteGraphique
    $r = [ordered]@{ Date = (Get-Date).ToString('s') }
    $sources = [ordered]@{ Revo = { Get-DernierRevo }; BatteryHub = { Get-DernierBatteryHub }; Windows = { Get-DerniereWindows }; Winget = { Get-MajWinget } }
    if ($carte.Marque -eq 'AMD') { $sources.Pilote = { Get-DernierAmd $carte } }
    elseif ($carte.Marque -eq 'NVIDIA') { $sources.Pilote = { Get-DernierNvidia $carte } }
    foreach ($nom in @($sources.Keys)) { $r[$nom] = try { & $sources[$nom] } catch { @{ Erreur = $_.Exception.GetBaseException().Message } } }
    $r
}

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
if ($Rechercher -and $Vers) {
    ConvertTo-Json -InputObject (Search-MisesAJour) -Depth 5 | Set-Content -LiteralPath "$Vers.tmp" -Encoding UTF8
    Move-Item -LiteralPath "$Vers.tmp" -Destination $Vers -Force
}
