# Onglet Profils : ce que chaque mode doit régler. Un profil retient la fréquence de la souris, la fréquence
# et le HDR des écrans, la veille, les réglages Windows et, en jeu, le lanceur dont on a besoin. Il s'applique en passant
# dans son mode, ou à la demande. Chargé par Application.ps1. Tout est dans Donnees\profils.json.
#
# En revenant en Bureautique, ce que le profil Bureautique ne règle pas reprend la valeur d'avant le jeu.
# Les réglages qui demandent un redémarrage ne suivent pas les profils.

$FichierProfils = Join-Path $Donnees 'profils.json'
$NomsModes = @{ Bureau = 'Bureautique'; Jeu = 'Jeu' }
$NePasChanger = 0             # fréquence choisie « Ne pas changer » ; $null = pas encore choisie
$Colonnes = @{}                # mode -> contrôles de sa colonne
$script:Profils = $null        # @{ Liste; Choix = @{ Jeu; Bureau }; Avant = @{ Souris; Ecrans; Hdr; Reglages }; Modeles }
$script:Passage = $null        # profil en cours d'application
$script:LanceurActif = ''      # dernier lanceur appliqué depuis l'ouverture

# ----------------------------------------------------------- Lire, écrire ------

function New-Profil([string]$Nom, [string]$Mode, [string]$Lanceur) {
    [pscustomobject]@{
        Id       = [guid]::NewGuid().ToString('N').Substring(0, 8)
        Nom      = $Nom
        Mode     = $Mode
        Date     = $null
        Souris   = [pscustomobject]@{ Frequence = $null }
        Ecrans   = [pscustomobject]@{ Liste = @() }                          # @{ Id; Titre; Frequence; Hdr = $true, $false ou $null }
        Alimentation = @{}                                                   # Ecran, Veille ou Mode -> valeur (voir Alimentation.ps1) ; absent = ne pas changer
        Reglages = [pscustomobject]@{ Inclus = $true; Etats = @{} }          # Id -> Active | Desactive
        Lanceur  = $Lanceur                                                  # Id dans Config.psd1, vide = tous
        Applis   = @{}                                                       # choix faits en changeant de mode : nom -> Fermer, Garder, Rouvrir ou Laisser
    }
}

function New-Avant { @{ Souris = $null; Ecrans = @{}; Hdr = @{}; Alimentation = @{}; Reglages = @{} } }

# Met un profil lu sur le disque au format actuel. Une ligne coupée dans l'ancien format devient « Ne pas changer ».
function Convert-Profil($Lu) {
    $p = New-Profil $Lu.Nom $Lu.Mode "$($Lu.Lanceur)"
    $p.Id = $Lu.Id
    $p.Date = $Lu.Date
    $p.Souris.Frequence = if ($Lu.Souris.Inclus -eq $false) { $NePasChanger } else { $Lu.Souris.Frequence }
    $p.Ecrans.Liste = @($Lu.Ecrans.Liste | Where-Object { $_ } | ForEach-Object {
            [pscustomobject]@{ Id = $_.Id; Titre = $_.Titre; Frequence = $(if ($Lu.Ecrans.Inclus -eq $false) { $NePasChanger } else { $_.Frequence }); Hdr = $_.Hdr }
        })
    $p.Alimentation = ConvertTo-Table $Lu.Alimentation
    $p.Reglages.Inclus = $Lu.Reglages.Inclus -ne $false
    $p.Reglages.Etats = ConvertTo-Table $Lu.Reglages.Etats
    $p.Applis = ConvertTo-Table $Lu.Applis
    $p
}

function Read-Profils {
    $p = @{ Liste = @(); Choix = @{}; Avant = New-Avant; Modeles = $false }
    if (Test-Path -LiteralPath $FichierProfils) {
        try {
            $json = Get-Content -LiteralPath $FichierProfils -Raw -Encoding UTF8 | ConvertFrom-Json
            $p.Liste = @($json.Liste | Where-Object { $_.Id -and $_.Nom -and $_.Mode -in 'Jeu', 'Bureau' } | ForEach-Object { Convert-Profil $_ })
            $p.Choix = ConvertTo-Table $json.Choix
            $p.Avant = @{ Souris = $json.Avant.Souris; Ecrans = ConvertTo-Table $json.Avant.Ecrans; Hdr = ConvertTo-Table $json.Avant.Hdr; Alimentation = ConvertTo-Table $json.Avant.Alimentation; Reglages = ConvertTo-Table $json.Avant.Reglages }
            $p.Modeles = [bool]$json.Modeles
        }
        catch {
            # Fichier abîmé : gardé de côté, on repart des profils de base.
            Move-Item -LiteralPath $FichierProfils -Destination "$FichierProfils.abime" -Force
            $p = @{ Liste = @(); Choix = @{}; Avant = New-Avant; Modeles = $false }
        }
    }
    foreach ($mode in 'Bureau', 'Jeu') {
        if (-not @($p.Liste | Where-Object { $_.Mode -eq $mode })) { $p.Liste += New-Profil $NomsModes[$mode] $mode }
    }
    # Fortnite, Steam et Riot Games : ajoutés une seule fois, pour pouvoir les supprimer.
    if (-not $p.Modeles) {
        foreach ($l in Get-Lanceurs | Where-Object { $_.Profil }) {
            if (-not @($p.Liste | Where-Object { $_.Mode -eq 'Jeu' -and $_.Nom -eq $l.Profil })) { $p.Liste += New-Profil $l.Profil 'Jeu' $l.Id }
        }
        $p.Modeles = $true
    }
    foreach ($mode in 'Bureau', 'Jeu') {
        if ($p.Choix[$mode] -notin @($p.Liste | Where-Object { $_.Mode -eq $mode }).Id) { $p.Choix[$mode] = @($p.Liste | Where-Object { $_.Mode -eq $mode })[0].Id }
    }
    $p
}

function Save-Profils {
    New-DossierDonnees
    # Écrit à côté puis remplace : une coupure de courant ne peut pas abîmer les profils.
    $script:Profils | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$FichierProfils.tmp" -Encoding UTF8
    Move-Item -LiteralPath "$FichierProfils.tmp" -Destination $FichierProfils -Force
}

function Get-ProfilsMode([string]$Mode) { @($script:Profils.Liste | Where-Object { $_.Mode -eq $Mode }) }
function Get-ProfilChoisi([string]$Mode) { $script:Profils.Liste | Where-Object { $_.Id -eq $script:Profils.Choix[$Mode] } | Select-Object -First 1 }
function Get-ModeActuel { if ($script:EnJeu) { 'Jeu' } else { 'Bureau' } }

# Jamais encore enregistré : la souris au maximum en jeu, à 1000 Hz en bureautique.
function Set-SourisParDefaut {
    if (-not $script:Souris) { return }
    $change = $false
    foreach ($profil in $script:Profils.Liste | Where-Object { -not $_.Date -and $null -eq $_.Souris.Frequence }) {
        $plafond = if ($profil.Mode -eq 'Jeu') { [int]::MaxValue } else { 1000 }
        $choix = $script:Souris.Frequences | Where-Object { $_ -le $plafond } | Select-Object -Last 1
        if ($choix) { $profil.Souris.Frequence = $choix; $change = $true }
    }
    if ($change) { Save-Profils }
}

