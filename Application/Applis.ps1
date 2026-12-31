# Onglet Applis : l'accélération matérielle des programmes installés, leurs overlays, et ce qui utilise la carte
# graphique en direct. Les programmes connus sont dans Applis.psd1.
# Chargé par Application.ps1, et relancé à part quand il faut fermer un programme, changer son réglage puis le rouvrir :
#   -ProgrammeAppli Brave -GenreAppli Acceleration -EtatAppli Desactive
param(
    [string]$ProgrammeAppli,
    [string]$GenreAppli,
    [string]$EtatAppli,
    [string]$CatalogueApplis = (Join-Path $PSScriptRoot 'Applis.psd1')
)

$Genres = [ordered]@{
    Acceleration    = @{ Nom = 'Accélération matérielle'; Active = 'activée'; Desactive = 'désactivée' }
    Overlay         = @{ Nom = 'Overlay'; Active = 'activé'; Desactive = 'désactivé' }
    Confidentialite = @{ Nom = 'Envoi de données'; Active = 'activé'; Desactive = 'désactivé' }   # voir Confidentialite.ps1
}

# ---------------------------------------------------- Programmes installés ------

function Get-ProfilFirefox {
    $base = "$env:APPDATA\Mozilla\Firefox"
    if (-not (Test-Path -LiteralPath "$base\profiles.ini")) { return }
    $texte = [IO.File]::ReadAllText("$base\profiles.ini")
    $m = [regex]::Match($texte, '(?m)^\[Install[^\]]*\][^\[]*?^Default=([^\r\n]+)')   # profil de la version installée
    if (-not $m.Success) { $m = [regex]::Match($texte, '(?m)^Path=([^\r\n]+)[^\[]*?^Default=1') }
    if (-not $m.Success) { return }
    $chemin = $m.Groups[1].Value.Trim().Replace('/', '\')
    if ([IO.Path]::IsPathRooted($chemin)) { $chemin } else { Join-Path $base $chemin }
}

# Remplace {Steam}, {Firefox}, {Installe:...} et %VARIABLE%. Rien si le programme n'est pas là.
function Resolve-Chemin([string]$Chemin) {
    $m = [regex]::Match($Chemin, '\{(Steam|Firefox|Installe:([^}]+))\}')
    if ($m.Success) {
        $dossier = switch -Wildcard ($m.Groups[1].Value) {
            'Steam' { (Get-Valeur 'HKCU:\Software\Valve\Steam' 'SteamPath').Valeur }
            'Firefox' { Get-ProfilFirefox }
            default {
                foreach ($r in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software') { (Get-Valeur "$r\Microsoft\Windows\CurrentVersion\Uninstall\$($m.Groups[2].Value)" 'InstallLocation').Valeur }
            }
        }
        $dossier = @($dossier | Where-Object { $_ })[0]
        if (-not $dossier) { return }
        $Chemin = $Chemin.Replace($m.Value, "$dossier".Replace('/', '\').TrimEnd('\'))
    }
    [Environment]::ExpandEnvironmentVariables($Chemin)
}

function Find-Existants($Chemins) { foreach ($c in $Chemins) { if ($c) { $r = Resolve-Chemin $c; if ($r -and (Test-Path -LiteralPath $r)) { $r } } } }

# Le catalogue, réduit aux programmes de ce PC. Chemins : leurs .exe trouvés.
function Get-CatalogueApplis {
    $contenu = Import-PowerShellDataFile -LiteralPath $CatalogueApplis
    $contenu.Programmes = @(foreach ($p in $contenu.Programmes) {
            $p.Chemins = @(Find-Existants $p.Exe)
            if ($p.Chemins -or @(Find-Existants $p.Presence)) { $p }
        })
    $contenu
}

function Test-Appartient($Programme, [string]$Nom, [string]$Chemin) {
    if ($Nom -notin $Programme.Processus) { return $false }
    if (-not $Chemin) { return $true }
    foreach ($c in $Programme.Chemins) { if ($Chemin.StartsWith("$(Split-Path $c)\", [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    foreach ($m in $Programme.Motifs) { if ($m -and $Chemin -like $m) { return $true } }
    -not $Programme.Chemins -and -not $Programme.Motifs
}

function Get-ProcessusProgramme($Programme) {
    $session = (Get-Process -Id $PID).SessionId
    Get-Process -Name $Programme.Processus -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session -and (Test-Appartient $Programme $_.ProcessName $_.Path) }
}

# ---------------------------------------------------- Fichiers de réglages ------
# On ne change que la valeur voulue, à sa place, puis on relit. Le reste du fichier n'est jamais réécrit ni recopié ailleurs.

function Read-Texte([string]$Fichier) {
    $flux = [IO.FileStream]::new($Fichier, 'Open', 'Read', 'ReadWrite, Delete')
    try { $memoire = [IO.MemoryStream]::new(); $flux.CopyTo($memoire); $octets = $memoire.ToArray() } finally { $flux.Dispose() }
    $debut = if ($octets.Length -ge 3 -and $octets[0] -eq 0xEF -and $octets[1] -eq 0xBB -and $octets[2] -eq 0xBF) { 3 } else { 0 }
    @{ Texte = [Text.UTF8Encoding]::new($false, $true).GetString($octets, $debut, $octets.Length - $debut); Marque = [bool]$debut }   # refuse ce qui n'est pas de l'UTF-8
}

# Écrit à côté puis remplace. Un programme qui vient de se fermer peut garder son fichier un instant.
function Save-Texte([string]$Fichier, [string]$Texte, [bool]$Marque) {
    $provisoire = "$Fichier.optimonor"
    foreach ($essai in 1..6) {
        try {
            [IO.File]::WriteAllText($provisoire, $Texte, [Text.UTF8Encoding]::new($Marque))
            [IO.File]::Replace($provisoire, $Fichier, [NullString]::Value)
            return
        }
        catch {
            Remove-Item -LiteralPath $provisoire -Force -ErrorAction SilentlyContinue
            if ($essai -eq 6) { throw 'son fichier de réglages est bloqué' }
            Start-Sleep -Milliseconds 400
        }
    }
}

# --- JSON ---

function Read-ArbreJson([string]$Texte) {
    if (-not $script:LecteurJson) {
        Add-Type -AssemblyName System.Web.Extensions
        $script:LecteurJson = [Web.Script.Serialization.JavaScriptSerializer]@{ MaxJsonLength = [int]::MaxValue; RecursionLimit = 500 }
    }
    , $script:LecteurJson.DeserializeObject([regex]::Replace($Texte, ',(?=\s*[}\]])', ' '))
}

# Commentaires remplacés par des espaces : les positions restent celles du fichier.
function Hide-Commentaires([string]$Texte) {
    [regex]::Replace($Texte, '("(?:[^"\\]|\\.)*")|//[^\r\n]*|/\*[\s\S]*?\*/', { param($m) if ($m.Groups[1].Success) { $m.Value } else { ' ' * $m.Length } })
}

function Get-ValeurArbre($Arbre, [string[]]$Noms) {
    foreach ($n in $Noms) { if ($Arbre -isnot [Collections.IDictionary] -or -not $Arbre.ContainsKey($n)) { return $null }; $Arbre = $Arbre[$n] }
    if ($Arbre -is [bool]) { "$Arbre".ToLower() } elseif ($Arbre -is [string]) { "`"$Arbre`"" } else { "$Arbre" }
}

function Remove-ValeurArbre($Arbre, [string[]]$Noms) {
    $parent = $Arbre
    foreach ($n in $Noms | Select-Object -SkipLast 1) { if ($parent -isnot [Collections.IDictionary] -or -not $parent.ContainsKey($n)) { return }; $parent = $parent[$n] }
    if ($parent -is [Collections.IDictionary]) { [void]$parent.Remove($Noms[-1]) }
    if ($Noms.Count -gt 1 -and -not $parent.Count) { [void]$Arbre.Remove($Noms[0]) }
}

# Vrai si la valeur est la bonne et que rien d'autre n'a bougé dans le fichier.
function Test-SeulChangement([string]$Avant, [string]$Apres, [string[]]$Noms, [string]$Voulu) {
    try { $a = Read-ArbreJson $Avant; $b = Read-ArbreJson $Apres } catch { return $false }
    if ((Get-ValeurArbre $b $Noms) -cne $Voulu) { return $false }
    Remove-ValeurArbre $a $Noms; Remove-ValeurArbre $b $Noms
    $script:LecteurJson.Serialize($a) -ceq $script:LecteurJson.Serialize($b)
}

function Set-ValeurJson([string]$Texte, $Reglage, [string]$Voulu) {
    $net = if ($Reglage.Commentaires) { Hide-Commentaires $Texte } else { $Texte }
    $noms = @($Reglage.Cle -split '/')
    $departs = @(0)
    if ($noms.Count -gt 1) { $departs = @([regex]::Matches($net, "`"$([regex]::Escape($noms[-2]))`"\s*:\s*\{") | ForEach-Object { $_.Index + $_.Length }) }
    $remplacements = @(
        # La valeur est déjà là : on la remplace.
        $motif = [regex]::new("`"$([regex]::Escape($noms[-1]))`"\s*:\s*(`"(?:[^`"\\]|\\.)*`"|[\w.+-]+)")
        foreach ($d in $departs) { foreach ($m in @($motif.Matches($net, $d) | Select-Object -First 5)) { @{ Place = $m.Groups[1].Index; Longueur = $m.Groups[1].Length; Texte = $Voulu } } }
        # Sinon on l'ajoute en premier, avec la même mise en page que la suite.
        $racine = $net.IndexOf('{') + 1
        $ajouts = @(if ($noms.Count -gt 1) { foreach ($d in $departs) { @{ Place = $d; Texte = "`"$($noms[-1])`"" } } })
        if ($noms.Count -le 2) { $ajouts += @{ Place = $racine; Texte = $(if ($noms.Count -gt 1) { "`"$($noms[0])`"" } else { "`"$($noms[-1])`"" }); Complet = $noms.Count -gt 1 } }
        foreach ($a in $ajouts) {
            $marge = [regex]::new('\G\s*').Match($net, $a.Place).Value
            if ($marge -match '^([ \t]*\r?\n)[\s\S]*?([ \t]*)$') { $marge = $matches[1].TrimStart(' ', "`t") + $matches[2] }
            $espace = if ($marge) { ' ' } else { '' }
            $valeur = if ($a.Complet) { "{$espace`"$($noms[-1])`":$espace$Voulu$espace}" } else { $Voulu }
            $virgule = if ([regex]::new('\G\s*\}').IsMatch($net, $a.Place)) { '' } else { ',' }
            @{ Place = $a.Place; Longueur = 0; Texte = "$marge$($a.Texte):$espace$valeur$virgule" }
        }
    )
    foreach ($r in $remplacements) {
        $essai = $net.Remove($r.Place, $r.Longueur).Insert($r.Place, $r.Texte)
        if (Test-SeulChangement $net $essai $noms $Voulu) { return $Texte.Remove($r.Place, $r.Longueur).Insert($r.Place, $r.Texte) }
    }
    throw 'son fichier de réglages n''a pas la forme attendue'
}

# --- Les autres : une ligne de texte, YAML, fichiers de Steam ---

# Là où se trouve la valeur, ou $null si elle n'est pas dans le fichier.
function Find-Valeur([string]$Texte, $Reglage) {
    $cle = @("$($Reglage.Cle)" -split '/' | ForEach-Object { [regex]::Escape($_) })
    $motif = switch ($Reglage.Format) {
        'Ligne' { "(?m)^$([regex]::Escape($Reglage.Avant))(.*?)$([regex]::Escape("$($Reglage.Apres)"))[ \t]*\r?$" }
        'Yaml' { "(?m)^$($cle[0]):[ \t]*\r?\n(?:[ \t]+[^\r\n]*\r?\n)*?[ \t]+$($cle[1]):[ \t]*([^\s#]+)" }
        'Vdf' { "(?m)^\t`"$($cle[0])`"[ \t]*\r?\n\t\{\r?\n(?:\t\t[^\r\n]*\r?\n)*?\t\t`"$($cle[1])`"[ \t]+`"([^`"]*)`"" }
    }
    $m = [regex]::Match($Texte, $motif)
    if ($m.Success) { $m.Groups[1] }
}

function Set-ValeurTexte([string]$Texte, $Reglage, [string]$Voulu) {
    if ($Reglage.Format -eq 'Json') { return Set-ValeurJson $Texte $Reglage $Voulu }
    $place = Find-Valeur $Texte $Reglage
    if ($place) { return $Texte.Remove($place.Index, $place.Length).Insert($place.Index, $Voulu) }
    $saut = if ($Texte.Contains("`r`n")) { "`r`n" } else { "`n" }
    switch ($Reglage.Format) {
        'Ligne' {
            $ligne = "$($Reglage.Avant)$Voulu$($Reglage.Apres)"
            $section = if ($Reglage.Section) { [regex]::Match($Texte, "(?m)^\[$([regex]::Escape($Reglage.Section))\][ \t]*\r?\n") }
            if ($section.Success) { return $Texte.Insert($section.Index + $section.Length, "$ligne$saut") }
            $fin = if ($Texte -and -not $Texte.EndsWith("`n")) { $saut } else { '' }
            return "$Texte$fin$(if ($Reglage.Section) { "[$($Reglage.Section)]$saut" })$ligne$saut"
        }
        'Vdf' {
            $noms = $Reglage.Cle -split '/'
            $bloc = [regex]::Match($Texte, "(?m)^\t`"$([regex]::Escape($noms[0]))`"[ \t]*\r?\n\t\{\r?\n")
            $ligne = "`t`t`"$($noms[1])`"`t`t`"$Voulu`"$saut"
            if ($bloc.Success) { return $Texte.Insert($bloc.Index + $bloc.Length, $ligne) }
            $fin = [regex]::Match($Texte, '(?m)^\}\s*\z')   # un compte où ce groupe n'existe pas encore
            if ($fin.Success) { return $Texte.Insert($fin.Index, "`t`"$($noms[0])`"$saut`t{$saut$ligne`t}$saut") }
        }
    }
    throw 'son fichier de réglages n''a pas la forme attendue'
}

function Get-ValeurTexte([string]$Texte, $Reglage) {
    if ($Reglage.Format -eq 'Json') { return Get-ValeurArbre (Read-ArbreJson $(if ($Reglage.Commentaires) { Hide-Commentaires $Texte } else { $Texte })) @($Reglage.Cle -split '/') }
    $place = Find-Valeur $Texte $Reglage
    if ($place) { $place.Value }
}

function Get-FichiersReglage($Reglage) {
    foreach ($f in $Reglage.Fichier) {
        $chemin = Resolve-Chemin $f
        if (-not $chemin) { continue }
        # Seule l'étoile est un motif : un dossier « Jeux [SSD] » est à prendre tel quel.
        if ($chemin.Contains('*')) { Get-Item -Path ([WildcardPattern]::Escape($chemin).Replace('`*', '*')) -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName } }
        elseif (Test-Path -LiteralPath $chemin) { $chemin }
    }
}
# Creer : ce programme marche sans fichier de réglages, tout y est alors d'office. Le fichier est créé au premier changement.
function Get-FichierACreer($Reglage) {
    if (-not $Reglage.Creer) { return }
    foreach ($f in $Reglage.Fichier) { $chemin = Resolve-Chemin $f; if ($chemin -and (Test-Path -LiteralPath (Split-Path $chemin) -PathType Container)) { return $chemin } }
}

# ------------------------------------------------------------ Lire et changer ------

function Get-ValeurVoulue($Reglage, [bool]$Actif) {
    if ($Actif) { if ($null -ne $Reglage.Oui) { $Reglage.Oui } else { 'true' } } else { if ($null -ne $Reglage.Non) { $Reglage.Non } else { 'false' } }
}

# 'Active', 'Desactive', 'Partiel', 'Absent' (jamais ouvert, ou pas installé) ou 'Inconnu' (illisible).
# Un réglage jamais touché n'est pas dans le fichier : tous ces programmes l'activent alors d'office.
function Get-EtatAppli($Reglage) {
    try {
        if ($Reglage.Format -eq 'Moteur') { if ($Rangees[$Reglage.Cle]) { return $Rangees[$Reglage.Cle].Lu } else { return 'Absent' } }
        if ($Reglage.Format -eq 'RegistreNom') {
            if ((Get-Valeur $Reglage.Chemin $Reglage.Cle).Existe) { return 'Active' }
            if ((Get-Valeur $Reglage.Chemin "$($Reglage.Cle).OptiMonor").Existe) { return 'Desactive' } else { return 'Absent' }
        }
        $valeurs = @(
            if ($Reglage.Format -eq 'Registre') { foreach ($n in $Reglage.Cle) { @{ V = (Get-Valeur $Reglage.Chemin $n).Valeur } } }
            else { foreach ($f in Get-FichiersReglage $Reglage) { @{ V = Get-ValeurTexte (Read-Texte $f).Texte $Reglage } } }
        )
        if (-not $valeurs) { return $(if (Get-FichierACreer $Reglage) { 'Active' } else { 'Absent' }) }
        $oui = "$(Get-ValeurVoulue $Reglage $true)"; $non = "$(Get-ValeurVoulue $Reglage $false)"
        $etats = @($valeurs | ForEach-Object { if ($null -eq $_.V -or "$($_.V)" -eq $oui) { 'Active' } elseif ("$($_.V)" -eq $non) { 'Desactive' } elseif ("$($_.V)" -in $Reglage.EnPartie) { 'Partiel' } else { 'Inconnu' } } | Select-Object -Unique)
        if ($etats.Count -eq 1) { $etats[0] } elseif ('Inconnu' -in $etats) { 'Inconnu' } else { 'Partiel' }
    }
    catch { 'Inconnu' }
}

function Set-EtatAppli($Reglage, [bool]$Actif) {
    $voulu = Get-ValeurVoulue $Reglage $Actif
    switch ($Reglage.Format) {
        # L'emplacement est gardé sous un autre nom : le réactiver le remet exactement comme avant.
        'RegistreNom' {
            $cache = "$($Reglage.Cle).OptiMonor"
            $de, $vers = if ($Actif) { $cache, $Reglage.Cle } else { $Reglage.Cle, $cache }
            $valeur = Get-Valeur $Reglage.Chemin $de
            if (-not $valeur.Existe) { throw 'rien à changer' }
            Set-Valeur $Reglage.Chemin $vers $valeur.Valeur $valeur.Type
            Set-Valeur $Reglage.Chemin $de $null
        }
        'Registre' { foreach ($n in $Reglage.Cle) { Set-Valeur $Reglage.Chemin $n $voulu } }
        default {
            $fichiers = @(Get-FichiersReglage $Reglage)
            if (-not $fichiers -and ($nouveau = Get-FichierACreer $Reglage)) { [IO.File]::WriteAllText($nouveau, "{`r`n}`r`n"); $fichiers = @($nouveau) }
            if (-not $fichiers) { throw 'ouvre-le une première fois, puis réessaie' }
            # Tout est préparé avant d'écrire : un fichier inattendu ne laisse pas un compte changé et l'autre non.
            $prets = @(foreach ($f in $fichiers) {
                if ((Get-Item -LiteralPath $f -Force).LinkType -eq 'SymbolicLink') { throw 'son fichier de réglages est un lien vers un autre : change-le dans l''appli' }
                $lu = Read-Texte $f
                if ($Reglage.Format -eq 'Json' -and -not $lu.Texte.Trim()) { $lu.Texte = "{`r`n}`r`n" }   # vide : comme s'il n'y avait encore aucun réglage
                $actuelle = Get-ValeurTexte $lu.Texte $Reglage
                if ($actuelle -ceq $voulu -or ($Actif -and $null -eq $actuelle)) { continue }
                $nouveau = Set-ValeurTexte $lu.Texte $Reglage $voulu
                if ((Get-ValeurTexte $nouveau $Reglage) -cne $voulu) { throw 'son fichier de réglages n''a pas la forme attendue' }
                @{ Fichier = $f; Texte = $nouveau; Marque = $lu.Marque }
            })
            foreach ($p in $prets) { Save-Texte $p.Fichier $p.Texte $p.Marque }
        }
    }
    if ((Get-EtatAppli $Reglage) -ne $(if ($Actif) { 'Active' } else { 'Desactive' })) { throw 'le réglage n''a pas été gardé' }
}

# ------------------------------------------ Fermer, changer, rouvrir (à part) ------

function Wait-Fermeture($Programme, [int]$Secondes) {
    $limite = (Get-Date).AddSeconds($Secondes)
    while (@(Get-ProcessusProgramme $Programme).Count) { if ((Get-Date) -gt $limite) { return $false }; Start-Sleep -Milliseconds 300 }
    $true
}

function Close-Programme($Programme, $Processus) {
    if ($Programme.JeuOuvert -and (Get-Valeur $Programme.JeuOuvert.Chemin $Programme.JeuOuvert.Nom).Valeur) { throw 'un jeu est ouvert, ferme-le d''abord' }
    $ferme = switch ($Programme.Fermer) {
        'Arret' { Start-Process -FilePath $Programme.Chemins[0] -ArgumentList $Programme.ArgumentArret; Wait-Fermeture $Programme 30 }
        'Fenetre' { foreach ($p in $Processus) { if ($p.MainWindowHandle -ne [IntPtr]::Zero) { [void]$p.CloseMainWindow() } }; Wait-Fermeture $Programme 12 }
        default { (Close-Processus $Processus 8 -SansForcer:(-not $Programme.Forcer)) -notin 'refus', 'echec' }
    }
    if (-not $ferme) { throw 'il ne s''est pas fermé. Ferme-le toi-même (son logo est peut-être près de l''horloge), puis réessaie' }
}

function Invoke-ChangementAppli($Programme, $Reglage, [bool]$Actif) {
    $processus = @(Get-ProcessusProgramme $Programme)
    $chemin = ($processus | Where-Object { $_.Path } | Sort-Object StartTime | Select-Object -First 1).Path
    if ($Programme.Fermer -eq 'Arret') { $chemin = $Programme.Chemins[0] }
    if ($processus) { Close-Programme $Programme $processus }
    # Rouvert même si le changement échoue : la personne retrouve son programme.
    try { Set-EtatAppli $Reglage $Actif }
    finally { if ($chemin) { Start-Appli ([pscustomobject]@{ Nom = $Programme.Nom; Processus = $Programme.Processus; Chemin = $chemin; Arguments = $Programme.Arguments }) } }
}

# ------------------------------------------------- Carte graphique en direct ------

$ExeLecture = Join-Path $PSScriptRoot 'Lanceur\Lecture.exe'

# --- Points de contact avec Windows : les tests les remplacent ---
function Open-Lecture {
    if (-not (Test-Path -LiteralPath $ExeLecture)) { throw 'Il manque le fichier Application\Lanceur\Lecture.exe.' }
    $p = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $ExeLecture; Arguments = "graphique $PID"; UseShellExecute = $false; CreateNoWindow = $true; RedirectStandardOutput = $true; StandardOutputEncoding = [Text.Encoding]::UTF8 })
    @{ Processus = $p; Attente = $p.StandardOutput.ReadLineAsync(); Finie = $false }
}
# Les lignes déjà arrivées, sans jamais attendre.
function Read-Lecture($Lecture) {
    while (-not $Lecture.Finie -and $Lecture.Attente.IsCompleted) {
        $ligne = $Lecture.Attente.Result
        if ($null -eq $ligne) { $Lecture.Finie = $true; break }
        $ligne
        $Lecture.Attente = $Lecture.Processus.StandardOutput.ReadLineAsync()
    }
}
function Close-Lecture($Lecture) { try { if (-not $Lecture.Processus.HasExited) { $Lecture.Processus.Kill() } } catch { }; $Lecture.Processus.Dispose() }
# Id des programmes du catalogue ouverts en ce moment.
function Get-Ouverts {
    $noms = @{}
    foreach ($p in $script:Connus.Programmes) { foreach ($n in $p.Processus) { $noms[$n] = @($noms[$n] | Where-Object { $_ }) + $p } }
    $session = (Get-Process -Id $PID).SessionId
    foreach ($q in Get-Process -Name @($noms.Keys) -ErrorAction SilentlyContinue) { if ($q.SessionId -ne $session) { continue }; foreach ($p in $noms[$q.ProcessName]) { if (Test-Appartient $p $q.ProcessName $q.Path) { $p.Id } } }
}

$script:Connus = $null                    # le catalogue de ce PC
$script:GpuDirect = $null                   # relevé en cours
$script:LignesLecture = @()               # début du relevé pas encore complet
$script:Releve = $null                    # dernier relevé complet : @{ Cartes; Groupes }
$script:Ouverts = @()
$script:Identites = @{}
$script:DemandeAppli = $null
$LignesAcceleration = [ordered]@{}; $LignesOverlay = [ordered]@{}; $LignesConfidentialite = [ordered]@{}; $LignesSansReglage = [ordered]@{}; $LignesDirect = [ordered]@{}; $LignesWindows = [ordered]@{}; $LignesInconnus = [ordered]@{}
$LignesGenre = @{ Acceleration = $LignesAcceleration; Overlay = $LignesOverlay; Confidentialite = $LignesConfidentialite }

# Moteurs de la carte graphique, avec des mots simples. L'ordre compte.
$NomsMoteurs = [ordered]@{ 'Decode' = 'lecture vidéo'; 'Encode' = 'enregistrement vidéo'; 'Codec|JPEG|Video' = 'vidéo'; '3D' = '3D'; 'Copy' = 'copie'; 'Compute' = 'calcul' }

function Get-Identite([string]$Nom, [string]$Chemin, [string]$Hote) {
    $cle = "$Nom|$Chemin|$Hote"
    if ($script:Identites[$cle]) { return $script:Identites[$cle] }
    if ($Hote) { $Nom = $Hote -replace '\.exe$'; $Chemin = '' }   # page Edge WebView2 : c'est l'appli qui s'en sert qui compte
    $i = @{ Nom = $Nom; Windows = $false; Programme = $null; Genre = 'Acceleration' }
    $overlay = $script:Connus.Programmes | Where-Object { $Nom -in $_.Overlay.Processus } | Select-Object -First 1
    $programme = $script:Connus.Programmes | Where-Object { Test-Appartient $_ $Nom $Chemin } | Select-Object -First 1
    $connu = $script:Connus.Noms | Where-Object { ($_.Chemin -and $Chemin -like $_.Chemin) -or ($_.Processus -and $Nom -in $_.Processus) } | Select-Object -First 1
    if ($overlay) { $i.Nom = "Overlay $($overlay.Nom)"; $i.Programme = $overlay; $i.Genre = 'Overlay' }
    elseif ($programme) { $i.Nom = $programme.Nom; $i.Programme = $programme }
    elseif ($script:Connus.Windows[$Nom]) { $i.Nom = $script:Connus.Windows[$Nom]; $i.Windows = $true }
    elseif ($connu) { $i.Nom = $connu.Nom }
    else {
        try { $texte = "$([Diagnostics.FileVersionInfo]::GetVersionInfo($Chemin).FileDescription)".Trim(); if ($texte) { $i.Nom = $texte } } catch { }
        $i.Windows = $Chemin -and $Chemin.StartsWith("$env:SystemRoot\", [StringComparison]::OrdinalIgnoreCase)
    }
    $script:Identites[$cle] = $i
    $i
}

# Un relevé de Lecture.exe -> cartes, et un groupe par programme (un navigateur a plusieurs processus).
function ConvertFrom-Releve([string[]]$Lignes) {
    $releve = @{ Cartes = @(); Groupes = [ordered]@{} }
    foreach ($ligne in $Lignes) {
        $v = $ligne -split "`t"
        if ($v[0] -eq 'C') { $releve.Cartes += @{ Nom = $v[1]; Utilisee = [double]$v[2]; Totale = [double]$v[3]; Charge = [double]$v[4] } }
        if ($v[0] -ne 'P') { continue }
        $i = Get-Identite $v[2] $v[3] $v[4]
        $g = $releve.Groupes[$i.Nom]
        if (-not $g) { $g = @{ Cle = $i.Nom; Nom = $i.Nom; Windows = $i.Windows; Programme = $i.Programme; Genre = $i.Genre; Memoire = 0.0; Charge = 0.0; Moteurs = @{}; Dessus = $false; Nombre = 0 }; $releve.Groupes[$i.Nom] = $g }
        $g.Nombre++
        $g.Memoire += [double]$v[6]
        if ($i.Genre -eq 'Overlay' -or ($v[10] -eq '1' -and -not $i.Windows)) { $g.Dessus = $true }
        foreach ($m in $v[9] -split ';' -ne '') {
            $type, $valeur = $m -split '='
            $nom = $NomsMoteurs.Keys | Where-Object { $type -match $_ } | Select-Object -First 1
            $nom = if ($nom) { $NomsMoteurs[$nom] } else { 'autre' }
            $g.Moteurs[$nom] = [double]$g.Moteurs[$nom] + [double]$valeur
            $g.Charge = [math]::Max($g.Charge, $g.Moteurs[$nom])
        }
    }
    $releve
}

function Format-Charge([double]$Valeur) { if ($Valeur -lt 0.1) { '0 %' } elseif ($Valeur -lt 1) { '< 1 %' } else { '{0:N0} %' -f [math]::Min(100, $Valeur) } }

function Start-Direct {
    if ($script:GpuDirect) { return }
    try { $script:GpuDirect = Open-Lecture } catch { $UI.TexteDirect.Text = $_.Exception.GetBaseException().Message; return }
    $script:LignesLecture = @()
    $MinuteurDirect.Start()
}
function Stop-Direct {
    $MinuteurDirect.Stop()
    if ($script:GpuDirect) { Close-Lecture $script:GpuDirect; $script:GpuDirect = $null }
}

function Receive-Direct {
    if (-not $script:GpuDirect) { return }
    if ($Fenetre.WindowState -eq 'Minimized') { return Stop-Direct }   # rien à montrer : rien à mesurer. Reprend au retour de la fenêtre.
    $complet = $null
    foreach ($ligne in Read-Lecture $script:GpuDirect) {
        if ($ligne -like "ERREUR`t*") { $UI.TexteDirect.Text = [Langue]::Lire(($ligne -split "`t")[1]); return Stop-Direct }
        if ($ligne -eq 'FIN') { $complet = $script:LignesLecture; $script:LignesLecture = @() } else { $script:LignesLecture += $ligne }
    }
    if ($null -ne $complet) {
        $script:Releve = ConvertFrom-Releve $complet
        $script:NombreReleves++
        if ($script:NombreReleves % 5 -eq 0) { $script:Ouverts = @(Get-Ouverts) }
        Update-Direct
    }
    if ($script:GpuDirect.Finie) { Stop-Direct }
}

# --------------------------------------------------------------- Affichage ------

$ModeleDirect = @'
<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        BorderBrush="{DynamicResource Trait}" BorderThickness="0,1,0,0" Padding="0,9,0,10">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="86"/><ColumnDefinition Width="86"/><ColumnDefinition Width="112"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center">
      <TextBlock x:Name="Nom" FontWeight="SemiBold" TextWrapping="Wrap"/>
      <TextBlock x:Name="Detail" FontSize="13" TextWrapping="Wrap" Foreground="{DynamicResource Discret}" Margin="0,1,0,0"/>
    </StackPanel>
    <TextBlock x:Name="Charge" Grid.Column="1" TextAlignment="Right" VerticalAlignment="Center"/>
    <TextBlock x:Name="Memoire" Grid.Column="2" TextAlignment="Right" VerticalAlignment="Center"/>
    <Grid x:Name="Droite" Grid.Column="3" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@

function New-LigneDirect($Groupe) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleDirect)
    $bloc.Uid = 'Ligne'   # pour la recherche
    $l = @{ Bloc = $bloc }
    foreach ($n in 'Nom', 'Detail', 'Charge', 'Memoire', 'Droite') { $l[$n] = $bloc.FindName($n) }
    $l.Nom.Text = $Groupe.Nom
    if ($Groupe.Programme -and $Groupe.Programme[$Groupe.Genre].Format) {
        $nom = if ($Groupe.Genre -eq 'Overlay') { $Groupe.Nom } else { "Accélération matérielle de $($Groupe.Nom)" }
        $l.Bascule = New-Bascule $nom $false $Groupe.Programme.Id $(if ($Groupe.Genre -eq 'Overlay') { { param($id, $actif) Invoke-Appli $id 'Overlay' $actif } } else { { param($id, $actif) Invoke-Appli $id 'Acceleration' $actif } })
        [void]$l.Droite.Children.Add($l.Bascule)
    }
    $l
}

function Update-LigneDirect($Ligne, $Groupe) {
    $moteurs = @($Groupe.Moteurs.GetEnumerator() | Where-Object { $_.Value -ge 0.5 } | Sort-Object Value -Descending | ForEach-Object { "$($_.Key) $(Format-Charge $_.Value)" })
    $texte = @(
        if ($Groupe.Dessus) { if ($Groupe.Genre -eq 'Overlay') { 'Overlay en marche' } else { 'Affiché par-dessus tes fenêtres' } }
        $moteurs
        if ($Groupe.Nombre -gt 1) { "$($Groupe.Nombre) processus" }
    ) -join ' · '
    Set-Texte $Ligne.Detail $texte
    $Ligne.Detail.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Groupe.Dessus) { 'Alerte' } else { 'Discret' }))
    Set-Texte $Ligne.Charge (Format-Charge $Groupe.Charge)
    $Ligne.Charge.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Groupe.Charge -ge 1) { 'Accent' } else { 'Discret' }))
    Set-Texte $Ligne.Memoire (Format-Taille ([long]$Groupe.Memoire))
    if ($Ligne.Bascule) { $rangee = $(if ($Groupe.Genre -eq 'Overlay') { $LignesOverlay } else { $LignesAcceleration })[$Groupe.Programme.Id]; if ($rangee) { Set-Bascule $Ligne.Bascule $rangee.Bascule.IsChecked; $Ligne.Bascule.IsEnabled = $rangee.Bascule.IsEnabled } }
}

# Après chaque relevé.
function Update-Direct {
    $groupes = @($script:Releve.Groupes.Values | Sort-Object { -$_.Memoire })
    Update-Presences

    # Les autres applis vues sur la carte graphique : pas d'interrupteur possible, mais on les montre.
    $autres = @($groupes | Where-Object { -not $_.Windows -and $_.Genre -ne 'Overlay' -and -not $LignesAcceleration.Contains("$($_.Programme.Id)") -and $_.Nom -notlike 'Opti Monor*' -and $_.Memoire -ge 1MB })
    $UI.TitreSansReglage.Visibility = if ($autres) { 'Visible' } else { 'Collapsed' }
    Sync-Lignes $UI.ListeSansReglage $LignesSansReglage $autres { param($g) New-Rangee $g.Nom 'Pas de réglage d''accélération connu pour cette appli.' $null $null } { param($l, $g) Set-Texte $l.Etat (Format-Taille ([long]$g.Memoire)) }

    if (-not $UI.VueDirect.IsChecked) { return }
    $UI.TexteDirect.Text = @($script:Releve.Cartes | Where-Object { $_.Utilisee -ge 1MB -or $_.Charge -ge 1 } | ForEach-Object { "$($_.Nom) : $(Format-Charge $_.Charge) d'utilisation, $(Format-Taille ([long]$_.Utilisee)) de mémoire sur $(Format-Taille ([long]$_.Totale))." }) -join "`n"
    $creer = { param($g) New-LigneDirect $g }; $remplir = { param($l, $g) Update-LigneDirect $l $g }
    Sync-Lignes $UI.ListeDirect $LignesDirect @($groupes | Where-Object { -not $_.Windows }) $creer $remplir
    Sync-Lignes $UI.ListeWindows $LignesWindows @($groupes | Where-Object { $_.Windows }) $creer $remplir
    $UI.EnTeteDirect.Visibility = 'Visible'
    $UI.TitreWindows.Visibility = if ($LignesWindows.Count) { 'Visible' } else { 'Collapsed' }
}

# Sous l'état : ce que l'appli fait en ce moment. Un vieux relevé ne compte plus.
function Update-Presences {
    $groupes = @(if ($script:GpuDirect -and $script:Releve) { $script:Releve.Groupes.Values })
    foreach ($id in $LignesAcceleration.Keys) {
        $memoire = ($groupes | Where-Object { $_.Programme.Id -eq $id -and $_.Genre -eq 'Acceleration' }).Memoire
        Set-Texte $LignesAcceleration[$id].Conseil $(if ($id -notin $script:Ouverts) { 'Fermé' } elseif ($memoire -ge 1MB) { "$(Format-Taille ([long]$memoire)) de mémoire vidéo" } else { 'Ouvert' })
    }
    # Un overlay est en marche s'il est affiché, ou si son programme est ouvert sans qu'il soit coupé : il se montrera dans le jeu.
    $places = @{ $true = 0; $false = 0 }
    foreach ($id in $LignesOverlay.Keys) {
        $c = $LignesOverlay[$id]; $ouvert = $id -in $script:Ouverts
        $visible = [bool]@($groupes | Where-Object { $_.Programme.Id -eq $id -and $_.Dessus }).Count
        $marche = $visible -or ($ouvert -and $c.Lu -notin 'Desactive', 'Absent')
        Set-Texte $c.Conseil $(if ($visible) { 'Affiché en ce moment' } elseif (-not $ouvert) { 'Fermé' } elseif ($marche -and $c.Lu) { 'Prêt pour ton prochain jeu' } else { 'Ouvert' })
        $c.Conseil.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($visible) { 'Accent' } else { 'Discret' }))
        $panneau = if ($marche) { $UI.OverlaysEnMarche } else { $UI.ListeOverlays }
        if ($c.Bloc.Parent -ne $panneau) {
            if ($c.Bloc.Parent) { $c.Bloc.Parent.Children.Remove($c.Bloc) }
            $panneau.Children.Insert($places[$marche], $c.Bloc)   # toujours dans le même ordre
        }
        $places[$marche]++
    }
    # Et ce qui s'affiche par-dessus le reste sans être dans le catalogue.
    $inconnus = @($groupes | Where-Object { $_.Dessus -and $_.Genre -ne 'Overlay' -and -not $LignesOverlay.Contains("$($_.Programme.Id)") -and $_.Nom -notlike 'Opti Monor*' })
    Sync-Lignes $UI.OverlaysInconnus $LignesInconnus $inconnus { param($g) New-Rangee $g.Nom 'Pas de réglage connu : ça se coupe dans l''appli elle-même.' $null $null } { param($l) Set-Texte $l.Conseil 'Affiché en ce moment'; $l.Conseil.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Accent') }
    $UI.AucunEnMarche.Visibility, $UI.CarteEnMarche.Visibility = if ($places[$true] + $LignesInconnus.Count) { 'Collapsed', 'Visible' } else { 'Visible', 'Collapsed' }
    $UI.TitreOverlays.Visibility = if ($places[$false]) { 'Visible' } else { 'Collapsed' }
}

function Update-RangeeAppli($Rangee, [string]$Genre) {
    $r = $Rangee.Programme[$Genre]
    if (-not $r.Format) { return }
    $etat = Get-EtatAppli $r
    $Rangee.Lu = $etat
    Set-Bascule $Rangee.Bascule $(switch ($etat) { 'Active' { $true } 'Desactive' { $false } default { $null } })
    $Rangee.Bascule.IsEnabled = $etat -in 'Active', 'Desactive', 'Partiel'
    $feminin = if ($Genre -eq 'Acceleration') { 'e' } else { '' }
    Set-Texte $Rangee.Etat $(switch ($etat) { 'Active' { "Activé$feminin" } 'Desactive' { "Désactivé$feminin" } 'Partiel' { "Activé$feminin en partie" } 'Absent' { 'Jamais ouvert' } default { 'Illisible' } })
    $Rangee.Etat.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($etat -in 'Partiel', 'Inconnu') { 'Alerte' } else { 'Texte' }))
}

function Get-ActionGenre([string]$Genre) {
    switch ($Genre) {
        'Acceleration' { { param($id, $actif) Invoke-Appli $id 'Acceleration' $actif } }
        'Overlay' { { param($id, $actif) Invoke-Appli $id 'Overlay' $actif } }
        'Confidentialite' { { param($id, $actif) Invoke-Appli $id 'Confidentialite' $actif } }
    }
}

# Les lignes des deux premières vues, et celles de l'onglet Confidentialité, une fois pour toutes. Appelé aussi par la recherche.
function Add-Applis {
    if (-not $script:Connus) {
        $script:Connus = Get-CatalogueApplis
        foreach ($genre in $Genres.Keys) {
            $lignes = $LignesGenre[$genre]
            $panneau = switch ($genre) { 'Acceleration' { $UI.ListeAcceleration } 'Confidentialite' { $UI.ListeConfApplis } }   # ceux des overlays : Update-Presences
            # Ce qui se change d'un clic d'abord.
            foreach ($p in @($script:Connus.Programmes | Where-Object { $_[$genre].Format }) + @($script:Connus.Programmes | Where-Object { $_[$genre] -and -not $_[$genre].Format })) {
                $r = $p[$genre]
                $action = if ($r.Format) { Get-ActionGenre $genre }
                $c = New-Rangee $p.Nom $(if ($r.Format) { $r.Detail } else { $r.Aide }) $p.Id $action
                $c.Programme = $p
                if ($genre -eq 'Confidentialite' -and -not $r.Format) { Set-Texte $c.Etat 'À vérifier dans l''appli' }
                if ($r.Ouvrir) {
                    $bouton = New-Bouton $r.Bouton $r.Ouvrir { param($cible) try { Start-Process -FilePath ([Environment]::ExpandEnvironmentVariables($cible)) } catch { Set-Statut 'Ce programme n''a pas pu être ouvert.' } }
                    [Windows.Controls.Grid]::SetColumn($bouton, 2)
                    [void]$c.Bloc.Child.Children.Add($bouton)
                }
                $lignes[$p.Id] = $c
                if ($panneau) { [void]$panneau.Children.Add($c.Bloc) }
            }
        }
        Update-Presences   # range les overlays
        $UI.AucunOverlay.Visibility = if ($LignesOverlay.Count) { 'Collapsed' } else { 'Visible' }
        $UI.AucuneAcceleration.Visibility = if ($LignesAcceleration.Count) { 'Collapsed' } else { 'Visible' }
    }
}

function Show-Applis {
    Add-Applis
    $script:Ouverts = @(Get-Ouverts)
    foreach ($id in $LignesAcceleration.Keys) { Update-RangeeAppli $LignesAcceleration[$id] 'Acceleration' }
    foreach ($id in $LignesOverlay.Keys) { Update-RangeeAppli $LignesOverlay[$id] 'Overlay' }
    Switch-Vue
    Update-Presences
}

function Switch-Vue {
    foreach ($v in 'Acceleration', 'Overlays', 'Direct', 'Demarrage', 'Services') { $UI["Panneau$v"].Visibility = if ($UI["Vue$v"].IsChecked) { 'Visible' } else { 'Collapsed' } }
    if ($UI.OngletApplis.IsChecked) {
        if ($UI.VueDemarrage.IsChecked) { Update-Demarrage }
        if ($UI.VueServices.IsChecked) { Update-Services }
        if ($UI.VueDemarrage.IsChecked -or $UI.VueServices.IsChecked -or ($UI.VueDirect.IsChecked -and $script:PauseDirect)) { Stop-Direct } else { Start-Direct }
    }
    $UI.BoutonDirect.Content = if ($script:PauseDirect) { 'Reprendre' } else { 'Mettre en pause' }
}

# ------------------------------------------------------------- Changer ------

# L'interrupteur a été touché : dans la liste, ou dans la vue en direct.
function Invoke-Appli([string]$Id, [string]$Genre, [bool]$Actif) {
    $c = $LignesGenre[$Genre][$Id]; $p = $c.Programme; $r = $p[$Genre]; $g = $Genres[$Genre]
    if ($r.Format -eq 'Moteur') { return Start-Changements @(@{ Id = $r.Cle; Voulu = $(if ($Actif) { 'Active' } else { 'Desactive' }) }) { param($resultats) Show-Applis; Show-Resultats $resultats } }

    $avant = switch ($c.Lu) { 'Active' { $g.Active } 'Desactive' { $g.Desactive } default { 'en partie' } }
    $apres = if ($Actif) { $g.Active } else { $g.Desactive }
    $script:DemandeAppli = @{ Id = $Id; Genre = $Genre; Actif = $Actif; Nom = $p.Nom; Texte = "$($g.Nom) de $($p.Nom) : $avant → $apres."; Suite = $r.Suite }
    if (-not $r.SansFermer -and @(Get-ProcessusProgramme $p).Count) {
        Update-RangeeAppli $c $Genre   # rien n'est changé tant que ce n'est pas confirmé
        Update-BasculesDirect
        return Show-Fiche @{
            Titre   = "Fermer et rouvrir $($p.Nom) ?"
            Texte   = "$($p.Nom) ne lit ce réglage qu'à son ouverture. Opti Monor va le fermer, changer le réglage, puis le rouvrir. $($p.Avertir)".Trim()
            Lignes  = @(@{ Nom = $g.Nom; Avant = $avant; Apres = $apres })
            Valider = 'Fermer et changer'; Action = { Start-ChangementAppli }; Fermer = 'Annuler'
        }
    }
    $erreur = ''
    try { Set-EtatAppli $r $Actif } catch { $erreur = $_.Exception.GetBaseException().Message }
    Complete-ChangementAppli $erreur
}

# Le programme est ouvert : un PowerShell à part le ferme, change et rouvre, sans figer la fenêtre.
function Start-ChangementAppli {
    $d = $script:DemandeAppli
    $arguments = "-File `"$(Join-Path $PSScriptRoot 'Applis.ps1')`" -ProgrammeAppli $($d.Id) -GenreAppli $($d.Genre) -EtatAppli $(if ($d.Actif) { 'Active' } else { 'Desactive' }) -CatalogueApplis `"$CatalogueApplis`""
    [void](Start-Tache "$($d.Nom) se ferme, change de réglage puis se rouvre..." $arguments -Sortie (Get-FichierSortie) {
            param($p)
            $lignes = @(Read-Sortie (Get-FichierSortie))
            $fin = $lignes | Where-Object { $_ -like 'RESULTAT *' } | Select-Object -Last 1
            $script:DemandeAppli.Suite = @($lignes | Where-Object { $_ -match '^\s*\[!\]\s*(.+)$' } | ForEach-Object { [Langue]::Lire($matches[1]) }) -join ' '
            Complete-ChangementAppli $(if (-not $fin) { 'le changement n''a pas répondu' } elseif ($fin -ne 'RESULTAT OK') { [Langue]::Lire($fin.Substring(9)) })
        })
}

function Complete-ChangementAppli([string]$Erreur) {
    if ($script:DemandeAppli.Genre -eq 'Confidentialite') { Show-Confidentialite } else { Show-Applis }
    Update-BasculesDirect
    $d = $script:DemandeAppli
    Set-Statut $(if ($Erreur) { "$($d.Nom) n'a pas été changé : $($Erreur.TrimEnd('.'))." } else { "$($d.Texte) $($d.Suite)".Trim() })
}

function Update-BasculesDirect { foreach ($g in $script:Releve.Groupes.Values) { $l = $LignesDirect[$g.Cle]; if ($l) { Update-LigneDirect $l $g } } }

# ----------------------------------------------------------------- Onglet ------

function Update-PiedApplis {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($n in 'ListeAcceleration', 'OverlaysEnMarche', 'ListeOverlays', 'ListeDirect', 'ListeDemarrage', 'ListeServices', 'ListeCoupes') { $UI[$n].IsEnabled = $libre }
}

function Connect-Applis {
    $script:MinuteurDirect = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(250) }
    $MinuteurDirect.Add_Tick({ Receive-Direct })
    foreach ($v in 'VueAcceleration', 'VueOverlays', 'VueDirect', 'VueDemarrage', 'VueServices') { $UI[$v].Add_Checked({ $UI.PageApplis.ScrollToTop(); Switch-Vue; Update-Pied }) }
    $UI.BoutonDirect.Add_Click({ $script:PauseDirect = -not $script:PauseDirect; Switch-Vue })
    # De retour sur la fenêtre : un réglage a pu être changé dans le programme lui-même.
}

# ------------------------------------------- Relancé à part, sans fenêtre ------

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)   # la page de codes de Windows n'a pas tous les accents dans chaque pays
try {
    . (Join-Path $PSScriptRoot 'Moteur.ps1')
    . (Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1')
    $programme = (Get-CatalogueApplis).Programmes | Where-Object { $_.Id -eq $ProgrammeAppli }
    if (-not $programme -or -not $programme[$GenreAppli].Format) { throw 'programme inconnu' }
    Invoke-ChangementAppli $programme $programme[$GenreAppli] ($EtatAppli -eq 'Active')
    'RESULTAT OK'
}
catch { "RESULTAT $($_.Exception.GetBaseException().Message)"; exit 1 }
