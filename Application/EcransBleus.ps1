# Écrans bleus : lit les rapports gardés par Windows et cherche le pilote en cause, comme WhoCrashed. Chargé par Evenements.ps1.
# La lecture se fait pendant l'analyse, à part. Un petit rapport contient un en-tête de 8 Ko (code, date), la pile de ce qui
# tournait et la liste des pilotes chargés : les adresses de la pile disent quels pilotes travaillaient à ce moment-là.
# Lecture seule, et rien n'est envoyé.

$CatalogueBleus = Join-Path $PSScriptRoot 'EcransBleus.psd1'
$script:SavoirBleus = $null
$script:CheminsPilotes = $null   # nom du fichier -> chemin, d'après les services de Windows
$JoursAvant = 7                  # un pilote changé plus tôt que ça n'est plus suspect
$PileMax = 0x10000               # une pile de Windows ne dépasse pas ça : plus grand, c'est un rapport abîmé
# Le paramètre qui donne l'adresse du code fautif. Les autres sont l'adresse visée : son propriétaire est la victime. Aucun pour 0xBE.
$ParametreFautif = @{ '0xA' = 3; '0xD1' = 3; '0x50' = 2; '0x1E' = 1; '0x3B' = 1; '0x7E' = 1; '0x8E' = 1; '0xBE' = 4 }
$NomsClasses = @{
    '4d36e968-e325-11ce-bfc1-08002be10318' = 'carte graphique'
    '4d36e96c-e325-11ce-bfc1-08002be10318' = 'son'
    '4d36e972-e325-11ce-bfc1-08002be10318' = 'réseau'
    'e0cbf06c-cd8b-4647-bb8a-263b43f0f974' = 'Bluetooth'
    '4d36e97d-e325-11ce-bfc1-08002be10318' = 'carte mère'
    'd94ee5d8-d189-4994-83d2-f68d7d41b0e6' = 'carte mère'
    '36fc9e60-c465-11cf-8056-444553540000' = 'USB'
    '745a17a0-74d3-11d0-b6fe-00a0c90f57da' = 'clavier, souris ou manette'
    '4d36e96b-e325-11ce-bfc1-08002be10318' = 'clavier, souris ou manette'
    '4d36e96f-e325-11ce-bfc1-08002be10318' = 'clavier, souris ou manette'
    '4d36e97b-e325-11ce-bfc1-08002be10318' = 'disques'
    '4d36e96a-e325-11ce-bfc1-08002be10318' = 'disques'
}

function Get-SavoirBleus { if (-not $script:SavoirBleus) { $script:SavoirBleus = Import-PowerShellDataFile -LiteralPath $CatalogueBleus }; $script:SavoirBleus }
function Find-PiloteConnu([string]$Fichier) { foreach ($p in (Get-SavoirBleus).Pilotes) { if ($Fichier -match "^($($p.Motif))") { return $p } } }

# ------------------------------------------------------------------ Lire ------

