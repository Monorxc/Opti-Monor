# Passer d'un mode à l'autre : choisir ce qui se ferme ou se rouvre, lancer ModeJeu.ps1, puis montrer ce qui a été fait.
# Chargé par Application.ps1. Les choix sont retenus dans le profil du mode.

$FichierBilan = Join-Path $Donnees 'bilan.json'                 # écrit par ModeJeu.ps1
$FichierDernier = Join-Path $Donnees 'dernier-passage.json'     # la dernière fenêtre avant → après d'un changement de mode
$IconesParties = @{ Reglages = [string][char]0xE713; Applis = [string][char]0xECAA; Services = [string][char]0xE9F5 }
$TypesServices = [ordered]@{ 'Windows' = 'Services Windows'; 'Mise à jour' = 'Mises à jour'; 'Non Microsoft' = 'Autres logiciels' }
$script:ModeVoulu = ''
$script:ChoixPassage = @()

# Range des lignes sous des titres. Un groupe vide n'est pas montré.
function Join-Groupes($Groupes) { foreach ($titre in $Groupes.Keys) { $lignes = @($Groupes[$titre] | Where-Object { $_ }); if ($lignes) { @{ Groupe = $titre }; $lignes } } }

# ------------------------------------------------------- Avant : les choix ------

# Relit Config.psd1, qui a pu être modifié avec « Modifier la liste ». $false s'il contient une erreur de saisie.
function Update-Config { $script:Lanceurs = $null; [void](Get-Lanceurs); $script:ConfigLanceurs.ContainsKey('Applis') }

# Ce qui peut se fermer ou se rouvrir en passant dans un mode. Coche : ce qui sera fait si on ne touche à rien.
function Get-ChoixPassage([string]$Mode) {
    $profil = Get-ProfilChoisi $Mode
    $coche = { param($nom, $habitude) if ($profil.Applis[$nom]) { $profil.Applis[$nom] -in 'Fermer', 'Rouvrir' } else { [bool]$habitude } }
    $ouvertes = @(Get-ApplisOuvertes $script:ConfigLanceurs)
    if ($Mode -eq 'Bureau') {
        foreach ($a in (Read-Etat).Applis) { if ($a.Nom -notin $ouvertes.Nom) { @{ Nom = $a.Nom; Groupe = 'À rouvrir'; Sens = 'Rouvrir'; Coche = & $coche $a.Nom $true } } }
        $ouvertes = @($ouvertes | Where-Object { $_.Lanceur })
    }
    foreach ($a in $ouvertes) {
        # Un profil fait pour un lanceur ferme les autres. Sans lanceur choisi, ils restent ouverts pendant le jeu.
        $habitude = if ($Mode -eq 'Bureau') { $true } elseif ($a.Lanceur) { $profil.Lanceur -and $a.Lanceur -ne $profil.Lanceur } else { -not $a.Config.Garder }
        $enJeu = $a.Lanceur -eq 'Steam' -and (Test-JeuSteam)
        @{
            Nom    = $a.Nom
            Groupe = if ($a.Lanceur) { 'Lanceurs de jeux' } elseif ($a.Config.Relancer -eq $false) { 'En arrière-plan' } else { 'Applis' }
            Sens   = 'Fermer'
            Mo     = $a.Mo
            Note   = if ($enJeu) { 'Un jeu ou un outil Steam est ouvert.' } elseif ($a.Lanceur) { 'Un téléchargement en cours s''arrêtera.' } else { $a.Config.Note }
            Coche  = -not $enJeu -and (& $coche $a.Nom $habitude)
        }
    }
}

function Set-TexteChoix($Choix) {
    $Choix.Texte.Text = if ($Choix.Sens -eq 'Fermer') { if ($Choix.Coche) { 'Se ferme' } else { 'Reste ouvert' } } elseif ($Choix.Coche) { 'Se rouvre' } else { 'Reste fermé' }
    $Choix.Texte.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Choix.Coche) { 'Accent' } else { 'Discret' }))
}

function New-LigneChoix($Choix) {
    $Choix.Texte = [Windows.Controls.TextBlock]@{ Width = 96; TextAlignment = 'Right'; VerticalAlignment = 'Center'; FontSize = 13; Margin = '0,0,14,0' }
    Set-TexteChoix $Choix
    $bascule = New-Bascule "$($Choix.Sens) $($Choix.Nom)" $Choix.Coche $Choix { param($c, $actif) $c.Coche = $actif; $c.Change = $true; Set-TexteChoix $c; Update-TextePassage }
    @{ Nom = $Choix.Nom; Detail = (@($(if ($Choix.Mo) { "$(Format-Taille ([long]$Choix.Mo * 1MB))." }), $Choix.Note) | Where-Object { $_ }) -join ' '; Controle = @($Choix.Texte, $bascule) }
}

