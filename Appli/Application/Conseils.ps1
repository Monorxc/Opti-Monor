# Onglet Conseils : ce qui vaut le coup dans le BIOS et dans Windows, vérifié sur ce PC, avec un guide pas à pas.
# L'application ne touche jamais au BIOS. Pour un réglage risqué, elle note la date de l'essai puis compte les plantages
# depuis, grâce à l'analyse de l'onglet Événements. Textes : Conseils.psd1. Chargé par Application.ps1.

$FichierConseils = Join-Path $Donnees 'conseils.json'   # étapes cochées et essais
$JoursEssai = 14                                        # sans plantage aussi longtemps, un réglage est jugé stable
$PlanNormal = '381b4222-f694-41f0-9685-ff5bb260df2e'    # « Utilisation normale », le même sur tous les PC
$PlanEconome = 'a1841308-3541-4fab-bc81-f71556f20b4a'   # « Économies d'énergie »
$PlanPuissant = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'  # « Performances élevées »
$PageCle = 'https://account.microsoft.com/devices/recoverykey'   # la clé de secours du disque, dans le compte Microsoft
$GroupesConseils = [ordered]@{
    Faire  = @{ Icone = 0xE7C1; Couleur = 'Alerte' }
    Tester = @{ Icone = 0xE90F; Couleur = 'Accent' }
    Fait   = @{ Icone = 0xE73E; Couleur = 'Charge' }
    Eviter = @{ Icone = 0xE711; Couleur = 'Critique' }
}
$LignesConseils = @{ Faire = [ordered]@{}; Tester = [ordered]@{}; Fait = [ordered]@{}; Eviter = [ordered]@{} }
$script:EtatPc = $null
$script:SuiviConseils = $null   # Id du guide -> @{ Faits; Debut; Note; Anciens }

