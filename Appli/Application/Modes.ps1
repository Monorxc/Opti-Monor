# Passer d'un mode à l'autre : choisir ce qui se ferme ou se rouvre, lancer ModeJeu.ps1, puis montrer ce qui a été fait.
# Chargé par Application.ps1. Les choix sont retenus dans le profil du mode.

$FichierBilan = Join-Path $Donnees 'bilan.json'                 # écrit par ModeJeu.ps1
$FichierDernier = Join-Path $Donnees 'dernier-passage.json'     # la dernière fenêtre avant → après d'un changement de mode
$IconesParties = @{ Reglages = [string][char]0xE713; Applis = [string][char]0xECAA; Taches = [string][char]0xE9D9; Services = [string][char]0xE9F5 }
$TypesServices = [ordered]@{ 'Windows' = 'Services Windows'; 'Mise à jour' = 'Mises à jour' }   # ceux des autres logiciels sont montrés avec les tâches
$AutreLogiciel = 'Non Microsoft'
$script:ModeVoulu = ''
$script:ChoixPassage = @()
$script:ServicesPassage = @()
$script:LecturesPassage = $null   # ce que Windows répond pour remplir la fenêtre. Pas $script:Passage : celui-là veut dire qu'un profil est en train de s'appliquer.

# Range des lignes sous des titres. Un groupe vide n'est pas montré.
function Join-Groupes($Groupes) { foreach ($titre in $Groupes.Keys) { $lignes = @($Groupes[$titre] | Where-Object { $_ }); if ($lignes) { @{ Groupe = $titre }; $lignes } } }

# ------------------------------------------------------- Avant : les choix ------

# Relit Config.psd1, qui a pu être modifié avec « Modifier la liste ». $false s'il contient une erreur de saisie.
function Update-Config { $script:Lanceurs = $null; [void](Get-Lanceurs); $script:ConfigLanceurs.ContainsKey('Applis') }

# Ce qui peut se fermer ou se rouvrir en passant dans un mode. Coche : ce qui sera fait si on ne touche à rien.
function Get-ChoixPassage([string]$Mode, $Ouvertes) {
    $profil = Get-ProfilChoisi $Mode
    $coche = { param($nom, $habitude) if ($profil.Applis[$nom]) { $profil.Applis[$nom] -in 'Fermer', 'Rouvrir' } else { [bool]$habitude } }
    $ouvertes = @($Ouvertes)
    if ($Mode -eq 'Bureau') {
        foreach ($a in (Read-Etat).Applis) {
            if ($a.Nom -in $ouvertes.Nom) { continue }
            if ($a.Tache) { @{ Nom = $a.Nom; Groupe = 'À rouvrir'; Onglet = 'Taches'; Partie = 'Taches'; Cle = $a.Cle; Sens = 'Rouvrir'; Coche = $profil.Taches[$a.Cle] -ne 'Laisser' } }
            else { @{ Nom = $a.Nom; Groupe = 'À rouvrir'; Sens = 'Rouvrir'; Coche = & $coche $a.Nom $true } }
        }
        $ouvertes = @($ouvertes | Where-Object { $_.Lanceur })
    }
    foreach ($a in $ouvertes) {
        # Un profil fait pour un lanceur ferme les autres. Sans lanceur choisi, ils restent ouverts pendant le jeu.
        $habitude = if ($Mode -eq 'Bureau') { $true } elseif ($a.Lanceur) { $profil.Lanceur -and $a.Lanceur -ne $profil.Lanceur } else { -not $a.Config.Garder }
        $enJeu = $a.Lanceur -eq 'Steam' -and (Test-JeuSteam)
        $vpn = $a.Config.Vpn -and (Test-VpnActif)
        $fond = -not $a.Lanceur -and $a.Config.Relancer -eq $false
        @{
            Nom    = $a.Nom
            Groupe = if ($a.Lanceur) { 'Lanceurs de jeux' } elseif ($fond) { 'Mises à jour et petits programmes' } else { 'Applis' }
            Onglet = if ($fond) { 'Taches' } else { 'Applis' }
            Sens   = 'Fermer'
            Mo     = $a.Mo
            Note   = if ($enJeu) { 'Un jeu ou un outil Steam est ouvert.' } elseif ($vpn) { 'Ton VPN est connecté : le fermer peut couper Internet.' } elseif ($a.Lanceur) { 'Un téléchargement en cours s''arrêtera.' } else { $a.Config.Note }
            Coche  = -not $enJeu -and -not $vpn -and (& $coche $a.Nom $habitude)
        }
    }
}

# La ligne d'une appli dans l'onglet « Applis », si elle est ouverte.
function Get-LigneAppli([string]$Nom) { if ($Nom) { foreach ($c in $script:ChoixPassage) { if (-not $c.Partie -and $c.Nom -eq $Nom) { return $c } } } }

