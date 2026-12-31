# Ce que ce PC a de particulier, et ce qu'il vaut mieux y régler. Chargé par Application.ps1.
# Au premier lancement, une fenêtre propose les réglages conseillés ici : rien ne change sans un clic. Elle se rouvre depuis l'Accueil.
# Les conseils de l'onglet Réglages suivent aussi le PC : pas de carte Wi-Fi, une imprimante, un portable, un disque dur...

$FichierAdaptation = Join-Path $Donnees 'adaptation.json'   # les composants vus la dernière fois que la fenêtre s'est ouverte
$NomsComposants = [ordered]@{ Processeur = 'processeur'; Carte = 'carte graphique'; CarteMere = 'carte mère'; Memoire = 'mémoire' }
$ConseilsAilleurs = 'Souris', 'DemarrageRapide'   # points de l'onglet Conseils qui sont déjà des réglages à cocher
$script:MaterielPc = $null         # vide tant que le PC n'a pas été lu : les conseils sont alors les mêmes pour tous
$script:PiecesNouvelles = @()           # composants changés depuis la dernière fois
$script:Proposees = [ordered]@{}   # Id -> @{ Voulu; Bascule } : ce que montre la fenêtre

# ------------------------------------ Lecture du PC : les tests la remplacent ------

# Sans droits administrateur. Une lecture qui échoue laisse le conseil général.
function Read-MaterielPc {
    $lire = { param($quoi) try { & $quoi } catch { } }
    $classes = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class'
    $systeme = & $lire { Get-CimInstance Win32_ComputerSystem -Property PCSystemType, TotalPhysicalMemory -OperationTimeoutSec 5 }
    $barrettes = & $lire { (Get-CimInstance Win32_PhysicalMemory -Property Capacity -OperationTimeoutSec 5 | Measure-Object Capacity -Sum).Sum }
    $sansFil = @(& $lire { [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -eq 'Wireless80211' } })
    @{
        Portable       = $systeme.PCSystemType -in 2, 8   # portable, tablette
        Coeurs         = [int](& $lire { (Get-CimInstance Win32_Processor -Property NumberOfCores -OperationTimeoutSec 5 | Measure-Object NumberOfCores -Sum).Sum })
        Memoire        = [int][math]::Round($(if ($barrettes) { $barrettes } else { $systeme.TotalPhysicalMemory }) / 1GB)
        Edition        = "$(& $lire { (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').EditionID })"
        # Le disque où est Windows.
        Disque         = & $lire {
            $espace = 'root\Microsoft\Windows\Storage'
            $numero = (Get-CimInstance -Namespace $espace -ClassName MSFT_Partition -OperationTimeoutSec 8 | Where-Object { "$($_.DriveLetter)" -eq $env:SystemDrive[0] }).DiskNumber
            if ($null -ne $numero) { switch ((Get-CimInstance -Namespace $espace -ClassName MSFT_PhysicalDisk -OperationTimeoutSec 8 | Where-Object { $_.DeviceId -eq "$numero" }).MediaType) { 3 { 'HDD' } 4 { 'SSD' } } }
        }
        # Le registre garde aussi une carte débranchée ou coupée : « absente » veut donc dire qu'il n'y en a jamais eu.
        WiFi           = [bool]$sansFil -or [bool](& $lire { Get-ItemProperty "$classes\{4d36e972-e325-11ce-bfc1-08002be10318}\0*" -ErrorAction SilentlyContinue | Where-Object { $_.'*PhysicalMediaType' -eq 9 -or $_.'*IfType' -eq 71 } })
        EnWiFi         = [bool](& $lire { $sansFil | Where-Object { $_.OperationalStatus -eq 'Up' -and $_.GetIPProperties().GatewayAddresses.Count } })
        Bluetooth      = [bool](& $lire { Get-ItemProperty "$classes\{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\0*" -ErrorAction SilentlyContinue })
        Associes       = @(& $lire { Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters\Devices' -ErrorAction SilentlyContinue }).Count
        # Sans celles qui n'écrivent que des fichiers.
        Imprimantes    = @(& $lire {
                Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Print\Printers\*' -ErrorAction SilentlyContinue | Where-Object { $_.Port -notmatch '^(PORTPROMPT|SHRFAX|nul|XPSPort|FILE)' -and "$($_.PSChildName) $($_.'Printer Driver')" -notmatch 'PDF|XPS|OneNote|Fax' } | ForEach-Object { $_.PSChildName }
                Get-ChildItem 'HKCU:\Printers\Connections' -ErrorAction SilentlyContinue | ForEach-Object { ($_.PSChildName -split ',')[-1] }
            })
        LecteursReseau = @(& $lire { Get-ChildItem 'HKCU:\Network' -ErrorAction SilentlyContinue }).Count
        Distance       = (& $lire { (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server').fDenyTSConnections }) -eq 0
        # Ce qui a besoin de la virtualisation.
        Machines       = @(
            if (& $lire { Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss' -ErrorAction SilentlyContinue }) { 'WSL' }
            if ([IO.Directory]::Exists("$env:ProgramFiles\Docker\Docker")) { 'Docker' }
        )
    }
}

function Start-LecturePc([scriptblock]$Ensuite) {
    Start-Lecture {
        param($dossier)
        $ErrorActionPreference = 'Stop'; $script:Erreurs = @()
        ${function:Write-Erreur} = { param($e) $script:Erreurs += @{ Erreur = $e } }   # notées ensuite par l'application
        foreach ($f in 'Moteur', 'MisesAJour', 'Conseils', 'Adaptation') { . $(if ('Chargeur' -as [type]) { [Chargeur]::Script("$dossier\$f.ps1") } else { "$dossier\$f.ps1" }) }
        @{ Etat = Read-EtatPc; Materiel = Read-MaterielPc }
        $script:Erreurs
    } $PSScriptRoot $Ensuite
}

# À chaque ouverture de l'application, en arrière-plan. $Lus : ce que Start-LecturePc a trouvé.
function Start-Adaptation { Start-LecturePc { param($lus) Complete-Adaptation $lus } }
function Complete-Adaptation($Lus) {
    foreach ($e in $Lus) { if ($e.Erreur) { Write-Erreur $e.Erreur } }
    $lu = $Lus | Where-Object { $_.Materiel } | Select-Object -First 1
    if (-not $lu) { return Update-LienPc }
    $script:MaterielPc = $lu.Materiel
    if (-not $script:EtatPc) { $script:EtatPc = $lu.Etat }   # l'onglet Conseils n'aura plus à le lire
    Update-ConseilsPc
    $vus = Read-Json $FichierAdaptation
    $composants = Get-Composants
    $script:PiecesNouvelles = @(foreach ($cle in $NomsComposants.Keys) { if ($vus.$cle -and $composants[$cle] -and ("$($vus.$cle)" -replace ' G[oB]$') -cne ($composants[$cle] -replace ' G[oB]$')) { "$($NomsComposants[$cle]) $($composants[$cle])" } })
    Update-LienPc
    # Premier lancement sur ce PC. Pas par-dessus une autre fenêtre, ni si on est déjà parti ailleurs : ce sera pour la prochaine fois.
    if (-not $vus -and $UI.Fiche.Visibility -ne 'Visible' -and $UI.OngletAccueil.IsChecked -and -not $script:Occupe -and -not $script:Essai) { Show-Adaptation }
    Start-Preparation
}

# ----------------------------------------------------------- Le nom des pièces ------

function Format-Processeur([string]$Nom) { ($Nom -replace '\((R|TM)\)', '' -replace '^\d+\w\w Gen ', '' -replace ' (CPU )?@ .*$| \d+-Core Processor.*$| Processor.*$| (with|w/) Radeon.*$| CPU$', '' -replace '^(AMD|Intel) ', '' -replace '\s+', ' ').Trim() }
function Format-NomCarte([string]$Nom) { ($Nom -replace '\((R|TM)\)', '' -replace '^(AMD|NVIDIA|Intel) ', '' -replace '\s+', ' ').Trim() }
function Get-Composants {
    $e = $script:EtatPc
    [ordered]@{ Processeur = Format-Processeur $e.Processeur; Carte = Format-NomCarte (Get-CarteGraphique).Nom; CarteMere = Get-NomCarteMere $e.Bios; Memoire = $(if ($script:MaterielPc.Memoire) { "$($script:MaterielPc.Memoire) Go" }) }
}

# ---------------------------------------------------- Le conseil, sur ce PC ------

# Etat : Active, Desactive, ou rien (selon l'usage). Raison : ce que le PC a de particulier. Inutile : ne change rien ici.
# Coche : proposé d'office. Ce que quelqu'un a coupé exprès n'est jamais coché, sauf si c'est sans contrepartie.
function Get-ConseilPc($Reglage) {
    $m = $script:MaterielPc
    $c = @{ Etat = $Reglage.Conseil; Raison = ''; Inutile = $false }
    if ($m) {
        switch ($Reglage.Id) {
            'WiFi' { if ($m.EnWiFi) { $c.Etat = 'Active'; $c.Raison = 'Tu es connecté en Wi-Fi.' } elseif (-not $m.WiFi) { $c.Inutile = $true; $c.Raison = 'Ce PC n''a pas de carte Wi-Fi.' } }
            'Bluetooth' { if (-not $m.Bluetooth) { $c.Inutile = $true; $c.Raison = 'Ce PC n''a pas de Bluetooth.' } elseif ($m.Associes) { $c.Etat = 'Active'; $c.Raison = if ($m.Associes -gt 1) { "Tu y as associé $($m.Associes) appareils." } else { 'Tu y as associé un appareil.' } } }
            'Impression' { if ($m.Imprimantes) { $c.Etat = 'Active'; $c.Raison = "Tu as une imprimante : $($m.Imprimantes[0])." } else { $c.Raison = 'Ce PC n''a pas d''imprimante.' } }
            'PartageReseau' { if ($m.LecteursReseau) { $c.Etat = 'Active'; $c.Raison = 'Tu as un lecteur réseau.' } }
            'BureauDistance' { if ($m.Edition -like 'Core*') { $c.Raison = 'Windows Famille ne peut pas être contrôlé de cette façon.' } elseif ($m.Distance) { $c.Etat = $null; $c.Raison = 'Tu as autorisé le contrôle de ce PC à distance.' } }
            'Virtualisation' { if ($m.Machines) { $c.Etat = 'Active'; $c.Raison = "$($m.Machines -join ' et ') en $(if ($m.Machines.Count -gt 1) { 'ont' } else { 'a' }) besoin sur ce PC." } }
            'SysMain' { if ($m.Disque -eq 'HDD') { $c.Etat = 'Active'; $c.Raison = 'Ton Windows est sur un disque dur : garde-le.' } }
            'PilotesWindowsUpdate' { if ($m.Portable) { $c.Etat = $null; $c.Raison = 'Sur un portable, les pilotes du fabricant arrivent par là.' } }
            'AccelerationSouris' { if ($m.Portable) { $c.Raison = 'Avec le pavé tactile, elle aide plutôt.' } }
        }
    }
    $c.Coche = if ($c.Etat -eq 'Desactive') { -not ($m.Portable -and $Reglage.Id -eq 'AccelerationSouris') } else { $Reglage.Id -in 'ModeJeuWindows', 'RapportsPlantage' }
    $c
}

# Les conseils de l'onglet Réglages.
function Update-ConseilsPc {
    foreach ($c in $Rangees.Values) {
        $p = Get-ConseilPc $c.Reglage
        Set-Texte $c.Conseil $(if ($p.Inutile) { 'Sans effet ici' } else { switch ($p.Etat) { 'Active' { 'Conseillé : activé' } 'Desactive' { 'Conseillé : désactivé' } default { 'Selon ton usage' } } })
        Set-Texte $c.Description "$($c.Reglage.Description) $($p.Raison)".Trim()
    }
}

# La souris en jeu : 4000 et 8000 Hz demandent plus au processeur, et un petit peut y perdre des FPS.
function Get-PlafondSouris { if ([Environment]::ProcessorCount -ge 12) { [int]::MaxValue } else { 2000 } }

# ------------------------------------------------------------ Les propositions ------

# Les réglages de Windows qui ne suivent pas le conseil donné pour ce PC. Ce qui touche à la vie privée se choisit dans son onglet.
function Get-Proposees {
    foreach ($c in $Rangees.Values) {
        if ($c.Reglage.Onglet -eq 'OngletConfidentialite') { continue }
        $p = Get-ConseilPc $c.Reglage
        if (-not $p.Etat -or $c.Attente -or $c.Lu -in $p.Etat, 'Absent', 'Verrouille', 'Inconnu') { continue }
        if ($p.Etat -eq 'Active' -and (Test-CoupeAilleurs $c.Reglage)) { continue }   # à rallumer ailleurs dans Windows
        @{ Rangee = $c; Conseil = $p }
    }
}

function New-LigneProposee($Proposee) {
    $c = $Proposee.Rangee; $p = $Proposee.Conseil; $r = $c.Reglage
    $bascule = New-Bascule "Appliquer : $($r.Nom)" $p.Coche $r.Id { Update-Proposees }
    $script:Proposees[$r.Id] = @{ Voulu = $p.Etat; Bascule = $bascule }
    @{
        Nom = $r.Nom; Detail = "$($r.Description) $($p.Raison)".Trim(); Avant = Format-EtatReglage $c.Lu; Apres = Format-EtatReglage $p.Etat
        Souci = $(if ($p.Etat -eq 'Active') { $r.AlerteActiver } else { $r.AlerteDesactiver }); Controle = $bascule
    }
}

function Get-LignesProposees {
    $script:Proposees = [ordered]@{}
    $toutes = @(Get-Proposees)
    $coches = @($toutes | Where-Object { $_.Conseil.Coche }); $autres = @($toutes | Where-Object { -not $_.Conseil.Coche })
    if ($coches -and $autres) { @{ Groupe = 'Conseillé sur ce PC' } }
    foreach ($p in $coches) { New-LigneProposee $p }
    if ($autres) { @{ Groupe = 'À toi de voir : laisse-les si c''est voulu' } }
    foreach ($p in $autres) { New-LigneProposee $p }
}

# Le bouton dit combien de réglages vont changer.
function Update-Proposees {
    $n = @($script:Proposees.Values | Where-Object { $_.Bascule.IsChecked }).Count
    $UI.ValiderFiche.Content = if ($n -gt 1) { "Appliquer ces $n réglages" } elseif ($n) { 'Appliquer ce réglage' } else { 'Appliquer' }
    $UI.ValiderFiche.IsEnabled = [bool]$n
}

function Invoke-Proposees {
    $demandes = @(foreach ($id in $script:Proposees.Keys) { if ($script:Proposees[$id].Bascule.IsChecked) { @{ Id = $id; Voulu = $script:Proposees[$id].Voulu } } })
    if ($demandes) { Start-Changements $demandes }
}

# Un écran plus lent que ce qu'il sait faire. Rien si un profil Jeu s'en charge, ni pour un petit écart.
function Get-EcransLents {
    foreach ($c in Get-EcransOrdonnes) {
        $max = ($c.Ecran.Frequences | Measure-Object -Maximum).Maximum
        $enJeu = (@(Get-ProfilsMode Jeu | ForEach-Object { $_.Ecrans.Liste } | Where-Object { $_.Id -eq $c.Ecran.Id -and $_.Frequence }).Frequence | Measure-Object -Maximum).Maximum
        if ($max -ge 1.3 * [math]::Max($c.Ecran.Frequence, [int]$enJeu)) { @{ Carte = $c; Max = $max } }
    }
}

# Ce que l'application ne règle pas toute seule : un bouton mène au bon endroit.
function Get-LignesAFaire {
    $voir = { param($nom, $detail, $entree) @{ Nom = $nom; Detail = $detail; Controle = New-Bouton 'Voir' $entree { param($e) Close-Fiche; Open-Trouve $e } } }
    foreach ($l in Get-EcransLents) {
        & $voir "$($l.Carte.Titre) : $($l.Max) Hz possibles" "Il tourne à $($l.Carte.Ecran.Frequence) Hz. Tu ne vois pas plus de $($l.Carte.Ecran.Frequence) images par seconde, même si le jeu en calcule davantage. Laisse comme ça si c'est voulu." @{ Titre = $l.Carte.Titre; Onglet = 'OngletEcrans'; Vue = ''; Cible = $l.Carte.Bloc }
    }
    if (-not $script:Evenements) { Read-Evenements }
    foreach ($p in Get-Points $script:EtatPc) { if ($p.Groupe -eq 'Faire' -and $p.Cle -notin $ConseilsAilleurs) { & $voir $p.Nom $p.Texte @{ Titre = $p.Nom; Onglet = 'OngletConseils'; Vue = ''; Cible = '' } } }
    & $voir 'Ce qui se lance avec Windows' 'Chaque programme et chaque service, avec un avis pour ceux qui sont connus. À trier une fois, après l''installation de nouveaux logiciels.' @{ Titre = 'Au démarrage'; Onglet = 'OngletApplis'; Vue = 'VueDemarrage'; Cible = 'PanneauDemarrage' }
}

# La fiche du PC : le nom de la pièce, puis ce qu'elle est.
function Get-LignesPc {
    $e = $script:EtatPc; $m = $script:MaterielPc; $n = Get-Composants; $carte = Get-CarteGraphique
    if ($n.Processeur) { @{ Nom = $n.Processeur; Detail = "Processeur$(if ($m.Coeurs) { ", $($m.Coeurs) cœurs" })" } }
    if ($n.Carte) { @{ Nom = $n.Carte; Detail = "Carte graphique$(if ($carte.Memoire -ge 1GB) { ", $([math]::Round($carte.Memoire / 1GB)) Go" })$(if ($carte.Version) { ", pilote $($carte.Version)" })" } }
    $integree = $e.Cartes | Where-Object { Test-CarteIntegree $_ } | Select-Object -First 1
    if ($integree -and (Format-NomCarte $integree.Nom) -ne $n.Carte) { @{ Nom = Format-NomCarte $integree.Nom; Detail = 'Puce graphique du processeur' } }
    if ($n.Memoire) {
        $vitesse = [int]($e.Barrettes | Where-Object { $_.Actuelle } | ForEach-Object { $_.Actuelle } | Measure-Object -Minimum).Minimum
        @{ Nom = $n.Memoire; Detail = "Mémoire$(if ($vitesse) { " à $vitesse MHz" })$(if ($e.Barrettes.Count -gt 1) { ", $($e.Barrettes.Count) barrettes" })" }
    }
    if ($n.CarteMere) { @{ Nom = $n.CarteMere; Detail = "$(if ($m.Portable) { 'Carte mère du portable' } else { 'Carte mère' })$(if ($e.Bios.Bios) { ", BIOS $($e.Bios.Bios)" })$(if ($e.Bios.Date) { ' du {0:dd/MM/yyyy}' -f $e.Bios.Date })" } }
    foreach ($c in Get-EcransOrdonnes) {
        $max = ($c.Ecran.Frequences | Measure-Object -Maximum).Maximum
        @{ Nom = "$($c.Ecran.Largeur) × $($c.Ecran.Hauteur) à $($c.Ecran.Frequence) Hz"; Detail = "$($c.Titre)$(if ($c.Ecran.Nom) { ", $($c.Ecran.Nom)" })$(if ($max -gt $c.Ecran.Frequence) { ", jusqu'à $max Hz" })$(if ($c.Ecran.HdrPossible) { ', HDR possible' })" }
    }
    if ($script:Souris) { @{ Nom = $script:Souris.Nom; Detail = "Souris à $($script:Souris.Frequence) Hz$(if ($script:Souris.Frequences) { ", jusqu'à $(($script:Souris.Frequences | Measure-Object -Maximum).Maximum) Hz" })" } }
    $edition = if ($m.Edition -like 'Core*') { ' Famille' } elseif ($m.Edition -like 'Professional*') { ' Pro' }
    @{ Nom = ((Get-VersionWindows) -replace '^(Windows \d+)', "`$1$edition"); Detail = "Windows$(switch ($m.Disque) { 'HDD' { ', sur un disque dur' } 'SSD' { ', sur un SSD' } })" }
    @{ Nom = $(if ($m.Portable) { 'PC portable' } else { 'PC fixe' }); Detail = "$(if ($m.EnWiFi) { 'Connecté en Wi-Fi' } elseif ($m.WiFi) { 'Avec une carte Wi-Fi' } else { 'Sans carte Wi-Fi' }), $(if ($m.Bluetooth) { 'avec' } else { 'sans' }) Bluetooth" }
}

# $Partie : l'onglet à ouvrir, sinon le premier qui a quelque chose à montrer.
function Show-Adaptation {
    if (-not $script:MaterielPc) { return Set-Statut 'Tes composants n''ont pas encore été lus. Réessaie dans quelques secondes.' }
    Update-Etats
    if (-not $Cartes.Count) { Show-Ecrans }
    $lignes = @(Get-LignesProposees)
    Show-Fiche @{
        Titre     = 'Réglages conseillés pour ton PC'
        Texte     = 'Choisis d''après tes composants et ce que tu utilises. Rien ne change tant que tu n''appliques pas, et tu pourras revenir à ton état d''origine dans Réglages.'
        Onglets   = @(
            @{ Nom = 'Réglages'; Lignes = $lignes; Vide = 'Windows suit déjà tout ce qui est conseillé pour ce PC.' }
            @{ Nom = 'À faire toi-même'; Lignes = @(Get-LignesAFaire) }
            @{ Nom = 'Ton PC'; Lignes = { Get-LignesPc } }
        )
        Valider   = $(if ($lignes) { 'Appliquer' })
        Action    = { Invoke-Proposees }
        Fermer    = $(if ($lignes) { 'Plus tard' })
    }
    if ($lignes) { Update-Proposees }
    $script:PiecesNouvelles = @()
    Write-Json $FichierAdaptation (Get-Composants)
    Update-LienPc
}

# ------------------------------------------------- Un autre PC, un autre compte ------

$FichierPc = Join-Path $Donnees 'pc.json'   # pour quel Windows et quel compte les états d'origine ont été notés

# Les numéros de Windows et du compte, brouillés : les vrais ne sont écrits nulle part.
function Read-IdentiteWindows { [Lecteur]::IdentiteWindows() }
function Read-IdentiteCompte { [Lecteur]::IdentiteCompte() }

# Dossier copié depuis un autre PC, partagé avec lui (clé USB, OneDrive) ou avec un autre compte, ou Windows réinstallé : l'état d'origine noté là-bas
# serait faux ici. Il est mis de côté, à la marque de son propriétaire, et remis en place quand ce Windows et ce compte reviennent. Le reste est commun.
# Renvoie 'Repris', 'Compte' ou 'Pc', ou rien si rien n'a changé.
function Test-AutrePc {
    $ici = Read-IdentiteWindows; $moi = Read-IdentiteCompte
    $pc = Read-Json $FichierPc
    $change = $pc.Windows -and ($pc.Windows -ne $ici -or ($pc.Compte -and $pc.Compte -ne $moi))
    $etats = foreach ($f in $FichierSuivi, $FichierPeripheriques, $FichierServices, $FichierDeparts, $FichierPartie, $FichierEtat) { $f; "$f.bak" }
    if ($change) {
        $cote = Join-Path $Donnees "autre-pc-$($pc.Windows)$(if ($pc.Compte) { "-$($pc.Compte)" })"
        $avant = (Read-Json $FichierProfils).Avant
        if ($avant) { Write-Json (Join-Path $cote 'avant.json') $avant } else { [void][IO.Directory]::CreateDirectory($cote) }
        foreach ($x in $etats) {
            if (-not [IO.File]::Exists($x)) { continue }
            $vers = Join-Path $cote ([IO.Path]::GetFileName($x))
            if ([IO.File]::Exists($vers)) { $vers += ".$([datetime]::Now.Ticks)" }
            [IO.File]::Move($x, $vers)
        }
    }
    if ($pc.Windows -ne $ici -or $pc.Compte -ne $moi) { Write-Json $FichierPc @{ Windows = $ici; Compte = $moi } }
    $repris = $false
    foreach ($nom in "autre-pc-$ici-$moi", "autre-pc-$ici") {   # sans compte : mis de côté pour un dossier d'avant la 1.11.3
        $mien = Join-Path $Donnees $nom
        if (-not [IO.Directory]::Exists($mien)) { continue }
        foreach ($x in @($etats) + $FichierAvant) {
            $de = Join-Path $mien ([IO.Path]::GetFileName($x))
            if ([IO.File]::Exists($de) -and -not [IO.File]::Exists($x)) { [IO.File]::Move($de, $x); $repris = $true }
        }
        if ([IO.Directory]::GetFileSystemEntries($mien)) { [IO.Directory]::Move($mien, "$mien-$([datetime]::Now.Ticks)") } else { [IO.Directory]::Delete($mien) }
    }
    if ($repris) { 'Repris' } elseif (-not $change) { } elseif ($pc.Windows -eq $ici) { 'Compte' } else { 'Pc' }
}
function Show-AutrePc {
    if (-not $script:AutrePc) { return }
    Set-Statut $(switch ($script:AutrePc) {
            'Repris' { 'Ce dossier a servi ailleurs entre-temps : l''état d''origine de tes réglages, noté ici la dernière fois, est repris.' }
            'Compte' { 'Ce dossier sert aussi à un autre compte de ce PC : l''état d''origine de tes réglages sera noté à part, pour toi.' }
            default { 'Nouveau PC, ou Windows réinstallé : tes profils sont gardés, et l''état d''origine de tes réglages sera noté à nouveau ici.' }
        })
    $script:AutrePc = $null
}
# Ouverte dans deux sessions à la fois : l'autre compte a pu mettre nos fichiers de côté pendant que cette fenêtre attendait.
function Sync-AutrePc {
    $script:AutrePc = try { Test-AutrePc } catch { }   # déjà noté à l'ouverture
    if ($script:AutrePc) { Switch-Avant; Update-Etats; Show-AutrePc }
}

# ------------------------------------------------------- Où le dossier est rangé ------

# Un dossier où rien ne peut être gardé, ou que les administrateurs ne voient pas : mieux vaut le dire en s'ouvrant que rester coincé au milieu d'un changement.
function Get-RefusDossier {
    if (-not (Test-Ecriture $Donnees)) {
        if ($DossierApplication.StartsWith("$env:USERPROFILE\", [StringComparison]::OrdinalIgnoreCase)) {
            return "Windows ou ton antivirus empêche Opti Monor d'écrire dans son dossier :`n$DossierApplication`n`nIl ne pourrait ni garder tes choix, ni remettre tes réglages comme avant.`n`nDéplace le dossier entier ailleurs, par exemple directement dans $env:SystemDrive\, puis rouvre-le de là."
        }
        return "Windows empêche Opti Monor d'écrire dans son dossier :`n$DossierApplication`n`nIl ne pourrait ni garder tes choix, ni remettre tes réglages comme avant.`n`nDéplace le dossier entier dans tes Documents, par exemple, puis rouvre-le de là."
    }
    if (-not (Test-Admin) -and (Test-LecteurReseau $DossierApplication)) {
        return "Opti Monor est rangé sur un lecteur réseau :`n$DossierApplication`n`nWindows ne montre pas ce lecteur aux administrateurs : le Mode Jeu et beaucoup de réglages ne marcheraient pas.`n`nCopie le dossier entier sur ce PC, dans tes Documents par exemple, puis ouvre-le de là."
    }
}
function Test-LecteurReseau([string]$Dossier) {
    if ($Dossier -notmatch '^[A-Za-z]:' -or [IO.DriveInfo]::new($Dossier.Substring(0, 1)).DriveType -ne 'Network') { return $false }
    (Get-Valeur 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' 'EnableLinkedConnections').Valeur -ne 1   # réglé exprès pour que les administrateurs le voient
}

# ------------------------------------------------------------------ Accueil ------

function Update-PiedAdaptation { $UI.LienPc.IsEnabled = [bool]$script:MaterielPc -and -not $script:Occupe -and -not $script:Essai }
function Update-LienPc {
    Update-PiedAdaptation
    if (-not $script:MaterielPc) { $UI.LienPc.Tag = 'Tes composants n''ont pas pu être lus. Les conseils sont les mêmes que pour tous les PC.'; return }
    if ($script:PiecesNouvelles) { $UI.LienPc.Tag = "Nouveau depuis la dernière fois : $($script:PiecesNouvelles -join ', '). Regarde ce qui est conseillé maintenant."; return }
    $n = Get-Composants
    $combien = @(Get-Proposees | Where-Object { $_.Conseil.Coche }).Count
    $UI.LienPc.Tag = "$((@($n.Processeur, $n.Carte, $n.Memoire) | Where-Object { $_ }) -join ', '). $(if ($combien -gt 1) { "$combien réglages sont conseillés ici." } elseif ($combien) { 'Un réglage est conseillé ici.' } else { 'Windows suit déjà les conseils pour ce PC.' })"
}

function Connect-Adaptation { $UI.LienPc.Add_Click({ Show-Adaptation }) }
