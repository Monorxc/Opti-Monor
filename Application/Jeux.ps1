# Les jeux installés, et le profil que chacun appelle quand il s'ouvre. Chargé par Application.ps1, utilisé par Automatique.ps1.
# Quatre sources, seulement lues : Steam, Epic Games, Riot Games, et la liste des jeux que Windows a reconnus, tous lanceurs confondus.
# Un jeu = @{ Cle; Nom; Lanceur; Motif }. Motif : où sont ses programmes, avec * pour ce qui change à chaque mise à jour.
# Relancé à part pour chercher sans figer la fenêtre :
#   Jeux.ps1 -Chercher -Vers <fichier.json>       les jeux ajoutés à la main sont lus dans jeux.json, à côté
param([switch]$Chercher, [string]$Vers)

$SourcesJeux = @{   # les tests en mettent de fausses
    Steam   = { (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath }
    Epic    = "$env:ProgramData\Epic\EpicGamesLauncher\Data\Manifests"
    Epic2   = "$env:LOCALAPPDATA\com.epicgames.eglv2\installations.jsonl"   # le nouveau lanceur d'Epic (décembre 2026), qui efface l'ancien dossier
    Riot    = "$env:ProgramData\Riot Games\RiotClientInstalls.json"
    Windows = 'HKCU:\System\GameConfigStore\Children'
}
$script:SavoirJeux = $null

function Get-SavoirJeux { if (-not $script:SavoirJeux) { $script:SavoirJeux = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Jeux.psd1') }; $script:SavoirJeux }
function Test-MotifJeu([string]$Chemin, [string]$Motif) { $Chemin -like ($Motif -replace '([\[\]`?])', '`$1') }
function New-Jeu([string]$Cle, [string]$Nom, [string]$Lanceur, [string]$Motif) { [pscustomobject]@{ Cle = $Cle; Nom = ($Nom -replace '[®™©]', '' -replace '\s+', ' ').Trim(); Lanceur = $Lanceur; Motif = $Motif } }

# ----------------------------------------------------------------- Sources ------

# Un lanceur a-t-il laissé ses fichiers sur ce PC ? Immédiat, pour les trois qui ont un profil tout prêt.
function Test-TraceLanceur([string]$Id) {
    switch ($Id) {
        'Steam' { [bool]@(Get-BibliothequesSteam).Count }
        'Epic' { [IO.Directory]::Exists($SourcesJeux.Epic) -or [IO.File]::Exists($SourcesJeux.Epic2) }
        'Riot' { [IO.File]::Exists($SourcesJeux.Riot) }
        default { $false }
    }
}

# Est-il installé ? Sinon, son nom dans la liste des programmes de Windows. Un lanceur ajouté à la main dans Config.psd1 est toujours proposé.
$NomsLanceurs = @{ Steam = 'Steam'; Epic = 'Epic Games Launcher'; Riot = 'Riot Client'; BattleNet = 'Battle.net'; EA = 'EA app'; Ubisoft = 'Ubisoft Connect'; Rockstar = 'Rockstar Games Launcher'; GOG = 'GOG GALAXY' }
$script:NomsInstalles = $null
function Test-LanceurPresent($Lanceur) {
    if (-not $NomsLanceurs[$Lanceur.Id] -or (Test-TraceLanceur $Lanceur.Id)) { return $true }
    if ($null -eq $script:NomsInstalles) { $script:NomsInstalles = @(Get-ProgrammesInstalles | ForEach-Object { $_.Nom }) }
    $NomsLanceurs[$Lanceur.Id] -in $script:NomsInstalles
}

function Get-BibliothequesSteam {
    $steam = if ($SourcesJeux.Steam -is [scriptblock]) { & $SourcesJeux.Steam } else { $SourcesJeux.Steam }
    if (-not $steam) { return }
    $steam = $steam -replace '/', '\'
    $liste = "$steam\steamapps\libraryfolders.vdf"   # pas Join-Path : il refuse un disque débranché
    $dossiers = @($steam) + @(if ([IO.File]::Exists($liste)) { [regex]::Matches([IO.File]::ReadAllText($liste), '"path"\s+"([^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' } })
    $dossiers | ForEach-Object { $_.TrimEnd('\') } | Sort-Object -Unique | Where-Object { [IO.Directory]::Exists("$_\steamapps") }
}

function Read-JeuxSteam {
    $savoir = Get-SavoirJeux
    foreach ($b in Get-BibliothequesSteam) {
        foreach ($f in [IO.Directory]::GetFiles("$b\steamapps", 'appmanifest_*.acf')) {
            $texte = [IO.File]::ReadAllText($f)
            $v = @{}; foreach ($cle in 'appid', 'name', 'installdir') { $v[$cle] = [regex]::Match($texte, "`"$cle`"\s+`"([^`"]+)`"").Groups[1].Value }
            $dossier = "$b\steamapps\common\$($v.installdir)"
            if (-not $v.installdir -or -not [IO.Directory]::Exists($dossier)) { continue }   # désinstallé, ou pas encore téléchargé
            $nom = if (-not $v.name -or $v.name -match '^appid_\d+$') { $v.installdir } else { $v.name }
            $exclu = $savoir.PasDesJeux.ContainsKey($v.appid) -or $nom -match $savoir.NomsExclus
            New-Jeu "steam:$($v.appid)" $nom $(if ($exclu) { 'aucun' } else { 'Steam' }) "$dossier\*"
        }
    }
}

function Read-JeuxEpic {
    foreach ($f in $(if ([IO.Directory]::Exists($SourcesJeux.Epic)) { [IO.Directory]::GetFiles($SourcesJeux.Epic, '*.item') })) {
        $j = try { [IO.File]::ReadAllText($f) | ConvertFrom-Json } catch { continue }
        if (-not $j.InstallLocation -or -not $j.DisplayName -or ($j.AppCategories -and 'games' -notin $j.AppCategories)) { continue }   # Unreal Engine n'est pas un jeu
        $dossier = ($j.InstallLocation -replace '/', '\').TrimEnd('\')
        if ([IO.Directory]::Exists($dossier)) { New-Jeu "epic:$((Split-Path $dossier -Leaf).ToLower())" $j.DisplayName 'Epic' "$dossier\*" }
    }
    # Le nouveau lanceur : une ligne par morceau installé, sans le nom du jeu. Seul le morceau principal a un programme à lancer.
    if (-not $SourcesJeux.Epic2 -or -not [IO.File]::Exists($SourcesJeux.Epic2)) { return }
    $flux = [IO.StreamReader]::new([IO.File]::Open($SourcesJeux.Epic2, 'Open', 'Read', 'ReadWrite, Delete'))   # Epic peut être en train d'y écrire
    $lignes = try { $flux.ReadToEnd() -split '\r?\n' } finally { $flux.Dispose() }
    foreach ($ligne in $lignes | Where-Object { $_ }) {
        $j = try { $ligne | ConvertFrom-Json } catch { continue }
        if (-not $j.dir -or -not $j.launchExecutable -or $j.namespace -eq 'ue') { continue }   # ue : Unreal Engine
        $dossier = ($j.dir -replace '/', '\').TrimEnd('\')
        $exe = "$dossier\$($j.launchExecutable -replace '/', '\')"
        if ([IO.File]::Exists($exe)) { New-Jeu "epic:$((Split-Path $dossier -Leaf).ToLower())" (Get-NomJeu $exe) 'Epic' "$dossier\*" }
    }
}

function Read-JeuxRiot {
    if (-not [IO.File]::Exists($SourcesJeux.Riot)) { return }
    $j = try { [IO.File]::ReadAllText($SourcesJeux.Riot) | ConvertFrom-Json } catch { return }
    foreach ($d in $j.associated_client.PSObject.Properties.Name) {
        $dossier = ($d -replace '/', '\').TrimEnd('\') -replace '\\(live|pbe)$', ''   # C:\Riot Games\VALORANT\live
        if ([IO.Directory]::Exists($dossier)) { New-Jeu "riot:$((Split-Path $dossier -Leaf).ToLower())" (Split-Path $dossier -Leaf) 'Riot' "$dossier\*" }
    }
}

# Un dossier au nom d'une version (Roblox, Java) change à chaque mise à jour : une étoile à sa place.
function ConvertTo-Motif([string]$Chemin) {
    $parties = $Chemin -split '\\'
    for ($i = 1; $i -lt $parties.Count - 1; $i++) { if ($parties[$i] -match '^version-|^[0-9a-f]{16,}$|^\d+(\.\d+){1,}|\d+\.\d+\.\d+') { $parties[$i] = '*' } }
    $parties -join '\'
}

function Get-NomJeu([string]$Exe) {
    foreach ($n in (Get-SavoirJeux).Noms) { if ($Exe -match $n.Dans) { return $n.Nom } }
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($Exe)
    foreach ($nom in $v.ProductName, $v.FileDescription) { if ("$nom".Trim().Length -gt 2 -and $nom -notmatch 'BootstrapPackagedGame|Unreal|Unity|Platform|Launcher$') { return $nom.Trim() } }
    # Sans nom : celui du programme, sans ce que les moteurs de jeu y ajoutent.
    ([IO.Path]::GetFileNameWithoutExtension($Exe) -replace '(-Win64-Shipping|Client-Win64-Shipping|-WinGDK-Shipping|Bootstrapper|_x64|_64|64)$', '' -replace '[_-]+', ' ').Trim()
}

function Read-JeuxWindows {
    if (-not (Test-Path -LiteralPath $SourcesJeux.Windows)) { return }
    foreach ($cle in Get-ChildItem -LiteralPath $SourcesJeux.Windows) {
        $exe = "$($cle.GetValue('MatchedExeFullPath'))"
        if (-not $exe -or -not [IO.File]::Exists($exe)) { continue }
        if ($exe -match '^(.+\\Epic Games\\(?!Launcher\\)([^\\]+))\\') { New-Jeu "epic:$($matches[2].ToLower())" (Get-NomJeu $exe) 'Epic' "$($matches[1])\*" }   # tout le dossier : l'anti-triche s'ouvre avant le jeu
        elseif ($exe -match '^(.+\\Riot Games\\(?!Riot Client\\)([^\\]+))\\') { New-Jeu "riot:$($matches[2].ToLower())" $matches[2] 'Riot' "$($matches[1])\*" }
        else { $motif = ConvertTo-Motif $exe; New-Jeu "exe:$($motif.ToLower())" (Get-NomJeu $exe) '' $motif }
    }
}

# $Ajoutes : les programmes choisis à la main, @{ Nom; Chemin }.
function Read-Jeux($Ajoutes) {
    $liste = [Collections.Generic.List[object]]::new(); $motifs = @{}
    $sources = { foreach ($a in $Ajoutes) { New-Jeu "exe:$((ConvertTo-Motif $a.Chemin).ToLower())" $a.Nom '' (ConvertTo-Motif $a.Chemin) } }, { Read-JeuxSteam }, { Read-JeuxEpic }, { Read-JeuxRiot }, { Read-JeuxWindows }
    foreach ($s in $sources) {
        $lus = try { @(& $s) } catch { @() }   # une source illisible n'empêche pas les autres
        foreach ($j in $lus) {
            if (-not $j -or $motifs[$j.Motif.ToLower()]) { continue }   # deux jeux dans le même dossier (campagne et multijoueur) : une seule ligne
            $exemple = $j.Motif -replace '\\\*$', '\x'
            if (@($liste | Where-Object { Test-MotifJeu $exemple $_.Motif }).Count) { continue }   # déjà couvert par le dossier d'un autre
            $motifs[$j.Motif.ToLower()] = $true
            $liste.Add($j)
        }
    }
    $liste
}

if ($MyInvocation.InvocationName -ne '.' -and $Chercher -and $Vers) {
    $ErrorActionPreference = 'Stop'
    $choix = Join-Path (Split-Path $Vers) 'jeux.json'
    $ajoutes = if ([IO.File]::Exists($choix)) { try { ([IO.File]::ReadAllText($choix) | ConvertFrom-Json).Ajoutes } catch { } }
    ConvertTo-Json -InputObject @{ Jeux = @(Read-Jeux @($ajoutes | Where-Object { $_.Chemin })) } -Depth 4 | Set-Content -LiteralPath "$Vers.tmp" -Encoding UTF8
    Move-Item -LiteralPath "$Vers.tmp" -Destination $Vers -Force
}
