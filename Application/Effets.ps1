# Ce qu'un réglage change vraiment dans Windows : ses services, ses tâches planifiées, ses valeurs du registre.
# Sert à le montrer avant « Appliquer », puis à vérifier après. Rien n'est changé ici. Chargé par Application.ps1.

Add-Type -AssemblyName System.ServiceProcess
$IconeTaches = [string][char]0xE823; $IconeRegistre = [string][char]0xE8F1
$DetailFonction = 'Fonction de Windows, à installer'
$NomsDemarrage = @{ 2 = 'automatique'; 3 = 'manuel'; 4 = 'désactivé' }

function Format-Service([bool]$EnMarche, [int]$Start) { "$(if ($EnMarche) { 'en marche' } else { 'arrêté' }), $(if ($NomsDemarrage[$Start]) { $NomsDemarrage[$Start] } else { 'géré par Windows' })" }
function Format-ValeurRegistre($Lue) {
    if (-not $Lue.Existe) { return 'absent' }
    $texte = if ($Lue.Valeur -is [byte[]]) { "$($Lue.Valeur.Count) octets" } else { "$($Lue.Valeur)" }
    if (-not $texte) { 'vide' } elseif ($texte.Length -gt 32) { $texte.Substring(0, 30) + '...' } else { $texte }
}

