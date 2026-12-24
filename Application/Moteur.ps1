# Moteur des réglages : lit l'état, change, et sait revenir à l'état d'origine.
# Chargé par Application.ps1, et relancé en administrateur pour les réglages qui l'exigent.
# Les listes sont des Id séparés par des virgules : -Activer Bluetooth,Impression
param(
    [string]$Activer,
    [string]$Desactiver,
    [string]$Retablir,
    [switch]$Bios,   # redémarre le PC directement dans son BIOS
    [string]$Sid,   # le compte Windows de la personne qui demande
    [string]$Catalogue = (Join-Path $PSScriptRoot 'Reglages.psd1'),
    [string]$Donnees = (Join-Path $PSScriptRoot 'Donnees'),
    [string]$RacineServices = 'HKLM:\SYSTEM\CurrentControlSet\Services'
)

$ErrorActionPreference = 'Stop'
$FichierSuivi = Join-Path $Donnees 'suivi.json'         # états d'origine, redémarrages en attente
$FichierResultat = Join-Path $Donnees 'resultat.json'   # compte rendu du dernier passage administrateur

# La lecture du registre est en C# (Lanceur\Lecteur.cs), déjà compilée dans Opti Monor.exe. Relancé en administrateur, ce script la compile.
if (-not $Bios -and -not ('Lecteur' -as [type])) { Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Lanceur\Lecteur.cs'))) }

# ---------------------------------------------------------------- Catalogue ------

# Dans l'application, les catalogues (.psd1) sont lus par Lanceur\Chargeur.cs : la commande de PowerShell met près d'un dixième de seconde à se réveiller.
if ('Chargeur' -as [type]) { function Import-PowerShellDataFile { [CmdletBinding()] param([string]$LiteralPath) [Chargeur]::Donnees($LiteralPath) } }

function Get-Catalogue {
    $contenu = Import-PowerShellDataFile -LiteralPath $Catalogue
    foreach ($groupe in $contenu.Groupes) {
        foreach ($r in $groupe.Reglages) {
            $r.Onglet = if ($groupe.Onglet) { $groupe.Onglet } else { 'OngletReglages' }
            # Sous HKCU, seule la partie « Policies » est réservée aux administrateurs.
            $r.Admin = [bool]($r.Services -or $r.Taches -or $r.Demarrage -or $r.Fonctions -or $r.Defender -or @($r.Registre | Where-Object { $_ -and ($_.Chemin -notlike 'HKCU:*' -or $_.Chemin -like 'HKCU:\Software\Policies\*') }))
        }
    }
    $contenu
}

function Get-Reglages { foreach ($g in (Get-Catalogue).Groupes) { foreach ($r in $g.Reglages) { $r } } }
# Un profil change ce réglage en passant d'un mode à l'autre. Pas ceux qui demandent un redémarrage, ni ceux qu'on choisit une fois pour toutes.
function Test-ReglageProfil($Reglage) { -not $Reglage.Redemarrage -and -not $Reglage.HorsProfil }

# Ce qu'un code reçu d'un ami peut changer : jamais ce qui protège le PC ou l'ouvre à d'autres.
function Test-ReglagePartage($Reglage) { (Test-ReglageProfil $Reglage) -and -not $Reglage.HorsPartage }

# ----------------------------------------------------------------- Fichiers ------

$script:Abimes = @()   # fichiers trouvés abîmés, à dire à la personne : @{ Fichier; Repris }

# Deux essais : un antivirus peut retenir le premier.
function Test-Ecriture([string]$Dossier) {
    $essai = Join-Path $Dossier "essai-$PID.tmp"
    foreach ($i in 1, 2) {
        try { [void][IO.Directory]::CreateDirectory($Dossier); [IO.File]::WriteAllText($essai, ''); [IO.File]::Delete($essai); return $true }
        catch { Start-Sleep -Milliseconds 300 }
    }
    $false
}
function New-DossierDonnees { if (-not (Test-Path -LiteralPath $Donnees)) { New-Item -ItemType Directory -Path $Donnees | Out-Null } }

# Écrit à côté, jusque sur le disque, puis échange : ni une coupure de courant ni un écran bleu ne peut abîmer le fichier.
# -Garder : la version d'avant reste à côté, en .bak. Pour ce que personne ne peut retrouver : profils, états d'origine, notes.
function Write-Json([string]$Fichier, $Contenu, [switch]$Garder) {
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Fichier))
    $flux = [IO.File]::Create("$Fichier.tmp")
    try {
        $plume = [IO.StreamWriter]::new($flux, [Text.UTF8Encoding]::new($true))
        $plume.Write((ConvertTo-Json -InputObject $Contenu -Depth 8))
        $plume.Flush()
        $flux.Flush($true)
    }
    finally { $flux.Dispose() }
    $copie = if ($Garder) { "$Fichier.bak" } else { [NullString]::Value }
    foreach ($essai in 1..6) {
        try {
            if ([IO.File]::Exists($Fichier)) { [IO.File]::Replace("$Fichier.tmp", $Fichier, $copie) } else { [IO.File]::Move("$Fichier.tmp", $Fichier) }
            return
        }
        catch { Start-Sleep -Milliseconds 80 }   # lu à cet instant par un autre programme
    }
    Move-Item -LiteralPath "$Fichier.tmp" -Destination $Fichier -Force   # un disque qui ne sait pas échanger deux fichiers
}