# Retient le choix d'un service seulement s'il diffère de ce qui se ferait sans lui : le service d'une appli continue ainsi de la suivre.
function Set-ChoixService($Profil, $Choix) {
    $appli = Get-LigneAppli $Choix.Appli
    $habitude = if ($appli) { $appli.Coche } else { $Choix.Habitude -ne $false }
    $nom = [Langue]::Origine($Choix.Nom); $Profil.Services.Remove($Choix.Cle); $Profil.Taches.Remove($nom)   # le même nom dans les deux langues
    if ($Choix.Coche -and -not $habitude) { $Profil.Taches[$nom] = 'Fermer' }
    elseif ($habitude -and -not $Choix.Coche) { $Profil.Services[$Choix.Cle] = $nom }
}

# Ce que le Gestionnaire des tâches montre en plus des applis : les logiciels qui tournent en arrière-plan (des services, comme NordVPN),
# ce que tes applis ont ouvert, et tous tes autres programmes. À appeler après Get-ChoixPassage.
function Get-ChoixTaches($Taches) {
    $profil = Get-ProfilChoisi Jeu
    foreach ($s in $script:ServicesPassage) {
        if ($s.Type -ne $AutreLogiciel -or $s.Raison) { continue }
        # Le service d'une appli suit son interrupteur : garder Claude garde aussi le sien. Un choix différent, fait à la main, passe avant.
        $appli = Get-LigneAppli $s.Appli
        $habitude = if ($appli) { $appli.Coche } else { -not $s.Appli -or $profil.Applis[$s.Appli] -ne 'Garder' }
        $ferme = if ($profil.Services[$s.Modele]) { $false } else { $habitude -or $profil.Taches[[Langue]::Origine($s.Affichage)] -eq 'Fermer' }
        @{
            Nom = $s.Affichage; Groupe = 'Logiciels en arrière-plan'; Onglet = 'Taches'; Partie = 'Services'; Cle = $s.Modele; Sens = 'Fermer'; Exe = $s.Programme; Mo = $s.Mo
            Note = $(if ($s.Appli) { "Va avec $($s.Appli)." }); Appli = $s.Appli; Habitude = $habitude
            Suit = $(if ($appli -and $ferme -eq $habitude) { $appli.Nom }); Coche = $ferme
        }
    }
    $fermees = @($script:ChoixPassage | Where-Object { $_.Coche } | ForEach-Object { $_.Nom })
    foreach ($t in $Taches) {
        if ($t.Garde) { $script:TachesGardees += @($t); continue }
        $suit = Test-SuitAppli $t @($t.Parent)   # se ferme avec l'appli qui l'a ouvert, tant qu'on n'a pas choisi autre chose
        $choix = $profil.Taches[$t.Cle]
        @{
            Nom = $t.Nom; Groupe = if ($t.Parent) { 'Ouverts par tes applis' } else { 'Tes autres programmes' }; Onglet = 'Taches'; Partie = 'Taches'; Cle = $t.Cle; Sens = 'Fermer'
            Exe = "$($t.Exe)$(if ($t.Nombre -gt 1) { " x $($t.Nombre)" })"; Mo = $t.Mo
            Note = (@($(if ($t.Parent) { "Ouvert par $($t.Parent)." }), $(if ($t.Fenetre) { 'Il a une fenêtre ouverte : enregistre ton travail avant.' })) | Where-Object { $_ }) -join ' '
            Suit = $(if ($suit -and -not $choix) { $t.Parent })
            Coche = if ($choix) { $choix -eq 'Fermer' } else { $suit -and $t.Parent -in $fermees }
        }
    }
}

function Set-TexteChoix($Choix) {
    $Choix.Texte.Text = if ($Choix.Mots) { $Choix.Mots[[int](-not $Choix.Coche)] } elseif ($Choix.Sens -eq 'Fermer') { if ($Choix.Coche) { 'Se ferme' } else { 'Reste ouvert' } } elseif ($Choix.Coche) { 'Se rouvre' } else { 'Reste fermé' }
    $Choix.Texte.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Choix.Coche) { 'Accent' } else { 'Discret' }))
}

function New-LigneChoix($Choix) {
    $Choix.Texte = [Windows.Controls.TextBlock]@{ Width = $(if ($Choix.Mots) { 116 } else { 96 }); TextAlignment = 'Right'; VerticalAlignment = 'Center'; FontSize = 13; Margin = '0,0,14,0' }
    Set-TexteChoix $Choix
    $Choix.Bascule = New-Bascule "$($Choix.Sens) $($Choix.Nom)" $Choix.Coche $Choix { param($c, $actif) $c.Coche = $actif; $c.Change = $true; Set-TexteChoix $c; Update-Suivants $c; Update-MaitreLanceurs; Update-TextePassage }
    @{ Nom = $Choix.Nom; Detail = (@($(if ($Choix.Exe -or $Choix.Mo) { "$(@($Choix.Exe, $(if ($Choix.Mo) { Format-Taille ([long]$Choix.Mo * 1MB) }) | Where-Object { $_ }) -join ', ')." }), $Choix.Note) | Where-Object { $_ }) -join ' '; Controle = @($Choix.Texte, $Choix.Bascule) }
}

