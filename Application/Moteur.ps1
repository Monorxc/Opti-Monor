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

# ---------------------------------------------------------------- Catalogue ------

function Get-Catalogue {
    $contenu = Import-PowerShellDataFile -LiteralPath $Catalogue
    foreach ($groupe in $contenu.Groupes) {
        foreach ($r in $groupe.Reglages) {
            # Sous HKCU, seule la partie « Policies » est réservée aux administrateurs.
            $r.Admin = [bool]($r.Services -or $r.Demarrage -or $r.Fonctions -or @($r.Registre | Where-Object { $_ -and ($_.Chemin -notlike 'HKCU:*' -or $_.Chemin -like 'HKCU:\Software\Policies\*') }))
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

# Lance un petit programme du dossier Lanceur et rend ses lignes. Ils sont à part pour qu'un plantage ne ferme pas l'application.
# $Sujet : ce qui est en cause s'il ne répond pas. Code 1 : le programme explique lui-même l'erreur.
function Invoke-Programme([string]$Nom, [string]$Arguments, [string]$Sujet, [int]$Delai = 6000) {
    $exe = Join-Path $PSScriptRoot "Lanceur\$Nom.exe"
    if (-not (Test-Path -LiteralPath $exe)) { throw "Il manque le fichier Application\Lanceur\$Nom.exe." }
    $p = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $exe; Arguments = $Arguments; UseShellExecute = $false; CreateNoWindow = $true; RedirectStandardOutput = $true; StandardOutputEncoding = [Text.Encoding]::UTF8 })
    try {
        $texte = $p.StandardOutput.ReadToEndAsync()
        if (-not $p.WaitForExit($Delai)) { $p.Kill(); throw "$Sujet ne répond pas." }
        if ($p.ExitCode -eq 1 -and $texte.Result.Trim()) { throw ($texte.Result.Trim() -replace "^ERREUR\t") }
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

$script:AutreCompte = $false   # vrai quand HKCU: mène au registre d'un autre compte (voir -Sid)

# Lue directement : avec Get-Item, c'est dix fois plus long, et la fenêtre en lit plus de cent en s'ouvrant.
function Get-Valeur([string]$Chemin, [string]$Nom) {
    $cle = try {
        if ($Chemin -like 'HKLM:\*') { [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($Chemin.Substring(6)) }
        elseif ($Chemin -like 'HKCU:\*' -and -not $script:AutreCompte) { [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Chemin.Substring(6)) }
        else { Get-Item -LiteralPath $Chemin -ErrorAction SilentlyContinue }
    }
    catch { }   # clé protégée : comme absente
    if ($cle -and $Nom -in $cle.GetValueNames()) {
        [pscustomobject]@{ Existe = $true; Valeur = $cle.GetValue($Nom); Type = "$($cle.GetValueKind($Nom))" }
    }
    else { [pscustomobject]@{ Existe = $false; Valeur = $null; Type = $null } }
}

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

function Get-DemarrageService([string]$Nom) {
    $start = Get-Valeur "$RacineServices\$Nom" 'Start'
    if (-not $start.Existe) { return $null }   # service absent de ce PC
    [pscustomobject]@{ Start = [int]$start.Valeur; Differe = [int](Get-Valeur "$RacineServices\$Nom" 'DelayedAutostart').Valeur }
}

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

function Set-Fonction([string]$Nom, [bool]$Active) {
    if ($Active) { Enable-WindowsOptionalFeature -Online -FeatureName $Nom -All -NoRestart -WarningAction SilentlyContinue | Out-Null }
    else { Disable-WindowsOptionalFeature -Online -FeatureName $Nom -NoRestart -WarningAction SilentlyContinue | Out-Null }
}

function Test-Hyperviseur { (Get-CimInstance Win32_ComputerSystem -Property HypervisorPresent -OperationTimeoutSec 5).HypervisorPresent }

# ---------------------------------------------------------- État d'un réglage ------

# Un autre réglage de Windows peut couper celui-ci, quelle que soit sa propre valeur.
function Test-CoupeAilleurs($Reglage) { $c = $Reglage.CoupeSi; if ($c) { $v = Get-Valeur $c.Chemin $c.Nom; $v.Existe -and $v.Valeur -eq $c.Valeur } }

# Active, Desactive, Partiel, Inconnu, Absent (rien de tout ça sur ce PC) ou Verrouille.
function Get-EtatReglage($Reglage, $Suivi) {
    if ($Reglage.Garde) {
        $v = Get-Valeur $Reglage.Garde.Chemin $Reglage.Garde.Nom
        if ($v.Existe -and $v.Valeur -notmatch $Reglage.Garde.Accepte) { return 'Verrouille' }
    }
    if (Test-CoupeAilleurs $Reglage) { return 'Desactive' }
    if ($Reglage.Detection -eq 'Hyperviseur') {
        if (Test-Hyperviseur) { return 'Active' } else { return 'Desactive' }
    }

    # Ce que "désactiver" écrirait, puis ce qui doit seulement ne pas gêner.
    $etats = @(); $genes = 0
    foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
        $v = Get-Valeur $c.Chemin $c.Nom
        if ($c.NettoyageSeul) { if ($c.ContainsKey('Gene') -and $v.Existe -and $v.Valeur -eq $c.Gene) { $genes++ } }
        else { $etats += if ($v.Existe -and $v.Valeur -eq $c.Desactive) { 'Desactive' } else { 'Active' } }
    }
    foreach ($s in @($Reglage.Services | Where-Object { $_ })) {
        $d = Get-DemarrageService $s.Nom
        if (-not $d) { continue }
        if ($s.GarderActif) { if ($d.Start -eq 4) { $genes++ } }
        else { $etats += if ($d.Start -eq 4) { 'Desactive' } else { 'Active' } }
    }
    foreach ($b in @($Reglage.Demarrage | Where-Object { $_ })) {
        if (-not $Suivi.Demarrage.Count) { return 'Inconnu' }
        $etats += if ("$($Suivi.Demarrage[$b.Nom])" -eq "$($b.Desactive)") { 'Desactive' } else { 'Active' }
    }

    $etats = @($etats | Select-Object -Unique)
    if (-not $etats) { 'Absent' }
    elseif ($etats.Count -gt 1 -or ($etats[0] -eq 'Active' -and $genes)) { 'Partiel' }
    else { $etats[0] }
}

# ------------------------------------------------------------- Changements ------

# Photo de tout ce que le réglage peut toucher, prise avant le premier changement.
function Get-Photo($Reglage) {
    [pscustomobject]@{
        Date      = (Get-Date).ToString('s')
        Registre  = @(foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
                $v = Get-Valeur $c.Chemin $c.Nom
                [pscustomobject]@{ Chemin = $c.Chemin; Nom = $c.Nom; Existe = $v.Existe; Valeur = $v.Valeur; Type = $v.Type }
            })
        Services  = @(foreach ($s in @($Reglage.Services | Where-Object { $_ })) {
                $d = Get-DemarrageService $s.Nom
                if ($d) { [pscustomobject]@{ Nom = $s.Nom; Start = $d.Start; Differe = $d.Differe; Actif = (Get-Service -Name $s.Nom -ErrorAction SilentlyContinue).Status -eq 'Running' } }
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
}

# $Origine : la photo d'avant le premier changement. Réactiver remet ce que la personne avait choisi, par exemple un UAC plus strict que celui
# de Windows, pas une valeur moyenne. Renvoie les remarques éventuelles.
function Set-Reglage($Reglage, [string]$Voulu, $Origine) {
    $activer = $Voulu -eq 'Active'
    foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
        if ($activer) {
            # Absent = Windows applique déjà son défaut : inutile d'écrire.
            if (-not (Get-Valeur $c.Chemin $c.Nom).Existe) { continue }
            $o = $Origine.Registre | Where-Object { $_.Chemin -eq $c.Chemin -and $_.Nom -eq $c.Nom } | Select-Object -First 1
            if ($o.Existe -and -not $c.NettoyageSeul -and "$($o.Valeur)" -ne "$($c.Desactive)") { Set-Valeur $c.Chemin $c.Nom $o.Valeur $o.Type } else { Set-Valeur $c.Chemin $c.Nom $c.Active }
        }
        elseif (-not $c.NettoyageSeul) { Set-Valeur $c.Chemin $c.Nom $c.Desactive }
    }
    foreach ($f in @($Reglage.Fonctions | Where-Object { $_ })) {
        if ($activer -and (Get-Fonction $f) -eq $false) { Set-Fonction $f $true }
    }
    foreach ($b in @($Reglage.Demarrage | Where-Object { $_ })) {
        Set-Bcd $b.Nom $(if ($activer) { $b.Active } else { $b.Desactive })
    }

    $services = @($Reglage.Services | Where-Object { $_ -and (Get-DemarrageService $_.Nom) })
    if ($activer) {
        foreach ($s in $services | Where-Object { (Get-DemarrageService $_.Nom).Start -eq 4 }) {
            $o = $Origine.Services | Where-Object { $_.Nom -eq $s.Nom -and $_.Start -in 2, 3 } | Select-Object -First 1
            if ($o) { Set-DemarrageService $s.Nom $o.Start $o.Differe } else { Set-DemarrageService $s.Nom $Demarrages[$s.Active] ([int]($s.Active -eq 'AutoDiffere')) }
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
            Set-DemarrageService $s.Nom 4 0
            if (-not (Stop-ServiceReglage $s.Nom)) { "$($s.Nom) s'arrêtera au prochain redémarrage" }
        }
    }
}

function Restore-Reglage($Photo) {
    foreach ($c in @($Photo.Registre | Where-Object { $_ })) {
        if ($c.Existe) { Set-Valeur $c.Chemin $c.Nom $c.Valeur $c.Type } else { Set-Valeur $c.Chemin $c.Nom $null }
    }
    foreach ($s in @($Photo.Services | Where-Object { $_ })) {
        $d = Get-DemarrageService $s.Nom
        if (-not $d -or $d.Start -eq $s.Start) { continue }
        Set-DemarrageService $s.Nom $s.Start $s.Differe
        if ($s.Start -eq 4) { if (-not (Stop-ServiceReglage $s.Nom)) { "$($s.Nom) s'arrêtera au prochain redémarrage" } }
        elseif ($s.Start -eq 2 -or $s.Actif) {   # il tournait : Windows ne relance pas toujours lui-même un service « Manuel »
            $reel = Get-Service -Name $s.Nom -ErrorAction SilentlyContinue
            if ($reel) { try { Start-Service -InputObject $reel -WarningAction SilentlyContinue } catch { "$($s.Nom) démarrera au prochain redémarrage" } }
        }
    }
    foreach ($b in @($Photo.Demarrage | Where-Object { $_ })) { Set-Bcd $b.Nom $b.Valeur }
    foreach ($f in @($Photo.Fonctions | Where-Object { $_ })) {
        if ((Get-Fonction $f.Nom) -ne $f.Active) { Set-Fonction $f.Nom $f.Active }
    }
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
            if ((Get-EtatReglage $r $suivi) -eq 'Verrouille') { throw 'géré par une organisation, laissé tel quel' }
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
if ($Sid) { Remove-PSDrive HKCU; New-PSDrive -Name HKCU -PSProvider Registry -Root "HKEY_USERS\$Sid" | Out-Null; $script:AutreCompte = $true }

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
