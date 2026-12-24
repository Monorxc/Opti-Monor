# Mode jeu réversible. Utilise les fichiers .bat, et Config.psd1 pour les réglages.
# Aucun type de démarrage de service n'est modifié : un redémarrage du PC suffit
# toujours à revenir à l'état normal.
param(
    [ValidateSet('Simulation', 'Jeu', 'Restaurer', 'RestaurerServices', 'Lanceur', 'Fermer')]
    [string]$Action = 'Simulation',
    [string]$Lanceur,   # Id d'un lanceur de Config.psd1 : les services des autres sont arrêtés
    [string]$Fermer,    # Noms séparés par | : ferme seulement ceux-là. Sans ce choix, toute la liste sauf les lignes Garder
    [string]$Rouvrir,   # Noms séparés par | : rouvre seulement ceux-là. Sans ce choix, tous
    [string]$Taches,    # Clés de Get-Taches séparées par | : ferme seulement celles-là. Sans ce choix, ce que les applis fermées avaient ouvert
    [string]$Laisser,   # Services séparés par | : laissés en marche
    [string]$Rapport,   # Fichier où écrire ce qui a été fait, pour la fenêtre de l'application
    [switch]$SansPause
)

$ErrorActionPreference = 'Stop'
$FichierConfig = Join-Path $PSScriptRoot 'Config.psd1'
$FichierEtat = Join-Path $PSScriptRoot 'etat.json'
$FichierJournal = Join-Path $PSScriptRoot 'journal.txt'   # compte rendu du dernier mode jeu
$DossierOptiMonor = $PSScriptRoot                          # rien de ce qui est ici n'est une tâche à fermer

# Garde-fou : jamais arrêtés, même si quelqu'un les ajoute dans Config.psd1.
$ServicesProteges = @(
    # Cœur de Windows
    'RpcSs', 'RpcEptMapper', 'DcomLaunch', 'LSM', 'SamSs', 'Power', 'PlugPlay', 'ProfSvc', 'UserManager',
    'BrokerInfrastructure', 'SystemEventsBroker', 'TimeBrokerSvc', 'CoreMessagingRegistrar', 'EventLog',
    'EventSystem', 'SENS', 'Winmgmt', 'Schedule', 'CryptSvc', 'gpsvc', 'StateRepository', 'camsvc', 'Appinfo',
    'TextInputManagementService', 'TrustedInstaller', 'msiserver', 'Themes', 'FontCache', 'WpnUserService',
    'seclogon', 'StorSvc',
    # Son, affichage, périphériques
    'Audiosrv', 'AudioEndpointBuilder', 'hidserv', 'DeviceInstall', 'DeviceAssociationService',
    'DispBrokerDesktopSvc', 'DisplayEnhancementService', 'GameInputSvc',
    # Réseau
    'Dhcp', 'Dnscache', 'nsi', 'netprofm', 'NlaSvc', 'Wcmsvc', 'WinHttpAutoProxySvc', 'NcbService',
    'WlanSvc', 'LanmanWorkstation',
    # Sécurité
    'BFE', 'mpssvc', 'WinDefend', 'WdNisSvc', 'MDCoreSvc', 'Sense', 'wscsvc', 'SecurityHealthService',
    'webthreatdefsvc', 'webthreatdefusersvc',
    # Connexion aux comptes et jeux Xbox / Microsoft Store
    'KeyIso', 'VaultSvc', 'TokenBroker', 'wlidsvc', 'ClipSVC', 'LicenseManager', 'AppXSvc',
    'GamingServices', 'GamingServicesNet', 'XblAuthManager', 'XblGameSave', 'XboxNetApiSvc', 'XboxGipSvc'
)