# Chaque morceau de Windows que ce réglage peut toucher : @{ Cle; Partie; Reglage; Nom; Detail; Avant; Apres }.
# Avant : l'état lu maintenant. Apres : ce que fera Set-Reglage ou Restore-Reglage (Moteur.ps1), à garder d'accord avec eux.
# $Voulu : Active, Desactive ou Origine. $Services : ceux de Windows, lus une seule fois pour tous les réglages.
# $Prevus : ce que les réglages d'avant, dans la même demande, auront déjà fait à un service. Celui-ci passe après eux.
function Get-EffetsReglage($Reglage, [string]$Voulu, $Services, $Suivi, $Prevus = @{}) {
    $photo = $Suivi.Origine[$Reglage.Id]
    $activer = $Voulu -eq 'Active'; $origine = $Voulu -eq 'Origine'
    $effet = { param($partie, $nom, $detail, $avant, $apres) @{ Cle = "$partie $detail $nom"; Partie = $partie; Id = $Reglage.Id; Reglage = $Reglage.Nom; Nom = $nom; Detail = $detail; Avant = $avant; Apres = $apres } }

    foreach ($s in @($Reglage.Services | Where-Object { $_ })) {
        $d = Get-DemarrageService $s.Nom
        if (-not $d) { continue }
        # Le service lui-même, ou sa copie de la session : BluetoothUserService_87730
        $instances = @($Services | Where-Object { $_.ServiceName -eq $s.Nom -or $_.ServiceName -match "^$([regex]::Escape($s.Nom))_[0-9a-f]+$" })
        $marche = [bool]@($instances | Where-Object { "$($_.Status)" -ne 'Stopped' }).Count
        $nom = ($instances | Where-Object { $_.DisplayName } | Select-Object -First 1).DisplayName -replace '_[0-9a-f]+$'
        $o = $photo.Services | Where-Object { $_.Nom -eq $s.Nom } | Select-Object -First 1
        $deja = $Prevus[$s.Nom]
        $start = if ($deja) { $deja.Start } else { $d.Start }; $ensuite = if ($deja) { $deja.Marche } else { $marche }
        if ($origine) {
            if ($o -and $o.Start -ne $start) { $start = [int]$o.Start; if ($start -eq 4) { $ensuite = $false } elseif ($start -eq 2 -or $o.Actif) { $ensuite = $true } }
        }
        elseif ($activer) {
            if ($start -eq 4) { $start = if ($o.Start -in 2, 3) { [int]$o.Start } else { $Demarrages[$s.Active] } }
            if ($s.Demarrer -or $s.Active -eq 'Auto') { $ensuite = $true }
        }
        elseif (-not $s.GarderActif) { $start = 4; $ensuite = $false }
        $Prevus[$s.Nom] = @{ Start = $start; Marche = $ensuite }
        & $effet 'Services' $(if ($nom) { $nom } else { $s.Nom }) $s.Nom (Format-Service $marche $d.Start) (Format-Service $ensuite $start)
    }

    foreach ($t in @($Reglage.Taches | Where-Object { $_ })) {
        $active = Get-TachePlanifiee $t
        if ($null -eq $active) { continue }
        $o = $photo.Taches | Where-Object { $_.Chemin -eq $t } | Select-Object -First 1
        $ensuite = if ($origine) { if ($o) { [bool]$o.Active } else { $active } } else { $activer }
        $mots = @{ $true = 'activée'; $false = 'désactivée' }
        & $effet 'Taches' (Split-Path $t -Leaf) (Split-Path $t).TrimStart('\') $mots[[bool]$active] $mots[$ensuite]
    }

    foreach ($c in @($Reglage.Registre | Where-Object { $_ })) {
        $lue = Get-Valeur $c.Chemin $c.Nom
        # Pas encore de photo : le moteur la prend juste avant de changer, donc c'est la valeur d'aujourd'hui.
        $o = if ($photo) { $photo.Registre | Where-Object { $_.Chemin -eq $c.Chemin -and $_.Nom -eq $c.Nom } | Select-Object -First 1 } else { $lue }
        $nouvelle = { param($valeur) @{ Existe = $null -ne $valeur; Valeur = $valeur } }
        $ensuite = if ($origine) { if ($o) { @{ Existe = $o.Existe; Valeur = $o.Valeur } } else { $lue } }
        elseif ($activer) {
            if (-not $lue.Existe) { if ($c.AbsentCoupe) { & $nouvelle $c.Active } else { $lue } }
            elseif (Test-SansAccord $Reglage $c $o) { & $nouvelle $null }
            elseif ($o.Existe -and -not $c.NettoyageSeul -and "$($o.Valeur)" -ne "$($c.Desactive)") { & $nouvelle $o.Valeur } else { & $nouvelle $c.Active }
        }
        elseif ($c.NettoyageSeul) { $lue } else { & $nouvelle $c.Desactive }
        & $effet 'Registre' $c.Nom $c.Chemin.Replace(':\', '\') (Format-ValeurRegistre $lue) (Format-ValeurRegistre $ensuite)
    }

    foreach ($b in @($Reglage.Demarrage | Where-Object { $_ })) {
        $texte = { param($valeur) if ($valeur) { "$valeur" } else { 'par défaut' } }
        $o = $photo.Demarrage | Where-Object { $_.Nom -eq $b.Nom } | Select-Object -First 1
        $ensuite = if ($origine) { if ($o) { $o.Valeur } else { $Suivi.Demarrage[$b.Nom] } } elseif ($activer) { $b.Active } else { $b.Desactive }
        & $effet 'Registre' $b.Nom 'Démarrage de Windows (bcdedit)' $(if ($Suivi.Demarrage.Count) { & $texte $Suivi.Demarrage[$b.Nom] } else { 'inconnu' }) (& $texte $ensuite)
    }

    # Installées à l'activation, laissées en place à la désactivation.
    $fonctions = @($Reglage.Fonctions | Where-Object { $_ -and $activer })
    if (@($fonctions | Where-Object { -not $script:FonctionsLues.ContainsKey($_) })) { Add-FonctionsLues (Get-Fonctions $fonctions) }
    foreach ($f in $fonctions) { if ($script:FonctionsLues[$f] -eq $false) { & $effet 'Registre' $f $DetailFonction 'désactivée' 'activée' } }
}

# Longues à lire : elles le sont à part, dès que l'interrupteur est activé, pour que la fenêtre d'avant « Appliquer » s'ouvre tout de suite.
$script:FonctionsLues = @{}
function Add-FonctionsLues($Lues) { foreach ($n in @($Lues.Keys)) { $script:FonctionsLues[$n] = $Lues[$n] } }
function Read-FonctionsReglage($Reglage) {
    $noms = [string[]]@($Reglage.Fonctions | Where-Object { $_ -and -not $script:FonctionsLues.ContainsKey($_) })
    if ($noms -and $script:Fluide) { Read-Apart Get-Fonctions { param($lecture) if (-not $lecture.Erreur) { Add-FonctionsLues $lecture.Lu[0] } } @(, $noms) }
}

function Get-ServicesWindows { [ServiceProcess.ServiceController]::GetServices() }

# $Demandes : liste de @{ Id; Voulu }. Deux réglages peuvent toucher au même service : le dernier fait passe après l'autre.
function Get-Effets($Demandes) {
    $suivi = Read-Suivi
    $services = @(Get-ServicesWindows)
    $tous = [ordered]@{}; $prevus = @{}
    foreach ($d in $Demandes) {
        $c = $Rangees[$d.Id]
        if (-not $c -or -not $d.Voulu) { continue }
        # Montrer le détail ne doit jamais empêcher d'appliquer.
        try { foreach ($e in @(Get-EffetsReglage $c.Reglage $d.Voulu $services $suivi $prevus)) { $deja = $tous[$e.Cle]; if ($deja) { $deja.Apres = $e.Apres; $deja.Reglage = "$($deja.Reglage), $($e.Reglage)" } else { $tous[$e.Cle] = $e } } } catch { Write-Erreur $_ }
    }
    $tous.Values
}
function Get-EffetsProfil($Profil) { Get-Effets @(Get-DemandesReglages (Get-Cible $Profil).Reglages) }

# Après coup : tout est relu dans Windows. $Prevus : ce que Get-Effets avait annoncé. $Resultats : ce qu'a répondu Invoke-Changements.
function Compare-Effets($Prevus, $Resultats) {
    $connus = @($Resultats | Where-Object { $_.Id })
    if (-not $connus -or -not $Prevus) { return }
    $script:FonctionsLues = @{}
    $relus = @{}
    foreach ($e in Get-Effets $connus) { $relus[$e.Cle] = $e }
    $lignes = @(foreach ($p in $Prevus) {
        $r = $relus[$p.Cle]
        if ($p.Detail -eq $DetailFonction) {   # installée, elle n'est plus à montrer. Sinon, Windows finit au redémarrage
            $e = $p.Clone(); if ($r) { $e.Apres = $r.Avant; $e.Souci = 'S''installera au prochain redémarrage.' }
            $e; continue
        }
        if (-not $r) { continue }
        $attendu = $p.Avant -ne $p.Apres
        if ($r.Avant -eq $p.Avant -and -not $attendu) { continue }
        $e = $p.Clone(); $e.Apres = $r.Avant
        if ($r.Avant -eq $p.Avant) { $e.Souci = 'Windows n''a pas gardé ce changement.' }
        elseif ($p.Partie -eq 'Services' -and $r.Avant -eq (Format-Service $true 4)) { $e.Souci = 'S''arrêtera au prochain redémarrage.' }
        $e
    })
    # Un réglage refusé n'est montré que si une partie a changé quand même.
    $refuses = @($connus | Where-Object { -not $_.Ok } | ForEach-Object { $_.Id }); $bouges = @(Get-Bouges $lignes)
    $lignes | Where-Object { $_.Id -notin $refuses -or $_.Id -in $bouges }
}
# Les réglages dont quelque chose a vraiment changé dans Windows.
function Get-Bouges($Effets) { $Effets | Where-Object { $_ -and $_.Avant -ne $_.Apres } | ForEach-Object { $_.Id } | Select-Object -Unique }

# --------------------------------------------------------- Dans la fenêtre ------

# Les lignes d'une partie, sous le nom de chaque réglage s'il y en a plusieurs.
function Get-LignesEffets($Effets, [string]$Partie) {
    $groupes = [ordered]@{}
    foreach ($e in $Effets) { if ($e.Partie -eq $Partie -and ($e.Avant -ne $e.Apres -or $e.Souci)) { $groupes[$e.Reglage] = @($groupes[$e.Reglage] | Where-Object { $_ }) + $e } }
    if ($groupes.Count -gt 1) { Join-Groupes $groupes } else { $groupes.Values | ForEach-Object { $_ } }
}

# Les onglets à ajouter à celui des réglages : seulement ceux qui ont quelque chose à montrer.
function Get-OngletsEffets($Effets, [string[]]$Sans) {
    foreach ($o in @{ Partie = 'Services'; Nom = 'Services'; Icone = $IconesParties.Services }, @{ Partie = 'Taches'; Nom = 'Tâches planifiées'; Icone = $IconeTaches }, @{ Partie = 'Registre'; Nom = 'Registre'; Icone = $IconeRegistre }) {
        if ($o.Partie -in $Sans) { continue }
        $lignes = @(Get-LignesEffets $Effets $o.Partie)
        if ($lignes) { @{ Nom = $o.Nom; Icone = $o.Icone; Lignes = $lignes } }
    }
}
# La fenêtre entière : les réglages, puis le détail. Rien s'il n'y a pas de détail : les lignes seules suffisent.
function Get-OngletsReglages($Lignes, $Effets) {
    $details = @(Get-OngletsEffets $Effets)
    if ($details) { @{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = @($Lignes) }; $details }
}

# « 2 services, 1 tâche planifiée et 3 valeurs du registre »
function Format-CompteEffets($Effets) {
    $morceaux = @(foreach ($m in @('Services', 'service', 'services'), @('Taches', 'tâche planifiée', 'tâches planifiées'), @('Registre', 'valeur du registre', 'valeurs du registre')) {
            $n = @($Effets | Where-Object { $_.Partie -eq $m[0] -and $_.Avant -ne $_.Apres }).Count
            if ($n) { "$n $(if ($n -gt 1) { $m[2] } else { $m[1] })" }
        })
    if ($morceaux.Count -gt 1) { ($morceaux[0..($morceaux.Count - 2)] -join ', ') + " et $($morceaux[-1])" } else { "$morceaux" }
}

# ------------------------------------------ Avant « Appliquer les paramètres » ------

function Get-AlerteReglage([string]$Id, [string]$Voulu) { $r = $Rangees[$Id].Reglage; if ($Voulu -eq 'Active') { $r.AlerteActiver } elseif ($Voulu -eq 'Desactive') { $r.AlerteDesactiver } }

# Les changements qui attendent, avec l'avertissement de chacun, et le détail dans Windows. $Changements : voir Get-ChangementsAttente.
function Get-ContenuAvant($Changements, $Demandes) {
    $lignes = @(foreach ($c in $Changements) { $l = $c.Clone(); if ($c.Partie -eq 'Reglage' -and $c.Valeur) { $l.Souci = Get-AlerteReglage $c.Id $c.Valeur }; $l })
    $effets = @(if ($Demandes) { Get-Effets $Demandes })
    @{ Lignes = $lignes; Effets = $effets; Onglets = @(Get-OngletsReglages $lignes $effets); Compte = Format-CompteEffets $effets }
}

# Rien n'est encore fait : on voit ce que chaque réglage change, puis on accepte ou on annule. Annuler garde les choix en attente.
function Show-AvantParametres($Changements, $Demandes, [scriptblock]$Ensuite) {
    $contenu = Get-ContenuAvant $Changements $Demandes
    $script:SuiteParametres = $Ensuite
    $admin = @($Demandes | Where-Object { $Rangees[$_.Id].Reglage.Admin }).Count
    Show-Fiche @{
        Titre   = if ($Changements.Count -gt 1) { "Appliquer ces $($Changements.Count) changements ?" } else { 'Appliquer ce changement ?' }
        Texte   = "Rien n'est encore fait.$(if ($contenu.Compte) { " Dans Windows, ça change $($contenu.Compte)." })$(if ($admin) { ' Windows te demandera ensuite ton autorisation.' })"
        Lignes  = $contenu.Lignes
        Onglets = $contenu.Onglets
        Valider = 'Appliquer'; Action = { Invoke-Parametres $script:SuiteParametres -Vu }
        Fermer  = 'Annuler'
    }
}