# Rien s'il manque ou s'il est illisible.
function Read-Json([string]$Fichier) { if ([IO.File]::Exists($Fichier)) { try { [IO.File]::ReadAllText($Fichier) | ConvertFrom-Json } catch { } } }

# Un fichier écrit avec -Garder. Occupé (antivirus, sauvegarde en ligne) : on attend un peu. Abîmé : mis de côté, et la version d'avant le remplace.
function Read-JsonGarde([string]$Fichier) {
    $abime = $false
    foreach ($f in $Fichier, "$Fichier.bak") {
        if (-not [IO.File]::Exists($f)) { continue }
        for ($i = 0; ; $i++) {
            try { $texte = [IO.File]::ReadAllText($f); break }
            catch { if ($i -ge 20) { throw "Le fichier $([IO.Path]::GetFileName($f)) est utilisé par un autre programme. Ferme-le, puis réessaie." }; Start-Sleep -Milliseconds 100 }
        }
        $lu = try { $texte | ConvertFrom-Json } catch { }
        if ($lu -is [Management.Automation.PSCustomObject]) {
            if ($abime) { $script:Abimes += @{ Fichier = $Fichier; Repris = $true }; try { [IO.File]::Copy($f, $Fichier) } catch { } }
            return $lu
        }
        if ($f -eq $Fichier) { $abime = $true; try { Move-Item -LiteralPath $Fichier -Destination "$Fichier.abime" -Force } catch { } }
    }
    if ($abime) { $script:Abimes += @{ Fichier = $Fichier; Repris = $false } }
}

# -------------------------------------------------------------------- Suivi ------

function ConvertTo-Table($Objet) {
    if ('Profils' -as [type]) { return [Profils]::EnTable($Objet) }
    $table = @{}
    if ($Objet) { foreach ($p in $Objet.PSObject.Properties) { $table[$p.Name] = $p.Value } }
    $table
}

function Read-Suivi {
    $json = Read-JsonGarde $FichierSuivi
    @{
        Origine     = ConvertTo-Table $json.Origine
        Redemarrage = ConvertTo-Table $json.Redemarrage
        Demarrage   = ConvertTo-Table $json.Demarrage   # dernière lecture de bcdedit (réservée aux administrateurs)
    }
}

# Ce qu'un programme lancé à part a écrit, en français, dans la langue de l'application.
function Read-Traduit($Lu) { if ('Langue' -as [type] -and [Langue]::Traduite) { [Chargeur]::Objet($Lu) } else { $Lu } }

# Lance un petit programme du dossier Lanceur et rend ses lignes. Ils sont à part pour qu'un plantage ne ferme pas l'application.
# $Sujet : ce qui est en cause s'il ne répond pas. Code 1 : le programme explique lui-même l'erreur.
function Invoke-Programme([string]$Nom, [string]$Arguments, [string]$Sujet, [int]$Delai = 6000) {
    $exe = Join-Path $PSScriptRoot "Lanceur\$Nom.exe"
    if (-not (Test-Path -LiteralPath $exe)) { throw "Il manque le fichier Application\Lanceur\$Nom.exe." }
    $p = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $exe; Arguments = $Arguments; UseShellExecute = $false; CreateNoWindow = $true; RedirectStandardOutput = $true; StandardOutputEncoding = [Text.Encoding]::UTF8 })
    try {
        $texte = $p.StandardOutput.ReadToEndAsync()
        if (-not $p.WaitForExit($Delai)) { $p.Kill(); throw "$Sujet ne répond pas." }
        if ($p.ExitCode -eq 1 -and $texte.Result.Trim()) { throw (Read-Traduit ($texte.Result.Trim() -replace "^ERREUR\t")) }
        if ($p.ExitCode) { throw "$Sujet a eu un problème. Redémarre le PC puis réessaie." }
        $texte.Result -split "\r?\n" | Where-Object { $_ }
    }
    finally { $p.Dispose() }
}