# Les programmes ouverts par une appli et ses services suivent son interrupteur, sauf ceux qu'on a réglés soi-même.
function Update-Suivants($Appli) {
    if ($Appli.Partie) { return }   # une tâche ou un service : rien ne les suit, même s'ils ont le nom de l'appli
    foreach ($c in $script:ChoixPassage) {
        if (-not $c.Suit -or $c.Suit -ne $Appli.Nom -or $c.Change) { continue }
        $c.Coche = $Appli.Coche
        if ($c.Bascule) { Set-Bascule $c.Bascule $c.Coche; Set-TexteChoix $c }
    }
}

# Un seul interrupteur pour tous les lanceurs, au-dessus des leurs.
function Get-ChoixLanceurs { @($script:ChoixPassage | Where-Object { $_.Groupe -eq 'Lanceurs de jeux' }) }
function New-MaitreLanceurs {
    $script:MaitreLanceurs = New-Bascule 'Fermer tous les lanceurs de jeux' $false $null {
        param($rien, $actif)
        foreach ($c in Get-ChoixLanceurs) { if ($c.Coche -ne $actif) { $c.Coche = $actif; $c.Change = $true; Set-Bascule $c.Bascule $actif; Set-TexteChoix $c; Update-Suivants $c } }
        Update-TextePassage
    }
    Update-MaitreLanceurs
    @{ Nom = 'Fermer tous les lanceurs'; Detail = 'Ou choisis-les un par un, juste en dessous.'; Controle = $script:MaitreLanceurs; HorsCompte = $true }
}
function Update-MaitreLanceurs { if ($script:MaitreLanceurs) { Set-Bascule $script:MaitreLanceurs (-not @(Get-ChoixLanceurs | Where-Object { -not $_.Coche })) } }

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

# Ce qui restera ouvert quoi qu'il arrive : le couper ferait perdre l'image, le son, la souris ou l'accès au jeu.
function Get-TachesLaissees {
    foreach ($s in $script:ServicesPassage) { if ($s.Type -eq $AutreLogiciel -and $s.Raison) { @{ Nom = $s.Affichage; Detail = "$($s.Programme)$(if ($s.Raison -notlike 'gardé*') { ", $($s.Raison)" })" } } }
    foreach ($t in $script:TachesGardees) { @{ Nom = $t.Nom; Detail = $t.Exe } }
}

# Les logiciels en arrière-plan que le mode Jeu a mis en pause, avant de revenir en Bureautique.
function Get-ServicesARelancer([bool]$Autres) {
    $etat = Read-Etat
    if ($etat.MemeDemarrage) { foreach ($s in $etat.Services) { if (($s.Type -eq $AutreLogiciel) -eq $Autres) { @{ Nom = $s.Affichage; Detail = $s.Programme; Avant = 'en pause'; Apres = 'en marche' } } } }
}

# Les services, avant de changer de mode : ce qui sera mis en pause ou relancé.
function Get-ServicesAvant {
    $changes = @(Get-LignesEffets $script:EffetsPassage 'Services' | Where-Object { -not $_.Groupe })
    if ($script:ModeVoulu -eq 'Bureau') {
        $relancer = @(Get-ServicesARelancer $false)
        return $(if ($changes) { Join-Groupes ([ordered]@{ 'À relancer' = $relancer; 'Changés par les réglages du profil' = $changes }) } else { $relancer })
    }
    $id = (Get-ProfilChoisi Jeu).Lanceur
    $plan = if ($id) { Read-PlanLanceur $id }
    $profil = Get-ProfilChoisi Jeu
    $liste = @($script:ServicesPassage | Where-Object { $_.Type -ne $AutreLogiciel })
    $groupes = [ordered]@{
        "Lancés pour $($plan.Nom)" = @(foreach ($s in $plan.Demarrer) { @{ Nom = $s.Affichage; Avant = 'arrêté'; Apres = 'en marche' } })
        'Autres lanceurs de jeux'  = @(foreach ($s in $plan.Arreter) { @{ Nom = $s.Affichage; Avant = 'en marche'; Apres = 'en pause' } })
    }
    foreach ($type in $TypesServices.Keys) {
        $groupes[$TypesServices[$type]] = @(foreach ($s in $liste) {
                if ($s.Type -ne $type -or $s.Raison) { continue }
                $c = @{ Nom = $s.Affichage; Partie = 'Services'; Cle = $s.Modele; Sens = 'Fermer'; Mots = 'Mis en pause', 'Reste en marche'; Coche = -not $profil.Services[$s.Modele] }
                $script:ChoixPassage += $c
                New-LigneChoix $c
            })
    }
    $groupes['Changés par les réglages du profil'] = $changes
    $groupes['Laissés en marche'] = @(foreach ($s in $liste) { if ($s.Raison) { @{ Nom = $s.Affichage; Detail = $s.Raison } } })
    Join-Groupes $groupes
}