# La mémoire que les choix en cours vont libérer, tenue à jour à chaque interrupteur.
function Update-TextePassage {
    $profil = Get-ProfilChoisi $script:ModeVoulu
    $mo = 0; foreach ($c in $script:ChoixPassage) { if ($c.Coche -and $c.Sens -eq 'Fermer') { $mo += $c.Mo } }
    $texte = switch ($script:ModeVoulu) {
        'Jeu' { 'Choisis ce qui se ferme. Windows demandera ensuite ton autorisation.' }
        default { if ($script:EnJeu -or $script:AppliARouvrir) { 'Choisis ce qui se rouvre et ce qui se ferme.' } else { 'Des lanceurs de jeux sont ouverts : choisis ceux à fermer.' } }
    }
    Set-Texte $UI.TexteFiche "$texte Tes choix sont retenus dans le profil « $($profil.Nom) ».$(if ($mo) { " Mémoire à libérer : environ $(Format-Taille ([long]$mo * 1MB))." })"
}

# Les services, avant de changer de mode : ce qui sera mis en pause ou relancé.
function Get-ServicesAvant {
    if ($script:ModeVoulu -eq 'Bureau') {
        $etat = Read-Etat
        return @(if ($etat.MemeDemarrage) { foreach ($s in $etat.Services) { @{ Nom = $s.Affichage; Avant = 'en pause'; Apres = 'en marche' } } })
    }
    $id = (Get-ProfilChoisi Jeu).Lanceur
    $plan = if ($id) { Read-PlanLanceur $id }
    $liste = @(Get-ServicesConcernes $script:ConfigLanceurs)
    $groupes = [ordered]@{
        "Lancés pour $($plan.Nom)" = @(foreach ($s in $plan.Demarrer) { @{ Nom = $s.Affichage; Avant = 'arrêté'; Apres = 'en marche' } })
        'Autres lanceurs de jeux'  = @(foreach ($s in $plan.Arreter) { @{ Nom = $s.Affichage; Avant = 'en marche'; Apres = 'en pause' } })
    }
    foreach ($type in $TypesServices.Keys) { $groupes[$TypesServices[$type]] = @(foreach ($s in $liste) { if ($s.Type -eq $type -and -not $s.Raison) { @{ Nom = $s.Affichage; Avant = 'en marche'; Apres = 'en pause' } } }) }
    $groupes['Laissés en marche'] = @(foreach ($s in $liste) { if ($s.Raison) { @{ Nom = $s.Affichage; Detail = $s.Raison } } })
    Join-Groupes $groupes
}

# Point d'entrée des deux boutons de mode.
function Show-Passage([string]$Mode) {
    if ($script:Occupe -or $script:Essai -or -not (Confirm-Attente 'de changer de mode' { param($m) Show-Passage $m } $Mode)) { return }
    if ($Mode -eq 'Jeu' -and $script:EnJeu) { return Start-Profil (Get-ProfilChoisi Jeu) 'Le Mode Jeu est déjà actif.' }
    if (-not (Update-Config)) { return Set-Statut 'La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste », en bas de l''accueil.' }
    $script:ModeVoulu = $Mode
    $script:ChoixPassage = @(Get-ChoixPassage $Mode)
    if (-not $script:ChoixPassage) { return Start-Passage }   # rien à choisir

    $groupes = [ordered]@{}
    foreach ($c in $script:ChoixPassage) { $groupes[$c.Groupe] += @(New-LigneChoix $c) }
    $change = $Mode -eq 'Jeu' -or $script:EnJeu -or $script:AppliARouvrir
    Show-Fiche @{
        Titre   = if ($Mode -eq 'Jeu') { 'Passer en mode Jeu' } elseif ($change) { 'Revenir en Bureautique' } else { 'Réappliquer le profil' }
        Onglets = @(
            @{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = { Get-Apercu (Get-ProfilChoisi $script:ModeVoulu) | Where-Object { $_.Partie -ne 'Services' } }; Vide = 'Rien à changer : tout est déjà en place.' }
            @{ Nom = 'Applis'; Icone = $IconesParties.Applis; Lignes = @(Join-Groupes $groupes); Ouvert = $true }
            if ($change) { @{ Nom = 'Services'; Icone = $IconesParties.Services; Lignes = { Get-ServicesAvant }; Vide = $(if ($Mode -eq 'Jeu') { 'Aucun service à mettre en pause.' } else { 'Rien à relancer : Windows s''en est déjà chargé.' }) } }
        )
        Valider = if ($Mode -eq 'Jeu') { 'Passer en mode Jeu' } elseif ($change) { 'Revenir en Bureautique' } else { 'Appliquer' }
        Action  = { Start-Passage }
        Fermer  = 'Annuler'
    }
    Update-TextePassage
}