function Save-Suivi($Suivi) { Write-Json $FichierSuivi $Suivi -Garder }

# WMI peut être coupé ou abîmé sur un PC « optimisé » : le compteur de Windows, qui part de zéro au démarrage, le remplace.
function Get-HeureDemarrage {
    try { (Get-CimInstance Win32_OperatingSystem -Property LastBootUpTime -OperationTimeoutSec 5).LastBootUpTime.ToUniversalTime() }
    catch { [datetime]::UtcNow.AddSeconds(-[Diagnostics.Stopwatch]::GetTimestamp() / [Diagnostics.Stopwatch]::Frequency) }
}

function Test-MemeDemarrage([string]$Date) {
    $avant = [datetime]::Parse($Date, [Globalization.CultureInfo]::InvariantCulture, 'RoundtripKind').ToUniversalTime()
    [math]::Abs(((Get-HeureDemarrage) - $avant).TotalMinutes) -lt 5
}

# ----------------------------------------------------------------- Registre ------

# @{ Existe; Valeur; Type }. Lue directement : avec Get-Item, c'est dix fois plus long, et la fenêtre en lit plus de cent en s'ouvrant.
function Get-Valeur([string]$Chemin, [string]$Nom) { [Lecteur]::Valeur($Chemin, $Nom) }

function Set-Valeur([string]$Chemin, [string]$Nom, $Valeur, [string]$Type) {
    if ($null -eq $Valeur) {
        if ((Get-Valeur $Chemin $Nom).Existe) { Remove-ItemProperty -LiteralPath $Chemin -Name $Nom }
        return
    }
    if (-not (Test-Path -LiteralPath $Chemin)) { New-Item -Path $Chemin -Force | Out-Null }
    if (-not $Type) { $Type = if ($Valeur -is [string]) { 'String' } else { 'DWord' } }
    New-ItemProperty -LiteralPath $Chemin -Name $Nom -Value $Valeur -PropertyType $Type -Force | Out-Null
}

# ----------------------------------------------------------------- Services ------

$Demarrages = @{ Auto = 2; AutoDiffere = 2; Manuel = 3; Desactive = 4 }

# @{ Start; Differe }, ou rien si le service est absent de ce PC.
function Get-DemarrageService([string]$Nom) { [Lecteur]::Service($RacineServices, $Nom) }

function Set-DemarrageService([string]$Nom, [int]$Start, [int]$Differe) {
    if ($RacineServices -like 'HKLM:*') {
        $mode = switch ($Start) { 2 { if ($Differe) { 'delayed-auto' } else { 'auto' } } 3 { 'demand' } 4 { 'disabled' } }
        if ($mode) { & sc.exe config $Nom start= $mode | Out-Null }
    }
    # Les services par utilisateur (BluetoothUserService...) refusent parfois sc.exe : registre.
    if ((Get-DemarrageService $Nom).Start -ne $Start) { Set-Valeur "$RacineServices\$Nom" 'Start' $Start 'DWord' }
    if ((Get-DemarrageService $Nom).Start -ne $Start) { throw "le service $Nom n'a pas accepté le changement" }
}

# Le modèle et ses copies par session : BluetoothUserService, BluetoothUserService_87730
function Get-InstancesService([string]$Nom) {
    Get-Service -Name $Nom, "${Nom}_*" -ErrorAction SilentlyContinue | Where-Object { $_.Name -match "^$([regex]::Escape($Nom))(_[0-9a-f]+)?$" }
}