# Point d'entrée des deux boutons de mode.
function Show-Passage([string]$Mode) {
    if ($script:Occupe -or $script:Essai -or -not (Confirm-Attente 'de changer de mode' { param($m) Show-Passage $m } $Mode)) { return }
    if ($Mode -eq 'Jeu' -and $script:EnJeu) { return Start-Profil (Get-ProfilChoisi Jeu) 'Le Mode Jeu est déjà actif.' }
    if (-not (Update-Config)) { return Set-Statut 'La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste », en bas de l''accueil.' }
    $script:ModeVoulu = $Mode
    Stop-Lectures Read-Ouverts, Get-ServicesConcernes   # demandées pour l'autre mode, puis annulées
    # La fenêtre s'ouvre tout de suite et se remplit dès que Windows a répondu. La fermer entre-temps annule tout.
    if ($script:Fluide) { Show-AttentePassage }
    $script:LecturesPassage = @{ Fiche = $script:ActionsFiche; Ouverts = $null; Services = $(if ($Mode -ne 'Jeu') { @{ Lu = @(); Erreur = '' } }) }
    if ($Mode -eq 'Jeu') { Read-Apart Get-ServicesConcernes { param($lecture) $script:LecturesPassage.Services = $lecture; Complete-ChoixPassage } @(, $script:ConfigLanceurs) }
    Read-Apart Read-Ouverts { param($lecture) $script:LecturesPassage.Ouverts = $lecture; Complete-ChoixPassage } @($script:ConfigLanceurs, ($Mode -eq 'Jeu'))
}

function Get-TitrePassage {
    if ($script:ModeVoulu -eq 'Jeu') { 'Passer en mode Jeu' } elseif ($script:EnJeu -or $script:AppliARouvrir) { 'Revenir en Bureautique' } else { 'Réappliquer le profil' }
}
function Get-BoutonPassage { if ($script:ModeVoulu -eq 'Jeu') { 'Passer en mode Jeu' } elseif ($script:EnJeu -or $script:AppliARouvrir) { 'Revenir en Bureautique' } else { 'Appliquer' } }
# La même fenêtre, encore vide : rien ne saute quand elle se remplit.
function Show-AttentePassage {
    $noms = [ordered]@{ Reglages = 'Réglages'; Applis = 'Applis' }
    if ($script:ModeVoulu -eq 'Jeu' -or $script:EnJeu -or $script:AppliARouvrir) { $noms.Taches = 'Tâches'; $noms.Services = 'Services' }
    Show-Fiche @{
        Titre   = Get-TitrePassage
        Texte   = 'Je regarde ce qui est ouvert sur ton PC...'
        Onglets = @(foreach ($cle in $noms.Keys) { @{ Nom = $noms[$cle]; Icone = $IconesParties[$cle]; Lignes = @(); Ouvert = $cle -eq 'Applis' } })
        Valider = Get-BoutonPassage
        Fermer  = 'Annuler'
    }
    $UI.ValiderFiche.IsEnabled = $false
    [void]$UI.FermerFiche.Focus()
}