function Get-TextesConseils { if (-not $script:TextesConseils) { $script:TextesConseils = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Conseils.psd1') }; $script:TextesConseils }

# ------------------------------------ Lecture du PC : les tests la remplacent ------

# Le disque de Windows est-il chiffré par BitLocker ? L'Explorateur le sait, sans droits administrateur.
function Test-DisqueChiffre { try { (New-Object -ComObject Shell.Application).NameSpace($env:SystemDrive).Self.ExtendedProperty('System.Volume.BitLockerProtection') -in 1, 3, 5, 6 } catch { $false } }   # 1 actif, 3 en cours, 5 suspendu, 6 verrouillé

function Read-EtatPc {
    $cpu = Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -ErrorAction SilentlyContinue
    $securise = Get-Valeur 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' 'UEFISecureBootEnabled'
    $e = @{
        Processeur   = ("$($cpu.ProcessorNameString)" -replace '\s+', ' ').Trim()
        Intel        = $cpu.VendorIdentifier -eq 'GenuineIntel'
        Barrettes    = @(Get-CimInstance Win32_PhysicalMemory -OperationTimeoutSec 5 -ErrorAction SilentlyContinue | ForEach-Object { @{ Reference = "$($_.PartNumber)".Trim(); Base = ConvertTo-VitesseMemoire $_.Speed $_.SMBIOSMemoryType; Actuelle = ConvertTo-VitesseMemoire $_.ConfiguredClockSpeed $_.SMBIOSMemoryType } })
        Cartes       = @()
        HagsPossible = $false
        Hags         = $false
        # 2 = intégrité de la mémoire
        Noyau        = (Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard -OperationTimeoutSec 5 -ErrorAction SilentlyContinue).SecurityServicesRunning -contains 2
        Uefi         = $securise.Existe -or $env:firmware_type -eq 'UEFI'
        SecureBoot   = $securise.Valeur -eq 1
        Bios         = Get-CarteMere
        Chiffre      = Test-DisqueChiffre
    }
    try {
        foreach ($ligne in Invoke-Programme Systeme 'lire' 'La carte graphique') {
            $v = $ligne -split "`t"
            if ($v[0] -eq 'Carte') { $e.Cartes += @{ Nom = $v[1]; Marque = $v[2]; Memoire = [long]$v[3]; Visible = [long]$v[4] } }
            elseif ($v[0] -eq 'Hags') { $e.HagsPossible = $v[1] -eq '1'; $e.Hags = $v[2] -eq '1' }
        }
    }
    catch { Write-Erreur $_ }   # le reste des conseils n'en dépend pas
    $e
}

# Certains BIOS notent la fréquence réelle, moitié moins que la vitesse écrite sur la boîte. Une DDR4 (26) à 1600 ou une DDR5 (34) à 3000, ça n'existe pas.
function ConvertTo-VitesseMemoire([int]$Vitesse, [int]$Type) { if (($Type -eq 26 -and $Vitesse -lt 2100) -or ($Type -eq 34 -and $Vitesse -le 3200)) { 2 * $Vitesse } else { $Vitesse } }

# La vitesse que le fabricant annonce, lue dans la référence : CMH32GX5M2B6000Z30, F5-6000J3038F16G, KF560C30-16.
function Get-VitesseAnnoncee([string]$Reference) {
    if ($Reference -match '^CT\d') { return }   # Crucial colle d'autres chiffres à la vitesse : CT16G4DFD8266 est une 2666
    if ($Reference -match '^KF[345](\d\d)[CS]') { return [int]$matches[1] * 100 }
    if ($Reference -match '(?<!\d)([2-9]\d(?:00|33|66))(?!\d)') { [int]$matches[1] }
}

function Test-CarteIntegree($Carte) { $Carte.Nom -match 'Radeon(\(TM\))? (\d{3}M|(RX )?(Vega \d+ )?Graphics)|HD Graphics|Iris|Intel\(R\) (Arc\(TM\) )?Graphics' }

# --------------------------------------------------------- Suivi des essais ------

function Read-SuiviConseils {
    $suivis = @{}
    $lus = ConvertTo-Table (Read-JsonGarde $FichierConseils)
    if ($lus.Count) {
        try {
            foreach ($id in $lus.Keys) { $suivis[$id] = @{ Faits = @($lus[$id].Faits | Where-Object { $_ } | ForEach-Object { [Langue]::Lire($_) }); Debut = "$($lus[$id].Debut)"; Note = "$($lus[$id].Note)"; Anciens = @($lus[$id].Anciens | Where-Object { $_ }) } }
        }
        catch { }
    }
    $suivis
}
# Les étapes faites sont enregistrées en français : elles restent cochées si l'application change de langue.
function Save-SuiviConseils {
    $suivis = $script:SuiviConseils
    if ([Langue]::Traduite) { $suivis = @{}; foreach ($id in $script:SuiviConseils.Keys) { $suivis[$id] = $script:SuiviConseils[$id].Clone(); $suivis[$id].Faits = @($suivis[$id].Faits | ForEach-Object { [Langue]::Origine($_) }) } }
    Write-Json $FichierConseils $suivis -Garder
}
function Get-SuiviConseil([string]$Id) {
    if (-not $script:SuiviConseils) { $script:SuiviConseils = Read-SuiviConseils }
    if (-not $script:SuiviConseils[$Id]) { $script:SuiviConseils[$Id] = @{ Faits = @(); Debut = ''; Note = ''; Anciens = @() } }
    $script:SuiviConseils[$Id]
}

# Les plantages depuis le début de l'essai. Rien s'il n'y a pas d'essai en cours.
function Get-BilanConseil([string]$Id) {
    $s = Get-SuiviConseil $Id
    if (-not $s.Debut) { return }
    $debut = ConvertTo-Moment $s.Debut
    $plantages = @($script:Evenements.Plantages | Where-Object { $_ -and (ConvertTo-Moment $_.Date) -gt $debut })
    $jours = [int][math]::Floor(([datetime]::Now - $debut).TotalDays)
    @{ Debut = $debut; Jours = $jours; Note = $s.Note; Plantages = $plantages; Etat = $(if ($plantages) { 'Instable' } elseif ($jours -ge $JoursEssai) { 'Stable' } else { 'EnCours' }) }
}
function Format-NomsPlantages($Plantages) { @($Plantages | ForEach-Object { $NomsPlantages[$_.Type] } | Select-Object -Unique) -join ', ' }
function Format-BilanConseil($Bilan) {
    $note = if ($Bilan.Note) { " avec « $($Bilan.Note) »" }
    switch ($Bilan.Etat) {
        'Stable' { "Aucun plantage en $($Bilan.Jours) jours$note." }
        'EnCours' {
            $reste = $JoursEssai - $Bilan.Jours
            "Essai commencé $(Format-Moment $Bilan.Debut)$note. Aucun plantage pour l'instant : encore $(if ($reste -gt 1) { "$reste jours" } else { '1 jour' }) pour être sûr."
        }
        'Instable' {
            $n = @($Bilan.Plantages).Count
            "$(if ($n -gt 1) { "$n plantages" } else { 'Un plantage' }) depuis l'essai commencé $(Format-Moment $Bilan.Debut)$note : $(Format-NomsPlantages $Bilan.Plantages). Reviens un cran en arrière."
        }
    }
}

function Set-EtapeConseil([string]$Id, [string]$Etape, [bool]$Faite) {
    $s = Get-SuiviConseil $Id
    $s.Faits = @(@($s.Faits | Where-Object { $_ -ne $Etape }) + $(if ($Faite) { $Etape }) | Where-Object { $_ })
    Save-SuiviConseils
}
# L'essai en cours part dans l'historique, avec ce qu'il a donné.
function Stop-SuiviConseil([string]$Id) {
    $s = Get-SuiviConseil $Id
    $b = Get-BilanConseil $Id
    if (-not $b) { return }
    $s.Anciens = @(@{ Debut = $s.Debut; Fin = [datetime]::Now.ToString('s'); Note = $s.Note; Plantages = @($b.Plantages).Count; Noms = Format-NomsPlantages $b.Plantages }) + @($s.Anciens) | Select-Object -First 20
    $s.Debut = ''; $s.Note = ''
    Save-SuiviConseils
}
function Start-SuiviConseil([string]$Id, [string]$Note) {
    Stop-SuiviConseil $Id
    $s = Get-SuiviConseil $Id
    $s.Debut = [datetime]::Now.ToString('s'); $s.Note = $Note.Trim()
    Save-SuiviConseils
}

# ------------------------------------------------------- Ce qui s'affiche ------

function New-Point([string]$Groupe, [string]$Id, [string]$Nom, [string]$Texte, $Boutons) { @{ Cle = $Id; Suivi = $Id; Groupe = $Groupe; Nom = $Nom; Texte = $Texte; Boutons = @($Boutons | Where-Object { $_ }); Alerte = $false } }
function New-Guide([string]$Id) { @{ Texte = 'Guide'; Donnee = $Id; Action = { param($id) Show-Guide $id } } }

# Serie : 5 pour un Ryzen 5000, etc. (rien avant les 5000 ni chez Intel). Bride : un X3D dont la fréquence est bloquée d'usine.
function Get-Ryzen([string]$Processeur) {
    $serie = if ($Processeur -match 'Ryzen \d (?:PRO )?([5-9])\d{3}') { [int]$matches[1] }
    @{ Serie = $serie; X3D = $Processeur -match 'X3D'; Bride = $Processeur -match 'X3D' -and $serie -and $serie -le 7 }
}

# $e : le résultat de Read-EtatPc.
function Get-Points($e) {
    $ouvrir = { param($quoi) Start-Process $quoi }
    $onglet = { param($nom) $UI[$nom].IsChecked = $true }
    $couper = { param($id) Start-Changements @(@{ Id = $id; Voulu = 'Desactive' }) { param($resultats) Show-Resultats $resultats; Update-Conseils } }
    $stabilite = Get-Stabilite
    $instable = [bool]$stabilite.Instable
    $portable = [bool](Get-Alimentation).Portable
    $integree = @($e.Cartes | Where-Object { Test-CarteIntegree $_ })
    $carte = $e.Cartes | Where-Object { -not (Test-CarteIntegree $_) } | Sort-Object { $_.Memoire } -Descending | Select-Object -First 1
    $puce = Get-Ryzen $e.Processeur
    $ryzen = $puce.Serie; $x3d = $puce.X3D

    # ---- Le PC plante : chercher la cause avant tout le reste ----
    if ($instable -or (Get-BilanConseil Stabilite)) {
        New-Point Faire Stabilite 'Trouver ce qui fait planter le PC' 'Mémoire, processeur, carte graphique, alimentation : un test à la fois, pour savoir quelle pièce est en cause.' (New-Guide Stabilite)
    }

    # ---- BIOS ----
    if ($e.Bios.Bios) {
        $date = if ($e.Bios.Date) { " du {0:dd/MM/yyyy}" -f $e.Bios.Date }
        $recent = $e.Bios.Date -and ([datetime]::Now - $e.Bios.Date).TotalDays -lt 180
        New-Point $(if ($recent) { 'Fait' } else { 'Faire' }) Bios 'BIOS à jour' $(if ($recent) { "Version $($e.Bios.Bios)$date : elle est récente." } else { "Tu as la version $($e.Bios.Bios)$date. Regarde s'il y a plus récent : une mise à jour règle souvent des plantages.$(if ($e.Chiffre) { ' Ton disque est chiffré : note d''abord ta clé BitLocker.' })" }) @{ Texte = 'Vérifier'; Donnee = 'OngletMaj'; Action = $onglet }
    }
    $actuelle = [int]($e.Barrettes | Where-Object { $_.Actuelle } | ForEach-Object { $_.Actuelle } | Measure-Object -Minimum).Minimum
    if ($actuelle) {
        $annoncee = [int]($e.Barrettes | ForEach-Object { Get-VitesseAnnoncee $_.Reference } | Measure-Object -Minimum).Minimum
        $base = [int]($e.Barrettes | ForEach-Object { $_.Base } | Measure-Object -Maximum).Maximum
        if ($annoncee -and $actuelle -ge $annoncee - 50) { New-Point Fait Memoire 'Mémoire à pleine vitesse (EXPO ou XMP)' "Elle tourne à $actuelle MHz, la vitesse annoncée par le fabricant." }
        elseif ($annoncee -and -not $portable) { New-Point Faire Memoire 'Mémoire bridée (EXPO ou XMP)' "Elle tourne à $actuelle MHz, alors qu'elle est faite pour $annoncee. C'est souvent le réglage qui rapporte le plus." (New-Guide Memoire) }
        elseif ($actuelle -gt $base) { New-Point Fait Memoire 'Mémoire à pleine vitesse (EXPO ou XMP)' "Elle tourne à $actuelle MHz, au-dessus de sa vitesse de base ($base)." }
        elseif (-not $portable) { New-Point Faire Memoire 'Vitesse de la mémoire (EXPO ou XMP)' "Elle tourne à $actuelle MHz. Si la boîte annonce plus, active EXPO ou XMP dans le BIOS." (New-Guide Memoire) }
    }
    if ($carte.Memoire -ge 2048 -and $carte.Nom -match 'RX [5679]\d{3}|RTX [3-9]\d{3}|Arc') {
        if ($carte.Visible -ge $carte.Memoire / 2) { New-Point Fait Rebar 'Resizable BAR' "Actif : le processeur voit toute la mémoire de la carte graphique ($([math]::Round($carte.Memoire / 1024)) Go)." }
        else { New-Point Faire Rebar 'Resizable BAR' 'Coupé. L''activer donne quelques FPS de plus dans beaucoup de jeux.' $(if (-not $portable) { New-Guide Rebar }) }
    }
    if ($e.SecureBoot) { New-Point Fait SecureBoot 'Démarrage sécurisé (Secure Boot)' 'Actif : VALORANT, Battlefield 6 et les tournois Fortnite le demandent.' }
    elseif ($e.Uefi) { New-Point Faire SecureBoot 'Démarrage sécurisé (Secure Boot)' 'Coupé. VALORANT, Battlefield 6 et les tournois Fortnite le demandent. Inutile si tu n''y joues pas.' (New-Guide SecureBoot) }

    # ---- Windows ----
    if ($e.HagsPossible) {
        if ($e.Hags) { New-Point Fait Hags 'Planification graphique (HAGS)' 'Active : la carte graphique gère elle-même sa file d''attente.' }
        else { New-Point Faire Hags 'Planification graphique (HAGS)' 'Coupée. Elle est nécessaire à la génération d''images de NVIDIA, et sinon presque sans effet. Demande un redémarrage.' @{ Texte = 'Ouvrir le réglage'; Donnee = 'ms-settings:display-advancedgraphics'; Action = $ouvrir } }
    }
    $etat = $Rangees['AccelerationSouris'].Lu
    if ($etat -eq 'Desactive') { New-Point Fait Souris 'Accélération de la souris' 'Coupée : le même geste donne toujours le même déplacement.' }
    elseif ($etat) { New-Point Faire Souris 'Accélération de la souris' 'Active : le pointeur va plus loin quand tu bouges vite, ce qui gêne pour viser.' @{ Texte = 'Couper'; Donnee = 'AccelerationSouris'; Action = $couper } }
    $etat = $Rangees['DemarrageRapide'].Lu
    if ($etat -eq 'Desactive') { New-Point Fait DemarrageRapide 'Démarrage rapide de Windows' 'Coupé : « Arrêter » éteint vraiment Windows, ce qui évite des bugs de pilotes.' }
    elseif ($etat) { New-Point $(if ($instable) { 'Faire' } else { 'Tester' }) DemarrageRapide 'Démarrage rapide de Windows' 'Actif : « Arrêter » garde les pilotes en mémoire, et leurs bugs avec. À couper si le PC plante au réveil ou au démarrage.' @{ Texte = 'Couper'; Donnee = 'DemarrageRapide'; Action = $couper } }
    $plan = (Get-Alimentation).Plans | Where-Object { $_.Actif } | Select-Object -First 1
    if ($plan) {
        if ($plan.Id -eq $PlanNormal) { New-Point Fait Plan 'Plan d''alimentation' "« $($plan.Nom) » suffit, même pour jouer. Les plans « Ultimate » chauffent plus, sans FPS en plus." }
        else {
            $changer = @{ Texte = 'Changer'; Donnee = 'OngletAlimentation'; Action = $onglet }
            if ($plan.Id -eq $PlanEconome) { New-Point Faire Plan 'Plan d''alimentation' "« $($plan.Nom) » bride le processeur, donc moins de FPS en jeu. « Utilisation normale » est conseillé." $changer }
            elseif ($plan.Id -eq $PlanPuissant -or $plan.Nom -match 'ultimate|performance') { New-Point Faire Plan 'Plan d''alimentation' "« $($plan.Nom) » chauffe plus, sans gain visible en jeu. « Utilisation normale » est conseillé." $changer }
            else { New-Point Tester Plan 'Plan d''alimentation' "« $($plan.Nom) » a été ajouté par un logiciel ou par le fabricant. « Utilisation normale » suffit en général, même pour jouer." $changer }
        }
    }
    $noyau = @{ Texte = 'Ouvrir le réglage'; Donnee = 'windowsdefender://coreisolation'; Action = $ouvrir }
    if ($e.Noyau) { New-Point Tester Noyau 'Isolation du noyau (intégrité de la mémoire)' 'Active : Windows est mieux protégé, contre quelques % de FPS. La garder est plus sûr. Certains anti-triche la demandent.' $noyau }
    else { New-Point Fait Noyau 'Isolation du noyau (intégrité de la mémoire)' 'Coupée : un peu plus de FPS, un peu moins de protection contre les faux pilotes.' }

    # ---- Réglages avancés, un par un, avec un suivi ----
    if (-not $portable) {
        $attendre = if ($instable) { ' À faire une fois le PC stable.' }
        $essai = Get-SuiviConseil Integree
        if ($integree -and $carte) { New-Point Tester Integree 'Puce graphique intégrée' "« $($integree[0].Nom) » est active en plus de ta carte. La couper enlève un pilote et libère un peu de mémoire." (New-Guide Integree) }
        elseif ($carte -and ($essai.Debut -or $essai.Faits -or $essai.Anciens)) { New-Point $(if ($essai.Anciens) { 'Fait' } else { 'Tester' }) Integree 'Puce graphique intégrée' "Elle est coupée$(if (-not $essai.Anciens) { ' : démarre le suivi dans le guide, pour voir si le PC reste stable' })." (New-Guide Integree) }
        # Intel : seulement les puces de PC fixe, celles des portables (HX, H, U, P) n'ont pas ce défaut.
        if ($ryzen) { New-Point Tester UndervoltCpu 'Undervolt du processeur' "Moins de chaleur, et des fréquences mieux tenues.$attendre" (New-Guide UndervoltCpu) }
        elseif ($e.Processeur -match 'i[579]-1[34]\d{3}(?![HUP])') { New-Point Faire Intel 'Réglages d''usine Intel' 'Les Core de 13e et 14e génération peuvent s''abîmer avec un ancien BIOS. Mets-le à jour, puis choisis « Intel Default Settings » dans le BIOS.' @{ Texte = 'Vérifier'; Donnee = 'OngletMaj'; Action = $onglet } }
        if ($carte.Marque -eq 'AMD' -and $carte.Nom -match 'RX [5679]\d{3}') { New-Point Tester UndervoltAmd 'Undervolt de la carte graphique' "Moins de chaleur et de bruit, avec autant de FPS ou un peu plus. Puis la mémoire.$attendre" (New-Guide UndervoltAmd) }
        elseif ($carte.Marque -eq 'NVIDIA' -and $carte.Nom -match 'RTX|GTX 1') { New-Point Tester UndervoltNvidia 'Undervolt de la carte graphique' "Moins de chaleur et de bruit, avec autant de FPS.$attendre" (New-Guide UndervoltNvidia) }
        New-Point Tester TimingsRam 'Timings de la mémoire' "En tout dernier : $(if ($x3d) { 'quelques % au mieux avec un processeur X3D' } else { 'quelques % de FPS' }), et beaucoup de tests.$attendre" (New-Guide TimingsRam)
    }
    foreach ($c in (Get-TextesConseils).Eviter) {
        if (($c.X3D -and -not $puce.Bride) -or ($c.Ryzen -and (-not $ryzen -or $puce.Bride))) { continue }
        $point = New-Point Eviter $c.Id $c.Nom $c.Texte $(if ($c.Guide) { New-Guide $c.Guide } elseif ($c.Reglage) { @{ Texte = 'Voir'; Donnee = $c.Reglage; Action = { param($id) Open-Reglage $id } } })
        if ($c.Guide) { $point.Suivi = $c.Guide }   # deux lignes peuvent mener au même guide, donc au même essai
        $point
    }
}

# Un essai en cours change le texte de sa ligne. Réussi, il la fait passer dans « Déjà fait ».
function Add-BilanPoint($Point) {
    $b = Get-BilanConseil $Point.Suivi
    if (-not $b) { return }
    $Point.Texte = Format-BilanConseil $b
    $Point.Alerte = $b.Etat -eq 'Instable'
    if ($b.Etat -eq 'Stable') { $Point.Groupe = 'Fait' }
    foreach ($bouton in $Point.Boutons) { $bouton.Texte = 'Suivi' }
}

function Update-Conseils {
    if (-not $script:EtatPc) { return }
    $points = @(Get-Points $script:EtatPc)
    foreach ($p in $points) { Add-BilanPoint $p }
    foreach ($groupe in $GroupesConseils.Keys) {
        $liste = @($points | Where-Object { $_.Groupe -eq $groupe })
        Sync-Lignes $UI["Conseils$groupe"] $LignesConseils[$groupe] $liste {
            param($p)
            $ligne = New-Ligne $p.Nom '' @(foreach ($b in $p.Boutons) { New-Bouton $b.Texte $b.Donnee $b.Action })
            Set-Icone $ligne ([string][char]$GroupesConseils[$p.Groupe].Icone) $GroupesConseils[$p.Groupe].Couleur
            $ligne
        } {
            param($ligne, $p)
            $ligne.Titre.Text = $p.Nom
            Set-Detail $ligne $p.Texte -Alerte:$p.Alerte
            for ($i = 0; $i -lt $p.Boutons.Count; $i++) { $ligne.Droite.Children[$i].Content = $p.Boutons[$i].Texte }
        }
        $UI["TitreConseils$groupe"].Visibility = if ($liste) { 'Visible' } else { 'Collapsed' }
    }

    $s = Get-Stabilite
    $n = @($script:Evenements.Plantages | Where-Object { $_ -and $_.Type -in 'EcranBleu', 'Arret', 'Bouton' }).Count
    $UI.TitreStabilite.Text = if (-not $s) { 'Stabilité du PC' } elseif ($s.Stable) { 'Ton PC est stable' } elseif ($s.Instable) { 'Ton PC n''est pas encore stable' } else { 'Aucun plantage pour l''instant' }
    $UI.TexteStabilite.Text = if (-not $s) { if ($script:AnalyseRatee) { 'Le journal de Windows n''a pas répondu. Réessaie dans l''onglet Événements.' } else { 'Lecture du journal de Windows...' } }
    elseif (-not $s.Stable -and -not $s.Instable) { "Le journal de Windows commence le $('{0:dd/MM/yyyy}' -f $s.Depuis) : c'est trop court pour être sûr. Attends 2 semaines sans plantage avant d'essayer les réglages avancés." }
    elseif (-not $s.Dernier) { "Aucun plantage depuis le $('{0:dd/MM/yyyy}' -f $s.Depuis). Tu peux essayer les réglages avancés, un seul à la fois." }
    elseif ($s.Stable) { "Aucun plantage depuis $($s.Jours) jours. Tu peux essayer les réglages avancés, un seul à la fois." }
    else { "$(if ($n -gt 1) { "$n arrêts brutaux ou écrans bleus" } elseif ($n) { 'Un arrêt brutal ou écran bleu' } else { 'Des erreurs matérielles' }) depuis le $('{0:dd/MM/yyyy}' -f $s.Depuis), le dernier plantage $(Format-Moment $s.Dernier). Cherche d'abord la cause : sinon, impossible de savoir si un nouveau réglage est fautif." }
    $UI.IconeStabilite.Text = [string][char]$(if ($s.Instable) { 0xE7BA } else { 0xE95E })
    $UI.IconeStabilite.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($s.Stable) { 'Charge' } elseif ($s.Instable) { 'Alerte' } else { 'Discret' }))
}