# Renvoie $true si le service est bien arrêté.
function Stop-ServiceReglage([string]$Nom) {
    foreach ($s in Get-InstancesService $Nom | Where-Object { $_.Status -ne 'Stopped' }) {
        try {
            Stop-Service -InputObject $s -Force -NoWait -WarningAction SilentlyContinue
            $s.WaitForStatus('Stopped', [timespan]::FromSeconds(10))
        }
        catch { return $false }
    }
    $true
}

# ------------------------------------------------------- Tâches planifiées ------

# $true si elle est activée, $false si elle est désactivée, rien si elle n'existe pas sur ce PC.
function Get-TachePlanifiee([string]$Chemin) { [Lecteur]::Tache($Chemin) }

function Set-TachePlanifiee([string]$Chemin, [bool]$Active) {
    $service = New-Object -ComObject Schedule.Service
    $service.Connect()
    try { $service.GetFolder((Split-Path $Chemin)).GetTask((Split-Path $Chemin -Leaf)).Enabled = $Active } catch { }   # protégée : c'est dit juste après
    if ((Get-TachePlanifiee $Chemin) -ne $Active) { throw "la tâche $(Split-Path $Chemin -Leaf) n'a pas accepté le changement" }
}

# ------------------------------------------------- Démarrage de Windows, fonctions ------

function Read-Bcd {
    $table = @{}
    $lignes = & bcdedit.exe /enum '{current}'
    if ($LASTEXITCODE) { throw 'bcdedit est illisible (droits administrateur ?)' }
    foreach ($ligne in $lignes) { if ($ligne -match '^(\w+)\s+(\S.*)$') { $table[$matches[1]] = $matches[2].Trim() } }
    $table
}

function Set-Bcd([string]$Nom, $Valeur) {
    $actuel = (Read-Bcd)[$Nom]
    if ("$actuel" -eq "$Valeur") { return }
    $sortie = if ($null -eq $Valeur) { & bcdedit.exe /deletevalue '{current}' $Nom } else { & bcdedit.exe /set '{current}' $Nom $Valeur }
    if ($LASTEXITCODE) { throw "bcdedit a refusé $Nom : $($sortie -join ' ')" }
}

function Get-Fonction([string]$Nom) {
    $f = Get-CimInstance Win32_OptionalFeature -Filter "Name='$Nom'"
    if ($f) { $f.InstallState -eq 1 }   # $null si la fonction n'existe pas sur cette édition
}

# Plusieurs d'un coup : Windows met presque aussi longtemps pour une que pour toutes.
function Get-Fonctions([string[]]$Noms) {
    $lues = @{}; foreach ($n in $Noms) { $lues[$n] = $null }
    Get-CimInstance Win32_OptionalFeature -Filter (@($Noms | ForEach-Object { "Name='$_'" }) -join ' OR ') | ForEach-Object { $lues[$_.Name] = $_.InstallState -eq 1 }
    $lues
}

function Set-Fonction([string]$Nom, [bool]$Active) {
    if ($Active) { Enable-WindowsOptionalFeature -Online -FeatureName $Nom -All -NoRestart -WarningAction SilentlyContinue | Out-Null }
    else { Disable-WindowsOptionalFeature -Online -FeatureName $Nom -NoRestart -WarningAction SilentlyContinue | Out-Null }
}

# L'application l'a demandé à Windows dès son départ (Lanceur\Chargeur.cs).
function Test-Hyperviseur {
    if ('Chargeur' -as [type]) { $lu = [Chargeur]::Hyperviseur(); if ($null -ne $lu) { return $lu } }
    (Get-CimInstance Win32_ComputerSystem -Property HypervisorPresent -OperationTimeoutSec 5).HypervisorPresent
}

# ----------------------------------------------------- Microsoft Defender ------
# La protection en temps réel ne se coupe par programme que si la « protection contre les falsifications » est déjà coupée dans Windows.
# Ses services (WinDefend...) sont protégés par Windows : rien ne peut les arrêter, c'est pourquoi on ne touche qu'à la protection en temps réel.

# État lu dans Windows. Microsoft = $true seulement si Defender est l'antivirus principal (pas en retrait derrière un autre). Les tests la remplacent.
function Read-DefenderReel {
    try {
        $s = Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus -OperationTimeoutSec 5 -ErrorAction Stop
        @{ Present = $true; RealTime = [bool]$s.RealTimeProtectionEnabled; Tamper = [bool]$s.IsTamperProtected; Microsoft = ("$($s.AMRunningMode)" -eq 'Normal') }
    }
    catch { @{ Present = $false; RealTime = $false; Tamper = $false; Microsoft = $false } }
}