# Les deux lectures sont-elles arrivées ? Les choix se montrent alors.
function Complete-ChoixPassage {
    $p = $script:LecturesPassage
    if (-not $p.Ouverts -or -not $p.Services) { return }
    if ($script:Fluide -and ($UI.Fiche.Visibility -ne 'Visible' -or -not [object]::ReferenceEquals($p.Fiche, $script:ActionsFiche))) { return }   # annulé, ou une autre fenêtre l'a remplacée
    if ($erreur = @($p.Ouverts.Erreur, $p.Services.Erreur | Where-Object { $_ })[0]) { $UI.Fiche.Visibility = 'Collapsed'; throw $erreur }
    $Mode = $script:ModeVoulu
    $script:TachesGardees = @()
    $script:ServicesPassage = @($p.Services.Lu)
    $script:ChoixPassage = @(Get-ChoixPassage $Mode $p.Ouverts.Lu[0].Applis)
    if ($Mode -eq 'Jeu') { $script:ChoixPassage += @(Get-ChoixTaches $p.Ouverts.Lu[0].Taches) }
    if (-not $script:ChoixPassage) { $UI.Fiche.Visibility = 'Collapsed'; return Start-Passage }   # rien à choisir

    $groupes = [ordered]@{}
    $taches = [ordered]@{ 'Logiciels en arrière-plan' = @(); 'Ouverts par tes applis' = @(); 'Mises à jour et petits programmes' = @(); 'Tes autres programmes' = @(); 'À rouvrir' = @() }
    foreach ($c in $script:ChoixPassage) { $ou = if ($c.Onglet -eq 'Taches') { $taches } else { $groupes }; $ou[$c.Groupe] += @(New-LigneChoix $c) }
    $script:MaitreLanceurs = $null
    if (@(Get-ChoixLanceurs).Count -gt 1) { $groupes['Lanceurs de jeux'] = @(New-MaitreLanceurs) + $groupes['Lanceurs de jeux'] }
    if ($Mode -eq 'Jeu') { $taches['Laissés ouverts, utiles en jeu'] = @(Get-TachesLaissees) } else { $taches['Logiciels à relancer'] = @(Get-ServicesARelancer $true) }
    $change = $Mode -eq 'Jeu' -or $script:EnJeu -or $script:AppliARouvrir
    $script:EffetsPassage = @(Get-EffetsProfil (Get-ProfilChoisi $Mode))
    Show-Fiche @{
        Titre   = Get-TitrePassage
        Onglets = @(
            @{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = { Get-Apercu (Get-ProfilChoisi $script:ModeVoulu) | Where-Object { $_.Partie -ne 'Services' } }; Vide = 'Rien à changer : tout est déjà en place.' }
            @{ Nom = 'Applis'; Icone = $IconesParties.Applis; Lignes = @(Join-Groupes $groupes); Ouvert = $true; Vide = 'Aucune appli de la liste n''est ouverte.' }
            if ($change) { @{ Nom = 'Tâches'; Icone = $IconesParties.Taches; Lignes = @(Join-Groupes $taches); Vide = if ($Mode -eq 'Jeu') { 'Aucun autre programme n''est ouvert.' } else { 'Rien à rouvrir ni à relancer.' } } }
            if ($change) { @{ Nom = 'Services'; Icone = $IconesParties.Services; Lignes = { Get-ServicesAvant }; Vide = $(if ($Mode -eq 'Jeu') { 'Aucun service à mettre en pause.' } else { 'Rien à relancer : Windows s''en est déjà chargé.' }) } }
            Get-OngletsEffets $script:EffetsPassage $(if ($change) { 'Services' })
        )
        Valider = Get-BoutonPassage
        Action  = { Start-Passage }
        Fermer  = 'Annuler'
    }
    Update-TextePassage
}

# ----------------------------------------------------------- Le changement ------