# Le code qui parle à Windows est dans Programmes.cs. Il est déjà compilé dans Opti Monor.exe ; lancé sans l'application (les fichiers .bat), ce script le compile.
if (-not ('ProgrammesOuverts' -as [type])) { Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Application\Lanceur\Programmes.cs'))) }

# ------------------------------------------------------------------ Outils ------

# Ce qui s'affiche ici, dans la langue de l'application. Le compte rendu reste en français : l'application le traduit elle-même.
function Convert-Affichage([string]$Texte) {
    if (-not $script:LangueLue) { return $Texte }
    $lu = [Langue]::Lire($Texte)
    if ($lu -ceq $Texte -and $Texte -match '^(.+)( \([^()]*\).*)$') { $lu = "$([Langue]::Lire($matches[1]))$($matches[2])" }   # un nom, puis son détail entre parenthèses
    $lu -replace '(?<=\d )([KMG])o\b', '$1B' -replace ' : ', ': '
}
function Write-Titre([string]$Texte) { Write-Host "`n== $(Convert-Affichage $Texte)" -ForegroundColor Cyan }
function Write-Ok([string]$Texte) { Write-Host "  [OK] $(Convert-Affichage $Texte)" -ForegroundColor Green }
function Write-Info([string]$Texte) { Write-Host "  [--] $(Convert-Affichage $Texte)" -ForegroundColor DarkGray }
function Write-Alerte([string]$Texte) { Write-Host "  [!]  $(Convert-Affichage $Texte)" -ForegroundColor Yellow }

# Le compte Administrateur d'origine de Windows : tout s'y lance en administrateur, il n'y a pas d'autre façon.
function Test-ToujoursAdmin {
    "$([Security.Principal.WindowsIdentity]::GetCurrent().User)" -like '*-500' -and (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' -ErrorAction SilentlyContinue).FilterAdministratorToken -ne 1
}

function Test-Admin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-Demarrage { (Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToUniversalTime() }

function Get-RamUtilisee {
    $os = Get-CimInstance Win32_OperatingSystem
    [math]::Round(($os.TotalVisibleMemorySize - $os.FreePhysicalMemory) / 1MB, 1)
}

function Start-Eleve([string]$ActionEleve, [switch]$Attendre) {
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -Action {1}' -f $PSCommandPath, $ActionEleve
    if ($Lanceur) { $arguments += " -Lanceur $Lanceur" }
    if ($SansPause) { $arguments += ' -SansPause' }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $arguments -Wait:$Attendre
}

# ------------------------------------------------------------------- Bilan ------

# Ce qui a été fait, appli par appli, tâche par tâche et service par service. Pour un même service, le dernier résultat compte.
# Applis et Taches : fermee, forcee, gardee, revenue, refus, echec, rouverte, dejaouverte, laissee, introuvable.
# Services : pause, revenu, reste, refus, demarre, relance, plustard, echec.
$script:Bilan = @{ Applis = [ordered]@{}; Taches = [ordered]@{}; Services = [ordered]@{}; Avant = $null; Apres = $null; Erreur = $null }
function Add-Bilan([string]$Partie, [string]$Nom, [string]$Affichage, [string]$Resultat, [string]$Detail, [int]$Mo) {
    $script:Bilan[$Partie][$Nom] = [ordered]@{ Nom = $Nom; Affichage = $Affichage; Resultat = $Resultat; Detail = $Detail; Mo = $Mo }
}
# Une appli, ou un petit programme que l'application montre avec les tâches.
function Add-BilanAppli($Appli, [string]$Resultat, [string]$Detail) {
    $partie = if ($Appli.Tache -or ($Appli.Config.Relancer -eq $false -and -not $Appli.Lanceur)) { 'Taches' } else { 'Applis' }
    Add-Bilan $partie $Appli.Nom $Appli.Nom $Resultat $Detail $Appli.Mo
}
# Avec son type et le nom de son programme : l'application range ceux des autres logiciels avec les tâches.
function Add-BilanService($Service, [string]$Resultat, [string]$Detail) {
    Add-Bilan Services $Service.Nom $Service.Affichage $Resultat $Detail $Service.Mo
    $script:Bilan.Services[$Service.Nom].Type = "$($Service.Type)"
    $script:Bilan.Services[$Service.Nom].Programme = "$($Service.Programme)"
}
function Save-Bilan {
    if (-not $Rapport) { return }
    $b = $script:Bilan
    [ordered]@{ Applis = @($b.Applis.Values); Taches = @($b.Taches.Values); Services = @($b.Services.Values); Avant = $b.Avant; Apres = $b.Apres; Erreur = $b.Erreur } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $Rapport -Encoding UTF8
}

# -------------------------------------------------------------------- État ------

function Read-Etat {
    if (-not (Test-Path -LiteralPath $FichierEtat)) { return $null }
    try {
        $json = Get-Content -LiteralPath $FichierEtat -Raw -Encoding UTF8 | ConvertFrom-Json
        $demarrage = [datetime]::Parse($json.Demarrage, [Globalization.CultureInfo]::InvariantCulture, 'RoundtripKind')
    }
    catch [IO.IOException] { throw }
    catch { Move-Item -LiteralPath $FichierEtat -Destination "$FichierEtat.abime" -Force; return $null }   # abîmé par un arrêt brusque du PC : sans ça, le mode Jeu ne se lancerait plus
    [pscustomobject]@{
        MemeDemarrage = [math]::Abs(((Get-Demarrage) - $demarrage.ToUniversalTime()).TotalMinutes) -lt 5
        Services      = @($json.Services | Where-Object { $_ })
        Applis        = @($json.Applis | Where-Object { $_ })
    }
}

# Fusionne avec un état existant : relancer le mode jeu deux fois ne perd rien.
function Save-Etat($Services, $Applis) {
    $ancien = Read-Etat
    $listeServices = @($Services | Select-Object Nom, Modele, Affichage, Type, Programme)
    $listeApplis = @($Applis | Select-Object Nom, Processus, Chemin, Arguments, Cle, Tache)
    if ($ancien) {
        if ($ancien.MemeDemarrage) {
            $listeServices = @($ancien.Services) + @($listeServices | Where-Object { $_.Modele -notin $ancien.Services.Modele })
        }
        $listeApplis = @($ancien.Applis | Where-Object { $_.Nom -notin $listeApplis.Nom }) + $listeApplis
    }
    [pscustomobject]@{
        Demarrage = (Get-Demarrage).ToString('o')
        Services  = @($listeServices | Where-Object { $_ })
        Applis    = @($listeApplis | Where-Object { $_ })
    } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$FichierEtat.tmp" -Encoding UTF8
    # Poussé jusqu'au disque avant de prendre la place de l'ancien : un écran bleu en plein jeu ne fait pas perdre les applis à rouvrir.
    $flux = [IO.File]::Open("$FichierEtat.tmp", 'Open', 'ReadWrite'); try { $flux.Flush($true) } finally { $flux.Dispose() }
    Move-Item -LiteralPath "$FichierEtat.tmp" -Destination $FichierEtat -Force
}

# ------------------------------------------------------------------ Applis ------

$SessionActuelle = [Diagnostics.Process]::GetCurrentProcess().SessionId

# Les programmes ouverts, rangés par nom. À donner à Get-ProcessusAppli pour chercher plusieurs applis : redemander la liste à chacune prend du temps.
function Get-ProgrammesParNom {
    $table = @{}
    foreach ($p in Get-Process) { if ($table[$p.ProcessName]) { $table[$p.ProcessName] += @($p) } else { $table[$p.ProcessName] = @($p) } }
    $table
}

function Get-ProcessusAppli($Appli, $Ouverts) {
    $memeNom = if (-not $Ouverts) { Get-Process -Name $Appli.Processus -ErrorAction SilentlyContinue }
    else { foreach ($nom in $Appli.Processus) { if ([WildcardPattern]::ContainsWildcardCharacters($nom)) { $Ouverts.Keys | Where-Object { $_ -like $nom } | ForEach-Object { $Ouverts[$_] } } else { $Ouverts[$nom] } } }
    foreach ($p in $memeNom) {
        if (-not $p -or -not ($Appli.Systeme -or $p.SessionId -eq $SessionActuelle)) { continue }
        if ($Appli.Chemin) { $chemin = $p.Path; if (-not @($Appli.Chemin | Where-Object { $chemin -like $_ }).Count) { continue } }
        $p
    }
}

# Tout ce qu'on sait fermer et qui est ouvert : les applis, puis les lanceurs de jeux.
function Get-ApplisOuvertes($Config) {
    $lanceurs = foreach ($l in $Config.Lanceurs) { if ($l.Processus) { @{ Nom = "$(if ($l.Fenetre) { $l.Fenetre } else { $l.Nom })"; Processus = $l.Processus; Chemin = $l.Chemin; Arret = $l.Arret; Relancer = $false; Garder = $true; Lanceur = $l.Id } } }
    $ouverts = Get-ProgrammesParNom
    foreach ($appli in @($Config.Applis) + @($lanceurs) | Where-Object { $_ }) {
        $processus = @(Get-ProcessusAppli $appli $ouverts)
        if (-not $processus) { continue }
        $principal = $processus | Where-Object { $_.Path } | Sort-Object StartTime | Select-Object -First 1
        [pscustomobject]@{
            Nom       = $appli.Nom
            Processus = @($appli.Processus)
            Chemin    = $principal.Path
            Arguments = $appli.Arguments
            Mo        = [int](($processus | Measure-Object WorkingSet64 -Sum).Sum / 1MB)
            Ids       = [int[]]$processus.Id
            Lanceur   = $appli.Lanceur
            Config    = $appli
        }
    }
}

# Celles à fermer : le choix fait dans l'application, sinon toutes sauf les lignes « Garder » de Config.psd1.
function Select-AFermer($Applis) {
    if ($Fermer) { $noms = $Fermer -split '\|'; $Applis | Where-Object { $_.Nom -in $noms } }
    else { $Applis | Where-Object { -not $_.Config.Garder -and -not ($_.Config.Vpn -and (Test-VpnActif)) } }
}

# Un jeu lancé par Steam tourne. Un outil comme Wallpaper Engine compte aussi : l'application laisse alors Steam ouvert, sauf si on lui demande de le fermer.
function Test-JeuSteam { [bool](Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).RunningAppID }

# Ferme une appli de Get-ApplisOuvertes et note le résultat.
function Close-Appli($Appli) {
    $processus = @(Get-ProcessusAppli $Appli.Config)
    if (-not $processus) { Write-Ok "$($Appli.Nom), déjà fermée"; return Add-BilanAppli $Appli 'fermee' }
    if ($Appli.Config.Arret -and $Appli.Chemin) {
        try {
            Start-Process -FilePath $Appli.Chemin -ArgumentList $Appli.Config.Arret
            $limite = (Get-Date).AddSeconds(15)
            while ((Get-Date) -lt $limite -and @(Get-ProcessusAppli $Appli.Config).Count) { Start-Sleep -Milliseconds 300 }
        }
        catch { }
        $processus = @(Get-ProcessusAppli $Appli.Config)
        if (-not $processus) { Write-Ok "$($Appli.Nom) ($($Appli.Mo) Mo)"; return Add-BilanAppli $Appli 'fermee' }
    }
    # Rien à sauvegarder dans les petits programmes qu'on ne rouvre pas : inutile d'attendre.
    $secondes = if ($Appli.Config.Relancer -eq $false -and -not $Appli.Lanceur) { 1 } else { 6 }
    Write-Fermeture $Appli (Close-Processus $processus $secondes)
}
function Write-Fermeture($Appli, [string]$Resultat) {
    switch -Wildcard ($Resultat) {
        'fermee' { Write-Ok "$($Appli.Nom) ($($Appli.Mo) Mo)"; Add-BilanAppli $Appli 'fermee' }
        'forcee*' { Write-Ok "$($Appli.Nom) ($($Appli.Mo) Mo), fermée de force$($Resultat.Substring(6))"; Add-BilanAppli $Appli 'forcee' }
        'refus' { Write-Alerte "$($Appli.Nom) refuse de se fermer (travail non enregistré ?), laissée ouverte"; Add-BilanAppli $Appli 'refus' 'Refuse de se fermer (travail non enregistré ?) : laissé ouvert.' }
        default { Write-Alerte "$($Appli.Nom) : impossible à fermer"; Add-BilanAppli $Appli 'echec' 'Impossible à fermer.' }
    }
}

# Renvoie 'fermee', 'forcee (x processus sur y)', 'refus' ou 'echec'.
function Close-Processus([Diagnostics.Process[]]$Processus, [int]$Secondes = 6, [switch]$SansForcer) {
    if (-not [FinDeSession]::Demander([int[]]$Processus.Id)) { return 'refus' }
    $limite = (Get-Date).AddSeconds($Secondes)
    while ((Get-Date) -lt $limite -and @($Processus | Where-Object { -not $_.HasExited }).Count) { Start-Sleep -Milliseconds 250 }
    $restants = @($Processus | Where-Object { -not $_.HasExited })
    if (-not $restants) { return 'fermee' }
    if ($SansForcer) { return 'refus' }
    $restants | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 700
    if (@($restants | Where-Object { -not $_.HasExited }).Count) { 'echec' } else { "forcee ($($restants.Count) processus sur $($Processus.Count))" }
}

# Les applis laissées ouvertes, dont on laisse aussi les services. Avec l'application, c'est elle qui donne la liste (-Laisser).
function Get-ApplisGardees($Ouvertes, $AFermer) { if (-not $Taches) { @($Ouvertes | Where-Object { $_.Nom -notin $AFermer.Nom } | ForEach-Object { $_.Nom }) } }

function Test-AppliOuverte($Appli) { [bool](Get-Process -Name $Appli.Processus -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Appli.Chemin }) }

function Start-Appli($Appli) {
    $rate = { param($detail) Write-Alerte "$($Appli.Nom) : $detail"; Add-BilanAppli $Appli 'introuvable' "Pas rouvert : $detail." }
    if (Test-AppliOuverte $Appli) {
        Add-BilanAppli $Appli 'dejaouverte'
        return Write-Info "$($Appli.Nom) : déjà ouverte"
    }
    # Applis du Store : lancées par leur identifiant, pas par leur .exe
    if ($Appli.Chemin -match '\\WindowsApps\\([^_\\]+)_[^\\]*__([^\\]+)\\') {
        $famille = '{0}_{1}' -f $matches[1], $matches[2]
        $id = (Get-StartApps | Where-Object { $_.AppID -like "$famille!*" } | Select-Object -First 1).AppID
        if (-not $id) { return & $rate 'introuvable, à rouvrir à la main' }
        Start-Process "shell:AppsFolder\$id"
    }
    elseif ($Appli.Chemin -and (Test-Path -LiteralPath $Appli.Chemin)) {
        $options = @{ FilePath = $Appli.Chemin; WorkingDirectory = [WildcardPattern]::Escape((Split-Path $Appli.Chemin)) }
        if ($Appli.Arguments) { $options.ArgumentList = $Appli.Arguments }
        Start-Process @options
    }
    else { return & $rate 'introuvable (mise à jour ?), à rouvrir à la main' }
    Write-Ok "$($Appli.Nom) rouverte"
    Add-BilanAppli $Appli 'rouverte'
}

# ------------------------------------------------------------------ Tâches ------

# Les autres programmes ouverts dans ta session, un par ligne comme dans le Gestionnaire des tâches. Windows et Opti Monor n'y sont pas.
# Cle : son .exe, avec l'appli de Config.psd1 qui l'a ouvert s'il y en a une (Parent). Garde : pilote, antivirus... à laisser.
# Fenetre : il a une fenêtre, donc peut-être un travail en cours.
function Get-Taches($Config, $Ouvertes) {
    $session = $SessionActuelle
    $tous = @{}; $connus = @{}; $groupes = [ordered]@{}
    foreach ($p in Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, ExecutablePath, CommandLine, SessionId, CreationDate, WorkingSetSize) { $tous[[int]$p.ProcessId] = $p }
    foreach ($a in $Ouvertes) { foreach ($id in $a.Ids) { $connus[$id] = $a } }
    $fenetres = [ProgrammesOuverts]::AvecFenetre()
    foreach ($p in $tous.Values | Sort-Object CreationDate) {
        $id = [int]$p.ProcessId
        if ($p.SessionId -ne $session -or $connus[$id] -or $id -eq $PID) { continue }
        $chemin = if ($p.ExecutablePath) { $p.ExecutablePath } else { [ProgrammesOuverts]::Chemin($id) }
        if (-not $chemin -or $chemin -like "$env:SystemRoot\*" -or $chemin.StartsWith("$DossierOptiMonor\", 'OrdinalIgnoreCase')) { continue }
        $exe = Split-Path $chemin -Leaf
        if ($exe -in 'msedgewebview2.exe', 'TrayCompact.exe', 'Opti Monor.exe' -or $chemin -like '*\Windows Defender\*') { continue }   # le premier affiche le contenu d'autres applis

        $appli = $null; $enfant = $p
        for ($n = 0; $n -lt 8 -and -not $appli; $n++) {
            $pere = $tous[[int]$enfant.ParentProcessId]
            if (-not $pere -or $pere.CreationDate -gt $enfant.CreationDate) { break }   # un autre programme a repris le numéro du père
            $appli = $connus[[int]$pere.ProcessId]; $enfant = $pere
        }
        $cle = if ($appli) { "$exe ($($appli.Nom))" } else { $exe }
        $t = $groupes[$cle]
        if (-not $t) {
            $infos = try { [Diagnostics.FileVersionInfo]::GetVersionInfo($chemin) } catch { }   # remplacé par une mise à jour pendant qu'il tourne
            $nom = "$($infos.FileDescription)".Trim(); if (-not $nom) { $nom = $exe }
            if ($nom -like 'Opti Monor*') { continue }
            if ($nom -in @($Ouvertes.Nom) + @($groupes.Values.Nom)) { $nom = "$nom ($exe)" }
            if ($nom -in @($groupes.Values.Nom)) { $nom = $cle }
            $court = [IO.Path]::GetFileNameWithoutExtension($exe); $editeur = "$($infos.CompanyName)".Trim()
            $ligne = "$($p.CommandLine)"
            $t = $groupes[$cle] = [pscustomobject]@{
                Cle = $cle; Nom = $nom -replace '\|', '-'; Exe = $exe; Processus = @($court); Chemin = $chemin; Mo = 0; Octets = [long]0; Nombre = 0; Ids = @(); Tache = $true; Config = @{}
                Arguments = if ($ligne.StartsWith($chemin, 'OrdinalIgnoreCase')) { $ligne.Substring($chemin.Length).Trim() } else { ($ligne -replace '^\s*("[^"]*"|\S+)').Trim() }
                Parent = $appli.Nom; Lanceur = $appli.Lanceur; Fenetre = $false
                Garde = [bool]($Config.ServicesTiersAGarder | Where-Object { $court -like $_ -or $nom -like $_ -or $editeur -like $_ })
            }
        }
        $t.Ids += $id; $t.Nombre++; $t.Octets += $p.WorkingSetSize; $t.Mo = [int]($t.Octets / 1MB)
        if ($id -in $fenetres) { $t.Fenetre = $true }
    }
    $groupes.Values
}

# Ce qui est ouvert, en une fois : pour la fenêtre de l'application.
function Read-Ouverts($Config, [bool]$AvecTaches) {
    $lu = @{ Applis = @(Get-ApplisOuvertes $Config); Taches = @() }
    if ($AvecTaches) { $lu.Taches = @(Get-Taches $Config $lu.Applis) }
    $lu
}

# Un programme de fond ouvert par une appli se ferme avec elle : node.exe avec ChatGPT, par exemple. Un jeu ne se ferme pas avec son lanceur.
function Test-SuitAppli($Tache, $Fermees) { $Tache.Parent -and $Tache.Parent -in $Fermees -and -not $Tache.Lanceur -and -not $Tache.Fenetre -and -not $Tache.Garde }
function Select-Taches($Liste, $Applis) {
    $cles = if ($Taches) { $Taches -split '\|' }
    foreach ($t in $Liste) { if (-not $t.Garde -and $(if ($Taches) { $t.Cle -in $cles } else { Test-SuitAppli $t @($Applis.Nom) })) { $t } }
}

# $Processus : ceux de la tâche, pris avant de fermer les applis. Avec une fenêtre, jamais de force : il y a peut-être un travail à enregistrer.
function Close-Tache($Tache, [Diagnostics.Process[]]$Processus) {
    $restants = @($Processus | Where-Object { $_ -and -not $_.HasExited })
    if (-not $restants) { Write-Ok "$($Tache.Nom), fermée avec son appli"; return Add-BilanAppli $Tache 'fermee' }
    Write-Fermeture $Tache (Close-Processus $restants $(if ($Tache.Fenetre) { 6 } else { 2 }) -SansForcer:$Tache.Fenetre)
}

# ---------------------------------------------------------------- Services ------

# Les services par utilisateur ont un suffixe qui change à chaque session : CDPUserSvc_87730
function Get-NomModele([string]$Nom) {
    if ($Nom -match '^(.+)_[0-9a-f]{4,}$' -and (Test-Path "HKLM:\SYSTEM\CurrentControlSet\Services\$($matches[1])")) { $matches[1] } else { $Nom }
}

function Get-ExeService([string]$Commande) {
    if ($Commande -match '^\s*"([^"]+)"' -or $Commande -match '^\s*(.+?\.exe)') { [Environment]::ExpandEnvironmentVariables($matches[1]) -replace '^\\\\\?\\', '' }
}

# Renvoie $null si le fichier du service est illisible : dans le doute, on n'y touche pas.
# $Lus : les fichiers déjà lus. Une grande partie des services partagent le même.
function Get-Editeur([string]$Commande, [hashtable]$Lus = @{}) {
    $exe = Get-ExeService $Commande
    if (-not $exe) { return $null }
    if (-not $Lus.ContainsKey($exe)) { $Lus[$exe] = if (Test-Path -LiteralPath $exe) { "$([Diagnostics.FileVersionInfo]::GetVersionInfo($exe).CompanyName)".Trim() } else { $null } }
    $Lus[$exe]
}

function Test-VpnActif {
    [bool]([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.Description -match 'Nord' -and $_.OperationalStatus -eq 'Up' })
}

# L'appli de Config.psd1 à qui appartient un service : par son nom (Services), ou parce que son programme est dans le dossier de l'appli (Chemin).
function Get-AppliService($Config, $Service) {
    $exe = Get-ExeService $Service.PathName
    foreach ($a in $Config.Applis) {
        if ($a.Services | Where-Object { $Service.Name -like $_ -or $Service.DisplayName -like $_ }) { return $a.Nom }
        if ($exe -and ($a.Chemin | Where-Object { $_ -and $exe -like $_ })) { return $a.Nom }
    }
}

# Renvoie tous les services en cours concernés, avec Raison remplie si on doit les laisser. Programme, Mo et Appli : pour ceux des autres logiciels.
# $Gardees : les applis qui restent ouvertes. Leurs services restent avec elles.
function Get-ServicesConcernes($Config, [string[]]$Gardees) {
    $vpn = Test-VpnActif
    $installation = [bool](Get-Process TiWorker, TrustedInstaller -ErrorAction SilentlyContinue)
    $editeurs = @{}

    $liste = @(foreach ($s in Get-CimInstance Win32_Service -Filter "State='Running'") {
        $modele = Get-NomModele $s.Name
        $raison = $null; $programme = ''; $mo = 0; $appli = ''; $affichage = $s.DisplayName
        if ($modele -in $ServicesProteges) { continue }
        elseif ($modele -in $Config.ServicesWindows) { $type = 'Windows' }
        elseif ($modele -in $Config.ServicesMiseAJour) {
            $type = 'Mise à jour'
            if ($installation) { $raison = 'une mise à jour Windows est en cours d''installation' }
        }
        else {
            $editeur = Get-Editeur $s.PathName $editeurs
            if ($null -eq $editeur -or $editeur -like '*Microsoft*') { continue }
            $type = 'Non Microsoft'
            $programme = Split-Path (Get-ExeService $s.PathName) -Leaf
            $mo = [int]((Get-Process -Id $s.ProcessId -ErrorAction SilentlyContinue).WorkingSet64 / 1MB)
            $garde = $Config.ServicesTiersAGarder | Where-Object { $s.Name -like $_ -or $s.DisplayName -like $_ -or $editeur -like $_ }
            if ($garde) { $raison = 'gardé (Config.psd1)' }
            elseif ($vpn -and $s.Name -like 'nord*') { $raison = 'VPN connecté' }
            $appli = "$(Get-AppliService $Config $s)"
            if (-not $raison -and $appli -and $appli -in $Gardees) { $raison = "$appli reste ouvert" }
            # Le service de Claude s'appelle aussi « Claude » : on les croirait pareils.
            if ($affichage -and $appli.IndexOf($affichage, [StringComparison]::OrdinalIgnoreCase) -ge 0) { $affichage = "$affichage (service en arrière-plan)" }
        }
        if (-not $raison -and $modele -in ($Laisser -split '\|')) { $raison = 'ton choix' }
        [pscustomobject]@{ Nom = $s.Name; Modele = $modele; Affichage = $affichage; Type = $type; Raison = $raison; Programme = $programme; Mo = $mo; Appli = $appli }
    })

    # Un service dont dépend un autre service qu'on garde n'est pas arrêté.
    $aArreter = @($liste | Where-Object { -not $_.Raison }).Nom
    foreach ($s in $liste | Where-Object { -not $_.Raison }) {
        $bloquants = @((Get-Service -Name $s.Nom).DependentServices | Where-Object { $_.Status -ne 'Stopped' -and $_.Name -notin $aArreter })
        if ($bloquants) { $s.Raison = "utilisé par $($bloquants.Name -join ', ')" }
    }
    $liste | Sort-Object Type, Nom
}

# ------------------------------------------------------- Lanceurs de jeux ------

# Services Windows non Microsoft liés à un lanceur de Config.psd1, avec l'Id de ce lanceur.
function Get-ServicesLanceurs($Config) {
    $editeurs = @{}
    foreach ($s in Get-CimInstance Win32_Service) {
        $editeur = $null; $lu = $false
        foreach ($l in $Config.Lanceurs) {
            $lie = [bool]($l.Services | Where-Object { $s.Name -like $_ -or $s.DisplayName -like $_ })
            if (-not $lie -and -not $lu) { $editeur = Get-Editeur $s.PathName $editeurs; $lu = $true }
            if (-not $lie -and $editeur -and $editeur -notlike '*Microsoft*') { $lie = [bool]($l.Services | Where-Object { $editeur -like $_ }) }
            if (-not $lie) { continue }
            # Partagé entre plusieurs lanceurs (EasyAntiCheat appartient à Epic mais sert partout) : jamais arrêté.
            $motifs = @($Config.Lanceurs.Services)
            $partage = [bool]($Config.ServicesTiersAGarder | Where-Object { $_ -notin $motifs } | Where-Object { $s.Name -like $_ -or $s.DisplayName -like $_ -or $editeur -like $_ })
            [pscustomobject]@{ Nom = $s.Name; Modele = $s.Name; Affichage = $s.DisplayName; Lanceur = $l.Id; Partage = $partage; EnMarche = $s.State -eq 'Running'; Desactive = $s.StartMode -eq 'Disabled' }
            break
        }
    }
}

function Test-Pilote([string]$Nom) {
    Add-Type -AssemblyName System.ServiceProcess
    try { [ServiceProcess.ServiceController]::new($Nom).Status -eq 'Running' } catch { $false }
}

# Ce qu'il faut arrêter et démarrer pour ne garder qu'un lanceur. Lecture seule, sans droits administrateur.
function Get-PlanLanceur($Config, [string]$Id) {
    $choisi = $Config.Lanceurs | Where-Object { $_.Id -eq $Id }
    $plan = @{ Nom = $choisi.Nom; Arreter = @(); Demarrer = @(); Alertes = @(); Services = @() }
    if (-not $choisi) { return $plan }
    $plan.Services = @(Get-ServicesLanceurs $Config)
    $plan.Arreter = @($plan.Services | Where-Object { $_.EnMarche -and -not $_.Partage -and $_.Lanceur -ne $Id })
    foreach ($s in $plan.Services | Where-Object { $_.Lanceur -eq $Id -and $_.Desactive }) { $plan.Alertes += "$($s.Affichage) est désactivé dans Windows : $($choisi.Nom) risque de ne pas démarrer." }
    if ($choisi.Pilote -and @($plan.Services | Where-Object { $_.Nom -in $choisi.Demarrer }) -and -not (Test-Pilote $choisi.Pilote)) {
        $plan.Alertes += "Le pilote anti-triche de $($choisi.Nom) n'est pas chargé : le jeu demandera un redémarrage du PC."
    }
    else { $plan.Demarrer = @($plan.Services | Where-Object { $_.Nom -in $choisi.Demarrer -and -not $_.EnMarche -and -not $_.Desactive }) }
    $plan
}

# À lancer en administrateur.
function Set-Lanceur($Plan) {
    Write-Titre "Services pour $($Plan.Nom)"
    if ($Plan.Arreter) { Stop-Services $Plan.Arreter }
    foreach ($s in $Plan.Demarrer) {
        try { Start-Service -Name $s.Nom -ErrorAction Stop; Write-Ok "$($s.Affichage) ($($s.Nom)) démarré"; Add-BilanService $s 'demarre' }
        catch { $m = $_.Exception.GetBaseException().Message; Write-Alerte "$($s.Affichage) ($($s.Nom)) : $m"; Add-BilanService $s 'refus' $m }
    }
    foreach ($a in $Plan.Alertes) { Write-Alerte $a }
    if (-not $Plan.Arreter -and -not $Plan.Demarrer) { Write-Info 'rien à changer' }
}

function Wait-Services([string[]]$Noms, [string]$Statut, [int]$Secondes = 15) {
    $limite = (Get-Date).AddSeconds($Secondes)
    while ((Get-Date) -lt $limite -and @(Get-Service -Name $Noms -ErrorAction SilentlyContinue | Where-Object { $_.Status -ne $Statut }).Count) {
        Start-Sleep -Milliseconds 300
    }
}

function Stop-Services($Services) {
    $erreurs = @{}
    foreach ($s in $Services) {
        try {
            $service = Get-Service -Name $s.Nom
            if ($service.Status -ne 'Stopped') { $service.Stop() }
        }
        catch { $erreurs[$s.Nom] = $_.Exception.GetBaseException().Message }
    }
    # Inutile d'attendre ceux qui ont refusé l'ordre.
    $attendus = @($Services.Nom | Where-Object { -not $erreurs[$_] })
    if ($attendus) { Wait-Services $attendus 'Stopped' }
    $arretes = @(Get-Service -Name $Services.Nom -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Stopped' }).Name
    Start-Sleep -Seconds 3   # laisse le temps à Windows de relancer ceux qu'il veut garder
    foreach ($s in $Services) {
        $statut = (Get-Service -Name $s.Nom -ErrorAction SilentlyContinue).Status
        if ($statut -in $null, 'Stopped') { Write-Ok "$($s.Affichage) ($($s.Nom))"; Add-BilanService $s 'pause' }
        elseif ($erreurs[$s.Nom]) { Write-Alerte "$($s.Affichage) ($($s.Nom)) : $($erreurs[$s.Nom])"; Add-BilanService $s 'refus' $erreurs[$s.Nom] }
        elseif ($s.Nom -in $arretes) { Write-Info "$($s.Affichage) ($($s.Nom)) : arrêté, puis relancé par Windows"; Add-BilanService $s 'revenu' }
        else { Write-Info "$($s.Affichage) ($($s.Nom)) : ne s'est pas arrêté"; Add-BilanService $s 'reste' }
    }
}

function Resolve-Service($Sauvegarde) {
    $service = Get-Service -Name $Sauvegarde.Nom -ErrorAction SilentlyContinue
    if (-not $service -and $Sauvegarde.Nom -ne $Sauvegarde.Modele) {
        $service = Get-Service -Name "$($Sauvegarde.Modele)_*" -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    $service
}

function Restore-Services($Sauvegardes) {
    $services = @($Sauvegardes | ForEach-Object { Resolve-Service $_ } | Where-Object { $_ -and $_.StartType -ne 'Disabled' })   # désactivé entre-temps : il reste coupé
    foreach ($service in $services) {
        try { if ($service.Status -ne 'Running') { $service.Start() } } catch { }
    }
    if ($services) { Wait-Services $services.Name 'Running' }
    foreach ($service in $services) {
        $service.Refresh()
        if ($service.Status -eq 'Running') { Write-Ok "$($service.DisplayName) ($($service.Name))" }
        elseif ($service.StartType -eq 'Automatic') { Write-Alerte "$($service.DisplayName) ($($service.Name)) : pas redémarré" }
        else { Write-Info "$($service.DisplayName) ($($service.Name)) : Windows le relancera quand il en aura besoin" }
    }
}

# Tout ce qui tourne encore, écrit dans le journal seulement.
function Add-ProcessusRestants {
    $services = Get-CimInstance Win32_Service -Filter "State='Running'" | Group-Object ProcessId -AsHashTable -AsString
    $table = Get-Process | Where-Object { $_.Id -gt 4 } | Sort-Object WorkingSet64 -Descending | ForEach-Object {
        [pscustomobject]@{ Mo = [int]($_.WorkingSet64 / 1MB); Processus = $_.Name; Services = $services["$($_.Id)"].Name -join ', ' }
    } | Format-Table -AutoSize -Wrap | Out-String -Width 180
    Add-Content -LiteralPath $FichierJournal -Encoding UTF8 -Value "`r`n== Processus encore ouverts`r`n$($table.Trim())"
}

# ----------------------------------------------------------------- Actions ------

function Invoke-Simulation {
    $config = Import-PowerShellDataFile -LiteralPath $FichierConfig
    Write-Host (Convert-Affichage 'SIMULATION : rien n''est fermé ni arrêté.') -ForegroundColor Magenta
    $ouvertes = @(Get-ApplisOuvertes $config)
    $aFermer = @(Select-AFermer $ouvertes)
    Write-Titre 'Applis qui seraient fermées'
    foreach ($a in $aFermer) { Write-Ok "$($a.Nom) ($($a.Mo) Mo)" }
    $laissees = @($ouvertes | Where-Object { $_.Nom -notin $aFermer.Nom })
    if ($laissees) {
        Write-Titre 'Applis laissées ouvertes'
        foreach ($a in $laissees) { Write-Info "$($a.Nom) ($($a.Mo) Mo)" }
    }
    $liste = @(Get-Taches $config $ouvertes)
    $avecElles = @(Select-Taches $liste $aFermer)
    if ($avecElles) {
        Write-Titre 'Programmes ouverts par ces applis, fermés avec elles'
        foreach ($t in $avecElles) { Write-Ok "$($t.Nom) ($($t.Exe), $($t.Mo) Mo)" }
    }
    Write-Titre 'Autres programmes, laissés ouverts (l''application permet de les cocher)'
    foreach ($t in $liste | Where-Object { $_.Cle -notin $avecElles.Cle }) { Write-Info "$($t.Nom) ($($t.Exe), $($t.Mo) Mo)" }
    $services = @(Get-ServicesConcernes $config (Get-ApplisGardees $ouvertes $aFermer))
    Write-Titre 'Services qui seraient arrêtés'
    $services | Where-Object { -not $_.Raison } | ForEach-Object { Write-Ok "$($_.Affichage) ($($_.Nom)) - $(Convert-Affichage $_.Type)" }
    $plan = if ($Lanceur) { Get-PlanLanceur $config $Lanceur }
    if ($plan) {
        Write-Titre "Services des lanceurs, pour $($plan.Nom)"
        foreach ($s in $plan.Arreter) { Write-Ok "$($s.Affichage) ($($s.Nom)) serait arrêté" }
        foreach ($s in $plan.Demarrer) { Write-Ok "$($s.Affichage) ($($s.Nom)) serait démarré" }
        foreach ($a in $plan.Alertes) { Write-Alerte $a }
        if (-not $plan.Arreter -and -not $plan.Demarrer) { Write-Info 'rien à changer' }
    }
    Write-Titre 'Services laissés'
    $services | Where-Object { $_.Raison } | ForEach-Object { Write-Info "$($_.Affichage) ($($_.Nom)) : $(Convert-Affichage $_.Raison)" }
}

function Invoke-Jeu {
    if (-not (Test-Admin)) {
        try { Start-Eleve 'Jeu' } catch { Write-Alerte 'Autorisation administrateur refusée : rien n''a été changé.'; Wait-Touche }
        return
    }
    $config = Import-PowerShellDataFile -LiteralPath $FichierConfig
    $avant = Get-RamUtilisee
    $presentes = @(Get-ApplisOuvertes $config)
    $applis = @(Select-AFermer $presentes)
    $liste = @(Get-Taches $config $presentes)
    $aFermer = @(Select-Taches $liste $applis)
    $processus = @{}   # pris tout de suite : une fois son appli fermée, on ne saurait plus qui avait ouvert quoi
    foreach ($t in $aFermer) { $processus[$t.Cle] = @(Get-Process -Id $t.Ids -ErrorAction SilentlyContinue); foreach ($p in $processus[$t.Cle]) { try { [void]$p.Handle } catch { } } }
    $gardees = @(Get-ApplisGardees $presentes $applis)
    $services = @(Get-ServicesConcernes $config $gardees | Where-Object { -not $_.Raison })

    $plan = if ($Lanceur) { Get-PlanLanceur $config $Lanceur }

    # Sauvegarde AVANT de toucher à quoi que ce soit. Ce qu'une appli avait ouvert, elle le rouvrira elle-même.
    Save-Etat @($services + @($plan.Arreter) | Where-Object { $_ }) @(@($applis | Where-Object { $_.Config.Relancer -ne $false }) + @($aFermer | Where-Object { -not $_.Parent }))
    Start-Transcript -LiteralPath $FichierJournal -Force | Out-Null

    Write-Titre 'Fermeture des applis'
    if (-not $applis) { Write-Info 'aucune appli à fermer' }
    foreach ($a in $applis) { Close-Appli $a }
    foreach ($a in $presentes | Where-Object { $_.Nom -notin $applis.Nom }) { Write-Info "$($a.Nom) : laissée ouverte"; Add-BilanAppli $a 'gardee' }

    if ($aFermer) { Write-Titre 'Fermeture des tâches' }
    foreach ($t in $aFermer) { Close-Tache $t $processus[$t.Cle] }
    foreach ($t in $liste | Where-Object { $_.Cle -notin $aFermer.Cle }) { Add-BilanAppli $t 'gardee' }

    Write-Titre 'Arrêt des services'
    if ($services) { Stop-Services $services } else { Write-Info 'aucun service à arrêter' }

    # Certains sont relancés pendant que les autres s'arrêtent : on repasse une fois.
    $revenus = @(Get-ServicesConcernes $config $gardees | Where-Object { -not $_.Raison })
    if ($revenus) {
        Write-Titre 'Deuxième passage'
        Save-Etat $revenus @()   # l'un d'eux a pu démarrer après la première sauvegarde : il doit être relancé au retour, lui aussi
        Stop-Services $revenus
    }

    if ($plan) { Set-Lanceur $plan }

    $ouvertes = @(@($applis | Where-Object { Get-ProcessusAppli $_.Config }) + @($aFermer | Where-Object { -not $_.Parent -and (Test-AppliOuverte $_) }))
    if ($ouvertes) {
        Write-Titre 'Applis encore là'
        foreach ($a in $ouvertes) {
            Write-Info "$($a.Nom) : pas fermée, ou relancée par Windows"
            if (@($script:Bilan.Applis[$a.Nom], $script:Bilan.Taches[$a.Nom] | Where-Object { $_.Resultat -in 'fermee', 'forcee' })) { Add-BilanAppli $a 'revenue' }
        }
    }

    $script:Bilan.Avant = $avant
    $script:Bilan.Apres = Get-RamUtilisee
    Write-Host "`n$(Convert-Affichage ('Mode jeu activé. Mémoire utilisée : {0} Go -> {1} Go' -f $avant, $script:Bilan.Apres))" -ForegroundColor Green
    Write-Host (Convert-Affichage 'Pour tout remettre : "2 - RESTAURER.bat", ou redémarre simplement le PC.')
    Stop-Transcript | Out-Null
    Save-Bilan
    Add-ProcessusRestants
    Wait-Touche
}

# Changer de jeu sans refaire tout le Mode Jeu : seulement les services des lanceurs.
function Invoke-Lanceur {
    if (-not (Test-Admin)) { throw 'Droits administrateur nécessaires.' }
    $plan = Get-PlanLanceur (Import-PowerShellDataFile -LiteralPath $FichierConfig) $Lanceur
    $etat = Read-Etat
    if ($etat -and $etat.MemeDemarrage -and $plan.Arreter) { Save-Etat $plan.Arreter @() }   # relancés au retour en Bureautique
    Set-Lanceur $plan
}

# Ferme les lanceurs de jeux ou les applis choisis, sans rien d'autre. Sans droits administrateur.
function Invoke-Fermer {
    if (-not $Fermer) { return }
    $applis = @(Select-AFermer (Get-ApplisOuvertes (Import-PowerShellDataFile -LiteralPath $FichierConfig)))
    if (-not $applis) { return }
    Write-Titre 'Fermeture'
    foreach ($a in $applis) { Close-Appli $a }
}

function Invoke-Restaurer {
    $etat = Read-Etat
    if (-not $etat) { Write-Info 'Rien à restaurer : le mode jeu n''est pas activé.'; return Wait-Touche }

    # Sinon Brave, Claude, etc. seraient rouverts avec les droits administrateur.
    $uac = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA
    if ((Test-Admin) -and $uac -ne 0 -and -not (Test-ToujoursAdmin)) {
        $script:Bilan.Erreur = 'Lance ce fichier par un double-clic normal, pas en tant qu''administrateur. Rien n''a été changé.'
        Write-Alerte $script:Bilan.Erreur
        Save-Bilan
        return Wait-Touche
    }

    Write-Titre 'Services'
    if (-not $etat.MemeDemarrage) { Write-Ok 'le PC a redémarré depuis, Windows a déjà tout relancé' }
    elseif ($etat.Services) {
        try { Start-Eleve 'RestaurerServices' -Attendre }
        catch { $script:Bilan.Erreur = 'Autorisation administrateur refusée : rien n''a été changé.'; Write-Alerte $script:Bilan.Erreur; Save-Bilan; return Wait-Touche }
        foreach ($s in $etat.Services) {
            $service = Resolve-Service $s
            if (-not $service -or $service.StartType -eq 'Disabled') { continue }
            Add-BilanService ([pscustomobject]@{ Nom = $service.Name; Affichage = $service.DisplayName; Type = $s.Type; Programme = $s.Programme }) $(if ($service.Status -eq 'Running') { 'relance' } elseif ($service.StartType -eq 'Automatic') { 'echec' } else { 'plustard' })
        }
        $manquants = @($etat.Services | ForEach-Object { Resolve-Service $_ } | Where-Object { $_.Status -ne 'Running' -and $_.StartType -eq 'Automatic' })
        if ($manquants) { Write-Alerte "pas redémarrés : $($manquants.DisplayName -join ', '). Un redémarrage du PC règle ça." }
        else { Write-Ok 'services relancés' }
    }

    Write-Titre 'Applis'
    $noms = if ($Rouvrir) { $Rouvrir -split '\|' } else { $etat.Applis.Nom }
    foreach ($a in $etat.Applis) {
        if ($a.Nom -notin $noms) {
            if (-not (Test-AppliOuverte $a)) { Write-Info "$($a.Nom) : laissée fermée"; Add-BilanAppli $a 'laissee' }
            continue
        }
        try { Start-Appli $a } catch { Write-Alerte "$($a.Nom) : $($_.Exception.Message)"; Add-BilanAppli $a 'introuvable' $_.Exception.Message }
    }
    Invoke-Fermer

    Remove-Item -LiteralPath $FichierEtat   # même si un service n'est pas reparti, c'est dit dans le bilan : sinon l'application se croirait encore en mode Jeu
    Save-Bilan
    Write-Host "`n$(Convert-Affichage 'Restauration terminée.')" -ForegroundColor Green
    Wait-Touche
}

function Invoke-RestaurerServices {
    if (-not (Test-Admin)) { throw 'Droits administrateur nécessaires.' }
    Write-Titre 'Relance des services'
    Restore-Services (Read-Etat).Services
    Start-Sleep -Seconds 2
}

function Wait-Touche { if (-not $SansPause) { [void](Read-Host "`n$(Convert-Affichage 'Appuie sur Entrée pour fermer')") } }

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé pour les tests

# Personne ne voit cette fenêtre quand l'application la lance. Ouverte par un fichier .bat, elle parle comme l'application ; si la table manque, en français.
if (-not $SansPause) {
    try {
        if (-not ('Langue' -as [type])) { Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Application\Lanceur\Langue.cs'))) -ReferencedAssemblies System.Core }
        [Langue]::Choisir($PSScriptRoot); $script:LangueLue = [Langue]::Traduite
    }
    catch { }
}

try {
    $Host.UI.RawUI.WindowTitle = Convert-Affichage "Mode jeu - $Action"
    switch ($Action) {
        'Simulation' { Invoke-Simulation; Wait-Touche }
        'Jeu' { Invoke-Jeu }
        'Restaurer' { Invoke-Restaurer }
        'RestaurerServices' { Invoke-RestaurerServices }
        'Lanceur' { Invoke-Lanceur; Save-Bilan; Wait-Touche }
        'Fermer' { Invoke-Fermer; Save-Bilan; Wait-Touche }
    }
}
catch {
    $script:Bilan.Erreur = $_.Exception.Message
    Save-Bilan
    Write-Host "`n$(Convert-Affichage "ERREUR : $($_.Exception.Message)")" -ForegroundColor Red
    Write-Host (Convert-Affichage "Ligne $($_.InvocationInfo.ScriptLineNumber). En cas de doute, redémarre le PC : tout revient à la normale.")
    Wait-Touche
    exit 1
}