# Lu une fois toutes les 3 s au plus : la fenêtre en appelle beaucoup, et un vrai changement passe par une relance administrateur (bien plus longue).
$script:DefenderCache = $null
function Get-DefenderReel {
    if (-not $script:DefenderCache -or ([datetime]::Now - $script:DefenderCache.Quand).TotalSeconds -gt 3) {
        $v = try { Read-DefenderReel } catch { @{ Present = $false; RealTime = $false; Tamper = $false; Microsoft = $false } }
        $v.Quand = [datetime]::Now; $script:DefenderCache = $v
    }
    $script:DefenderCache
}
function Reset-DefenderCache { $script:DefenderCache = $null }

# Allume ou coupe la protection en temps réel. Les tests la remplacent pour ne jamais toucher au vrai Defender.
function Set-DefenderTempsReel([bool]$Actif) { Set-MpPreference -DisableRealtimeMonitoring (-not $Actif) -ErrorAction Stop }

# Active, Desactive, Verrouille (protégé par Windows ou par un autre antivirus : rien à faire ici) ou Absent.
function Get-EtatDefender {
    $r = Get-DefenderReel
    if (-not $r.Present) { 'Absent' }
    elseif ($r.Tamper -or -not $r.Microsoft) { 'Verrouille' }
    elseif ($r.RealTime) { 'Active' } else { 'Desactive' }
}

# ---------------------------------------------------------- État d'un réglage ------

# Un autre réglage de Windows peut couper celui-ci, quelle que soit sa propre valeur.
function Test-CoupeAilleurs($Reglage) { [Lecteur]::CoupeAilleurs($Reglage) }

# Active, Desactive, Partiel, Inconnu, Absent (rien de tout ça sur ce PC) ou Verrouille.
function Get-EtatReglage($Reglage, $Suivi) {
    if ($Reglage.Defender) { return Get-EtatDefender }
    $etat = [Lecteur]::Etat($Reglage, $Suivi.Demarrage, $RacineServices)
    if ($etat -ne 'Hyperviseur') { $etat } elseif (Test-Hyperviseur) { 'Active' } else { 'Desactive' }
}

# ------------------------------------------------------------- Changements ------

# Photo de tout ce que le réglage peut toucher, prise avant le premier changement.
function Get-Photo($Reglage) {
    $photo = [pscustomobject]@{
        Date      = (Get-Date).ToString('s')
        Registre  = @(foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
                $v = Get-Valeur $c.Chemin $c.Nom
                [pscustomobject]@{ Chemin = $c.Chemin; Nom = $c.Nom; Existe = $v.Existe; Valeur = $v.Valeur; Type = $v.Type }
            })
        Services  = @(foreach ($s in @($Reglage.Services | Where-Object { $_ })) {
                $d = Get-DemarrageService $s.Nom
                if ($d) { [pscustomobject]@{ Nom = $s.Nom; Start = $d.Start; Differe = $d.Differe; Actif = (Get-Service -Name $s.Nom -ErrorAction SilentlyContinue).Status -eq 'Running' } }
            })
        Taches    = @(foreach ($t in @($Reglage.Taches | Where-Object { $_ })) {
                $active = Get-TachePlanifiee $t
                if ($null -ne $active) { [pscustomobject]@{ Chemin = $t; Active = $active } }
            })
        Demarrage = @(if ($Reglage.Demarrage) {
                $bcd = Read-Bcd
                foreach ($b in $Reglage.Demarrage) { [pscustomobject]@{ Nom = $b.Nom; Valeur = $bcd[$b.Nom] } }
            })
        Fonctions = @(foreach ($f in @($Reglage.Fonctions | Where-Object { $_ })) {
                $active = Get-Fonction $f
                if ($null -ne $active) { [pscustomobject]@{ Nom = $f; Active = $active } }
            })
    }
    # Seulement pour Defender : sinon la propriété, nulle, se sérialise en {} et le retour en arrière la croirait présente.
    if ($Reglage.Defender) { $photo | Add-Member -NotePropertyName Defender -NotePropertyValue ([pscustomobject]@{ RealTime = [bool](Get-DefenderReel).RealTime }) }
    $photo
}