function Start-Passage {
    $profil = Get-ProfilChoisi $script:ModeVoulu
    $changes = @($script:ChoixPassage | Where-Object { $_.Change })
    $services = @($script:ChoixPassage | Where-Object { $_.Partie -eq 'Services' })
    if ($changes) { foreach ($c in $services) { if ($c.Change -or $c.Appli) { Set-ChoixService $profil $c } } }   # celui d'une appli aussi : elle a pu changer
    foreach ($c in $changes) {
        if ($c.Partie -eq 'Services') { continue }
        $choix = if ($c.Coche) { $c.Sens } elseif ($c.Sens -eq 'Fermer') { 'Garder' } else { 'Laisser' }
        if ($c.Partie -eq 'Taches') { $profil.Taches[$c.Cle] = $choix } else { $profil.Applis[$c.Nom] = $choix }
    }
    if ($changes) { Save-Profils; Update-Profils }

    # Une barre seule : rien de cette liste. Sans elle, ModeJeu.ps1 prendrait toute la liste.
    $liste = { param($noms) $n = @($noms) -join '|'; if ($n) { $n } else { '|' } }
    $noms = { param($sens) & $liste @($script:ChoixPassage | Where-Object { $_.Coche -and $_.Sens -eq $sens -and ($sens -eq 'Rouvrir' -or -not $_.Partie) } | ForEach-Object { $_.Nom }) }
    $fermer = & $noms 'Fermer'
    New-DossierDonnees
    if (Test-Path -LiteralPath $FichierBilan) { Remove-Item -LiteralPath $FichierBilan -Force }
    $lancer = "-File `"$ScriptModeJeu`" -Rapport `"$FichierBilan`" -SansPause -Fermer `"$fermer`""
    if ($script:ModeVoulu -eq 'Jeu') {
        $lanceur = if ($profil.Lanceur) { " -Lanceur `"$($profil.Lanceur)`"" }
        $taches = & $liste @($script:ChoixPassage | Where-Object { $_.Partie -eq 'Taches' -and $_.Coche } | ForEach-Object { $_.Cle })
        # Ceux qu'on voit : leur interrupteur. Les autres (onglet « Services » pas ouvert...) : ce que le profil a retenu.
        $montres = @($services | ForEach-Object { $_.Cle })
        $garder = @(@($profil.Services.Keys | Where-Object { $_ -notin $montres }) + @($services | Where-Object { -not $_.Coche } | ForEach-Object { $_.Cle }) | Sort-Object)
        $laisser = if ($garder) { " -Laisser `"$($garder -join '|')`"" }
        [void](Start-Tache -Admin 'Fermeture des applis et mise en pause des services...' "$lancer -Taches `"$taches`"$laisser -Action Jeu$lanceur" { Complete-Passage })
    }
    elseif ($script:EnJeu -or $script:AppliARouvrir) { [void](Start-Tache 'Relance des services et réouverture des applis...' "$lancer -Action Restaurer -Rouvrir `"$(& $noms 'Rouvrir')`"" { Complete-Passage }) }
    elseif ($fermer -ne '|') { [void](Start-Tache 'Fermeture des lanceurs de jeux...' "$lancer -Action Fermer" { Complete-Passage }) }
    else { Clear-Partie; Start-Profil $profil 'Le mode Bureautique est déjà actif.' }
}

# Ses noms ne sont pas traduits : ils servent de repères, comme dans Config.psd1.
function Read-Bilan {
    if (-not (Test-Path -LiteralPath $FichierBilan)) { return }
    $b = try { Get-Content -LiteralPath $FichierBilan -Raw -Encoding UTF8 | ConvertFrom-Json } catch { }
    if ([Langue]::Traduite) { foreach ($x in @($b.Applis) + @($b.Taches) + @($b.Services)) { foreach ($cle in 'Detail', 'Type', 'Affichage') { if ($x.$cle) { $x.$cle = [Langue]::Lire($x.$cle) } } }; if ($b.Erreur) { $b.Erreur = [Langue]::Lire($b.Erreur) } }
    $b
}

function Complete-Passage {
    Update-Mode
    $bilan = Read-Bilan
    $jeu = $script:ModeVoulu -eq 'Jeu'
    if ($jeu -and -not $script:EnJeu) { return Set-Statut "Le Mode Jeu ne s'est pas activé. $($bilan.Erreur)".Trim() }
    if ($bilan.Erreur) { return Set-Statut $bilan.Erreur }
    if (-not $bilan -and -not $jeu) { return Set-Statut 'Le retour en Bureautique s''est arrêté avant la fin. Réessaie.' }
    Clear-Partie   # le mode a été changé à la main : la fermeture du jeu ne le changera plus
    $debut = if ($jeu) { "Mode Jeu activé.$(if ($bilan.Avant) { ' Mémoire utilisée : {0:N1} Go → {1:N1} Go.' -f $bilan.Avant, $bilan.Apres })" }
    elseif (@(@($bilan.Applis) + @($bilan.Taches) + @($bilan.Services) | Where-Object { $_.Resultat -in 'echec', 'introuvable', 'refus' })) { 'Mode Bureautique : presque tout est fait.' }
    else { 'Mode Bureautique : tout est en place.' }
    Start-Profil (Get-ProfilChoisi $script:ModeVoulu) $debut $bilan
}

# ------------------------------------- Fermer les lanceurs, sans changer de mode ------

function Show-Lanceurs {
    if ($script:Occupe -or $script:Essai) { return }
    if (-not (Update-Config)) { return Set-Statut 'La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste ».' }
    Stop-Lectures Read-Ouverts
    Read-Apart Read-Ouverts { param($lecture) Show-LanceursOuverts $lecture } @($script:ConfigLanceurs, $false)
}

function Show-LanceursOuverts($Lecture) {
    if ($Lecture.Erreur) { return Set-Statut "Les lanceurs n'ont pas pu être lus : $($Lecture.Erreur)" }
    $script:LanceursOuverts = @(foreach ($a in $Lecture.Lu[0].Applis) {
            if (-not $a.Lanceur) { continue }
            $enJeu = $a.Lanceur -eq 'Steam' -and (Test-JeuSteam)
            @{ Nom = $a.Nom; Mo = $a.Mo; Coche = -not $enJeu; Note = $(if ($enJeu) { 'Un jeu ou un outil Steam est ouvert.' }) }
        })
    if (-not $script:LanceursOuverts) { return Set-Statut 'Aucun lanceur de jeux n''est ouvert.' }
    Set-Statut ''
    Show-Fiche @{
        Titre   = if ($script:LanceursOuverts.Count -gt 1) { "Fermer les $($script:LanceursOuverts.Count) lanceurs de jeux ?" } else { "Fermer $($script:LanceursOuverts[0].Nom) ?" }
        Texte   = 'Un téléchargement en cours s''arrêtera, et reprendra quand tu rouvriras le lanceur.'
        Lignes  = @(foreach ($c in $script:LanceursOuverts) {
                @{ Nom = $c.Nom; Detail = (@("$(Format-Taille ([long]$c.Mo * 1MB)).", $c.Note) | Where-Object { $_ }) -join ' '; Controle = New-Bascule "Fermer $($c.Nom)" $c.Coche $c { param($c, $actif) $c.Coche = $actif; $UI.ValiderFiche.IsEnabled = [bool]@($script:LanceursOuverts | Where-Object { $_.Coche }).Count } }
            })
        Valider = 'Fermer'; Action = { Close-Lanceurs @($script:LanceursOuverts | Where-Object { $_.Coche } | ForEach-Object { $_.Nom }) }; Fermer = 'Annuler'
    }
    $UI.ValiderFiche.IsEnabled = [bool]@($script:LanceursOuverts | Where-Object { $_.Coche }).Count
}

function Close-Lanceurs([string[]]$Noms) {
    if (-not $Noms) { return }
    New-DossierDonnees
    [IO.File]::Delete($FichierBilan)
    [void](Start-Tache 'Fermeture des lanceurs de jeux...' "-File `"$ScriptModeJeu`" -Rapport `"$FichierBilan`" -SansPause -Fermer `"$($Noms -join '|')`" -Action Fermer" {
            $bilan = Read-Bilan
            if (-not $bilan -or $bilan.Erreur) { return Set-Statut "Les lanceurs n'ont pas été fermés. $($bilan.Erreur)".Trim() }
            $fermes = @($bilan.Applis | Where-Object { $_.Resultat -in 'fermee', 'forcee' })
            $restes = @($bilan.Applis | Where-Object { $_.Resultat -notin 'fermee', 'forcee' })
            $mo = ($fermes | Measure-Object Mo -Sum).Sum
            $texte = if ($fermes.Count -gt 1) { "$($fermes.Count) lanceurs fermés" } elseif ($fermes) { "$($fermes[0].Nom) est fermé" }
            Set-Statut "$(if ($texte) { "$texte$(if ($mo) { ", environ $(Format-Taille ([long]$mo * 1MB)) de mémoire libérés" })." })$(if ($restes) { " Resté ouvert : $(@($restes | ForEach-Object { $_.Nom }) -join ', ')." })".Trim()
        })
}

# -------------------------------------------------- Après : ce qui a changé ------

# $Liste : les applis ou les tâches du bilan.
function Get-ApplisApres($Liste) {
    $rouvertes = @((Read-Etat).Applis | ForEach-Object { $_.Nom })   # en jeu : celles que la Bureautique rouvrira
    $groupes = [ordered]@{ 'À vérifier' = @(); 'Rouvertes' = @(); 'Fermées, et rouvertes en Bureautique' = @(); 'Fermées' = @(); 'Laissées ouvertes' = @(); 'Laissées fermées' = @() }
    foreach ($a in $Liste) {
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

# Les tâches : d'abord les logiciels en arrière-plan (des services), puis les programmes.
function Get-TachesApres($Bilan) {
    $groupes = [ordered]@{ 'Logiciels en arrière-plan' = @() }
    foreach ($s in $Bilan.Services) {
        if ($s.Type -ne $AutreLogiciel) { continue }
        $detail = (@($s.Programme, $(if ($s.Mo) { Format-Taille ([long]$s.Mo * 1MB) })) | Where-Object { $_ }) -join ', '
        $groupes['Logiciels en arrière-plan'] += switch ($s.Resultat) {
            'pause' { @{ Nom = $s.Affichage; Detail = $detail; Avant = 'ouvert'; Apres = 'fermé' } }
            'relance' { @{ Nom = $s.Affichage; Detail = $detail; Avant = 'fermé'; Apres = 'ouvert' } }
            'plustard' { @{ Nom = $s.Affichage; Detail = 'Windows le relancera au besoin.' } }
            'echec' { @{ Nom = $s.Affichage; Souci = 'Pas relancé. Un redémarrage du PC règle ça.' } }
            'refus' { @{ Nom = $s.Affichage; Souci = $s.Detail } }
            'revenu' { @{ Nom = $s.Affichage; Souci = 'Fermé, puis relancé tout seul.' } }
            'reste' { @{ Nom = $s.Affichage; Souci = 'Ne s''est pas fermé.' } }
        }
    }
    Join-Groupes $groupes
    Get-ApplisApres $Bilan.Taches
}

# $Lanceurs : lignes des services de lanceurs changés par le profil lui-même. $Changes : ceux que ses réglages Windows coupent ou rallument.
function Get-ServicesApres($Bilan, $Lanceurs, $Changes) {
    $groupes = [ordered]@{ 'À vérifier' = @($Lanceurs | Where-Object { $_.Souci }); 'Lanceurs de jeux' = @($Lanceurs | Where-Object { -not $_.Souci }); 'Changés par les réglages du profil' = @($Changes); 'Relancés' = @() }
    foreach ($titre in $TypesServices.Values) { $groupes["$titre en pause"] = @() }
    $groupes['Restés en marche'] = @(); $groupes['Windows les relancera au besoin'] = @()
    foreach ($s in $Bilan.Services) {
        if ($s.Type -eq $AutreLogiciel) { continue }
        switch ($s.Resultat) {
            'refus' { $groupes['À vérifier'] += @{ Nom = $s.Affichage; Souci = $s.Detail } }
            'echec' { $groupes['À vérifier'] += @{ Nom = $s.Affichage; Souci = 'Pas relancé. Un redémarrage du PC règle ça.' } }
            'demarre' { $groupes['Lanceurs de jeux'] += @{ Nom = $s.Affichage; Avant = 'arrêté'; Apres = 'en marche' } }
            'pause' { $groupes[$(if ($s.Type) { "$($TypesServices[$s.Type]) en pause" } else { 'Lanceurs de jeux' })] += @{ Nom = $s.Affichage; Avant = 'en marche'; Apres = 'en pause' } }
            'relance' { $groupes['Relancés'] += @{ Nom = $s.Affichage; Avant = 'en pause'; Apres = 'en marche' } }
            'plustard' { $groupes['Windows les relancera au besoin'] += @{ Nom = $s.Affichage } }
            'revenu' { $groupes['Restés en marche'] += @{ Nom = $s.Affichage; Detail = 'Arrêté, puis relancé par Windows.' } }
            'reste' { $groupes['Restés en marche'] += @{ Nom = $s.Affichage; Detail = 'Ne s''est pas arrêté.' } }
        }
    }
    Join-Groupes $groupes
}

# Les onglets de la fenêtre avant → après. $Bilan : ce que ModeJeu.ps1 a fait, vide si le mode n'a pas changé. $Effets : voir Effets.ps1.
function Get-OngletsApres($Bilan, $Lignes, $Effets) {
    $lanceurs = @($Lignes | Where-Object { $_.Partie -eq 'Services' })
    $changes = @(Get-LignesEffets $Effets 'Services' | Where-Object { -not $_.Groupe })
    $details = @(Get-OngletsEffets $Effets 'Services')
    if (-not $Bilan -and -not $lanceurs -and -not $changes -and -not $details) { return }
    @{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = @($Lignes | Where-Object { $_.Partie -ne 'Services' }); Vide = 'Rien à changer : tout était déjà en place.' }
    if ($Bilan) {
        @{ Nom = 'Applis'; Icone = $IconesParties.Applis; Lignes = @(Get-ApplisApres $Bilan.Applis); Vide = 'Rien à fermer ni à rouvrir.' }
        @{ Nom = 'Tâches'; Icone = $IconesParties.Taches; Lignes = @(Get-TachesApres $Bilan); Vide = 'Rien à fermer ni à rouvrir.' }
    }
    if ($Bilan -or $lanceurs -or $changes) { @{ Nom = 'Services'; Icone = $IconesParties.Services; Lignes = @(Get-ServicesApres $Bilan $lanceurs $changes); Vide = 'Rien à changer.' } }
    $details
}

function Save-Dernier($Contenu) {
    @{ Date = (Get-Date).ToString('s'); Langue = [Langue]::Code; Titre = $Contenu.Titre; Texte = $Contenu.Texte; Onglets = @($Contenu.Onglets | ForEach-Object { @{ Nom = $_.Nom; Icone = $_.Icone; Lignes = $_.Lignes; Vide = $_.Vide } }) } |
        ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $FichierDernier -Encoding UTF8
}

function Show-Dernier {
    $d = try { Read-Traduit (Get-Content -LiteralPath $FichierDernier -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { }
    if (-not $d) { return Set-Statut 'Le dernier changement de mode est illisible.' }
    $date = [datetime]::Parse($d.Date, [Globalization.CultureInfo]::InvariantCulture)
    $ailleurs = if ($d.Langue -and $d.Langue -notin 'fr', [Langue]::Code) { ' Ce compte rendu est resté dans la langue choisie ce jour-là.' }   # seul le français se retraduit
    Show-Fiche @{
        Titre   = $d.Titre
        Texte   = ('Le {0:dd/MM/yyyy à HH:mm}. {1}' -f $date, $d.Texte).Trim() + $ailleurs
        Onglets = @($d.Onglets | ForEach-Object { @{ Nom = $_.Nom; Icone = $_.Icone; Lignes = @($_.Lignes); Vide = $_.Vide } })
    }
}