# ----------------------------------------------------------- Le changement ------

function Start-Passage {
    $profil = Get-ProfilChoisi $script:ModeVoulu
    $changes = @($script:ChoixPassage | Where-Object { $_.Change })
    foreach ($c in $changes) { $profil.Applis[$c.Nom] = if ($c.Coche) { $c.Sens } elseif ($c.Sens -eq 'Fermer') { 'Garder' } else { 'Laisser' } }
    if ($changes) { Save-Profils; Update-Profils }

    # Une barre seule : rien de cette liste. Sans elle, ModeJeu.ps1 prendrait toute la liste.
    $noms = { param($sens) $n = @($script:ChoixPassage | Where-Object { $_.Coche -and $_.Sens -eq $sens } | ForEach-Object { $_.Nom }) -join '|'; if ($n) { $n } else { '|' } }
    $fermer = & $noms 'Fermer'
    New-DossierDonnees
    if (Test-Path -LiteralPath $FichierBilan) { Remove-Item -LiteralPath $FichierBilan -Force }
    $lancer = "-File `"$ScriptModeJeu`" -Rapport `"$FichierBilan`" -SansPause -Fermer `"$fermer`""
    if ($script:ModeVoulu -eq 'Jeu') {
        $lanceur = if ($profil.Lanceur) { " -Lanceur `"$($profil.Lanceur)`"" }
        [void](Start-Tache -Admin 'Fermeture des applis et mise en pause des services...' "$lancer -Action Jeu$lanceur" { Complete-Passage })
    }
    elseif ($script:EnJeu -or $script:AppliARouvrir) { [void](Start-Tache 'Relance des services et réouverture des applis...' "$lancer -Action Restaurer -Rouvrir `"$(& $noms 'Rouvrir')`"" { Complete-Passage }) }
    elseif ($fermer -ne '|') { [void](Start-Tache 'Fermeture des lanceurs de jeux...' "$lancer -Action Fermer" { Complete-Passage }) }
    else { Clear-Partie; Start-Profil $profil 'Le mode Bureautique est déjà actif.' }
}

function Read-Bilan { if (Test-Path -LiteralPath $FichierBilan) { try { Get-Content -LiteralPath $FichierBilan -Raw -Encoding UTF8 | ConvertFrom-Json } catch { } } }

function Complete-Passage {
    Update-Mode
    $bilan = Read-Bilan
    $jeu = $script:ModeVoulu -eq 'Jeu'
    if ($jeu -and -not $script:EnJeu) { return Set-Statut "Le Mode Jeu ne s'est pas activé. $($bilan.Erreur)".Trim() }
    if ($bilan.Erreur) { return Set-Statut $bilan.Erreur }
    if (-not $bilan -and -not $jeu) { return Set-Statut 'Le retour en Bureautique s''est arrêté avant la fin. Réessaie.' }
    Clear-Partie   # le mode a été changé à la main : la fermeture du jeu ne le changera plus
    $debut = if ($jeu) { "Mode Jeu activé.$(if ($bilan.Avant) { ' Mémoire utilisée : {0:N1} Go → {1:N1} Go.' -f $bilan.Avant, $bilan.Apres })" }
    elseif (@(@($bilan.Applis) + @($bilan.Services) | Where-Object { $_.Resultat -in 'echec', 'introuvable', 'refus' })) { 'Mode Bureautique : presque tout est fait.' }
    else { 'Mode Bureautique : tout est en place.' }
    Start-Profil (Get-ProfilChoisi $script:ModeVoulu) $debut $bilan
}

# -------------------------------------------------- Après : ce qui a changé ------

function Get-ApplisApres($Bilan) {
    $rouvertes = @((Read-Etat).Applis | ForEach-Object { $_.Nom })   # en jeu : celles que la Bureautique rouvrira
    $groupes = [ordered]@{ 'À vérifier' = @(); 'Rouvertes' = @(); 'Fermées, et rouvertes en Bureautique' = @(); 'Fermées' = @(); 'Laissées ouvertes' = @(); 'Laissées fermées' = @() }
    foreach ($a in $Bilan.Applis) {
        $taille = if ($a.Mo) { Format-Taille ([long]$a.Mo * 1MB) }
        switch ($a.Resultat) {
            { $_ -in 'refus', 'echec', 'introuvable' } { $groupes['À vérifier'] += @{ Nom = $a.Nom; Souci = $a.Detail } }
            'revenue' { $groupes['À vérifier'] += @{ Nom = $a.Nom; Souci = 'Fermé, puis relancé tout seul.' } }
            'rouverte' { $groupes['Rouvertes'] += @{ Nom = $a.Nom; Avant = 'fermé'; Apres = 'ouvert' } }
            { $_ -in 'fermee', 'forcee' } {
                $groupes[$(if ($a.Nom -in $rouvertes) { 'Fermées, et rouvertes en Bureautique' } else { 'Fermées' })] += @{ Nom = $a.Nom; Detail = (@($taille, $(if ($_ -eq 'forcee') { 'arrêté de force' })) | Where-Object { $_ }) -join ', '; Avant = 'ouvert'; Apres = 'fermé' }
            }
            { $_ -in 'gardee', 'dejaouverte' } { $groupes['Laissées ouvertes'] += @{ Nom = $a.Nom; Detail = $taille } }
            'laissee' { $groupes['Laissées fermées'] += @{ Nom = $a.Nom } }
        }
    }
    Join-Groupes $groupes
}

# $Lanceurs : lignes des services de lanceurs changés par le profil lui-même.
function Get-ServicesApres($Bilan, $Lanceurs) {
    $groupes = [ordered]@{ 'À vérifier' = @($Lanceurs | Where-Object { $_.Souci }); 'Lanceurs de jeux' = @($Lanceurs | Where-Object { -not $_.Souci }); 'Relancés' = @() }
    foreach ($titre in $TypesServices.Values) { $groupes["$titre en pause"] = @() }
    $groupes['Restés en marche'] = @(); $groupes['Windows les relancera au besoin'] = @()
    foreach ($s in $Bilan.Services) {
        switch ($s.Resultat) {
            'refus' { $groupes['À vérifier'] += @{ Nom = $s.Affichage; Souci = $s.Detail } }
            'echec' { $groupes['À vérifier'] += @{ Nom = $s.Affichage; Souci = 'Pas relancé. Un redémarrage du PC règle ça.' } }
            'demarre' { $groupes['Lanceurs de jeux'] += @{ Nom = $s.Affichage; Avant = 'arrêté'; Apres = 'en marche' } }
            'pause' { $groupes[$(if ($TypesServices[$s.Detail]) { "$($TypesServices[$s.Detail]) en pause" } else { 'Lanceurs de jeux' })] += @{ Nom = $s.Affichage; Avant = 'en marche'; Apres = 'en pause' } }
            'relance' { $groupes['Relancés'] += @{ Nom = $s.Affichage; Avant = 'en pause'; Apres = 'en marche' } }
            'plustard' { $groupes['Windows les relancera au besoin'] += @{ Nom = $s.Affichage } }
            'revenu' { $groupes['Restés en marche'] += @{ Nom = $s.Affichage; Detail = 'Arrêté, puis relancé par Windows.' } }
            'reste' { $groupes['Restés en marche'] += @{ Nom = $s.Affichage; Detail = 'Ne s''est pas arrêté.' } }
        }
    }
    Join-Groupes $groupes
}

# Les onglets de la fenêtre avant → après. $Bilan : ce que ModeJeu.ps1 a fait, vide si le mode n'a pas changé.
function Get-OngletsApres($Bilan, $Lignes) {
    $lanceurs = @($Lignes | Where-Object { $_.Partie -eq 'Services' })
    if (-not $Bilan -and -not $lanceurs) { return }
    @{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = @($Lignes | Where-Object { $_.Partie -ne 'Services' }); Vide = 'Rien à changer : tout était déjà en place.' }
    if ($Bilan) { @{ Nom = 'Applis'; Icone = $IconesParties.Applis; Lignes = @(Get-ApplisApres $Bilan); Vide = 'Rien à fermer ni à rouvrir.' } }
    @{ Nom = 'Services'; Icone = $IconesParties.Services; Lignes = @(Get-ServicesApres $Bilan $lanceurs); Vide = 'Rien à changer.' }
}

function Save-Dernier($Contenu) {
    @{ Date = (Get-Date).ToString('s'); Titre = $Contenu.Titre; Texte = $Contenu.Texte; Onglets = @($Contenu.Onglets | ForEach-Object { @{ Nom = $_.Nom; Icone = $_.Icone; Lignes = $_.Lignes; Vide = $_.Vide } }) } |
        ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $FichierDernier -Encoding UTF8
}

function Show-Dernier {
    $d = try { Get-Content -LiteralPath $FichierDernier -Raw -Encoding UTF8 | ConvertFrom-Json } catch { }
    if (-not $d) { return Set-Statut 'Le dernier changement de mode est illisible.' }
    $date = [datetime]::Parse($d.Date, [Globalization.CultureInfo]::InvariantCulture)
    Show-Fiche @{
        Titre   = $d.Titre
        Texte   = ('Le {0:dd/MM/yyyy à HH:mm}. {1}' -f $date, $d.Texte).Trim()
        Onglets = @($d.Onglets | ForEach-Object { @{ Nom = $_.Nom; Icone = $_.Icone; Lignes = @($_.Lignes); Vide = $_.Vide } })
    }
}
