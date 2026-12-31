# Recherche des mises à jour : Opti Monor, pilote AMD ou NVIDIA, Revo Uninstaller, Windows, et les autres logiciels avec winget.
# Chargé par Application.ps1, et relancé à part pour ne pas figer la fenêtre pendant que les sites répondent :
#   -Rechercher -Vers <fichier.json>    écrit ce qui a été trouvé
#   -Seulement OptiMonor, Pilote, Revo, Spicetify ou Winget : une seule source, le reste du fichier ne bouge pas
# Ce script lit seulement des pages : il ne télécharge et n'installe rien. Rien n'est envoyé aux sites, à part
# le modèle de la carte graphique à AMD et à NVIDIA.
param([switch]$Rechercher, [string]$Vers, [string]$Seulement)

$SiteRevo = 'https://www.revouninstaller.com/version-history/'
$SiteAmd = 'https://www.amd.com/en/support/downloads/drivers.html'
$ApiOptiMonor = 'https://api.github.com/repos/Monorxc/Opti-Monor/releases/latest'
$FichiersOptiMonor = 'https://github.com/Monorxc/Opti-Monor/releases/download/'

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

# Windows garde la fiche d'une carte retirée. Deux façons de savoir si elle est encore là : sa liste des cartes qui affichent, refaite à chaque
# démarrage et lue tout de suite ; ou celle des périphériques, plus lente, pour la carte d'un portable qui calcule sans être reliée à un écran.
function Read-CartesAffichees { [Lecteur]::CartesAffichees() }