# ---------------------------------------------------- Guide et suivi d'un essai ------

function Show-Guide([string]$Id, [string]$Partie) {
    # Ouvert aussi depuis Réglages, sans être passé par l'onglet Conseils.
    if (-not $script:EtatPc) { $script:EtatPc = Read-EtatPc }
    if (-not $script:Evenements) { Read-Evenements }
    $g = (Get-TextesConseils).Guides[$Id]
    $s = Get-SuiviConseil $Id
    $script:GuideOuvert = $Id
    $ouvrir = { param($adresse) if ($adresse -like 'http*') { Open-Page $adresse } else { Open-PageWindows $adresse } }
    $etapes = @(
        if ($g.Risques) {
            @{ Groupe = 'Les risques' }
            foreach ($r in $g.Risques) { @{ Nom = $r.Nom; Detail = $r.Detail; Controle = $(if ($r.Bouton) { New-Bouton $r.Bouton.Texte $r.Bouton.Adresse $ouvrir }) } }
            @{ Groupe = 'Comment faire' }
        }
        if ($g.Bios) {
            $modele = "$($script:EtatPc.Bios.Marque) $($script:EtatPc.Bios.Modele)".Trim()
            @{ Nom = 'Où ça se trouve sur ta carte mère'; Detail = "$modele. Chaque BIOS range ses menus à sa façon."; Controle = New-Bouton 'Chercher' "$modele BIOS $($g.Bios)" { param($texte) Open-Page "https://www.google.com/search?q=$([uri]::EscapeDataString($texte))" } }
            if ($script:EtatPc.Chiffre) { @{ Nom = 'D''abord : note ta clé BitLocker'; Detail = 'Ton disque est chiffré. Après un changement dans le BIOS, Windows peut la demander pour démarrer.'; Controle = New-Bouton 'Voir ma clé' $PageCle { param($adresse) Open-Page $adresse } } }
        }
        $n = 0
        foreach ($etape in $g.Etapes) {
            $n++
            $faite = $etape.Nom -in $s.Faits
            $detail = $etape.Detail
            if ($etape.Stable) {
                $stabilite = Get-Stabilite
                $faite = $stabilite -and $stabilite.Stable
                if ($stabilite -and -not $faite) { $detail += " Pour l'instant : $(if ($stabilite.Jours -gt 1) { "$($stabilite.Jours) jours" } elseif ($stabilite.Jours) { '1 jour' } else { 'moins d''un jour' })." }
            }
            $bascule = New-Bascule "Fait : $($etape.Nom)" $faite @{ Guide = $Id; Etape = $etape.Nom } { param($d, $actif) Set-EtapeConseil $d.Guide $d.Etape $actif }
            $bascule.IsEnabled = -not $etape.Stable
            $bascule.ToolTip = if ($etape.Stable) { 'Coché par l''application' } else { 'Coche quand c''est fait' }
            @{ Nom = "$n. $($etape.Nom)"; Detail = $detail; Controle = $(if ($etape.Bouton) { New-Bouton $etape.Bouton.Texte $etape.Bouton.Adresse $ouvrir } elseif (-not $g.SansCases) { $bascule }) }
        }
        if ($g.Souci) { @{ Nom = 'Revenir en arrière'; Detail = $g.Souci } }
    )
    $fiche = @{ Titre = $g.Nom; Texte = $g.Intro; Lignes = $etapes }
    if ($g.Page) { $script:PageGuide = $g.Page.Adresse; $fiche.Valider = $g.Page.Texte; $fiche.Action = { Open-PageWindows $script:PageGuide } }
    if ($g.Bios -and $script:EtatPc.Uefi) { $fiche.Autre = 'Redémarrer dans le BIOS'; $fiche.ActionAutre = { Show-Bios } }
    if ($g.Exemple) {
        $bilan = Get-BilanConseil $Id
        $script:NoteConseil = [Windows.Controls.TextBox]@{ Width = 250; MaxLength = 60; Text = $s.Note; VerticalAlignment = 'Center' }
        [Windows.Automation.AutomationProperties]::SetName($script:NoteConseil, 'Ce que tu as réglé')
        $lignes = @(
            if ($bilan) {
                @{
                    Nom      = @{ EnCours = 'Essai en cours'; Stable = 'Réglage stable'; Instable = 'Essai raté' }[$bilan.Etat]
                    Detail   = Format-BilanConseil $bilan
                    Controle = New-Bouton 'Arrêter' $Id { param($id) Stop-SuiviConseil $id; Update-Conseils; Show-Guide $id Suivi }
                }
            }
            @{ Nom = $(if ($bilan) { 'Tu as changé quelque chose ?' } else { 'Ce que tu as réglé' }); Detail = "$(if ($bilan) { 'Note-le et relance un essai : le compte repart de zéro. ' })Par exemple : $($g.Exemple)."; Controle = $script:NoteConseil }
            if ($s.Anciens) {
                @{ Groupe = 'Essais d''avant' }
                foreach ($a in $s.Anciens) {
                    $debut = ConvertTo-Moment $a.Debut; $fin = ConvertTo-Moment $a.Fin
                    @{ Nom = $(if ($a.Note) { "« $($a.Note) »" } else { 'Sans précision' }); Detail = "Du $($debut.ToString('dd/MM/yyyy')) au $($fin.ToString('dd/MM/yyyy')) : $(if ($a.Plantages) { $a.Noms } else { 'aucun plantage' })." }
                }
            }
        )
        $fiche.Remove('Lignes')
        $fiche.Onglets = @(
            @{ Nom = 'Étapes'; Icone = [string][char]0xE9D5; Lignes = $etapes; Ouvert = $Partie -ne 'Suivi' }
            @{ Nom = 'Suivi'; Icone = [string][char]0xE9D9; Lignes = $lignes; Ouvert = $Partie -eq 'Suivi' }
        )
        $fiche.Valider = if ($bilan) { 'Relancer un essai' } else { 'Démarrer le suivi' }
        $fiche.Action = { Start-SuiviConseil $script:GuideOuvert $script:NoteConseil.Text; Update-Conseils; Set-Statut 'Suivi démarré : l''application compte les plantages à partir de maintenant.' }
    }
    Show-Fiche $fiche
}