# Une mise à jour de Windows, ou d'Opti Monor, a pu ajouter une tâche ou un service depuis la photo : sans lui, le retour à l'origine l'oublierait.
function Complete-Photo($Photo, $Reglage) {
    $maintenant = Get-Photo $Reglage; $cle = { param($e) "$($e.Chemin) $($e.Nom)" }; $ajoute = $false
    foreach ($partie in 'Registre', 'Services', 'Taches', 'Demarrage', 'Fonctions') {
        $deja = @($Photo.$partie | Where-Object { $_ }); $cles = @($deja | ForEach-Object { & $cle $_ })
        $neufs = @($maintenant.$partie | Where-Object { $_ -and (& $cle $_) -notin $cles })
        if ($neufs) { $Photo | Add-Member -Force -NotePropertyName $partie -NotePropertyValue @($deja + $neufs); $ajoute = $true }
    }
    $ajoute
}

# Un service ou une tâche a refusé : le reste est fait quand même, puis c'est dit.
function Stop-SiRefus($Refus, [bool]$Fait) {
    if (-not $Refus.Count) { return }
    $dit = $Refus -join ', '
    if ($Fait) { throw "$dit. Le reste est fait" } else { throw $dit }
}

# Une valeur que Windows n'avait pas : dans la confidentialité, l'écrire serait donner un accord que la personne n'a jamais donné. On l'enlève.
function Test-SansAccord($Reglage, $Cle, $Origine) { $Reglage.Onglet -eq 'OngletConfidentialite' -and $Origine -and -not $Origine.Existe -and -not $Cle.AbsentCoupe -and -not $Cle.NettoyageSeul }

# $Origine : la photo d'avant le premier changement. Réactiver remet ce que la personne avait choisi, par exemple un UAC plus strict que celui
# de Windows, pas une valeur moyenne. Renvoie les remarques éventuelles.
function Set-Reglage($Reglage, [string]$Voulu, $Origine) {
    $activer = $Voulu -eq 'Active'
    if ($Reglage.Defender) {
        Reset-DefenderCache
        $r = Read-DefenderReel
        if (-not $r.Present) { throw 'Microsoft Defender est introuvable sur ce PC' }
        if (-not $r.Microsoft) { throw 'un autre antivirus protège le PC : coupe-le depuis son propre menu, pas ici' }
        if ($r.Tamper) { throw 'la protection contre les falsifications empêche de couper Defender ; coupe-la d''abord dans Sécurité Windows, puis réessaie' }
        if ($r.RealTime -ne $activer) {
            Set-DefenderTempsReel $activer
            Start-Sleep -Milliseconds 500; Reset-DefenderCache
            if ((Read-DefenderReel).RealTime -ne $activer) { throw 'Windows a aussitôt rétabli la protection (la protection contre les falsifications est peut-être encore active)' }
        }
        return
    }
    $refus = [Collections.Generic.List[string]]::new(); $fait = [bool]($Reglage.Registre -or $Reglage.Demarrage)
    foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
        if ($activer) {
            # Absent = Windows applique déjà son défaut : inutile d'écrire, sauf si ce défaut est « coupé ».
            if (-not (Get-Valeur $c.Chemin $c.Nom).Existe) { if ($c.AbsentCoupe) { Set-Valeur $c.Chemin $c.Nom $c.Active }; continue }
            $o = $Origine.Registre | Where-Object { $_.Chemin -eq $c.Chemin -and $_.Nom -eq $c.Nom } | Select-Object -First 1
            if (Test-SansAccord $Reglage $c $o) { Set-Valeur $c.Chemin $c.Nom $null }
            elseif ($o.Existe -and -not $c.NettoyageSeul -and "$($o.Valeur)" -ne "$($c.Desactive)") { Set-Valeur $c.Chemin $c.Nom $o.Valeur $o.Type } else { Set-Valeur $c.Chemin $c.Nom $c.Active }
        }
        elseif (-not $c.NettoyageSeul) { Set-Valeur $c.Chemin $c.Nom $c.Desactive }
    }
    foreach ($f in @($Reglage.Fonctions | Where-Object { $_ })) {
        if ($activer -and (Get-Fonction $f) -eq $false) { Set-Fonction $f $true }
    }
    foreach ($b in @($Reglage.Demarrage | Where-Object { $_ })) {
        Set-Bcd $b.Nom $(if ($activer) { $b.Active } else { $b.Desactive })
    }
    foreach ($t in @($Reglage.Taches | Where-Object { $_ })) {
        $lue = Get-TachePlanifiee $t
        if ($null -ne $lue -and $lue -ne $activer) { try { Set-TachePlanifiee $t $activer; $fait = $true } catch { $refus.Add($_.Exception.Message) } }
    }

    $services = @($Reglage.Services | Where-Object { $_ -and (Get-DemarrageService $_.Nom) })
    if ($activer) {
        foreach ($s in $services | Where-Object { (Get-DemarrageService $_.Nom).Start -eq 4 }) {
            $o = $Origine.Services | Where-Object { $_.Nom -eq $s.Nom -and $_.Start -in 2, 3 } | Select-Object -First 1
            try { if ($o) { Set-DemarrageService $s.Nom $o.Start $o.Differe } else { Set-DemarrageService $s.Nom $Demarrages[$s.Active] ([int]($s.Active -eq 'AutoDiffere')) }; $fait = $true } catch { $refus.Add($_.Exception.Message) }
        }
        foreach ($s in $services | Where-Object { $_.Demarrer -or $_.Active -eq 'Auto' }) {
            $reel = Get-Service -Name $s.Nom -ErrorAction SilentlyContinue
            if ($reel -and $reel.Status -ne 'Running') {
                try { Start-Service -InputObject $reel -WarningAction SilentlyContinue } catch { "$($s.Nom) démarrera au prochain redémarrage" }
            }
        }
    }
    else {
        foreach ($s in $services | Where-Object { -not $_.GarderActif }) {
            try { Set-DemarrageService $s.Nom 4 0; $fait = $true } catch { $refus.Add($_.Exception.Message); continue }
            if (-not (Stop-ServiceReglage $s.Nom)) { "$($s.Nom) s'arrêtera au prochain redémarrage" }
        }
    }
    Stop-SiRefus $refus $fait
}