# Points de contact avec Windows : les tests les remplacent.
function Get-DossierRapports {
    $dossier = try { (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl' -ErrorAction Stop).MinidumpDir } catch { }
    if ($dossier) { [Environment]::ExpandEnvironmentVariables($dossier) } else { "$env:SystemRoot\Minidump" }
}

# Le fichier du pilote tel qu'il est aujourd'hui sur le disque.
function Get-InfosPilote([string]$Nom) {
    if (-not $script:CheminsPilotes) {
        $script:CheminsPilotes = @{}
        foreach ($s in Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Services' -ErrorAction SilentlyContinue) {
            $chemin = "$($s.GetValue('ImagePath'))" -replace '^\\\?\?\\' -replace '^\\?SystemRoot\\', "$env:SystemRoot\" -replace '^system32\\', "$env:SystemRoot\System32\"
            if ($chemin -match '([^\\]+\.sys)$') { $script:CheminsPilotes[$matches[1]] = $chemin }
        }
    }
    $chemin = @($script:CheminsPilotes[$Nom], "$env:SystemRoot\System32\drivers\$Nom", "$env:SystemRoot\System32\$Nom") | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    if (-not $chemin) { return }
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($chemin)
    # La date de fabrication, écrite dans le fichier : différente de celle du rapport, le pilote a été remplacé depuis.
    $marque = try {
        $debut = [byte[]]::new(4096); $flux = [IO.File]::OpenRead($chemin)
        try { [void]$flux.Read($debut, 0, 4096) } finally { $flux.Dispose() }
        [BitConverter]::ToUInt32($debut, [BitConverter]::ToInt32($debut, 0x3C) + 8)
    } catch { 0 }
    @{ Chemin = $chemin; Editeur = "$($v.CompanyName)".Trim(); Description = "$($v.FileDescription)".Trim(); Version = "$($v.FileMajorPart).$($v.FileMinorPart).$($v.FileBuildPart).$($v.FilePrivatePart)"; Marque = $marque }
}

# Un rapport. Etat : Lu, EnTete (le code et la date seulement : rapport complet, ou liste des pilotes illisible) ou Illisible.
# Vus : les pilotes rencontrés, du plus probant au moins probant.
function Read-Rapport([string]$Chemin) {
    $flux = [IO.File]::Open($Chemin, 'Open', 'Read', 'ReadWrite')
    try {
        $o = [byte[]]::new([math]::Min($flux.Length, 32MB)); $lu = 0
        while ($lu -lt $o.Length -and ($n = $flux.Read($o, $lu, $o.Length - $lu))) { $lu += $n }
    }
    finally { $flux.Dispose() }
    if ($o.Length -lt 0x2000 -or [Text.Encoding]::ASCII.GetString($o, 0, 8) -ne 'PAGEDU64') { return @{ Etat = 'Illisible' } }
    $u32 = { param($p) [BitConverter]::ToUInt32($o, $p) }
    $u64 = { param($p) [BitConverter]::ToUInt64($o, $p) }
    $code = & $u32 0x38
    $parametres = @(0x40, 0x48, 0x50, 0x58 | ForEach-Object { & $u64 $_ })
    $r = @{
        Etat = 'EnTete'; Code = ConvertTo-CodeErreur ('0x{0:x8}' -f $code); Parametres = @($parametres | ForEach-Object { '0x{0:x}' -f $_ })
        Date = $(try { [datetime]::FromFileTimeUtc((& $u64 0xFA8)).ToLocalTime() } catch { [IO.File]::GetLastWriteTime($Chemin) }); Allume = [long]((& $u64 0x1030) / 1e7); Vus = @()
    }
    if ((& $u32 0xF98) -ne 4 -or $o.Length -lt 0x2080) { return $r }
    try {
        $texte = { param($p) $lettres = & $u32 $p; if (-not $lettres -or $lettres -gt 260) { throw 'nom illisible' }; (Split-Path ([Text.Encoding]::Unicode.GetString($o, $p + 4, 2 * $lettres).Trim([char]0)) -Leaf) }
        $liste = & $u32 0x2030
        $modules = @(for ($i = 0; $i -lt (& $u32 0x2034); $i++) {
                $l = $liste + 0x90 * $i; $base = & $u64 ($l + 0x38)
                @{ Nom = & $texte (& $u32 $l); Base = $base; Fin = $base + [uint64](& $u32 ($l + 0x48)); Marque = & $u32 ($l + 0x88) }
            })
        $bas = ($modules.Base | Measure-Object -Minimum).Minimum; $haut = ($modules.Fin | Measure-Object -Maximum).Maximum
        $trouver = { param($a) if ($a -ge $bas -and $a -lt $haut) { foreach ($m in $modules) { if ($a -ge $m.Base -and $a -lt $m.Fin) { return $m } } } }
        $vus = [ordered]@{}
        $noter = { param($m, $preuve) if ($m -and -not $vus.Contains($m.Nom)) { $vus[$m.Nom] = @{ Fichier = $m.Nom; Preuve = $preuve; Marque = $m.Marque } } }

        # 1. Celui que Windows désigne lui-même.
        if ($p = & $u32 0x2040) { $nom = & $texte $p; & $noter ($modules | Where-Object { $_.Nom -eq $nom } | Select-Object -First 1) 'Windows' }
        # 2. L'adresse du code fautif : elle est dans les paramètres de beaucoup de codes. Pour ceux de la mémoire, c'est ce qui a été abîmé.
        $memoire = (Get-Connus).Codes[$r.Code].Genre -eq 'Memoire'
        foreach ($p in $(if ($ParametreFautif.ContainsKey($r.Code)) { $parametres[$ParametreFautif[$r.Code]] } elseif (-not $memoire) { $parametres })) { if ($p) { & $noter (& $trouver $p) 'Adresse' } }
        # 3. 0x9F : la demande de veille restée sans réponse mène à l'appareil, donc à son pilote.
        if ($r.Code -eq '0x9F' -and $parametres[0] -eq 3) {
            $blocs = @(for ($i = 0; $i -lt (& $u32 0x207C); $i++) { $l = (& $u32 0x2078) + 16 * $i; @{ Debut = & $u64 $l; Ou = & $u32 ($l + 8); Taille = & $u32 ($l + 12) } })
            $lire = { param([uint64]$a) foreach ($b in $blocs) { if ($a -ge $b.Debut -and $a - $b.Debut + 8 -le $b.Taille) { return & $u64 ($b.Ou + [int]($a - $b.Debut)) } }; 0 }
            $etape = & $lire ($parametres[3] + 0xB8)
            foreach ($appareil in $(if ($etape) { & $lire ($etape + 0x28) }), $parametres[1]) {
                if (-not $appareil) { continue }
                $pilote = & $lire ($appareil + 8)
                if ($pilote) { & $noter (& $trouver (& $lire ($pilote + 0x18))) 'Appareil' }
            }
        }
        # 4. La pile, du plus récent au plus ancien. Sauf si la mémoire est en cause : n'importe quel pilote peut y être tombé.
        $pile = & $u32 0x2028; $taille = if ($memoire) { 0 } else { [math]::Min((& $u32 0x202C), $PileMax) }
        for ($i = 0; $i + 8 -le $taille; $i += 8) { & $noter (& $trouver (& $u64 ($pile + $i))) 'Pile' }
        $r.Vus = @($vus.Values); $r.Etat = 'Lu'
    }
    catch { }   # rapport coupé ou format inconnu : il reste le code et la date
    $r
}

# Le pilote à montrer du doigt, et les autres croisés. Un pilote ajouté passe avant ceux de Windows, qui sont presque toujours
# appelés par lui. Sauf pour 0x9F : l'appareil resté bloqué est connu, la pile n'a rien à voir.
function Resolve-Pilote($Vus, [string]$Code) {
    if ((Get-Connus).Codes[$Code].Genre -eq 'Materiel') { return @{ Autres = @() } }   # processeur ou mémoire : les pilotes n'y sont pour rien
    $complets = @(foreach ($v in $Vus) {
            $connu = Find-PiloteConnu $v.Fichier; $infos = Get-InfosPilote $v.Fichier
            @{
                Fichier = $v.Fichier; Preuve = $v.Preuve; Editeur = $infos.Editeur; Version = $infos.Version; Chemin = $infos.Chemin
                Nom     = $(if ($connu) { $connu.Nom } elseif ($infos.Description) { $infos.Description } else { $v.Fichier })
                Genre   = $(if ($connu) { "$($connu.Genre)" } else { 'Logiciel' })
                Windows = [bool]$(if ($connu) { $connu.Windows } else { $infos.Editeur -match '^Microsoft' })
                Change  = [bool]($infos.Marque -and $v.Marque -and $infos.Marque -ne $v.Marque)
                Parti   = -not $infos -and $v.Preuve -ne 'Microsoft'
            }
        })
    $ajoutes = @($complets | Where-Object { -not $_.Windows })
    $surs = @($complets | Where-Object { $_.Preuve -eq 'Appareil' -and $_.Genre })
    $choix = @($(if ($Code -eq '0x9F') { $surs })) + $ajoutes + @($complets | Where-Object { $_.Windows -and $_.Genre }) | Where-Object { $_ } | Select-Object -First 1
    if (-not $choix) { $choix = $null }   # un vrai vide : sinon il devient {} dans le fichier
    @{ Pilote = $choix; Autres = @($ajoutes | Where-Object { $_.Fichier -ne $choix.Fichier } | Select-Object -First 4 | ForEach-Object { "$($_.Nom) ($($_.Fichier))" }) }
}

# Un écran bleu par ligne, du plus récent au plus ancien. $Plantages vient du journal : le code y reste même quand le rapport a été effacé.
# Etat : celui du rapport, ou Efface, Refuse (il faut une autorisation), Complet (seulement le gros MEMORY.DMP).
# $Avant : les écrans bleus de l'analyse précédente. Ce qui a été lu avec une autorisation reste vrai, inutile de la redemander.
function Get-EcransBleus($Plantages, $Avant) {
    $refuse = $false; $rapports = @()
    try {
        $dossier = Get-DossierRapports
        $rapports = @(if ([IO.Directory]::Exists($dossier)) {
                foreach ($f in [IO.DirectoryInfo]::new($dossier).GetFiles('*.dmp') | Sort-Object LastWriteTime -Descending | Select-Object -First 20) {
                    try { $r = Read-Rapport $f.FullName; $r.Fichier = $f.FullName; if ($r.Etat -ne 'Illisible') { $r } } catch [UnauthorizedAccessException] { $refuse = $true } catch { }
                }
            })
    }
    catch { $refuse = $true }
    $dejaLus = @(if ($refuse) { $Avant | Where-Object { $_.Etat -in 'Lu', 'EnTete' } })
    $reponses = @(Read-Journal @{ LogName = 'Application'; ProviderName = 'Windows Error Reporting'; Id = 1001 } 1000 | Where-Object { $_.Properties.Count -gt 5 -and "$($_.Properties[2].Value)" -eq 'BlueScreen' })
    $liste = @(
        foreach ($p in $Plantages) {
            if ($p.Type -ne 'EcranBleu') { continue }
            $moment = [datetime]::Parse($p.Date, [Globalization.CultureInfo]::InvariantCulture); $nom = if ($p.Fichier) { Split-Path $p.Fichier -Leaf }
            # Par le nom, sinon par le code et la date : quand Windows garde aussi un MEMORY.DMP, le journal ne cite que lui.
            $r = $rapports | Where-Object { -not $_.Pris -and $nom -and (Split-Path $_.Fichier -Leaf) -eq $nom } | Select-Object -First 1
            if (-not $r) { $r = $rapports | Where-Object { -not $_.Pris -and $_.Code -eq $p.Code -and $_.Date -lt $moment.AddMinutes(5) -and $_.Date -gt $moment.AddDays(-1) } | Sort-Object { $_.Date } -Descending | Select-Object -First 1 }
            if ($r) { $r.Pris = $true }
            @{ Date = $moment; Code = $p.Code; Parametres = @($p.Parametres | Where-Object { $_ }); Fichier = $p.Fichier; Rapport = $r }
        }
        foreach ($r in $rapports) { if (-not $r.Pris) { @{ Date = $r.Date; Code = $r.Code; Parametres = $r.Parametres; Fichier = $r.Fichier; Rapport = $r } } }   # le journal a été vidé
    )
    $suivant = [datetime]::MaxValue
    foreach ($b in $liste | Sort-Object { $_.Date } -Descending | Select-Object -First 30) {
        $r = $b.Rapport; $vus = @($r.Vus | Where-Object { $_ })
        $limite = $suivant; $suivant = $b.Date.AddMinutes(-5)
        if (-not $r -and ($deja = $dejaLus | Where-Object { $_.Date -eq $b.Date.ToString('s') } | Select-Object -First 1)) { $deja; continue }
        if (-not $vus) {
            # Microsoft renvoie parfois le nom du pilote, quand Windows lui a envoyé le rapport : après ce plantage, et avant le suivant.
            $reponse = $reponses | Where-Object { $_.TimeCreated -ge $b.Date.AddMinutes(-5) -and $_.TimeCreated -lt $b.Date.AddDays(2) -and $_.TimeCreated -lt $limite -and "$($_.Properties[0].Value)" -match 'IMAGE_([\w\-.]+?\.(?:sys|dll|exe))' } | Select-Object -Last 1
            if ($reponse) { $vus = @(@{ Fichier = [regex]::Match("$($reponse.Properties[0].Value)", 'IMAGE_([\w\-.]+?\.(?:sys|dll|exe))').Groups[1].Value; Preuve = 'Microsoft' }) }
        }
        $dit = Resolve-Pilote $vus $b.Code
        [ordered]@{
            Date       = $b.Date.ToString('s')
            Moment     = $(if ($r) { $r.Date } else { $b.Date }).ToString('s')
            Exact      = [bool]$r
            Code       = $b.Code
            Parametres = @(if ($r) { $r.Parametres } else { $b.Parametres })
            Fichier    = $(if ($r) { $r.Fichier } else { "$($b.Fichier)" })
            Etat       = $(if ($r) { $r.Etat } elseif ($refuse) { 'Refuse' } elseif ($b.Fichier -like '*\MEMORY.DMP' -and (Test-Path -LiteralPath $b.Fichier)) { 'Complet' } else { 'Efface' })
            Allume     = [long]$r.Allume
            Pilote     = $dit.Pilote
            Autres     = @($dit.Autres)
        }
    }
}

function Format-Editeur([string]$Nom) {
    foreach ($m in 'AMD', 'NVIDIA', 'Intel', 'Realtek', 'Logitech', 'Microsoft', 'MediaTek', 'Razer', 'Corsair', 'SteelSeries') { if ($Nom -match "\b$m\b") { return $m } }
    if ($Nom -match 'Advanced Micro') { return 'AMD' }
    ($Nom -replace ',?\s+(Inc|LLC|Ltd|Limited|Corp|Corporation|GmbH|Co|S\.?A\.?S?|Technolog\w+)\b.*$').Trim()
}

# Les pilotes changés sur ce PC et les mises à jour de Windows, regroupés par installation. Un pilote revu à chaque démarrage
# (VPN, disque virtuel) n'est compté qu'à son arrivée, et le premier jour du journal ne compte pas : on ne sait pas ce qu'il y avait avant.
function Get-NouveauxPilotes {
    $lus = @(try { Read-Journal @{ LogName = 'Microsoft-Windows-Kernel-PnP/Configuration'; Id = 400 } 5000 | Sort-Object TimeCreated } catch { })
    $debut = if ($lus) { $lus[0].TimeCreated.AddDays(1) }
    $connus = @{}; $parAppareil = @{}
    $changes = @(
        foreach ($e in $lus) {
            $p = $e.Properties
            if ($p.Count -lt 12 -or "$($p[1].Value)" -notlike 'oem*' -or "$($p[6].Value)" -eq 'True') { continue }   # livré avec Windows
            $nom = if ($p.Count -gt 14 -and $p[14].Value) { "$($p[14].Value)" -replace '\.inf.*$' } else { "$($p[1].Value)" -replace '\.inf$' }
            $cle = "$nom $($p[4].Value)"; $appareil = "$($p[0].Value)"
            $nouveau = -not $connus.ContainsKey($cle) -or ($parAppareil[$appareil] -and $parAppareil[$appareil] -ne $cle)
            $connus[$cle] = $true; $parAppareil[$appareil] = $cle
            if ($nouveau -and $e.TimeCreated -ge $debut) { @{ Date = $e.TimeCreated; Editeur = Format-Editeur "$($p[5].Value)"; Classe = $NomsClasses["$($p[2].Value)".Trim('{', '}').ToLower()]; Nom = $cle.Trim() } }
        }
        foreach ($e in Read-Journal @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-WindowsUpdateClient'; Id = 19 } 300) {
            $titre = "$($e.Properties[0].Value)"
            if ($titre -match 'KB\d+' -and $titre -notmatch 'KB2267602|KB4052623|KB890830|Defender') { @{ Date = $e.TimeCreated; Editeur = 'Windows'; Nom = $titre } }   # sans les définitions de l'antivirus, presque quotidiennes
        }
    )
    $groupes = [Collections.Generic.List[object]]::new()
    foreach ($c in $changes | Sort-Object { $_.Date }) {
        $g = $groupes | Where-Object { $_.Editeur -eq $c.Editeur -and ($c.Date - $_.Fin).TotalMinutes -lt 60 } | Select-Object -Last 1
        if (-not $g) { $g = @{ Date = $c.Date; Fin = $c.Date; Editeur = $c.Editeur; Classes = @(); Noms = @() }; $groupes.Add($g) }
        $g.Fin = $c.Date
        if ($c.Classe -and $c.Classe -notin $g.Classes) { $g.Classes += $c.Classe }
        if ($c.Nom -notin $g.Noms) { $g.Noms += $c.Nom }
    }
    foreach ($g in $groupes | Select-Object -Last 60) { [ordered]@{ Date = $g.Date.ToString('s'); Editeur = $g.Editeur; Classes = @($g.Classes); Noms = @($g.Noms | Select-Object -First 12) } }
}

# --------------------------------------------------------------- Montrer ------

$LignesBleus = [ordered]@{}
$MontresBleus = 5   # les autres sont dans la fenêtre « Plantages du PC »
$NomsPreuves = @{
    Windows   = 'Windows le désigne lui-même dans son rapport.'
    Adresse   = 'L''erreur s''est produite dans son code.'
    Appareil  = 'C''est lui qui n''a pas répondu.'
    Pile      = 'Il travaillait au moment du plantage : c''est une piste, pas une preuve.'
    Microsoft = 'D''après l''analyse de Microsoft.'
}

function Format-Ecart([timespan]$Duree) {
    if ($Duree.TotalMinutes -lt 1) { 'moins d''une minute' } elseif ($Duree.TotalHours -lt 1) { "$([int][math]::Floor($Duree.TotalMinutes)) min" }
    elseif ($Duree.TotalHours -lt 48) { "$([int][math]::Round($Duree.TotalHours)) h" } else { "$([int][math]::Floor($Duree.TotalDays)) jours" }
}

# Ce qui avait changé dans les jours d'avant, du plus proche au plus ancien.
function Get-ChangementsAvant([datetime]$Moment, [double]$Jours = $JoursAvant) {
    @($script:Evenements.Changements | Where-Object { $_ } | ForEach-Object { @{ Quand = ConvertTo-Moment $_.Date; Editeur = $_.Editeur; Classes = @($_.Classes | Where-Object { $_ }); Noms = @($_.Noms | Where-Object { $_ }) } } |
            Where-Object { $_.Quand -lt $Moment -and ($Moment - $_.Quand).TotalDays -le $Jours } | Sort-Object { $_.Quand } -Descending)
}
function Format-Changement($Change) { if ($Change.Editeur -eq 'Windows') { 'mise à jour de Windows' } else { "pilotes $($Change.Editeur)$(if ($Change.Classes) { " ($($Change.Classes -join ', '))" })" } }
function Get-TexteAvant([datetime]$Moment, [double]$Jours = $JoursAvant) {
    $c = @(Get-ChangementsAvant $Moment $Jours)[0]
    if ($c) { " Changé $(Format-Ecart ($Moment - $c.Quand)) avant : $(Format-Changement $c)." }
}

function Get-GenreBleu($Bleu) {
    foreach ($g in $Bleu.Pilote.Genre, (Get-Connus).Codes["$($Bleu.Code)"].Genre) { if ($g) { return $g } }
    'Pilote'
}
function Get-RechercheBleu($Bleu) { "$($Bleu.Code) $((Get-Connus).Codes["$($Bleu.Code)"].Nom) $($Bleu.Pilote.Fichier) Windows".Replace('  ', ' ') }

# En une phrase : le pilote, sinon la piste donnée par le code.
function Get-PisteBleu($Bleu) {
    if ($Bleu.Pilote) { return "Pilote probable : $($Bleu.Pilote.Nom) ($($Bleu.Pilote.Fichier)).$(if ($Bleu.Pilote.Change) { ' Il a été remplacé depuis : attends de voir si ça recommence.' } elseif ($Bleu.Pilote.Parti) { ' Il n''est plus sur ce PC.' })" }
    $c = (Get-Connus).Codes["$($Bleu.Code)"]
    if ($c) { "Piste : $($c.Texte)." } else { "Code $($Bleu.Code)." }
}

function Get-BleuDe([string]$Date) { $script:Evenements.Bleus | Where-Object { $_.Date -eq $Date } | Select-Object -First 1 }

function Update-EcransBleus {
    $bleus = @($script:Evenements.Bleus | Where-Object { $_ })
    $elements = @(
        foreach ($b in $bleus | Select-Object -First $MontresBleus) { @{ Cle = "$($b.Date)"; Bleu = $b } }
        if ($Rangees.RapportsPlantage.Lu -eq 'Desactive') { @{ Cle = 'activer'; Titre = 'Windows ne garde aucun rapport'; Detail = 'Au prochain écran bleu, impossible de trouver le pilote en cause. Un rapport pèse à peine quelques Mo.'; Bouton = 'Les garder'; Action = { Enable-Rapports } } }
        if (@($bleus | Where-Object { $_.Etat -eq 'Refuse' })) { @{ Cle = 'lire'; Titre = 'Rapports protégés'; Detail = 'Windows demande une autorisation pour les lire.'; Bouton = 'Lire les rapports'; Action = { Read-RapportsProteges } } }
    )
    $UI.BlocBleus.Visibility = if ($elements) { 'Visible' } else { 'Collapsed' }
    Sync-Lignes $UI.ListeBleus $LignesBleus $elements ${function:New-LigneBleu} ${function:Update-LigneBleu}
    # Le même pilote dans plusieurs rapports : c'est le meilleur indice.
    $repete = $bleus | Where-Object { $_.Pilote } | Group-Object { $_.Pilote.Nom } | Sort-Object Count -Descending | Select-Object -First 1
    Set-Texte $UI.ConclusionBleus $(
        if ($repete.Count -gt 1) { "$($repete.Name) revient dans $($repete.Count) écrans bleus sur $($bleus.Count) : commence par lui." }
        elseif ($bleus.Count -gt $MontresBleus) { "Les $MontresBleus derniers sur $($bleus.Count). Clique sur « Écrans bleus » au-dessus pour tout voir." })
}

function New-LigneBleu($Element) {
    $bouton = if ($Element.Bleu) { New-Bouton 'Rapport' $Element.Cle { param($cle) Show-RapportBleu $cle } } else { New-Bouton $Element.Bouton $null $Element.Action }
    New-Ligne '' '' $bouton
}
function Update-LigneBleu($Ligne, $Element) {
    $b = $Element.Bleu
    if (-not $b) { $Ligne.Titre.Text = $Element.Titre; Set-Detail $Ligne $Element.Detail; return Set-Icone $Ligne ([string][char]0xE946) 'Alerte' }
    $moment = ConvertTo-Moment $b.Moment
    $Ligne.Titre.Text = "Écran bleu $(Format-Moment $moment)"
    Set-Detail $Ligne "$(Get-PisteBleu $b)$(Get-TexteAvant $moment)"
    Set-Icone $Ligne ([string][char]0xE7F8) 'Critique'
}

function Enable-Rapports { Start-Changements @(@{ Id = 'RapportsPlantage'; Voulu = 'Active' }) }
function Read-RapportsProteges {
    [void](Start-Tache -Admin 'Lecture des rapports...' "-File `"$(Join-Path $PSScriptRoot 'Evenements.ps1')`" -Analyser -Vers `"$FichierEvenements`"" { param($p) Complete-Analyse ($p.ExitCode -eq 0) })
}

# Une chose à essayer : ouvre l'onglet ou l'outil de Windows.
function Open-Solution($Solution) {
    if ($Solution.Programme) { try { Start-Process $Solution.Programme } catch { Set-Statut 'Windows n''a pas ouvert cet outil.' } }
    else { Close-Fiche; $UI[$Solution.Onglet].IsChecked = $true }
}

function Get-EtatRapport($Bleu) {
    switch ($Bleu.Etat) {
        'Efface' { 'Le rapport de Windows n''existe plus : un nettoyage l''a sans doute effacé. Opti Monor garde maintenant les prochains.' }
        'Refuse' { 'Windows demande une autorisation pour lire ce rapport : bouton « Lire les rapports » dans l''onglet.' }
        'Complet' { 'Windows n''a gardé que le gros rapport (MEMORY.DMP), qu''Opti Monor ne sait pas lire.' }
        'EnTete' { 'Le rapport ne contient pas la liste des pilotes.' }
        default { if ((Get-Connus).Codes["$($Bleu.Code)"].Genre -eq 'Materiel') { 'Ce code vient du matériel, pas d''un pilote.' } else { 'Aucun pilote ne ressort de ce rapport.' } }
    }
}

function Show-RapportBleu([string]$Date) {
    $b = Get-BleuDe $Date; $script:BleuOuvert = $Date
    $code = (Get-Connus).Codes["$($b.Code)"]; $p = $b.Pilote; $moment = ConvertTo-Moment $b.Moment
    $avant = @(Get-ChangementsAvant $moment)
    Show-Fiche @{
        Titre = "Écran bleu $(Format-Moment $moment)"
        Texte = $(if ($code) { "$($code.Nom) ($($b.Code)). Piste donnée par ce code : $($code.Texte)." } else { "Code $($b.Code)." })
        Lignes = @(
            @{ Groupe = 'Pilote probable' }
            if ($p) {
                @{ Nom = $p.Nom; Detail = (@($p.Fichier; $(if ($p.Version -and -not $p.Change) { "version $($p.Version)" }); $p.Editeur) | Where-Object { $_ }) -join ', '; Souci = $(if ($p.Change) { 'Il a été remplacé depuis ce plantage : attends de voir si ça recommence.' } elseif ($p.Parti) { 'Il n''est plus sur ce PC.' }) }
                @{ Nom = 'Pourquoi lui'; Detail = $NomsPreuves["$($p.Preuve)"] }
                if (@($b.Autres | Where-Object { $_ })) { @{ Nom = 'Aussi en marche à ce moment'; Detail = "$($b.Autres -join ', ')." } }
            }
            else { @{ Nom = 'Pas trouvé'; Detail = Get-EtatRapport $b } }
            if ($avant) { @{ Groupe = 'Ce qui avait changé juste avant' } }
            foreach ($c in $avant | Select-Object -First 4) {
                $nom = Format-Changement $c
                @{ Nom = "$($nom.Substring(0, 1).ToUpper())$($nom.Substring(1))"; Detail = "$(Format-Ecart ($moment - $c.Quand)) avant, $(Format-Moment $c.Quand). $(@($c.Noms | Select-Object -First 6) -join ', ')$(if ($c.Noms.Count -gt 6) { '...' } else { '.' })" }
            }
            @{ Groupe = 'Quoi essayer, dans l''ordre' }
            foreach ($s in @($code.Faire | Where-Object { $_ -and -not $p }) + @((Get-SavoirBleus).Genres[(Get-GenreBleu $b)])) {
                @{ Nom = $s.Nom; Detail = $s.Detail; Controle = $(if ($s.Bouton) { New-Bouton $s.Bouton $s { param($s) Open-Solution $s } }) }
            }
            @{ Groupe = 'Détails techniques' }
            if ($b.Allume) { @{ Nom = "Le PC tournait depuis $(Format-Ecart ([timespan]::FromSeconds($b.Allume)))" } }
            @{ Nom = 'Paramètres'; Detail = "$(@($b.Parametres | Where-Object { $_ }) -join ', ')" }
            if ($b.Fichier) { @{ Nom = 'Rapport'; Detail = "$($b.Fichier)$(if ($b.Etat -eq 'Efface') { ' (effacé)' })"; Controle = $(if (Test-Path -LiteralPath $b.Fichier) { New-Bouton 'Montrer le fichier' $b.Fichier { param($f) Start-Process explorer.exe -ArgumentList "/select,`"$f`"" } }) } }
        )
        Valider = 'Chercher sur Internet'; Action = { Open-Page "https://www.google.com/search?q=$([uri]::EscapeDataString((Get-RechercheBleu (Get-BleuDe $script:BleuOuvert))))" }
        Autre = 'Copier le rapport'; ActionAutre = { Copy-RapportBleu $script:BleuOuvert }
    }
}

# À coller dans un message à quelqu'un qui s'y connaît. Ni nom d'utilisateur, ni nom du PC.
function Get-TexteRapportBleu([string]$Date) {
    $b = Get-BleuDe $Date; $moment = ConvertTo-Moment $b.Moment; $p = $b.Pilote
    if (-not $script:EtatPc) { $script:EtatPc = Read-EtatPc }
    $e = $script:EtatPc; $bios = $e.Bios
    @(
        "Écran bleu du $($moment.ToString('dd/MM/yyyy HH:mm'))"
        "Code : $($b.Code) $((Get-Connus).Codes["$($b.Code)"].Nom) ($(@($b.Parametres | Where-Object { $_ }) -join ', '))"
        "Pilote probable : $(if ($p) { "$($p.Fichier) ($($p.Nom)$(if ($p.Version) { ", version $($p.Version)" })), trouvé par : $($p.Preuve)" } else { 'pas trouvé' })"
        if (@($b.Autres | Where-Object { $_ })) { "Aussi en marche : $($b.Autres -join ', ')" }
        foreach ($c in @(Get-ChangementsAvant $moment) | Select-Object -First 4) { "Changé $(Format-Ecart ($moment - $c.Quand)) avant : $(Format-Changement $c) : $($c.Noms -join ', ')" }
        "PC : $($e.Processeur), $(@($e.Cartes | ForEach-Object { $_.Nom }) -join ' + '), $($bios.Marque) $($bios.Modele) BIOS $($bios.Bios), Windows $([Environment]::OSVersion.Version.Build)"
    ) -join "`r`n"
}
function Copy-RapportBleu([string]$Date) {
    try { [Windows.Clipboard]::SetText((Get-TexteRapportBleu $Date)); Set-Statut 'Rapport copié : colle-le dans un message.' } catch { Set-Statut 'Le rapport n''a pas pu être copié. Réessaie.' }
}