# Une page de Windows : windowsdefender://, ms-settings:
function Open-PageWindows([string]$Adresse) { try { Start-Process $Adresse } catch { Set-Statut 'Windows n''a pas pu ouvrir cette page. Cherche-la dans les Paramètres.' } }

function Show-Bios {
    Show-Fiche @{
        Titre   = 'Redémarrer dans le BIOS ?'
        Texte   = "Windows ferme toutes tes applis, puis le PC s'ouvre directement dans le BIOS. Enregistre ton travail avant. Pour en sortir sans rien changer, choisis « Exit without saving ».$(if ($script:EtatPc.Chiffre) { ' Ton disque est chiffré : note ta clé BitLocker avant de changer quoi que ce soit.' })"
        Valider = 'Redémarrer maintenant'
        Action  = { Start-Bios }
        Fermer  = 'Annuler'
    }
}
function Start-Bios {
    [void](Start-Tache -Admin 'Le PC va redémarrer dans le BIOS...' "-File `"$(Join-Path $PSScriptRoot 'Moteur.ps1')`" -Bios" {
            param($p)
            if ($p.ExitCode) { Set-Statut 'Windows n''a pas pu ouvrir le BIOS. Redémarre le PC et appuie plusieurs fois sur Suppr ou F2.' }
        })
}

# --------------------------------------------------------------- Branchement ------

function Show-Conseils {
    if (-not $script:EtatPc) {
        Read-Apart Read-EtatPc { param($lecture)
            if ($lecture.Erreur) { throw $lecture.Erreur }
            if (-not $script:EtatPc) { $script:EtatPc = $lecture.Lu[0] }
            if ($script:Fluide -and $UI.OngletConseils.IsChecked) { Show-Conseils }
        }
        if ($script:Fluide) { return }
    }
    if (-not $script:Evenements) { Read-Evenements }
    if (Test-AnalyseAncienne) { Start-Analyse }   # Complete-Analyse remet ensuite la page à jour
    Update-Conseils
}
function Connect-Conseils {
    $UI.BoutonStabilite.Add_Click({ $UI.OngletEvenements.IsChecked = $true })
}
