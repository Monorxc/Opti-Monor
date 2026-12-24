# Onglet Outils : des logiciels utiles rangés par catégorie, d'abord ceux du PC, puis ceux qu'on peut ajouter. Leurs mises à jour sont
# réunies avec les autres dans OngletMaj.ps1. Chargé par Application.ps1.
# Relancé à part pour chercher ce qui est déjà sur le PC, sans figer la fenêtre :
#   Outils.ps1 -Chercher -Vers <fichier.json>
# « Installer » et « Mettre à jour » passent par winget, l'outil de Microsoft : il prend le programme chez l'éditeur, vérifie que
# c'est le bon fichier, puis ouvre son installation. Chaque ligne garde aussi le lien vers le site, au cas où.
param([switch]$Chercher, [string]$Vers)

function Get-CatalogueOutils { if (-not $script:CatalogueOutils) { $script:CatalogueOutils = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Outils.psd1') }; $script:CatalogueOutils }

# ------------------------------------------------- Trouver ce qui est là ------

$DossiersIgnores = '^(node_modules|\.git|obj|site-packages|\.venv|__pycache__)$'

# Les programmes installés, comme dans les paramètres de Windows.
function Get-ProgrammesInstalles {
    $suite = 'Microsoft\Windows\CurrentVersion\Uninstall'
    foreach ($racine in "HKLM:\SOFTWARE\$suite", "HKLM:\SOFTWARE\WOW6432Node\$suite", "HKCU:\SOFTWARE\$suite") {
        foreach ($cle in Get-ChildItem -LiteralPath $racine -ErrorAction SilentlyContinue) {
            $nom = "$($cle.GetValue('DisplayName'))".Trim()
            if ($nom) { [pscustomobject]@{ Nom = $nom; Version = "$($cle.GetValue('DisplayVersion'))"; Dossier = "$($cle.GetValue('InstallLocation'))".Trim('"', ' '); Icone = "$($cle.GetValue('DisplayIcon'))"; Retrait = "$($cle.GetValue('UninstallString'))" } }
        }
    }
}

# Le programme à ouvrir : celui de l'icône, sinon on regarde dans les dossiers que l'installation a notés.
function Find-ExeInstalle($Programme, [string]$Fichier) {
    $chemins = @(foreach ($t in $Programme.Icone, $Programme.Retrait) { if ($t -match '^\s*"?([A-Za-z]:\\[^"]+?\.exe)') { $matches[1] } })
    if ($chemins -and (Split-Path $chemins[0] -Leaf) -match $Fichier -and (Test-Path -LiteralPath $chemins[0])) { return $chemins[0] }
    $dossiers = @($Programme.Dossier) + @($chemins | ForEach-Object { Split-Path $_ })
    foreach ($d in $dossiers | Where-Object { $_ -and $_ -notlike "$env:SystemRoot*" } | Select-Object -Unique) {
        $trouve = Get-ChildItem -LiteralPath $d -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match $Fichier } | Sort-Object { $_.Name -notmatch '64' } | Select-Object -First 1
        if ($trouve) { return $trouve.FullName }
    }
}

# Les outils sans installation, là où on les range d'habitude. Du dossier le plus proche au plus profond, avec une limite de temps.
function Find-Portables([string]$Modele, [string[]]$Racines, [int]$Profondeur = 4, [int]$Secondes = 8) {
    $fin = [datetime]::Now.AddSeconds($Secondes)
    $file = [Collections.Generic.Queue[object]]::new()
    foreach ($r in $Racines | Where-Object { $_ } | Select-Object -Unique) { $file.Enqueue(@($r, 0)) }
    while ($file.Count -and [datetime]::Now -lt $fin) {
        $dossier, $niveau = $file.Dequeue()
        try {
            $infos = [IO.DirectoryInfo]::new($dossier)
            foreach ($f in $infos.EnumerateFiles('*.exe')) { if ($f.Name -match $Modele) { $f } }
            if ($niveau -ge $Profondeur) { continue }
            foreach ($d in $infos.EnumerateDirectories()) { if ($d.Name -notmatch $DossiersIgnores -and -not ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $file.Enqueue(@($d.FullName, ($niveau + 1))) } }
        }
        catch { }   # dossier protégé ou disparu
    }
}

# Une copie de l'outil. Lire la version d'un fichier rangé seulement en ligne (OneDrive) le téléchargerait : on s'en passe.
function New-CopieOutil([string]$Fichier, [string]$Version, [bool]$Installe) {
    $date = ''
    if ($Fichier) {
        $f = Get-Item -LiteralPath $Fichier -Force
        $date = $f.LastWriteTime.ToString('s')
        if (-not $Version -and -not ([int]$f.Attributes -band 0x441000)) { $v = $f.VersionInfo; $Version = "$(if ($v.ProductVersion) { $v.ProductVersion } else { $v.FileVersion })".Trim() -replace '\s*,\s*', '.' }
    }
    [pscustomobject]@{ Fichier = $Fichier; Version = $Version; Date = $date; Installe = $Installe }
}

# Cle -> copies trouvées : l'installation d'abord, puis la plus récente. Les numéros de version ne suffisent pas pour trier :
# Autoruns 14.3 est sorti après la 14.11.
function Find-Outils($Programmes, [string[]]$Racines) {
    $outils = @((Get-CatalogueOutils).Categories.Outils | Where-Object { $_.Fichier })
    $portables = @(Find-Portables (($outils | ForEach-Object { "(?:$($_.Fichier))" }) -join '|') $Racines)
    $r = [ordered]@{}
    foreach ($o in $outils) {
        $copies = @(
            foreach ($p in $Programmes) {
                if (-not $o.Motif -or $p.Nom -notmatch $o.Motif) { continue }
                $exe = Find-ExeInstalle $p $o.Fichier
                New-CopieOutil $exe $p.Version ("$exe" -notlike '*\WinGet\Packages\*')   # rangé là par winget : un simple fichier, pas une installation
            }
            # Un outil livré en 32 et en 64 bits dans le même dossier ne compte qu'une fois.
            foreach ($g in $portables | Where-Object { $_.Name -match $o.Fichier } | Group-Object { "$($_.DirectoryName)|$(if (-not ([int]$_.Attributes -band 0x441000)) { $_.VersionInfo.FileVersion })" }) {
                New-CopieOutil ($g.Group | Sort-Object { $_.Name -notmatch '64' } | Select-Object -First 1).FullName '' $false
            }
        )
        $vus = @{}
        $r[$o.Cle] = @($copies | Sort-Object @{ Expression = 'Installe'; Descending = $true }, @{ Expression = 'Date'; Descending = $true } | Where-Object { $dossier = if ($_.Fichier) { "$(Split-Path $_.Fichier)|$($_.Date)" } else { 'installe' }; if (-not $vus[$dossier]) { $vus[$dossier] = $true; $true } })
    }
    $r
}
function Get-RacinesOutils {
    [Environment]::GetFolderPath('Desktop')
    (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path
    [Environment]::GetFolderPath('MyDocuments')
    "$env:LOCALAPPDATA\Microsoft\WinGet\Packages"
}

if ($MyInvocation.InvocationName -ne '.') {
    $ErrorActionPreference = 'Stop'
    if ($Chercher -and $Vers) {
        $trouves = Find-Outils @(Get-ProgrammesInstalles) @(Get-RacinesOutils)
        # Le script de Spotify sait où regarder. Lire l'état ne remplit pas son journal.
        try {
            . (Join-Path $PSScriptRoot 'SpicetifyAuto.ps1')
            function Write-Log { }
            $trouves.Spicetify = Get-SpicetifyState
        }
        catch { }
        ConvertTo-Json -InputObject $trouves -Depth 4 | Set-Content -LiteralPath "$Vers.tmp" -Encoding UTF8
        Move-Item -LiteralPath "$Vers.tmp" -Destination $Vers -Force
    }
    return
}

# ---------------------------------------------------------------- État ------

$FichierOutils = Join-Path $Donnees 'outils.json'
$LignesOutils = [ordered]@{}
$script:OutilsPresents = $null           # dernier inventaire
$script:Inventaire = $null       # recherche sur le PC en cours
$script:DateInventaire = [datetime]::MinValue
$script:Installation = $null     # winget au travail : @{ Id; Nom; Cle; Processus }

function Read-Outils {
    $script:OutilsPresents = $null
    if (Test-Path -LiteralPath $FichierOutils) { try { $script:OutilsPresents = Read-Traduit (Get-Content -LiteralPath $FichierOutils -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { } }
}
function Start-Inventaire {
    if ($script:Inventaire) { return }
    $script:DateInventaire = [datetime]::Now
    try { $script:Inventaire = Start-Fond 'Outils.ps1' "-Chercher -Vers `"$FichierOutils`"" { $script:Inventaire = $null; Read-Outils; Update-Recherche } 60 } catch { Write-Erreur $_ }
}

function Test-Winget { [bool](Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue) }
function Test-WingetPresent { if ($null -eq $script:WingetPresent) { $script:WingetPresent = Test-Winget }; $script:WingetPresent }   # cherché une seule fois
function Test-LogosActifs { [bool](Read-Barre).Actif }

# Une copie sans installation, face à la dernière version connue de winget : 'Neuve', 'AJour', ou rien quand on ne peut pas savoir. AnyDesk écrit
# « 9.8 » dans son fichier pour toutes les 9.8.x, une copie plus récente que celle de winget ne prouve pas qu'elle est la dernière, et la 14.3
# d'Autoruns est sortie après la 14.11.
function Get-AvisPortable([string]$Connue, [string]$Ici) {
    $neuve = Test-PlusRecent $Connue $Ici
    $douteux = $Connue -like "$Ici.*" -or ($Connue -match '^\d+\.\d+$' -and $Ici -match '^\d+\.\d+$' -and [decimal]$Connue -lt [decimal]$Ici)
    if ($neuve) { if (-not $douteux) { 'Neuve' } }
    elseif ($null -ne $neuve -and -not (Test-PlusRecent $Ici $Connue)) { 'AJour' }
}

# @{ Copie; Copies; Nouvelle; AuSite; AJour; Id; Doublon } : ce que la ligne doit dire de cet outil. Nouvelle : winget peut l'installer. AuSite : à prendre
# sur son site, parce que la copie est un simple fichier.
function Get-EtatOutil($Outil) {
    if ($Outil.Cle -eq 'Revo') { $e = Get-EtatMaj Revo; $exe = Get-ExeRevo; return @{ Copie = $(if ($exe) { [pscustomobject]@{ Fichier = $exe; Version = $e.Installee; Installe = $true } }); Copies = @(); Nouvelle = $(if ($e.Nouveau) { $e.Derniere }) } }
    if ($Outil.Cle -eq 'Spicetify') { $e = Get-EtatSpotify; return @{ Spotify = $e; Copie = $(if ($e.Etat -notin 'Inconnu', 'Absent', 'Store') { [pscustomobject]@{ Fichier = $e.Lu.Exe; Version = $e.Installee; Installe = $true } }); Copies = @(); Nouvelle = $e.Nouveau } }
    $copies = @(if ($script:OutilsPresents) { $script:OutilsPresents.($Outil.Cle) | Where-Object { $_ } })
    $copie = $copies | Select-Object -First 1
    $maj = $script:Maj.Winget.Liste | Where-Object { $_.Id -in $Outil.Winget } | Select-Object -First 1
    $doublon = $Outil.Doublon -and $copie -and $(if ($Outil.Doublon.Avec -eq 'Logos') { Test-LogosActifs } else { $autre = (Get-CatalogueOutils).Categories.Outils | Where-Object { $_.Cle -eq $Outil.Doublon.Avec }; (Get-EtatOutil $autre).Copie })
    $suivi = $Outil.Winget -and ($copie.Installe -or "$($copie.Fichier)" -like '*\WinGet\Packages\*')   # winget connaît les logiciels installés, pas ceux rangés dans un dossier
    $connue = if (-not $suivi -and $copie.Version -and $Outil.Winget -and $script:Maj.Winget.Connues -and (Test-WingetPresent)) { "$($script:Maj.Winget.Connues.(@($Outil.Winget)[0]))" }
    $avis = if ($connue) { Get-AvisPortable $connue $copie.Version }
    @{
        Copie    = $copie
        Copies   = $copies
        AuSite   = $(if ($avis -eq 'Neuve') { $connue })
        AJour    = $avis -eq 'AJour'
        Suivi    = $suivi
        Nouvelle = $(if ($suivi -and $maj -and (Test-PlusRecent $maj.Derniere $copie.Version)) { $maj.Derniere })
        Id       = $(if ($maj) { $maj.Id } else { @($Outil.Winget)[0] })
        Doublon  = $(if ($doublon) { $Outil.Doublon.Texte })
    }
}

# ------------------------------------------------------------- Affichage ------

function Format-EtatOutil($Outil, $Etat) {
    if ($Etat.Spotify) { return Format-EtatSpotify $Etat.Spotify }
    if ($script:Installation.Cle -eq $Outil.Cle) { return 'winget le télécharge chez l''éditeur. Son installation va s''ouvrir.' }
    $c = $Etat.Copie
    if (-not $c) { return '' }
    $texte = if ($c.Version) { "Version $($c.Version)" } else { 'Sur ce PC' }
    if (-not $c.Installe) { $texte += ', sans installation' }
    if ($Etat.Nouvelle -or $Etat.AuSite) { $texte += ". La $($Etat.Nouvelle)$($Etat.AuSite) est disponible" }
    if ($Etat.Copies.Count -gt 1) {
        $ancienne = ($Etat.Copies | Where-Object { $_.Date } | Sort-Object Date | Select-Object -First 1).Date
        $texte += ". Tu en as $($Etat.Copies.Count) copies$(if ($ancienne) { ", la plus vieille de $($ancienne.Substring(0, 4))" })"
    }
    "$texte.$(if ($Etat.Doublon) { " $($Etat.Doublon)" })"
}

# $Demande : @{ Id; Nom; Cle; Nouveau }
function New-BoutonWinget($Demande) {
    $b = New-Bouton $(if ($Demande.Nouveau) { 'Installer' } else { 'Mettre à jour' }) $Demande { param($d) Start-Winget $d }
    $b.IsEnabled = -not $script:Installation
    $b
}

function Get-ActionsOutil($Outil, $Etat) {
    if ($Etat.Spotify) { return Get-ActionsSpotify $Etat.Spotify }
    $c = $Etat.Copie
    $winget = $Etat.Id -and (Test-WingetPresent)
    $demande = @{ Id = $Etat.Id; Nom = $Outil.Nom; Cle = $Outil.Cle; Nouveau = -not $c }
    if (-not $c) {
        if ($Outil.Cle -eq 'Revo') { return Get-ActionRevo (Get-EtatMaj Revo) }
        if ($Outil.Site) { New-Bouton $(if ($winget) { 'Site' } else { 'Télécharger sur le site' }) $Outil.Site { param($a) Open-Page $a } }
        if ($winget) { New-BoutonWinget $demande }
        return
    }
    if ($Etat.Copies.Count -gt 1) { New-Bouton 'Voir les copies' $Outil { param($o) Show-Copies $o } }
    if ($Etat.Nouvelle) { if ($Outil.Cle -eq 'Revo') { Get-ActionRevo (Get-EtatMaj Revo) | Select-Object -Last 1 } elseif ($winget) { New-BoutonWinget $demande } }
    if ($Etat.AuSite) { New-Bouton 'Télécharger sur le site' $Outil.Site { param($a) Open-Page $a } }
    if ($c.Fichier) { New-Bouton 'Ouvrir' $c.Fichier { param($f) Open-Outil $f } }
}

# Ce qui est sur le PC d'abord, puis le reste. Pas de liste tant qu'on ne sait pas : un outil installé ne doit pas passer pour absent.
function Update-Outils {
    if (-not $LignesOutils.Count) { return }
    $connu = $script:OutilsPresents -or -not $script:Inventaire
    $ici = @{ Nom = 'Sur ton PC'; Groupes = @() }; $absents = @{ Nom = 'Pas installés'; Groupes = @() }
    foreach ($categorie in (Get-CatalogueOutils).Categories) {
        $cles = @{ Ici = @(); Absents = @() }
        foreach ($o in $categorie.Outils) {
            $ligne = $LignesOutils[$o.Cle]
            if (-not $ligne -or -not $connu) { continue }
            $e = Get-EtatOutil $o
            if ($e.Copie) { $cles.Ici += $o.Cle } elseif (-not $o.SiPresent) { $cles.Absents += $o.Cle }
            Set-Texte $ligne.Etat (Format-EtatOutil $o $e)
            $ligne.Etat.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($e.Nouvelle -or $e.AuSite) { 'Alerte' } else { 'Discret' }))
            Set-Actions $ligne @(Get-ActionsOutil $o $e)
        }
        $ici.Groupes += @{ Nom = $categorie.Nom; Cles = $cles.Ici }
        $absents.Groupes += @{ Nom = $categorie.Nom; Cles = $cles.Absents }
    }
    Set-Parties $UI.ListeOutils @($ici, $absents) $LignesOutils
    Set-Texte $UI.TexteOutils $(if (-not $connu) { 'Je regarde ce qui est déjà sur ton PC...' }
        elseif (-not (Test-WingetPresent)) { 'winget n''est pas sur ce PC : les boutons ouvrent les sites des éditeurs. Il est gratuit dans le Microsoft Store, sous le nom « Programme d''installation d''application ».' })
}

# ---------------------------------------------------- Ouvrir, voir les copies ------

function Open-Outil([string]$Fichier) {
    try { Start-Process -FilePath $Fichier -WorkingDirectory ([WildcardPattern]::Escape((Split-Path $Fichier))) } catch { Set-Statut "$(Split-Path $Fichier -Leaf) n'a pas été ouvert." }
}
function Show-Dossier([string]$Fichier) { try { Start-Process -FilePath explorer.exe -ArgumentList "/select,`"$Fichier`"" } catch { Set-Statut "Impossible d'ouvrir le dossier : $($_.Exception.Message)" } }

function Show-Copies($Outil) {
    $copies = @((Get-EtatOutil $Outil).Copies)
    Show-Fiche @{
        Titre  = "$($Outil.Nom) : $($copies.Count) copies"
        Texte  = 'Une seule suffit : garde la première. Opti Monor ne supprime rien, « Montrer » ouvre le dossier pour que tu puisses le faire.'
        Lignes = @($copies | ForEach-Object {
                $dossier = if ($_.Fichier) { $_.Fichier -replace [regex]::Escape($env:USERPROFILE), '~' } else { 'Installé, programme introuvable' }
                @{
                    Nom      = $dossier
                    Detail   = "$(if ($_.Version) { "Version $($_.Version)" } else { 'Version inconnue' })$(if ($_.Date) { ', fichier du {0:dd/MM/yyyy}' -f [datetime]$_.Date })$(if ($_.Installe) { ', installé' })."
                    Controle = $(if ($_.Fichier) { New-Bouton 'Montrer' $_.Fichier { param($f) Show-Dossier $f } })
                }
            })
    }
}

# ---------------------------------------------------------------- winget ------

# Seul point de contact avec winget pour installer : les tests le remplacent. La fenêtre de l'éditeur s'ouvre (--interactive),
# mais winget ne pose pas de question lui-même : sa console est cachée, il attendrait une réponse sans fin.
function Invoke-Winget([string]$Id, [bool]$Nouveau) {
    New-DossierDonnees
    $verbe = if ($Nouveau) { 'install' } else { 'upgrade' }
    $p = Start-Process -FilePath winget.exe -ArgumentList "$verbe --id $Id --exact --source winget --interactive --disable-interactivity --accept-source-agreements" -WindowStyle Hidden -PassThru -RedirectStandardOutput (New-Sortie (Join-Path $Donnees 'winget.txt'))
    try { [void]$p.Handle } catch { }   # garde l'accès au processus après sa fin
    $p
}

# $Demande : @{ Id; Nom; Cle; Nouveau }
function Start-Winget($Demande) {
    if ($script:Installation) { return Set-Statut "$($script:Installation.Nom) d'abord : une installation à la fois." }
    if (Test-NettoyageTemp) { return }
    try { $p = Invoke-Winget $Demande.Id ([bool]$Demande.Nouveau) } catch { return Set-Statut "winget n'a pas démarré : $($_.Exception.Message)" }
    $script:Installation = @{ Id = $Demande.Id; Nom = $Demande.Nom; Cle = "$($Demande.Cle)"; Processus = $p }
    Set-Statut "$($Demande.Nom) : winget le télécharge chez l'éditeur. Son installation va s'ouvrir, suis-la jusqu'au bout."
    Update-Recherche
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(500) }
    $minuteur.Add_Tick({ param($source)
            if (-not $script:Installation.Processus.HasExited) { return }
            $source.Stop()
            Complete-Winget $script:Installation.Processus.ExitCode
        })
    $minuteur.Start()
}

function Complete-Winget([int]$Code) {
    $i = $script:Installation
    $script:Installation = $null
    if (-not $Code) {
        # Il n'est plus à mettre à jour : on le retire de la liste sans relancer toute la recherche.
        if ($script:Maj.Winget.Liste) {
            $script:Maj.Winget.Liste = @($script:Maj.Winget.Liste | Where-Object { $_.Id -ne $i.Id })
            # Dans le fichier aussi, relu tel que la recherche l'a écrit : à l'écran, il est peut-être traduit.
            try {
                $brut = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8 | ConvertFrom-Json
                $brut.Winget.Liste = @($brut.Winget.Liste | Where-Object { $_.Id -ne $i.Id })
                ConvertTo-Json -InputObject $brut -Depth 5 | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
            }
            catch { }
        }
        Start-Inventaire
    }
    Update-Recherche
    Set-Statut $(switch ('{0:X8}' -f $Code) {
            '00000000' { "$($i.Nom) : installation terminée." }
            '8A150011' { "$($i.Nom) : l'éditeur a changé son fichier depuis, winget l'a refusé par sécurité. Passe par le site." }
            { $_ -in '80190194', '8A150014' } { "$($i.Nom) : winget ne trouve plus cette version. Passe par le site." }
            '8A15002B' { "$($i.Nom) : winget n'a rien de plus récent." }
            { $_ -in '80072EE2', '80072EE7', '80072EFD', '80072EFE' } { "$($i.Nom) : le téléchargement n'a pas abouti. Vérifie ta connexion à Internet, puis réessaie." }
            '8A150041' { "$($i.Nom) : l'éditeur demande d'accepter ses conditions. Passe par le site pour les lire." }
            default { "$($i.Nom) : l'installation n'est pas allée au bout. Si tu ne l'as pas annulée, passe par le site." }
        })
    Add-FaitMaj (-not $Code) $UI.Statut.Text   # « Tout mettre à jour » passe au suivant
}

# ------------------------------------------- Les autres logiciels du PC ------

# Ceux que winget peut mettre à jour et qui ne sont pas dans le catalogue : montrés dans l'onglet Mises à jour.
function Get-AutresMaj {
    if (-not (Test-WingetPresent)) { return }
    $connus = @((Get-CatalogueOutils).Categories.Outils | ForEach-Object { $_.Winget })
    @($script:Maj.Winget.Liste | Where-Object { $_ -and $_.Id -notin $connus -and $_.Id -notlike 'RevoUninstaller.*' -and $_.Id -notlike '*BatteryHub*' -and $_.Id -ne 'Microsoft.AppInstaller' })   # Revo a sa ligne ; Opti Monor affiche déjà les batteries ; winget lui-même passe par le Microsoft Store
}

# ---------------------------------------------------------------- Onglet ------

function Add-Outils {
    foreach ($categorie in (Get-CatalogueOutils).Categories) {
        foreach ($o in $categorie.Outils) {
            if ($o.Carte -and $o.Carte -ne $script:Carte.Marque) { continue }
            $ligne = New-Ligne $o.Nom $o.Texte @() -Horizontal
            $ligne.Etat = [Windows.Controls.TextBlock]@{ FontSize = $ligne.Detail.FontSize; TextWrapping = 'Wrap' }   # où il en est, sous l'explication
            [void]$ligne.Detail.Parent.Children.Add($ligne.Etat)
            $LignesOutils[$o.Cle] = $ligne
        }
    }
    foreach ($o in (Get-CatalogueOutils).Windows) {
        $cible = if ($o.Commande) { $o.Commande } else { Join-Path $PSScriptRoot $o.Chemin }
        if (-not $o.Commande -and -not (Test-Path -LiteralPath $cible)) { continue }
        $bouton = New-Bouton $o.Nom @{ Nom = $o.Nom; Cible = $cible; Arguments = $o.Arguments } { param($d)
            $options = @{ FilePath = $d.Cible }
            if ($d.Arguments) { $options.ArgumentList = $d.Arguments }
            try { Start-Process @options } catch { Set-Statut "Impossible d'ouvrir $($d.Nom) : $($_.Exception.Message)" }
        }
        $bouton.ToolTip = $o.Description
        $bouton.Margin = '0,0,8,8'
        [void]$UI.Outils.Children.Add($bouton)
    }
}

function Show-Outils {
    if (-not $script:Carte) { $script:Carte = Get-CarteGraphique }
    if (-not $script:Maj) { Read-Maj }
    if (-not $LignesOutils.Count) { Read-Outils; Add-Outils }
    if (([datetime]::Now - $script:DateInventaire).TotalMinutes -gt 5) { Start-Inventaire }   # un logiciel a pu être installé ou enlevé
    Update-Outils
}

function Connect-Outils {
    Read-Outils   # ce qui a été trouvé la dernière fois : le compteur de l'onglet Mises à jour est juste dès l'ouverture
    $UI.BoutonOutils.Add_Click({ $UI.OngletMaj.IsChecked = $true })
}