# Réglages Windows qu'un profil peut retenir, avec ce que montre l'interrupteur.
function Get-ReglagesActuels {
    $etats = @{}
    foreach ($c in $Rangees.Values) {
        $etat = if ($c.Voulu) { $c.Voulu } else { $c.Lu }
        if ((Test-ReglageProfil $c.Reglage) -and $etat -in 'Active', 'Desactive') { $etats[$c.Reglage.Id] = $etat }
    }
    $etats
}

# Met l'état actuel du PC dans le profil. Ce qui est illisible (souris éteinte, écran débranché) garde l'ancienne valeur.
function Save-DansProfil($Profil) {
    Update-Souris
    Show-Ecrans
    if ($script:Souris) { $Profil.Souris.Frequence = $script:Souris.Frequence }
    $debranches = @($Profil.Ecrans.Liste | Where-Object { -not $Cartes[$_.Id] })
    $Profil.Ecrans.Liste = @(
        foreach ($c in $Cartes.Values) { [pscustomobject]@{ Id = $c.Ecran.Id; Titre = $c.Titre; Frequence = $c.Ecran.Frequence; Hdr = $(if ($c.Ecran.HdrPossible) { [bool]$c.Ecran.Hdr }) } }
        $debranches
    )
    $script:Alimentation = $null
    $alimentation = Get-Alimentation
    foreach ($cle in $NomsAlimentation.Keys) { if ($alimentation[$cle]) { $Profil.Alimentation[$cle] = $alimentation[$cle] } }
    $Profil.Reglages.Etats = Get-ReglagesActuels
    $Profil.Date = (Get-Date).ToString('s')
    Save-Profils
}

# ------------------------------------------------------------- Comparer ------

# Ce qu'un profil contient, ligne par ligne : clé -> @{ Nom; Texte }
function Get-ContenuProfil($Profil) {
    $contenu = [ordered]@{}
    if ($Profil.Souris.Frequence) { $contenu.Souris = @{ Nom = 'Souris'; Texte = "$($Profil.Souris.Frequence) Hz" } }
    foreach ($e in $Profil.Ecrans.Liste) {
        if ($e.Frequence) { $contenu["Hz $($e.Id)"] = @{ Nom = $e.Titre; Texte = "$($e.Frequence) Hz" } }
        if ($null -ne $e.Hdr) { $contenu["Hdr $($e.Id)"] = @{ Nom = "$($e.Titre), HDR"; Texte = Format-Hdr $e.Hdr } }
    }
    foreach ($cle in $NomsAlimentation.Keys) { if ($Profil.Alimentation[$cle]) { $contenu["Alimentation $cle"] = @{ Nom = $NomsAlimentation[$cle]; Texte = Format-Alimentation $cle $Profil.Alimentation[$cle] } } }
    foreach ($id in $Rangees.Keys) { if ($Profil.Reglages.Etats[$id]) { $contenu["Reglage $id"] = @{ Nom = $Rangees[$id].Reglage.Nom; Texte = Format-EtatReglage $Profil.Reglages.Etats[$id] } } }
    $contenu
}

# Lignes « avant → après » entre deux contenus.
function Compare-Contenus($Avant, $Apres) {
    foreach ($cle in $Apres.Keys) {
        $ancien = if ($Avant[$cle]) { $Avant[$cle].Texte } else { 'rien' }
        if ($ancien -ne $Apres[$cle].Texte) { @{ Nom = $Apres[$cle].Nom; Avant = $ancien; Apres = $Apres[$cle].Texte } }
    }
}

# Ce que le PC doit devenir : le profil, complété en Bureautique par les valeurs d'avant le jeu.
function Get-Cible($Profil) {
    $cible = New-Avant
    if ($Profil.Mode -eq 'Bureau') {
        $avant = $script:Profils.Avant
        $cible = @{ Souris = $avant.Souris; Ecrans = $avant.Ecrans.Clone(); Hdr = $avant.Hdr.Clone(); Alimentation = $avant.Alimentation.Clone(); Reglages = $avant.Reglages.Clone() }
    }
    if ($Profil.Souris.Frequence) { $cible.Souris = $Profil.Souris.Frequence }
    foreach ($e in $Profil.Ecrans.Liste) {
        if ($e.Frequence) { $cible.Ecrans[$e.Id] = $e.Frequence }
        if ($null -ne $e.Hdr) { $cible.Hdr[$e.Id] = [bool]$e.Hdr }
    }
    foreach ($cle in $Profil.Alimentation.Keys) { $cible.Alimentation[$cle] = $Profil.Alimentation[$cle] }
    if ($Profil.Reglages.Inclus) { foreach ($id in $Profil.Reglages.Etats.Keys) { $cible.Reglages[$id] = $Profil.Reglages.Etats[$id] } }
    $cible
}

# Ce que le profil changerait maintenant, sans rien toucher.
function Get-Apercu($Profil) {
    Update-Etats
    Update-Souris
    Set-SourisParDefaut
    $cible = Get-Cible $Profil
    if ($cible.Ecrans.Count -or $cible.Hdr.Count) { Show-Ecrans }
    if ($cible.Souris -and $script:Souris -and $cible.Souris -ne $script:Souris.Frequence) { @{ Nom = 'Souris'; Avant = "$($script:Souris.Frequence) Hz"; Apres = "$($cible.Souris) Hz" } }
    foreach ($c in $Cartes.Values) {
        $id = $c.Ecran.Id
        if ($cible.Hdr.ContainsKey($id) -and $c.Ecran.HdrPossible -and $cible.Hdr[$id] -ne [bool]$c.Ecran.Hdr) { @{ Nom = "$($c.Titre), HDR"; Avant = Format-Hdr $c.Ecran.Hdr; Apres = Format-Hdr $cible.Hdr[$id] } }
        if ($cible.Ecrans[$id] -and $cible.Ecrans[$id] -ne $c.Ecran.Frequence) { @{ Nom = $c.Titre; Avant = "$($c.Ecran.Frequence) Hz"; Apres = "$($cible.Ecrans[$id]) Hz" } }
    }
    if ($cible.Alimentation.Count) { $script:Alimentation = $null; Get-EcartsAlimentation $cible.Alimentation }
    foreach ($d in Get-DemandesReglages $cible.Reglages) { @{ Nom = $Rangees[$d.Id].Reglage.Nom; Avant = Format-EtatReglage $Rangees[$d.Id].Lu; Apres = Format-EtatReglage $d.Voulu } }
    if ($Profil.Lanceur -and $Profil.Lanceur -ne $script:LanceurActif) { @{ Partie = 'Services'; Nom = 'Services des lanceurs de jeux'; Avant = Get-NomLanceur $script:LanceurActif; Apres = Get-NomLanceur $Profil.Lanceur } }
}

function Get-DemandesReglages($Cible) {
    foreach ($id in $Rangees.Keys) {
        $c = $Rangees[$id]
        if ($Cible[$id] -and (Test-ReglageProfil $c.Reglage) -and $c.Lu -in 'Active', 'Desactive', 'Partiel' -and $c.Lu -ne $Cible[$id]) { @{ Id = $id; Voulu = $Cible[$id] } }
    }
}