function Restore-Reglage($Photo) {
    if ($Photo.Defender) {
        Reset-DefenderCache
        $r = Read-DefenderReel
        if ($r.Present -and $r.Microsoft -and -not $r.Tamper -and $r.RealTime -ne [bool]$Photo.Defender.RealTime) {
            try { Set-DefenderTempsReel ([bool]$Photo.Defender.RealTime); Start-Sleep -Milliseconds 500; Reset-DefenderCache }
            catch { throw "Microsoft Defender n'a pas accepté le retour en arrière : $($_.Exception.Message)" }
        }
        return
    }
    $refus = [Collections.Generic.List[string]]::new(); $fait = [bool]($Photo.Registre -or $Photo.Demarrage)
    foreach ($c in @($Photo.Registre | Where-Object { $_ })) {
        if ($c.Existe) { Set-Valeur $c.Chemin $c.Nom $c.Valeur $c.Type } else { Set-Valeur $c.Chemin $c.Nom $null }
    }
    foreach ($s in @($Photo.Services | Where-Object { $_ })) {
        $d = Get-DemarrageService $s.Nom
        if (-not $d -or $d.Start -eq $s.Start) { continue }
        try { Set-DemarrageService $s.Nom $s.Start $s.Differe; $fait = $true } catch { $refus.Add($_.Exception.Message); continue }
        if ($s.Start -eq 4) { if (-not (Stop-ServiceReglage $s.Nom)) { "$($s.Nom) s'arrêtera au prochain redémarrage" } }
        elseif ($s.Start -eq 2 -or $s.Actif) {   # il tournait : Windows ne relance pas toujours lui-même un service « Manuel »
            $reel = Get-Service -Name $s.Nom -ErrorAction SilentlyContinue
            if ($reel) { try { Start-Service -InputObject $reel -WarningAction SilentlyContinue } catch { "$($s.Nom) démarrera au prochain redémarrage" } }
        }
    }
    foreach ($t in @($Photo.Taches | Where-Object { $_ })) {
        $lue = Get-TachePlanifiee $t.Chemin
        if ($null -ne $lue -and $lue -ne $t.Active) { try { Set-TachePlanifiee $t.Chemin $t.Active; $fait = $true } catch { $refus.Add($_.Exception.Message) } }
    }
    foreach ($b in @($Photo.Demarrage | Where-Object { $_ })) { Set-Bcd $b.Nom $b.Valeur }
    foreach ($f in @($Photo.Fonctions | Where-Object { $_ })) {
        if ((Get-Fonction $f.Nom) -ne $f.Active) { Set-Fonction $f.Nom $f.Active }
    }
    Stop-SiRefus $refus $fait
}