function Read-CartesPresentes { try { Get-PnpDevice -Class Display -PresentOnly -ErrorAction SilentlyContinue | ForEach-Object { "$((Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Enum\$($_.InstanceId)" -ErrorAction SilentlyContinue).Driver)" -replace '^.*\\' } | Where-Object { $_ } } catch { } }
function Test-CartePresente($Cle) {
    if ($Cle.MatchingDeviceId -in @(Read-CartesAffichees)) { return $true }
    if ($null -eq $script:CartesPresentes) { $script:CartesPresentes = @(Read-CartesPresentes) }   # une seule fois : on ne change pas de carte sans éteindre le PC
    $Cle.PSChildName -in $script:CartesPresentes
}

# La carte graphique de jeu : une carte dédiée passe avant le circuit intégré au processeur. Chez Intel, ce sont les Arc A et B (A770, B580) ; « Arc 140V » est intégré.
function Test-CarteDediee($Cle) { (Get-MarqueCarte $Cle) -ne 'Autre' -or $Cle.DriverDesc -match '\bArc\b.* [AB]\d{3}' }
function Get-MarqueCarte($Cle) { if ($Cle.MatchingDeviceId -match 'VEN_10DE') { 'NVIDIA' } elseif ($Cle.MatchingDeviceId -match 'VEN_1002') { 'AMD' } else { 'Autre' } }
function Read-FichesCartes { [Lecteur]::FichesCartes() }
function Get-CarteGraphique {
    $cles = @(Read-FichesCartes | Where-Object { $_.DriverDesc -and $_.MatchingDeviceId -like 'PCI\*' } |
            Sort-Object @{ Expression = { Test-CarteDediee $_ }; Descending = $true }, @{ Expression = { ConvertTo-Memoire $_.'HardwareInformation.qwMemorySize' }; Descending = $true })
    if (-not $cles) { return }
    $cle = if ($cles.Count -gt 1) { $cles | Where-Object { Test-CartePresente $_ } | Select-Object -First 1 }
    if (-not $cle) { $cle = $cles[0] }
    $marque = Get-MarqueCarte $cle
    [pscustomobject]@{ Marque = $marque; Nom = $cle.DriverDesc; Memoire = ConvertTo-Memoire $cle.'HardwareInformation.qwMemorySize'; Version = Get-VersionPilote $marque $cle; Vega = $cle.MatchingDeviceId -match 'DEV_(15D8|15DD|15E7|1636|1638|164C)' }
}

# AMD : numéro du logiciel (26.12.1). NVIDIA : les cinq derniers chiffres de la version Windows (32.0.15.6094 = 560.94, et 32.0.16.142 = 601.42 :
# Windows enlève les zéros).
function Get-VersionPilote([string]$Marque, $Cle) {
    if ($Marque -eq 'AMD') { return "$($Cle.RadeonSoftwareVersion)" }
    $v = "$($Cle.DriverVersion)" -as [version]
    if ($Marque -eq 'NVIDIA' -and $v -and $v.Revision -ge 0) { $n = ($v.Build % 10) * 10000 + $v.Revision; return '{0}.{1:00}' -f [math]::Floor($n / 100), ($n % 100) }
    "$($Cle.DriverVersion)"
}

function Get-CarteMere {
    # Le registre répond tout de suite ; Win32_BaseBoard et les autres mettraient une seconde.
    $b = Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS' -ErrorAction SilentlyContinue
    $intel = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -ErrorAction SilentlyContinue).VendorIdentifier -eq 'GenuineIntel'
    $date = [datetime]::MinValue
    $lue = [datetime]::TryParseExact("$($b.BIOSReleaseDate)", 'MM/dd/yyyy', [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$date)
    [pscustomobject]@{ Marque = "$($b.BaseBoardManufacturer)".Trim(); Modele = "$($b.BaseBoardProduct)".Trim(); Bios = "$($b.BIOSVersion)".Trim(); Date = $(if ($lue) { $date }); Intel = $intel
        Pc = "$($b.SystemManufacturer)".Trim(); Produit = $(if ($b.SystemManufacturer -eq 'LENOVO' -and $b.SystemVersion) { "$($b.SystemVersion) ($($b.SystemProductName))" } else { "$($b.SystemProductName)".Trim() }) }   # Lenovo met un code à la place du nom
}

# PC de marque et portables : le BIOS vient de la marque du PC, et le nom de leur carte mère est un code interne.
$PagesMarques = [ordered]@{ '^(HP\b|Hewlett)' = 'https://support.hp.com/fr-fr/drivers'; 'Dell|Alienware' = 'https://www.dell.com/support'; 'Lenovo' = 'https://pcsupport.lenovo.com'; '^(Acer|Gateway|Packard Bell)' = 'https://www.acer.com/fr-fr/support' }
function Test-NomPc($Carte) { $Carte.Produit -and "$($Carte.Pc) $($Carte.Produit)" -notmatch 'To Be Filled|System (manufacturer|Product)|Default string|O\.E\.M|Not Applicable' }
# Le nom à chercher sur le site du fabricant.
function Get-NomCarteMere($Carte) {
    if ((Test-NomPc $Carte) -and ($Carte.Modele -match '^MS-\w+$' -or ($PagesMarques.Keys | Where-Object { $Carte.Marque -match $_ }))) { return "$($Carte.Pc) $($Carte.Produit)" }
    "$($Carte.Marque) $($Carte.Modele)".Trim()
}

# Page officielle des BIOS de cette carte mère. ASRock, MSI et Gigabyte refusent la lecture par un programme :
# l'application ouvre la bonne page, et c'est à l'utilisateur de comparer.
function Get-PageBios($Carte) {
    $modele = $Carte.Modele
    foreach ($m in $PagesMarques.Keys) { if ($Carte.Marque -match $m) { return $PagesMarques[$m] } }
    if ($modele -match '^MS-\w+$') { return 'https://www.msi.com/support' }   # portable MSI
    if ($Carte.Marque -like '*ASRock*') { return "https://www.asrock.com/mb/$(if ($Carte.Intel) { 'Intel' } else { 'AMD' })/$([uri]::EscapeDataString(($modele -replace '/')))/index.asp#BIOS" }
    if ($Carte.Marque -like '*ASUS*') { return "https://www.asus.com/supportonly/$([uri]::EscapeDataString($modele))/helpdesk_bios/" }
    if ($Carte.Marque -like '*Micro-Star*' -or $Carte.Marque -like '*MSI*') { return "https://www.msi.com/Motherboard/$([uri]::EscapeDataString((($modele -replace '\s*\(.*\)').Trim() -replace '\s+', '-')))/support#bios" }
    if ($Carte.Marque -like '*Gigabyte*') { return "https://www.gigabyte.com/Search?kw=$([uri]::EscapeDataString($modele))" }
    "https://www.google.com/search?q=$([uri]::EscapeDataString("$(if (Test-NomPc $Carte) { "$($Carte.Pc) $($Carte.Produit)" } else { "$($Carte.Marque) $modele" }) BIOS"))"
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

# Pourquoi un site n'a pas répondu, en français de tous les jours. Sans point à la fin.
function Format-ErreurWeb($Erreur) {
    $e = $Erreur
    while ($e -and $e -isnot [Net.WebException]) { $e = $e.InnerException }
    if (-not $e) { return $Erreur.GetBaseException().Message.TrimEnd('.') }
    switch ("$($e.Status)") {
        { $_ -in 'NameResolutionFailure', 'ProxyNameResolutionFailure', 'ConnectFailure' } { return 'le site est injoignable, vérifie ta connexion à Internet' }
        { $_ -in 'Timeout', 'RequestCanceled' } { return 'le site ne répond pas' }
        'ProtocolError' {
            # Sans compte, GitHub répond à 60 demandes par heure et par connexion à Internet : vite atteint à plusieurs derrière la même box.
            if ([int]$e.Response.StatusCode -in 403, 429 -and $e.Response.ResponseUri.Host -eq 'api.github.com') { return 'GitHub a reçu trop de demandes depuis ta connexion, réessaie dans une heure' }
            return "le site a répondu par une erreur ($([int]$e.Response.StatusCode))"
        }
        { $_ -in 'TrustFailure', 'SecureChannelFailure' } { return 'la connexion sécurisée a échoué, vérifie la date et l''heure du PC' }
        default { return 'la connexion a été coupée' }
    }
}

# Les deux seuls points de contact avec Internet : les tests les remplacent.
function Get-Page([string]$Adresse) {
    $ProgressPreference = 'SilentlyContinue'   # sinon Windows dessine une barre que personne ne voit : 12 secondes de plus par recherche
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    try { (Invoke-WebRequest -Uri $Adresse -UseBasicParsing -TimeoutSec 20 -UserAgent 'OptiMonor/1.0').Content } catch { throw (Format-ErreurWeb $_.Exception) }
}

# Où mène une adresse, sans y aller.
function Get-Redirection([string]$Adresse) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $demande = [Net.WebRequest]::Create($Adresse)
    $demande.AllowAutoRedirect = $false; $demande.Timeout = 20000; $demande.UserAgent = 'OptiMonor/1.0'
    try { $reponse = $demande.GetResponse(); $reponse.Headers['Location']; $reponse.Dispose() } catch { throw (Format-ErreurWeb $_.Exception) }
}
# La page « latest » d'un projet mène à sa dernière version. GitHub ne la compte pas dans sa limite de 60 demandes par heure.
function Get-VersionGitHub([string]$Depot) {
    if ("$(Get-Redirection "https://github.com/$Depot/releases/latest")" -notmatch '/releases/tag/v?(\d+(?:\.\d+)+)$') { throw 'GitHub n''a pas donné de version' }
    $matches[1]
}

function Get-DernierAmd($Carte) {
    # Une page par carte ; le pilote est le même pour toutes les RX 5000 et plus, d'où la page de secours.
    $pages = @()
    if ($Carte.Nom -match 'RX\s*(\d)(\d{3})\s*(.*)$') {
        $modele = ("$($matches[1])$($matches[2]) $($matches[3])".Trim() -replace '\s+', '-').ToLower()
        $pages += "$SiteAmd/graphics/radeon-rx/radeon-rx-$($matches[1])000-series/amd-radeon-rx-$modele.html"
    }
    if ($Carte.Nom -match 'RX\s*\d{4}|Radeon\(TM\) Graphics|Radeon \d{3}M') { $pages += "$SiteAmd/graphics/radeon-rx/radeon-rx-7000-series/amd-radeon-rx-7900-xtx.html" }
    # Une RX 580 ou une puce Vega ont un pilote à part : les comparer aux autres proposerait une mise à jour qui n'existe pas.
    if ($Carte.Vega -or -not $pages) { return @{ Version = ''; Page = 'https://www.amd.com/fr/support/download/drivers.html' } }
    $muet = ''   # aucune page n'a pu être lue : le dire, plutôt que d'accuser la carte
    foreach ($page in $pages) {
        try { $texte = Get-Page $page } catch { $muet = $_.Exception.Message; continue }
        $muet = ''
        $m = [regex]::Match($texte, 'Adrenalin\s+(\d+\.\d+(?:\.\d+)?)[^<]{0,20}Recommended')
        if (-not $m.Success) { $m = [regex]::Match($texte, 'Adrenalin\s+(\d+\.\d+(?:\.\d+)?)') }
        if ($m.Success) { return @{ Version = $m.Groups[1].Value; Page = $page } }
    }
    throw $(if ($muet) { $muet } else { 'le site d''AMD n''a pas donné de version pour cette carte' })
}

function Get-DernierNvidia($Carte) {
    $nom = ($Carte.Nom -replace '^NVIDIA\s+').Trim()
    $liste = [xml](Get-Page 'https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3')
    $noms = @($nom, ($nom -replace '\s+\d+ ?GB\b' -replace '\s+with Max-Q Design'))   # la liste de NVIDIA ne connaît pas « GTX 1060 6GB », seulement « GTX 1060 »
    $produit = foreach ($n in $noms) { $liste.LookupValueSearch.LookupValues.LookupValue | Where-Object { ("$($_.Name)" -replace '^NVIDIA\s+').Trim() -eq $n } | Select-Object -Last 1 }
    $produit = @($produit)[0]
    if (-not $produit) { return @{ Version = ''; Page = 'https://www.nvidia.com/fr-fr/drivers/' } }   # carte absente de sa liste
    $adresse = 'https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup' +
    "&psid=$($produit.ParentID)&pfid=$($produit.Value)&osID=$(if ([Environment]::OSVersion.Version.Build -ge 22000) { 135 } else { 57 })&languageCode=1036&isWHQL=1&dch=1&sort1=0&numberOfResults=1"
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

# Empreinte : calculée par GitHub sur le fichier publié. L'application s'en sert pour vérifier qu'elle a reçu exactement le même.
function Get-DernierOptiMonor {
    $r = try { Get-Page $ApiOptiMonor | ConvertFrom-Json } catch {
        # Au moins le numéro et la page. Sans l'empreinte, l'application ne s'installe pas toute seule : elle propose le site.
        $panne = $_.Exception.GetBaseException().Message
        $v = try { Get-VersionGitHub 'Monorxc/Opti-Monor' } catch { throw $panne }
        return @{ Version = $v; Page = "https://github.com/Monorxc/Opti-Monor/releases/tag/v$v"; Fichier = ''; Empreinte = ''; Notes = '' }
    }
    if (-not $r.tag_name) { throw 'GitHub n''a pas donné de version' }
    $f = @($r.assets | Where-Object { $_.name -match '^Opti-Monor-[\d.]+\.zip$' -and "$($_.browser_download_url)".StartsWith($FichiersOptiMonor) })[0]
    @{ Version = "$($r.tag_name)".TrimStart('v'); Page = "$($r.html_url)"; Fichier = "$($f.browser_download_url)"; Empreinte = "$($f.digest)" -replace '^sha256:'; Notes = "$($r.body)" }
}

# Spicetify et sa boutique Marketplace, seulement s'ils sont sur ce PC.
function Test-Spicetify { Test-Path -LiteralPath $(if ($env:SPICETIFY_CONFIG) { $env:SPICETIFY_CONFIG } else { "$env:APPDATA\spicetify" }) }
function Get-DernierSpicetify { @{ Version = Get-VersionGitHub 'spicetify/cli'; Marketplace = Get-VersionGitHub 'spicetify/marketplace' } }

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
# Les outils rangés dans un dossier, sans installation : winget ne les met pas à jour, mais il connaît leur dernière version. Lesquels : d'après
# l'inventaire du PC (Outils.ps1). Pas encore fait : tous ceux du catalogue.
function Get-IdsPortables([string]$Inventaire) {
    $lu = try { [IO.File]::ReadAllText($Inventaire) | ConvertFrom-Json } catch { }
    foreach ($o in (Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Outils.psd1')).Categories.Outils) {
        if (-not $o.Winget -or $o.Cle -eq 'Spicetify') { continue }
        $copie = @($lu.($o.Cle))[0]
        if (-not $lu -or ($copie -and -not $copie.Installe -and "$($copie.Fichier)" -notlike '*\WinGet\Packages\*')) { @($o.Winget)[0] }
    }
}
function Get-VersionsWinget([string[]]$Ids) {
    $r = [ordered]@{}
    foreach ($id in $Ids) {
        foreach ($l in @(winget.exe search --id $id --exact --source winget --accept-source-agreements --disable-interactivity)) { if ($l -match "\s$([regex]::Escape($id))\s+(\d\S*)") { $r[$id] = $matches[1]; break } }
    }
    $r
}
# Index = la date de la liste de winget. Elle ne se rafraîchit plus quand Windows Update est bloqué. Connues = identifiant -> dernière version.
function Get-MajWinget {
    if (-not (Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue)) { throw 'winget n''est pas sur ce PC' }
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    $liste = @(ConvertFrom-TableWinget @(winget.exe upgrade --source winget --accept-source-agreements --disable-interactivity))
    $code = '{0:X8}' -f $LASTEXITCODE
    if (-not $liste -and $code -notin '00000000', '8A150014', '8A15002B') { throw "winget n'a pas répondu, code $code" }   # les deux derniers : rien à mettre à jour
    $paquet = Get-AppxPackage -Name Microsoft.Winget.Source | Sort-Object { [version]$_.Version } | Select-Object -Last 1
    @{ Liste = $liste; Connues = Get-VersionsWinget (Get-IdsPortables $(if ($Vers) { Join-Path (Split-Path $Vers) 'outils.json' })); Index = $(if ("$($paquet.Version)" -match '^(\d{4})\.(\d{1,2})(\d{2})\.') { '{0}-{1:00}-{2}' -f $matches[1], [int]$matches[2], $matches[3] }) }
}

function Get-DerniereWindows {
    $date = (New-Object -ComObject Microsoft.Update.AutoUpdate).Results.LastInstallationSuccessDate
    @{ Installee = $(if ($date) { $date.ToString('s') }) }
}

function Search-MisesAJour([string]$Seulement) {
    $carte = Get-CarteGraphique
    $r = [ordered]@{}
    if (-not $Seulement) { $r.Date = (Get-Date).ToString('s') }
    $sources = [ordered]@{ OptiMonor = { Get-DernierOptiMonor }; Revo = { Get-DernierRevo }; Windows = { Get-DerniereWindows }; Winget = { Get-MajWinget } }
    if (Test-Spicetify) { $sources.Spicetify = { Get-DernierSpicetify } }
    if ($carte.Marque -eq 'AMD') { $sources.Pilote = { Get-DernierAmd $carte } }
    elseif ($carte.Marque -eq 'NVIDIA') { $sources.Pilote = { Get-DernierNvidia $carte } }
    foreach ($nom in @($sources.Keys | Where-Object { -not $Seulement -or $_ -eq $Seulement })) { $r[$nom] = try { & $sources[$nom] } catch { @{ Erreur = $_.Exception.GetBaseException().Message } } }
    if ($r.Pilote) { $r.Pilote.Carte = $carte.Nom }   # la version trouvée pour une carte ne vaut rien pour la suivante
    # Aucun site n'a répondu : le PC n'est sans doute pas connecté. Sans date, la recherche sera refaite.
    if (Test-SitesMuets $r) { $r.Remove('Date') }
    $r
}

# $Maj : ce que Search-MisesAJour a trouvé, ou le fichier relu.
function Test-SitesMuets($Maj) { [bool]($Maj.OptiMonor.Erreur -and $Maj.Revo.Erreur -and (-not $Maj.Pilote -or $Maj.Pilote.Erreur)) }

# Une seule source cherchée : les autres, et la date de la dernière recherche complète, restent. Une source qui n'a pas répondu garde ce
# qu'on savait d'elle, avec son erreur : une coupure d'Internet ne fait pas oublier les mises à jour déjà trouvées.
function Join-MisesAJour($Avant, $Trouve) {
    $r = [ordered]@{}
    foreach ($p in $Avant.PSObject.Properties) { $r[$p.Name] = $p.Value }
    foreach ($nom in $Trouve.Keys) {
        $t = $Trouve[$nom]; $su = $r[$nom]
        if ($t.Erreur -and $su -and "$($su.Carte)" -eq "$($t.Carte)") {
            $t = [ordered]@{}
            foreach ($p in $su.PSObject.Properties) { $t[$p.Name] = $p.Value }
            $t.Erreur = $Trouve[$nom].Erreur
        }
        if ($nom -eq 'OptiMonor' -and -not $t.Empreinte -and $su.Empreinte -and "$($su.Version)" -eq "$($t.Version)") { $t = $su }   # la même version, dont on savait déjà tout
        $r[$nom] = $t
    }
    $r
}

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
if ($Rechercher -and $Vers) {
    if (-not ('Lecteur' -as [type])) { Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Lanceur\Lecteur.cs'))) }   # déjà dans Opti Monor.exe, mais la recherche tourne à part
    $trouve = Search-MisesAJour $Seulement
    $avant = if (Test-Path -LiteralPath $Vers) { try { Get-Content -LiteralPath $Vers -Raw -Encoding UTF8 | ConvertFrom-Json } catch { } }
    if ($avant -and -not $Seulement -and -not $trouve.Contains('Pilote')) { $avant.PSObject.Properties.Remove('Pilote') }   # une carte AMD ou NVIDIA remplacée par une autre
    $trouve = Join-MisesAJour $avant $trouve
    ConvertTo-Json -InputObject $trouve -Depth 5 | Set-Content -LiteralPath "$Vers.tmp" -Encoding UTF8
    Move-Item -LiteralPath "$Vers.tmp" -Destination $Vers -Force
}