# ------------------------------------------------------------- Lanceurs ------
# Get-PlanLanceur et Get-ServicesLanceurs viennent de ModeJeu.ps1.

function Get-Lanceurs {
    if ($null -eq $script:Lanceurs) {
        # Une erreur de saisie dans Config.psd1 ne doit pas empêcher l'application de s'ouvrir.
        $script:ConfigLanceurs = try { Import-PowerShellDataFile -LiteralPath $FichierConfig } catch { @{} }
        $script:Lanceurs = @($script:ConfigLanceurs.Lanceurs | Where-Object { $_ })
    }
    $script:Lanceurs
}
function Get-NomLanceur([string]$Id) { if ($Id) { ($script:Lanceurs | Where-Object { $_.Id -eq $Id }).Nom } else { 'Tous les lanceurs' } }
function Read-PlanLanceur([string]$Id) { [void](Get-Lanceurs); Get-PlanLanceur $script:ConfigLanceurs $Id }

# Nom affiché -> en marche ou non, pour comparer avant et après.
function Read-EtatsLanceurs {
    [void](Get-Lanceurs)
    $etats = @{}
    foreach ($s in Get-ServicesLanceurs $script:ConfigLanceurs) { $etats[$s.Affichage] = $s.EnMarche }
    $etats
}

# -------------------------------------------------------------- Appliquer ------

# Retient une seule fois la valeur d'avant le jeu : passer d'un profil Jeu à un autre ne l'écrase pas.
function Save-Avant($Cible) {
    $avant = $script:Profils.Avant
    if ($Cible.Souris -and $script:Souris -and -not $avant.Souris) { $avant.Souris = $script:Souris.Frequence }
    foreach ($id in $Cible.Ecrans.Keys) { if ($Cartes[$id] -and -not $avant.Ecrans[$id]) { $avant.Ecrans[$id] = $Cartes[$id].Ecran.Frequence } }
    foreach ($id in $Cible.Hdr.Keys) { if ($Cartes[$id].Ecran.HdrPossible -and -not $avant.Hdr.ContainsKey($id)) { $avant.Hdr[$id] = [bool]$Cartes[$id].Ecran.Hdr } }
    if ($Cible.Alimentation.Count) {
        $a = Get-Alimentation
        if ($Cible.Alimentation.Mode -and $a.Mode -and -not $avant.Alimentation.Mode) { $avant.Alimentation.Secteur = $a.Secteur }
        foreach ($cle in $Cible.Alimentation.Keys) { if ($a[$cle] -and -not $avant.Alimentation[$cle]) { $avant.Alimentation[$cle] = $a[$cle] } }
    }
    foreach ($id in $Cible.Reglages.Keys) { if ($Rangees[$id].Lu -in 'Active', 'Desactive' -and -not $avant.Reglages[$id]) { $avant.Reglages[$id] = $Rangees[$id].Lu } }
    Save-Profils
}

# Des réglages du profil Jeu sont encore en place : le retour en Bureautique n'a pas été fait.
function Test-Avant {
    $a = $script:Profils.Avant
    [bool]($a.Souris -or $a.Ecrans.Count -or $a.Hdr.Count -or $a.Alimentation.Count -or $a.Reglages.Count)
}

# $Partie : l'onglet de la fenêtre avant → après où montrer la ligne.
function Add-Passage([string]$Nom, [string]$Avant, [string]$Apres, [string]$Souci, [string]$Partie = 'Reglages') { $script:Passage.Lignes += @{ Partie = $Partie; Nom = $Nom; Avant = $Avant; Apres = $Apres; Souci = $Souci } }

# La partie Alimentation d'un profil. Ce qui n'a pas pris est noté comme un souci : au retour en Bureautique, les valeurs
# d'avant le jeu sont alors gardées pour le prochain essai.
function Set-AlimentationProfil($Profil, $Cible) {
    $a = Get-Alimentation
    if (-not $script:Alimentation) { return Add-Passage 'Alimentation' '' '' 'Windows n''a pas répondu : rien n''a été changé.' }
    # Un portable a un mode pour le secteur et un pour la batterie, et Windows ne laisse changer que celui du moment.
    if ($Profil.Mode -eq 'Bureau' -and $Cible.Secteur -and $Cible.Secteur -ne $a.Secteur) {
        Add-Passage $NomsAlimentation.Mode '' '' "$(if ($Cible.Secteur -eq '1') { 'Rebranche' } else { 'Débranche' }) le PC, puis applique encore ce profil : le jeu a été lancé $(if ($Cible.Secteur -eq '1') { 'sur secteur' } else { 'sur batterie' }), et ce mode-là n'est pas encore remis."
        if (-not $Profil.Alimentation.Mode) { $Cible.Remove('Mode') }
    }
    $ecarts = @(Get-EcartsAlimentation $Cible)
    if (-not $ecarts) { return }
    $valeurs = @{}
    foreach ($e in $ecarts) { $valeurs[$e.Id] = $e.Valeur }
    try { Set-Alimentation $valeurs } catch { Add-Passage 'Alimentation' '' '' $_.Exception.GetBaseException().Message; $ecarts = @() }
    $script:Alimentation = $null
    $a = Get-Alimentation
    foreach ($e in $ecarts) { if ($a[$e.Id] -eq $e.Valeur) { Add-Passage $e.Nom $e.Avant $e.Apres '' } else { Add-Passage $e.Nom '' '' 'Windows n''a pas gardé ce changement.' } }
    if ($UI.OngletAlimentation.IsChecked) { Show-Alimentation }
}

# $Debut : phrase affichée avant le bilan du profil. $Bilan : ce que ModeJeu.ps1 vient de faire, si le mode a changé.
function Start-Profil($Profil, [string]$Debut, $Bilan) {
    if ($script:Occupe -or $script:Essai) { return }
    Update-Etats
    Update-Souris
    Set-SourisParDefaut   # premier usage : la souris n'avait pas encore été lue
    $cible = Get-Cible $Profil
    if ($cible.Ecrans.Count -or $cible.Hdr.Count) { Show-Ecrans }
    if ($cible.Alimentation.Count) { $script:Alimentation = $null }   # à relire : elle a pu être changée dans Windows
    if ($Profil.Mode -eq 'Jeu') { Save-Avant $cible }
    $script:Passage = @{ Profil = $Profil; Debut = $Debut; Cible = $cible; Bilan = $Bilan; Lignes = @(); AFaire = [Collections.Queue]::new() }
    # Le HDR d'abord : l'activer peut changer les fréquences acceptées par l'écran.
    foreach ($id in $cible.Hdr.Keys) { $script:Passage.AFaire.Enqueue(@{ Id = $id; Hdr = $true; Valeur = $cible.Hdr[$id] }) }
    foreach ($id in $cible.Ecrans.Keys) { $script:Passage.AFaire.Enqueue(@{ Id = $id; Hdr = $false; Valeur = [int]$cible.Ecrans[$id] }) }

    if ($cible.Souris) {
        if (-not $script:Souris) { Add-Passage 'Souris' '' '' $UI.TexteSansSouris.Text }
        elseif ($script:Souris.Integree) { Add-Passage 'Souris' '' '' 'Mode mémoire intégrée : désactive-le dans G HUB.' }
        elseif ($cible.Souris -notin $script:Souris.Frequences) { Add-Passage 'Souris' '' '' "$($cible.Souris) Hz n'existe pas sur $($script:Souris.Nom)." }
        elseif ($cible.Souris -ne $script:Souris.Frequence) {
            $ancienne = $script:Souris.Frequence
            try {
                $remarque = Set-FrequenceSouris $script:Souris $cible.Souris
                Add-Passage 'Souris' "$ancienne Hz" "$($cible.Souris) Hz" $remarque
            }
            catch { Add-Passage 'Souris' '' '' $_.Exception.GetBaseException().Message }
            Update-Souris
        }
    }
    if ($cible.Alimentation.Count) { Set-AlimentationProfil $Profil $cible.Alimentation }
    Start-EcranProfil
}