# Actions : liste de @{ Id = ...; Voulu = 'Active' | 'Desactive' | 'Origine' }
function Invoke-Changements($Actions) {
    $reglages = @{}
    foreach ($r in Get-Reglages) { $reglages[$r.Id] = $r }
    $suivi = Read-Suivi

    foreach ($a in $Actions) {
        $r = $reglages[$a.Id]
        $resultat = [pscustomobject]@{ Id = $a.Id; Nom = "$($r.Nom)"; Voulu = $a.Voulu; Ok = $true; Message = '' }
        try {
            if (-not $r) { throw 'réglage inconnu' }
            if (-not $r.Defender -and (Get-EtatReglage $r $suivi) -eq 'Verrouille') { throw 'géré par une organisation, laissé tel quel' }
            if ($a.Voulu -eq 'Active' -and (Test-CoupeAilleurs $r)) { throw $r.CoupeSi.Raison }

            if ($a.Voulu -eq 'Origine') {
                $photo = $suivi.Origine[$a.Id]
                if (-not $photo) { throw 'aucun état d''origine enregistré' }
                $remarques = @(Restore-Reglage $photo)
                $suivi.Origine.Remove($a.Id)
            }
            else {
                # La sauvegarde est écrite sur le disque AVANT de toucher à quoi que ce soit.
                if (-not $suivi.Origine[$a.Id]) { $suivi.Origine[$a.Id] = Get-Photo $r; Save-Suivi $suivi }
                elseif (Complete-Photo $suivi.Origine[$a.Id] $r) { Save-Suivi $suivi }
                $remarques = @(Set-Reglage $r $a.Voulu $suivi.Origine[$a.Id])
            }
            if ($r.Redemarrage) { $suivi.Redemarrage[$a.Id] = [pscustomobject]@{ Voulu = $a.Voulu; Demarrage = (Get-HeureDemarrage).ToString('o') } }
            if ($r.Souris) { try { [void](Invoke-Programme Systeme 'souris' 'La souris') } catch { $remarques += 'pris en compte à la prochaine ouverture de session' } }
            $resultat.Message = $remarques -join ', '
        }
        catch { $resultat.Ok = $false; $resultat.Message = $_.Exception.Message }
        if ($r.Demarrage) { try { $suivi.Demarrage = Read-Bcd } catch { } }
        Save-Suivi $suivi
        $resultat
    }
}

# --------------------------------------------- Passage en administrateur ------

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

if ($Bios) {
    # Windows refuse parfois la première demande : la seconde passe.
    foreach ($essai in 1, 2) {
        $p = Start-Process -FilePath shutdown.exe -ArgumentList '/r /fw /t 3' -WindowStyle Hidden -Wait -PassThru
        if (-not $p.ExitCode) { break }
    }
    exit $p.ExitCode
}

# Sans droits administrateur, l'autorisation passe par un autre compte : HKCU doit rester celui de la personne qui demande.
if ($Sid) { Remove-PSDrive HKCU; New-PSDrive -Name HKCU -PSProvider Registry -Root "HKEY_USERS\$Sid" | Out-Null; [Lecteur]::Compte = $Sid }

try {
    $actions = @(
        foreach ($id in $Activer -split ',' -ne '') { @{ Id = $id; Voulu = 'Active' } }
        foreach ($id in $Desactiver -split ',' -ne '') { @{ Id = $id; Voulu = 'Desactive' } }
        foreach ($id in $Retablir -split ',' -ne '') { @{ Id = $id; Voulu = 'Origine' } }
    )
    $resultats = @(Invoke-Changements $actions)
}
catch { $resultats = @([pscustomobject]@{ Id = ''; Nom = 'Erreur'; Voulu = ''; Ok = $false; Message = $_.Exception.Message }) }

New-DossierDonnees
ConvertTo-Json -InputObject $resultats -Depth 4 | Set-Content -LiteralPath $FichierResultat -Encoding UTF8