# Un écran après l'autre, sans essai : ces fréquences marchaient au moment de l'enregistrement.
function Start-EcranProfil {
    while ($script:Passage.AFaire.Count) {
        $d = $script:Passage.AFaire.Dequeue()
        $c = $Cartes[$d.Id]
        if (-not $c) { continue }   # débranché
        $suite = { param($erreur)
            $e = $script:Passage.Ecran
            if ($erreur) { Add-Passage $e.Nom '' '' $erreur } else { Add-Passage $e.Nom $e.Avant $e.Apres '' }
            Update-Ecrans   # le HDR a pu changer la fréquence ou la liste proposée
            Start-EcranProfil
        }
        if ($d.Hdr) {
            if (-not $c.Ecran.HdrPossible -or [bool]$c.Ecran.Hdr -eq $d.Valeur) { continue }
            $script:Passage.Ecran = @{ Nom = "$($c.Titre), HDR"; Avant = Format-Hdr $c.Ecran.Hdr; Apres = Format-Hdr $d.Valeur }
            return Start-ChangementHdr $d.Id $c.Ecran.Peripherique $d.Valeur $suite
        }
        if ($c.Ecran.Frequence -eq $d.Valeur) { continue }
        if ($d.Valeur -notin $c.Ecran.Frequences) { Add-Passage $c.Titre '' '' "$($d.Valeur) Hz n'est pas proposé à cette résolution."; continue }
        $script:Passage.Ecran = @{ Nom = $c.Titre; Avant = "$($c.Ecran.Frequence) Hz"; Apres = "$($d.Valeur) Hz" }
        return Start-Changement $d.Id $c.Ecran.Peripherique $d.Valeur $true $suite
    }
    Start-ReglagesProfil
}

function Start-ReglagesProfil {
    $demandes = @(Get-DemandesReglages $script:Passage.Cible.Reglages)
    if (-not $demandes) { return Start-LanceurProfil }
    $script:Passage.AvantReglages = @{}
    foreach ($d in $demandes) { $script:Passage.AvantReglages[$d.Id] = $Rangees[$d.Id].Lu }
    Start-Changements $demandes {
        param($resultats)
        foreach ($r in $resultats) {
            $nom = $Rangees[$r.Id].Reglage.Nom
            if ($r.Ok) { Add-Passage $nom (Format-EtatReglage $script:Passage.AvantReglages[$r.Id]) (Format-EtatReglage $r.Voulu) $r.Message } else { Add-Passage $nom '' '' $r.Message }
        }
        Start-LanceurProfil
    }
}

# Ne demande les droits administrateur que s'il y a vraiment un service à arrêter ou à lancer.
function Start-LanceurProfil {
    $lanceur = $script:Passage.Profil.Lanceur
    if ($script:Passage.Profil.Mode -ne 'Jeu') { $script:LanceurActif = ''; return Complete-Profil }
    if (-not $lanceur) { return Complete-Profil }
    $script:Passage.AvantLanceurs = Read-EtatsLanceurs
    $plan = Read-PlanLanceur $lanceur
    $script:Passage.AlertesLanceur = $plan.Alertes
    if (-not $plan.Arreter -and -not $plan.Demarrer) { return Complete-LanceurProfil }
    $lance = Start-Tache -Admin "Services pour $($plan.Nom)..." "-File `"$ScriptModeJeu`" -Action Lanceur -Lanceur `"$lanceur`" -SansPause" { param($p) Complete-LanceurProfil }
    if (-not $lance) { Add-Passage "Services pour $($plan.Nom)" '' '' 'Autorisation administrateur refusée.' Services; Complete-Profil }
}

function Complete-LanceurProfil {
    $avant = $script:Passage.AvantLanceurs
    $apres = Read-EtatsLanceurs
    $mots = @{ $true = 'en marche'; $false = 'arrêté' }
    foreach ($nom in $apres.Keys | Sort-Object) { if ($avant.ContainsKey($nom) -and $avant[$nom] -ne $apres[$nom]) { Add-Passage $nom $mots[[bool]$avant[$nom]] $mots[[bool]$apres[$nom]] '' Services } }
    foreach ($a in $script:Passage.AlertesLanceur) { Add-Passage (Get-NomLanceur $script:Passage.Profil.Lanceur) '' '' $a Services }
    $script:LanceurActif = $script:Passage.Profil.Lanceur
    Complete-Profil
}

function Complete-Profil {
    $p = $script:Passage
    $script:Passage = $null
    $rates = @($p.Lignes | Where-Object { -not $_.Apres })
    $faits = @($p.Lignes | Where-Object { $_.Apres })
    # De retour en Bureautique sans accroc : les valeurs d'avant le jeu ont fini de servir.
    if ($p.Profil.Mode -eq 'Bureau' -and -not $rates) { $script:Profils.Avant = New-Avant; Save-Profils }
    $bilan = if ($faits.Count -gt 1) { "$($faits.Count) modifications" } elseif ($faits) { '1 modification' } elseif ($rates) { 'rien n''a pu être changé' } else { 'tout est déjà en place' }
    Update-Mode
    Set-Statut "$($p.Debut) Profil « $($p.Profil.Nom) » : $bilan.".Trim()
    Update-Profils
    if ($UI.OngletAccueil.IsChecked) { Update-Tuiles }
    $contenu = @{
        Titre   = "Profil « $($p.Profil.Nom) » appliqué"
        Texte   = $p.Debut
        Vide    = 'Rien à changer : tout est déjà en place.'
        Lignes  = $p.Lignes
        Onglets = @(Get-OngletsApres $p.Bilan $p.Lignes)
    }
    if ($p.Bilan) { Save-Dernier $contenu }
    Show-Fiche $contenu
}

# ----------------------------------------------------------------- Onglet ------

$ModeleColonne = @'
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <TextBlock x:Name="Titre" FontFamily="Bahnschrift, Segoe UI" FontSize="20" Margin="0,0,0,10"/>
  <WrapPanel x:Name="Choix" Margin="0,0,-8,4"/>
  <DockPanel x:Name="Saisie" Margin="0,0,0,12" Visibility="Collapsed">
    <Button x:Name="AnnulerNom" DockPanel.Dock="Right" Content="Annuler" Margin="8,0,0,0"/>
    <Button x:Name="ValiderNom" DockPanel.Dock="Right" Style="{DynamicResource Principal}" Content="Créer" Margin="8,0,0,0"/>
    <TextBox x:Name="Nom" MaxLength="30"/>
  </DockPanel>
  <Border Background="{DynamicResource Panneau}" BorderBrush="{DynamicResource Trait}" BorderThickness="1" CornerRadius="12" Padding="20,16,20,18">
    <StackPanel>
      <TextBlock x:Name="NomProfil" FontWeight="SemiBold" FontSize="16" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="Date" FontSize="13" Foreground="{DynamicResource Discret}" Margin="0,2,0,8"/>
      <StackPanel x:Name="Lignes"/>
      <Button x:Name="Enregistrer" Content="Enregistrer mes réglages actuels" Margin="0,14,0,0"/>
      <Button x:Name="Appliquer" Style="{DynamicResource Principal}" Content="Appliquer maintenant" Margin="0,8,0,0"/>
      <StackPanel Orientation="Horizontal" Margin="0,8,0,0">
        <Button x:Name="Renommer" Style="{DynamicResource Lien}" Content="Renommer" Margin="0,0,20,0"/>
        <Button x:Name="Supprimer" Style="{DynamicResource Lien}" Content="Supprimer"/>
      </StackPanel>
    </StackPanel>
  </Border>
</StackPanel>
'@

function Add-Colonne([string]$Mode, $Hote) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleColonne)
    $k = @{ Bloc = $bloc; Mode = $Mode; Renomme = $false; Lignes = [ordered]@{}; Structure = '' }
    foreach ($nom in 'Choix', 'Saisie', 'Nom', 'ValiderNom', 'AnnulerNom', 'NomProfil', 'Date', 'Enregistrer', 'Appliquer', 'Renommer', 'Supprimer') {
        $k[$nom] = $bloc.FindName($nom)
        if ($k[$nom] -is [Windows.Controls.Control]) { $k[$nom].Tag = $Mode }
    }
    $k.Hote = $bloc.FindName('Lignes')
    $bloc.FindName('Titre').Text = $NomsModes[$Mode]
    # La colonne garde la couleur de son mode, quel que soit le mode en cours.
    $bloc.Resources['Accent'] = New-Pinceau $Couleurs[$Mode]
    [Windows.Automation.AutomationProperties]::SetName($k.Nom, "Nom du profil $($NomsModes[$Mode])")

    $k.Enregistrer.Add_Click({ param($source) Invoke-Enregistrer $source.Tag })
    $k.Appliquer.Add_Click({ param($source) Start-Profil (Get-ProfilChoisi $source.Tag) '' })
    $k.Renommer.Add_Click({ param($source) Show-Saisie $source.Tag $true })
    $k.Supprimer.Add_Click({ param($source) Remove-Profil $source.Tag })
    $k.ValiderNom.Add_Click({ param($source) Complete-Saisie $source.Tag })
    $k.AnnulerNom.Add_Click({ param($source) Hide-Saisie $source.Tag })
    $k.Nom.Add_KeyDown({ param($source, $e)
            if ($e.Key -eq 'Return') { $e.Handled = $true; Complete-Saisie $source.Tag }
            elseif ($e.Key -eq 'Escape') { $e.Handled = $true; Hide-Saisie $source.Tag }
        })
    $Colonnes[$Mode] = $k
    [void]$Hote.Children.Add($bloc)
}

function Set-ValeurProfil($Profil, $Cible, $Valeur) {
    switch ($Cible.Partie) {
        'Souris' { $Profil.Souris.Frequence = $Valeur }
        'Lanceur' { $Profil.Lanceur = "$Valeur" }
        'Alimentation' { if ("$Valeur") { $Profil.Alimentation[$Cible.Id] = "$Valeur" } else { $Profil.Alimentation.Remove($Cible.Id) } }
        'Reglages' { $Profil.Reglages.Inclus = $Valeur }
        'Reglage' {   # un seul réglage Windows
            if (-not $Profil.Reglages.Inclus) { $Profil.Reglages.Inclus = $true; $Profil.Reglages.Etats = @{} }   # le profil n'en suivait aucun : les anciens ne doivent pas revenir avec lui
            $Profil.Reglages.Etats[$Cible.Id] = $Valeur
        }
        default {   # Frequence ou Hdr d'un écran
            $e = $Profil.Ecrans.Liste | Where-Object { $_.Id -eq $Cible.Id } | Select-Object -First 1
            if (-not $e) {
                $e = [pscustomobject]@{ Id = $Cible.Id; Titre = $Cible.Titre; Frequence = $NePasChanger; Hdr = $null }
                $Profil.Ecrans.Liste = @($Profil.Ecrans.Liste) + $e
            }
            $e.($Cible.Partie) = $Valeur
        }
    }
}

# Un choix dans un menu : enregistré tout de suite dans le profil, appliqué au prochain passage ou sur demande.
function Set-PartieProfil($Cible, $Valeur) {
    $profil = Get-ProfilChoisi $Cible.Mode
    Set-ValeurProfil $profil $Cible $Valeur
    Save-Profils
    Update-Profils
    Set-Statut $(if ($Cible.Mode -eq (Get-ModeActuel)) { "Enregistré dans « $($profil.Nom) ». Clique sur « Appliquer maintenant » pour l'utiliser tout de suite." } else { "Enregistré dans « $($profil.Nom) » : s'appliquera en passant en mode $($NomsModes[$Cible.Mode])." })
}

function Select-Profil([string]$Mode, [string]$Id) {
    if ($script:Occupe -or $script:Essai) { return Update-Profils }
    $change = $script:Profils.Choix[$Mode] -ne $Id
    $script:Profils.Choix[$Mode] = $Id
    Update-Profils
    if (-not $change) { return }
    Save-Profils
    $profil = Get-ProfilChoisi $Mode
    $lignes = @(Get-Apercu $profil)
    Update-Profils
    if ($Mode -eq (Get-ModeActuel)) {
        Set-Statut "Profil « $($profil.Nom) » choisi."
        Show-Fiche @{
            Titre = "Passer au profil « $($profil.Nom) »"; Texte = 'Voici ce qui va changer sur ton PC.'; Lignes = $lignes
            Valider = $(if ($lignes) { 'Appliquer maintenant' }); Action = { Start-Profil (Get-ProfilChoisi (Get-ModeActuel)) '' }; Fermer = $(if ($lignes) { 'Plus tard' } else { 'Fermer' })
            Vide = 'Rien : tout est déjà en place.'
        }
    }
    else {
        Set-Statut "Profil « $($profil.Nom) » choisi : il s'appliquera en passant en mode $($NomsModes[$Mode])."
        Show-Fiche @{ Titre = "Profil « $($profil.Nom) » choisi"; Texte = "Il s'appliquera quand tu passeras en mode $($NomsModes[$Mode]). Voici ce qu'il changera."; Lignes = $lignes; Vide = 'Rien par rapport à maintenant.' }
    }
}

function Invoke-Enregistrer([string]$Mode) {
    if ($script:Occupe -or $script:Essai) { return }
    $profil = Get-ProfilChoisi $Mode
    $avant = Get-ContenuProfil $profil
    [void](Save-DansProfil $profil)
    Update-Profils
    $attente = @($Rangees.Values | Where-Object { $_.Voulu }).Count
    Set-Statut "Réglages actuels enregistrés dans « $($profil.Nom) »."
    Show-Fiche @{
        Titre  = "Enregistré dans « $($profil.Nom) »"
        Texte  = "Ce que le profil retient, avant et après.$(if ($attente) { ' Les interrupteurs pas encore appliqués sont compris.' })"
        Lignes = @(Compare-Contenus $avant (Get-ContenuProfil $profil))
        Vide   = 'Rien de nouveau : il contenait déjà ces réglages.'
    }
}

function Remove-Profil([string]$Mode) {
    $profil = Get-ProfilChoisi $Mode
    if ((Get-ProfilsMode $Mode).Count -lt 2 -or -not (Confirm-Choix "Supprimer le profil « $($profil.Nom) » ?")) { return }
    $script:Profils.Liste = @($script:Profils.Liste | Where-Object { $_.Id -ne $profil.Id })
    $script:Profils.Choix[$Mode] = (Get-ProfilsMode $Mode)[0].Id
    Save-Profils
    Update-Profils
    Set-Statut "Profil « $($profil.Nom) » supprimé."
}

# La même ligne sert à créer et à renommer.
function Show-Saisie([string]$Mode, [bool]$Renomme) {
    $k = $Colonnes[$Mode]
    $k.Renomme = $Renomme
    $k.Nom.Text = if ($Renomme) { (Get-ProfilChoisi $Mode).Nom } else { '' }
    $k.ValiderNom.Content = if ($Renomme) { 'Renommer' } else { 'Créer' }
    $k.Saisie.Visibility = 'Visible'
    [void]$k.Nom.Focus()
    $k.Nom.SelectAll()
    Set-Statut $(if ($Renomme) { '' } elseif ($Mode -eq 'Jeu') { 'Donne un nom au profil, par exemple celui du jeu. Il partira de tes réglages actuels.' } else { 'Donne un nom au profil. Il partira de tes réglages actuels.' })
}

function Hide-Saisie([string]$Mode) { $Colonnes[$Mode].Saisie.Visibility = 'Collapsed'; Set-Statut '' }

# Ce qui empêche d'utiliser ce nom, ou rien. $Sauf : le profil qu'on renomme.
function Get-ErreurNom([string]$Nom, [string]$Mode, [string]$Sauf) {
    if (-not $Nom) { return 'Donne un nom au profil.' }
    if (@(Get-ProfilsMode $Mode | Where-Object { $_.Nom -eq $Nom -and $_.Id -ne $Sauf })) { "Un profil « $Nom » existe déjà." }
}

# Un nouveau profil part de l'état actuel du PC.
function Add-Profil([string]$Nom, [string]$Mode) {
    $profil = New-Profil $Nom $Mode
    $script:Profils.Liste += $profil
    [void](Save-DansProfil $profil)
    $profil
}

function Complete-Saisie([string]$Mode) {
    if ($script:Occupe -or $script:Essai) { return }
    $k = $Colonnes[$Mode]
    $nom = $k.Nom.Text.Trim()
    $erreur = Get-ErreurNom $nom $Mode $(if ($k.Renomme) { $script:Profils.Choix[$Mode] })
    if ($erreur) { return Set-Statut $erreur }
    Hide-Saisie $Mode
    if ($k.Renomme) {
        (Get-ProfilChoisi $Mode).Nom = $nom
        Save-Profils
        Set-Statut "Profil renommé en « $nom »."
    }
    else {
        $script:Profils.Choix[$Mode] = (Add-Profil $nom $Mode).Id
        Save-Profils
        Set-Statut "Profil « $nom » créé avec tes réglages actuels."
    }
    Update-Profils
}

# ------------------------------------ Sauvegarder un changement déjà fait ------

# Un changement : @{ Partie; Id; Titre; Valeur } pour Set-ValeurProfil, et @{ Nom; Avant; Apres } pour l'afficher.
# Set-Statut les propose dans le bandeau du bas, Show-Fiche dans la petite fenêtre.

function Add-AuProfil($Profil, $Changements) {
    foreach ($c in $Changements) { Set-ValeurProfil $Profil $c $c.Valeur }
    $Profil.Date = (Get-Date).ToString('s')
    Save-Profils
    Update-Profils
}

function Format-NomProfil($Profil) { if ($Profil.Nom -eq $NomsModes[$Profil.Mode]) { $Profil.Nom } else { "$($Profil.Nom) ($($NomsModes[$Profil.Mode]))" } }

# La liste de tous les profils : ceux du mode en cours d'abord.
function Show-Sauver($Changements, [string]$Id) {
    $script:ASauver = @($Changements | Where-Object { $_ })
    $UI.SauverFiche.Visibility = if ($script:ASauver) { 'Visible' } else { 'Collapsed' }
    if (-not $script:ASauver) { return }
    $actuel = Get-ModeActuel
    $modes = @($actuel) + @('Jeu', 'Bureau' | Where-Object { $_ -ne $actuel })
    Set-Choix $UI.ListeSauver @($modes | ForEach-Object { Get-ProfilsMode $_ } | ForEach-Object { @{ Texte = Format-NomProfil $_; Valeur = $_.Id } }) $(if ($Id) { $Id } else { $script:Profils.Choix[$actuel] })
    Set-Choix $UI.ModeSauver @($modes | ForEach-Object { @{ Texte = "Mode $($NomsModes[$_])"; Valeur = $_ } }) $actuel
    Switch-SaisieSauver $false
}

function Switch-SaisieSauver([bool]$Ouverte) {
    $UI.SaisieSauver.Visibility = if ($Ouverte) { 'Visible' } else { 'Collapsed' }
    $UI.ChoixSauver.Visibility = if ($Ouverte) { 'Collapsed' } else { 'Visible' }
    $UI.NomSauver.Text = ''
    Set-Texte $UI.TexteSauver $(if ($Ouverte) { 'Donne-lui un nom, par exemple celui du jeu. Il partira de tes réglages actuels.' })
    [void]$(if ($Ouverte) { $UI.NomSauver } else { $UI.ListeSauver }).Focus()
}

function Save-Changements {
    if ($script:Occupe -or $script:Essai) { return }
    $profil = $script:Profils.Liste | Where-Object { $_.Id -eq $UI.ListeSauver.SelectedItem.Tag } | Select-Object -First 1
    if (-not $profil) { return }
    Add-AuProfil $profil $script:ASauver
    Set-Texte $UI.TexteSauver "Sauvegardé dans « $($profil.Nom) »."
}

function Add-ProfilSauver {
    if ($script:Occupe -or $script:Essai) { return }
    $nom = $UI.NomSauver.Text.Trim()
    $mode = $UI.ModeSauver.SelectedItem.Tag
    $erreur = Get-ErreurNom $nom $mode
    if ($erreur) { return Set-Texte $UI.TexteSauver $erreur }
    $profil = Add-Profil $nom $mode
    Update-Profils
    Show-Sauver $script:ASauver $profil.Id
    Set-Texte $UI.TexteSauver "Profil « $nom » créé avec tes réglages actuels. Pour l'utiliser, choisis-le à l'accueil."
}

function Connect-Sauver {
    foreach ($nom in 'ListeSauver', 'ModeSauver') { $UI[$nom].Tag = @{ Options = '' } }
    $UI.BoutonSauver.Add_Click({ Save-Changements })
    $UI.PlusSauver.Add_Click({ Switch-SaisieSauver $true })
    $UI.AnnulerSauver.Add_Click({ Switch-SaisieSauver $false })
    $UI.CreerSauver.Add_Click({ Add-ProfilSauver })
    $UI.NomSauver.Add_KeyDown({ param($source, $e) if ($e.Key -eq 'Return') { $e.Handled = $true; Add-ProfilSauver } })
    $UI.SauverPied.Add_Click({
            Show-Fiche @{ Titre = 'Sauvegarder dans un profil'; Texte = 'Le profil choisi remettra ce réglage à chaque passage dans son mode.'; Lignes = $script:Changements; Sauver = $script:Changements }
        })
}

function Format-Date([string]$Date) {
    if (-not $Date) { return 'Profil de départ, à personnaliser' }
    'Enregistré le {0:dd/MM/yyyy à HH:mm}' -f [datetime]::Parse($Date, [Globalization.CultureInfo]::InvariantCulture)
}

function Format-Reglages($Etats) {
    if (-not $Etats.Count) { return 'Choisis-les dans l''onglet Réglages, puis « Enregistrer mes réglages actuels ».' }
    $actuels = Get-ReglagesActuels
    $ecarts = @($Rangees.Keys | Where-Object { $Etats[$_] -and $actuels[$_] -and $Etats[$_] -ne $actuels[$_] } | ForEach-Object { "$($Rangees[$_].Reglage.Nom) $(Format-EtatReglage $Etats[$_])" })
    if ($ecarts) { "Changera : $($ecarts -join ', ')." } else { 'Identiques à l''état actuel.' }
}

# Écrans à montrer dans un profil : ceux qui sont branchés, puis ceux qu'il retient mais qui ne le sont pas.
function Get-EcransProfil($Profil) {
    foreach ($c in $Cartes.Values) { @{ Id = $c.Ecran.Id; Titre = $c.Titre; Nom = $c.Ecran.Nom; Frequences = $c.Ecran.Frequences; HdrPossible = $c.Ecran.HdrPossible } }
    foreach ($e in $Profil.Ecrans.Liste) { if (-not $Cartes[$e.Id]) { @{ Id = $e.Id; Titre = 'Écran débranché'; Nom = "« $($e.Titre) » quand il était branché"; Frequences = @($e.Frequence | Where-Object { $_ }); HdrPossible = $null -ne $e.Hdr } } }
}

function Get-OptionsHz($Frequences) { @{ Texte = 'Ne pas changer'; Valeur = $NePasChanger }; foreach ($f in $Frequences) { @{ Texte = "$f Hz"; Valeur = $f } } }

# Recrée les lignes d'une colonne. Seulement si les écrans ou la souris ont changé : sinon le menu ouvert se fermerait.
function New-LignesColonne($k, $Ecrans) {
    $k.Hote.Children.Clear()
    $k.Lignes.Clear()
    $agir = { param($cible, $valeur) Set-PartieProfil $cible $valeur }
    $mode = $k.Mode
    $suffixe = "profil $($NomsModes[$mode])"

    $menu = New-Choix "Fréquence de la souris, $suffixe" (Get-OptionsHz) $NePasChanger @{ Mode = $mode; Partie = 'Souris' } $agir
    $k.Lignes.Souris = New-Ligne 'Souris' '' $menu
    $k.Lignes.Souris.Menu = $menu
    foreach ($e in $Ecrans) {
        $menu = New-Choix "Fréquence, $($e.Titre), $suffixe" (Get-OptionsHz) $NePasChanger @{ Mode = $mode; Partie = 'Frequence'; Id = $e.Id; Titre = $e.Titre } $agir
        $hdr = if ($e.HdrPossible) {
            New-Choix "HDR, $($e.Titre), $suffixe" @(@{ Texte = 'HDR : ne pas changer'; Valeur = $null }, @{ Texte = 'HDR activé'; Valeur = $true }, @{ Texte = 'HDR désactivé'; Valeur = $false }) $null @{ Mode = $mode; Partie = 'Hdr'; Id = $e.Id; Titre = $e.Titre } $agir
        }
        $ligne = New-Ligne $e.Titre $e.Nom @($menu, $hdr)
        $ligne.Menu = $menu; $ligne.Hdr = $hdr; $ligne.Ecran = $e
        $k.Lignes["Ecran $($e.Id)"] = $ligne
    }
    $menus = @(foreach ($cle in $NomsAlimentation.Keys) { New-Choix "$($NomsAlimentation[$cle]), $suffixe" @(@{ Texte = '...'; Valeur = '' }) '' @{ Mode = $mode; Partie = 'Alimentation'; Id = $cle } $agir })
    $k.Lignes.Alimentation = New-Ligne 'Alimentation' '' $menus
    $k.Lignes.Alimentation.Menus = $menus
    if ($mode -eq 'Jeu' -and @(Get-Lanceurs).Count) {
        $options = @(@{ Texte = 'Tous les lanceurs'; Valeur = '' }) + @(Get-Lanceurs | ForEach-Object { @{ Texte = $_.Nom; Valeur = $_.Id } })
        $menu = New-Choix "Lanceur de jeux, $suffixe" $options '' @{ Mode = $mode; Partie = 'Lanceur' } $agir
        $k.Lignes.Lanceur = New-Ligne 'Lanceur de jeux' '' $menu
        $k.Lignes.Lanceur.Menu = $menu
    }
    $k.Lignes.Applis = New-Ligne 'Applis' ''
    $menu = New-Choix "Réglages Windows, $suffixe" @(@{ Texte = 'Ne pas changer'; Valeur = $false }) $false @{ Mode = $mode; Partie = 'Reglages' } $agir
    $k.Lignes.Reglages = New-Ligne 'Réglages Windows' '' $menu
    $k.Lignes.Reglages.Menu = $menu
    foreach ($l in $k.Lignes.Values) { [void]$k.Hote.Children.Add($l.Bloc) }
}

function Update-Profils {
    if (-not $script:Profils) { return }
    Set-SourisParDefaut
    foreach ($mode in $Colonnes.Keys) {
        $profil = Get-ProfilChoisi $mode
        $UI["Profil$mode"].Text = Format-ResumeProfil $profil
        if ($UI.OngletProfils.IsChecked) { Update-Colonne $Colonnes[$mode] $profil }
    }
    Update-MenusProfil
}

# Les choix d'applis faits en changeant de mode.
function Format-ApplisProfil($Profil) {
    $verbes = [ordered]@{ Fermer = 'Ferme'; Garder = 'Garde ouvert'; Rouvrir = 'Rouvre'; Laisser = 'Laisse fermé' }
    @(foreach ($choix in $verbes.Keys) { $noms = @($Profil.Applis.Keys | Where-Object { $Profil.Applis[$_] -eq $choix } | Sort-Object); if ($noms) { "$($verbes[$choix]) : $($noms -join ', ')." } }) -join ' '
}

# Ce que le profil règle, en une phrase, pour la page d'accueil.
function Format-ResumeProfil($Profil) {
    $parties = @(
        if ($Profil.Souris.Frequence) { "souris $($Profil.Souris.Frequence) Hz" }
        foreach ($e in $Profil.Ecrans.Liste) {
            if ((-not $e.Frequence -and $null -eq $e.Hdr) -or ($Cartes.Count -and -not $Cartes[$e.Id])) { continue }   # rien, ou écran débranché
            "$(if ($Cartes[$e.Id]) { $Cartes[$e.Id].Titre } else { $e.Titre })$(if ($e.Frequence) { " $($e.Frequence) Hz" })$(if ($e.Hdr) { ' avec HDR' } elseif ($null -ne $e.Hdr) { ' sans HDR' })"
        }
        if ($Profil.Alimentation.Count) { 'alimentation' }
        if ($Profil.Reglages.Inclus -and $Profil.Reglages.Etats.Count) { "$($Profil.Reglages.Etats.Count) réglages Windows" }
        if ($Profil.Lanceur) { "services de $(Get-NomLanceur $Profil.Lanceur) seulement" }
    )
    if ($parties) { "Règle : $($parties -join ', ')." } else { 'Ne règle rien pour l''instant.' }
}

function Update-Colonne($k, $Profil) {
    $mode = $k.Mode
    $k.Choix.Children.Clear()
    foreach ($p in Get-ProfilsMode $mode) {
        $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = $p.Nom; IsChecked = $p.Id -eq $Profil.Id; Tag = @{ Mode = $mode; Id = $p.Id }; MaxWidth = 220; Style = $Fenetre.FindResource('Frequence') }
        $bouton.Add_Click({ param($source) Select-Profil $source.Tag.Mode $source.Tag.Id })
        [void]$k.Choix.Children.Add($bouton)
    }
    $nouveau = [Windows.Controls.Button]@{ Content = '+ Nouveau'; Tag = $mode; Height = 36; Margin = '0,0,8,8' }
    $nouveau.Add_Click({ param($source) Show-Saisie $source.Tag $false })
    [void]$k.Choix.Children.Add($nouveau)

    $k.NomProfil.Text = $Profil.Nom
    $k.Date.Text = Format-Date $Profil.Date
    $ecrans = @(Get-EcransProfil $Profil)
    $structure = ($ecrans | ForEach-Object { "$($_.Id) $($_.Titre) $($_.Nom) $($_.HdrPossible)" }) -join '|'
    if ($k.Structure -ne $structure -or -not $k.Lignes.Count) { New-LignesColonne $k $ecrans; $k.Structure = $structure }

    $voulue = if ($null -eq $Profil.Souris.Frequence) { $NePasChanger } else { $Profil.Souris.Frequence }
    $frequences = if ($script:Souris) { $script:Souris.Frequences } else { $voulue | Where-Object { $_ } }
    Set-Choix $k.Lignes.Souris.Menu (Get-OptionsHz $frequences) $voulue
    Set-Detail $k.Lignes.Souris $(if ($script:Souris) { $script:Souris.Nom } else { 'Souris Logitech non détectée' })
    foreach ($e in $ecrans) {
        $retenu = $Profil.Ecrans.Liste | Where-Object { $_.Id -eq $e.Id } | Select-Object -First 1
        $ligne = $k.Lignes["Ecran $($e.Id)"]
        Set-Choix $ligne.Menu (Get-OptionsHz $e.Frequences) $(if ($retenu.Frequence) { $retenu.Frequence } else { $NePasChanger })
        if ($ligne.Hdr) { Set-Choix $ligne.Hdr @(@{ Texte = 'HDR : ne pas changer'; Valeur = $null }, @{ Texte = 'HDR activé'; Valeur = $true }, @{ Texte = 'HDR désactivé'; Valeur = $false }) $retenu.Hdr }
    }
    $menus = $k.Lignes.Alimentation.Menus
    $portable = (Get-Alimentation).Portable
    Set-Choix $menus[0] (@(@{ Texte = 'Écran : ne pas changer'; Valeur = '' }) + @(Get-OptionsDuree 'Écran : ' $Profil.Alimentation.Ecran $portable)) "$($Profil.Alimentation.Ecran)"
    Set-Choix $menus[1] (@(@{ Texte = 'Veille : ne pas changer'; Valeur = '' }) + @(Get-OptionsDuree 'Veille : ' $Profil.Alimentation.Veille $portable)) "$($Profil.Alimentation.Veille)"
    Set-Choix $menus[2] (@(@{ Texte = 'Mode : ne pas changer'; Valeur = '' }) + @(Get-OptionsMode 'Mode : ' $Profil.Alimentation.Mode)) "$($Profil.Alimentation.Mode)"
    Set-Detail $k.Lignes.Alimentation 'Délai avant d''éteindre l''écran, puis avant la mise en veille.'
    if ($k.Lignes.Lanceur) {
        Set-Choix $k.Lignes.Lanceur.Menu (@(@{ Texte = 'Tous les lanceurs'; Valeur = '' }) + @(Get-Lanceurs | ForEach-Object { @{ Texte = $_.Nom; Valeur = $_.Id } })) $Profil.Lanceur
        Set-Detail $k.Lignes.Lanceur $(if ($Profil.Lanceur) { 'Les services des autres lanceurs sont arrêtés.' } else { 'Aucun service de lanceur n''est arrêté.' })
    }
    Set-Detail $k.Lignes.Applis (Format-ApplisProfil $Profil)
    $k.Lignes.Applis.Bloc.Visibility = if ($Profil.Applis.Count) { 'Visible' } else { 'Collapsed' }
    $nombre = $Profil.Reglages.Etats.Count
    $options = @(@{ Texte = 'Ne pas changer'; Valeur = $false }) + @(if ($nombre) { @{ Texte = $(if ($nombre -gt 1) { "Les $nombre enregistrés" } else { 'Celui enregistré' }); Valeur = $true } })
    Set-Choix $k.Lignes.Reglages.Menu $options ([bool]($nombre -and $Profil.Reglages.Inclus))
    $k.Lignes.Reglages.Menu.IsEnabled = [bool]$nombre
    Set-Detail $k.Lignes.Reglages $(if ($nombre -and -not $Profil.Reglages.Inclus) { '' } else { Format-Reglages $Profil.Reglages.Etats })
    $k.Supprimer.Visibility = if ((Get-ProfilsMode $mode).Count -gt 1) { 'Visible' } else { 'Collapsed' }
}

function Show-Profils {
    if (-not $script:Souris) { Update-Souris }
    if (-not $Cartes.Count) { Show-Ecrans }   # pour proposer les fréquences de chaque écran
    Update-Profils
}

function Update-PiedProfils { $UI.ListeProfils.IsEnabled = -not $script:Occupe -and -not $script:Essai }

function Connect-Profils {
    $script:Profils = Read-Profils
    foreach ($mode in 'Bureau', 'Jeu') { Add-Colonne $mode $UI.ListeProfils }
    $Colonnes.Bureau.Bloc.Margin = '0,14,14,0'
    $Colonnes.Jeu.Bloc.Margin = '14,14,0,0'
}
