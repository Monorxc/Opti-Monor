# Le profil affiché. Il se choisit dans le menu sous « Opti Monor » et vaut pour tous les onglets dont les réglages suivent un profil.
# Au départ c'est le profil actif : les onglets montrent l'état réel du PC. Un autre profil montre ce qu'il retient, sans rien changer au PC.
# Un changement attend « Appliquer les paramètres », en bas : il est alors gardé dans le profil affiché et, si ce profil est actif, fait sur le PC.
# Chargé par Application.ps1.

$script:ProfilVu = $null       # Id du profil affiché ; $null = le profil actif
$script:ActifVu = $null        # Id du profil actif au dernier affichage
$script:ProfilModifie = $null  # Id du profil actif, changé dans l'onglet Profils et pas encore appliqué
$ChoixEnAttente = [ordered]@{} # « Partie Id » -> changement pas encore appliqué. Ceux des réglages Windows sont retenus par leur ligne (Voulu).
$OngletsProfil = 'OngletAccueil', 'OngletProfils', 'OngletSouris', 'OngletEcrans', 'OngletAlimentation', 'OngletReglages', 'OngletConfidentialite'

function Get-ProfilActif { Get-ProfilChoisi (Get-ModeActuel) }
function Get-ProfilVu {
    if ($script:ProfilVu) { foreach ($p in $script:Profils.Liste) { if ($p.Id -eq $script:ProfilVu) { return $p } } }
    Get-ProfilActif
}
function Test-VueActive { -not $script:ProfilVu -or $script:ProfilVu -eq $script:Profils.Choix[(Get-ModeActuel)] }

# ------------------------------------------------------------- Valeurs ------
# Un réglage : une Partie (Souris, Dpi, Resolution, Frequence, Hdr, Alimentation ou Reglage) et l'Id de l'écran, de la durée ou du réglage Windows.

# Ce qu'un profil retient. $null : rien, il n'y touche pas.
function Get-ValeurProfil($Profil, [string]$Partie, [string]$Id) {
    switch ($Partie) {
        'Souris' { if ($Profil.Souris.Frequence) { $Profil.Souris.Frequence } }
        'Dpi' { if ($Profil.Souris.Dpi) { $Profil.Souris.Dpi } }
        'Alimentation' { if ($Profil.Alimentation[$Id]) { $Profil.Alimentation[$Id] } }
        'Reglage' { if ($Profil.Reglages.Inclus -and $Profil.Reglages.Etats[$Id]) { $Profil.Reglages.Etats[$Id] } }
        default { foreach ($e in $Profil.Ecrans.Liste) { if ($e.Id -eq $Id) { if ($Partie -eq 'Hdr') { return $e.Hdr }; if ($Partie -eq 'Resolution') { if ($e.Resolution) { return $e.Resolution }; return }; if ($e.Frequence) { return $e.Frequence } } } }
    }
}

function Format-ValeurProfil([string]$Partie, [string]$Id, $Valeur) {
    switch ($Partie) {
        'Hdr' { Format-Hdr $Valeur }
        'Alimentation' { Format-Alimentation $Id $Valeur }
        'Reglage' { Format-EtatReglage $Valeur }
        'Dpi' { "$Valeur DPI" }
        'Resolution' { Format-Resolution $Valeur }
        default { "$Valeur Hz" }
    }
}

# La valeur de départ : l'état du PC ($Actuelle) pour le profil actif, ce que retient le profil pour un autre.
function Get-DepartVue([string]$Partie, [string]$Id, $Actuelle) { if (Test-VueActive) { $Actuelle } else { Get-ValeurProfil (Get-ProfilVu) $Partie $Id } }

# Ce qu'un onglet doit montrer : le choix en attente, sinon la valeur de départ.
function Get-ValeurVue([string]$Partie, [string]$Id, $Actuelle) {
    $cle = "$Partie $Id".Trim()
    if ($ChoixEnAttente.Contains($cle)) { $ChoixEnAttente[$cle].Valeur } else { Get-DepartVue $Partie $Id $Actuelle }
}

# La même chose pour la ligne d'un réglage Windows. Celles de l'onglet Périphériques n'ont pas de profil.
function Get-DepartRangee($c) { if (-not $c.Reglage -or (Test-VueActive) -or -not (Test-ReglageProfil $c.Reglage)) { $c.Lu } else { Get-ValeurProfil (Get-ProfilVu) Reglage $c.Reglage.Id } }

# Un réglage qui ne suit pas les profils vaut pour tout le PC : il ne se change qu'avec le profil actif.
function Test-RangeeLibre($c) { $c.Lu -notin 'Absent', 'Verrouille' -and (-not $c.Reglage -or (Test-VueActive) -or (Test-ReglageProfil $c.Reglage)) }

# ----------------------------------------------------- Ce qui attend ------

# Retient un changement jusqu'à « Appliquer les paramètres ». Revenir à la valeur de départ l'annule. $Valeur = $null le retire du profil.
function Set-EnAttente([string]$Partie, [string]$Id, [string]$Nom, $Valeur, $Actuelle, [string]$Titre) {
    $cle = "$Partie $Id".Trim()
    $depart = Get-DepartVue $Partie $Id $Actuelle
    if ("$depart" -eq "$Valeur") { $ChoixEnAttente.Remove($cle) }
    else {
        $ChoixEnAttente[$cle] = @{
            Partie = $Partie; Id = $Id; Titre = $Titre; Nom = $Nom; Valeur = $Valeur
            Avant = if ($null -eq $depart) { 'pas réglé' } else { Format-ValeurProfil $Partie $Id $depart }
            Apres = if ($null -eq $Valeur) { 'retiré du profil' } else { Format-ValeurProfil $Partie $Id $Valeur }
        }
    }
    Set-Statut ''
    Update-Pied
}

# Un deuxième clic sur le choix qui attend l'annule.
function Switch-EnAttente([string]$Partie, [string]$Id, [string]$Nom, $Valeur, $Actuelle, [string]$Titre) {
    $c = $ChoixEnAttente["$Partie $Id".Trim()]
    Set-EnAttente $Partie $Id $Nom $(if ($c -and "$($c.Valeur)" -eq "$Valeur") { Get-DepartVue $Partie $Id $Actuelle } else { $Valeur }) $Actuelle $Titre
}

# Tout ce qui attend, dans l'ordre où ce sera fait. Une ligne prête pour Show-Fiche et pour Set-ValeurProfil.
function Get-ChangementsAttente {
    foreach ($partie in 'Souris', 'Dpi', 'Alimentation', 'Hdr', 'Resolution', 'Frequence') { foreach ($c in $ChoixEnAttente.Values) { if ($c.Partie -eq $partie) { $c } } }
    foreach ($c in $Rangees.Values) {
        if (-not $c.Voulu) { continue }
        $depart = Get-DepartRangee $c
        @{
            Partie = 'Reglage'; Id = $c.Reglage.Id; Nom = $c.Reglage.Nom; Valeur = $(if ($c.Voulu -ne 'Retire') { $c.Voulu })
            Avant = if ($depart) { Format-EtatReglage $depart } else { 'pas réglé' }
            Apres = if ($c.Voulu -eq 'Retire') { 'retiré du profil' } else { Format-EtatReglage $c.Voulu }
        }
    }
}

function Clear-EnAttente { $ChoixEnAttente.Clear(); foreach ($c in $Rangees.Values) { $c.Voulu = $null } }

# Avant de changer de profil, de mode, ou de fermer la fenêtre. Renvoie $true si rien n'attend ; sinon demande quoi en faire, puis lance $Suite.
function Confirm-Attente([string]$Quoi, [scriptblock]$Suite, $Argument) {
    $lignes = @(Get-ChangementsAttente)
    if (-not $lignes) { return $true }
    $script:SuiteAttente = @{ Action = $Suite; Argument = $Argument }
    $contenu = Get-ContenuAvant $lignes @(if (Test-VueActive) { Get-DemandesAttente $lignes })
    Show-Fiche @{
        Titre = if ($lignes.Count -gt 1) { "$($lignes.Count) changements ne sont pas encore appliqués" } else { 'Un changement n''est pas encore appliqué' }
        Texte = "Dans le profil « $((Get-ProfilVu).Nom) ». Que veux-tu en faire avant $Quoi ?"
        Lignes = $contenu.Lignes; Onglets = $contenu.Onglets
        Valider = 'Appliquer les paramètres'; Action = { Invoke-Parametres { & $script:SuiteAttente.Action $script:SuiteAttente.Argument } -Vu }
        Autre = if ($lignes.Count -gt 1) { 'Les abandonner' } else { 'L''abandonner' }; ActionAutre = { Clear-EnAttente; Update-Vue; & $script:SuiteAttente.Action $script:SuiteAttente.Argument }
        Fermer = 'Annuler'
    }
    $false
}

# --------------------------------------------- « Appliquer les paramètres » ------

function Get-DemandesAttente($Changements) { foreach ($c in $Changements) { if ($c.Partie -eq 'Reglage') { @{ Id = $c.Id; Voulu = $c.Valeur } } } }

# $Ensuite est lancé si tout a marché, à la place du compte rendu. $Vu : la fenêtre qui montre ce qui va changer vient d'être acceptée.
function Invoke-Parametres([scriptblock]$Ensuite, [switch]$Vu) {
    if ($script:Occupe -or $script:Essai) { return }
    $changements = @(Get-ChangementsAttente)
    if (-not $changements) { return }
    $profil = Get-ProfilVu
    if (-not (Test-VueActive)) { return Save-ProfilVu $profil $changements $Ensuite }

    # Un réglage de Windows touche à des services ou au registre : tout est montré avant. La souris et les écrans changent tout de suite.
    $demandes = @(Get-DemandesAttente $changements)
    if ($demandes -and -not $Vu) { return Show-AvantParametres $changements $demandes $Ensuite }
    $cible = New-Avant
    foreach ($c in $changements) {
        switch ($c.Partie) {
            'Souris' { $cible.Souris = $c.Valeur; Update-Souris }
            'Dpi' { $cible.Dpi = $c.Valeur; Update-Souris }
            'Resolution' { $cible.Resolutions[$c.Id] = $c.Valeur }
            'Frequence' { $cible.Ecrans[$c.Id] = $c.Valeur }
            'Hdr' { $cible.Hdr[$c.Id] = $c.Valeur }
            'Alimentation' { $cible.Alimentation[$c.Id] = $c.Valeur; $script:Alimentation = $null }
            'Reglage' { if (Test-ReglageProfil $Rangees[$c.Id].Reglage) { $cible.Reglages[$c.Id] = $c.Valeur } }
        }
    }
    $ChoixEnAttente.Clear()   # les onglets montrent de nouveau l'état réel, qui va changer
    Start-Cible $profil $cible @{ Parametres = $changements; Demandes = $demandes; Ensuite = $Ensuite }
}

# Un autre profil que celui qui est actif : le PC ne change pas.
function Save-ProfilVu($Profil, $Changements, [scriptblock]$Ensuite) {
    Clear-EnAttente
    Add-AuProfil $Profil $Changements
    Update-Vue
    $faits = if ($Changements.Count -gt 1) { "$($Changements.Count) changements gardés" } else { "$($Changements[0].Nom) : $($Changements[0].Avant) → $($Changements[0].Apres). Gardé" }
    Set-Statut "$faits dans « $($Profil.Nom) »$(if ($Profil.Mode -ne (Get-ModeActuel)) { ", pour ton prochain passage en mode $($NomsModes[$Profil.Mode])" })."
    if ($Ensuite) { & $Ensuite }
}

# Ce changement est-il vraiment en place sur le PC ?
function Test-EnPlace($c) {
    switch ($c.Partie) {
        'Souris' { $script:Souris.Frequence -eq $c.Valeur }
        'Dpi' { $script:Souris.Dpi -eq $c.Valeur }
        'Resolution' { $Cartes[$c.Id] -and (Get-ResolutionEcran $Cartes[$c.Id].Ecran) -eq $c.Valeur }
        'Frequence' { $Cartes[$c.Id] -and (Test-MemeFrequence $Cartes[$c.Id].Ecran.Frequence $c.Valeur) }
        'Hdr' { $Cartes[$c.Id] -and [bool]$Cartes[$c.Id].Ecran.Hdr -eq $c.Valeur }
        'Alimentation' { (Get-Alimentation)[$c.Id] -eq $c.Valeur }
        'Reglage' { $Rangees[$c.Id].Lu -eq $c.Valeur }
    }
}

# La fin de « Appliquer les paramètres » : ce qui a marché est gardé dans le profil. $p : ce que Start-Cible a fait.
function Complete-Parametres($p) {
    Update-Mode
    $faits = @($p.Parametres | Where-Object { Test-EnPlace $_ })
    $gardes = @($faits | Where-Object { $_.Partie -ne 'Reglage' -or (Test-ReglageProfil $Rangees[$_.Id].Reglage) })
    if ($gardes) { Add-AuProfil $p.Profil $gardes }
    Update-Vue
    if ($UI.OngletAccueil.IsChecked) { Update-Tuiles }

    $garde = if ($gardes) { " Gardé dans « $($p.Profil.Nom) »." }
    $attente = @($Rangees.Values | Where-Object { $_.Attente } | ForEach-Object { $_.Reglage.Nom })
    $lignes = @($p.Lignes)
    $enPartie = [bool](Get-Bouges $p.Effets)
    $texte = if ($lignes.Count -eq 1 -and $faits) { "$($lignes[0].Nom) : $($lignes[0].Avant) → $($lignes[0].Apres).$garde" }
    elseif ($lignes.Count -eq 1) { "$($lignes[0].Nom) : $($lignes[0].Souci)" }
    elseif ($faits.Count -gt 1) { "$($faits.Count) changements appliqués.$garde" }
    elseif ($faits) { "1 changement appliqué.$garde" }
    elseif ($enPartie) { 'Appliqué en partie.' }
    else { 'Rien n''a été changé.' }
    Set-Statut $texte $gardes
    if ($p.Ensuite -and $faits.Count -eq $p.Parametres.Count) { return & $p.Ensuite }
    # Un service ou une tâche a changé : la fenêtre montre ce que Windows répond maintenant.
    $details = @($p.Effets | Where-Object { $_.Partie -ne 'Registre' -or $_.Souci })
    if ($lignes.Count -lt 2 -and -not $details -and -not ($faits -and $lignes[0].Souci)) { return }
    Show-Fiche @{
        Titre  = if ($faits.Count -eq $p.Parametres.Count) { 'Paramètres appliqués' } elseif ($faits -or $enPartie) { 'Une partie des paramètres est appliquée' } else { 'Rien n''a été changé' }
        Texte  = "$(if ($faits.Count -gt 1) { "$($faits.Count) changements.$garde" } elseif ($faits) { "1 changement.$garde" })$(if ($attente) { " Redémarre le PC pour finir : $($attente -join ', ')." })".Trim()
        Lignes = $lignes
        Onglets = @(Get-OngletsReglages $lignes $p.Effets)
        Sauver = $gardes
        Garde  = $p.Profil.Id
    }
}

# ------------------------------------------------------- Choisir le profil ------

# $Id : le profil à montrer. Rien ne change sur le PC.
function Set-Vue([string]$Id) {
    if ($script:Occupe -or $script:Essai) { return Update-ChoixVue }
    if ($Id -eq (Get-ProfilVu).Id) { return }
    if (-not (Confirm-Attente 'd''afficher un autre profil' { param($voulu) Set-Vue $voulu } $Id)) { return Update-ChoixVue }
    $script:ProfilVu = if ($Id -ne (Get-ProfilActif).Id) { $Id }
    Set-Statut ''
    Update-Vue
    if ($script:ProfilVu -and -not @($OngletsProfil | Where-Object { $UI[$_].IsChecked })) { $UI.OngletProfils.IsChecked = $true }   # un onglet sans profil ne montrerait rien
}

# « Utiliser ce profil » : il devient celui de son mode. L'aperçu, puis la demande, viennent de Select-Profil ou de Show-Passage.
function Invoke-UtiliserVu {
    if ($script:Occupe -or $script:Essai) { return }
    $profil = Get-ProfilVu
    if ($profil.Mode -eq (Get-ModeActuel)) { return Select-Profil $profil.Mode $profil.Id }
    $script:Profils.Choix[$profil.Mode] = $profil.Id
    Save-Profils
    Update-Profils
    Show-Passage $profil.Mode
}

# Le profil actif a changé (mode, jeu lancé, autre profil choisi) : les onglets doivent suivre.
function Update-SuiviVue {
    $actif = (Get-ProfilActif).Id
    if ($actif -eq $script:ActifVu) { return }
    $premier = -not $script:ActifVu
    $script:ActifVu = $actif
    if (-not $premier) { Update-Vue }
}

# Remet à jour tout ce qui montre le profil affiché.
function Update-Vue {
    foreach ($c in $Rangees.Values) { Set-Voulu $c $c.Voulu }
    if ($script:Souris) { Update-CarteSouris } elseif ($UI.OngletSouris.IsChecked) { Update-Souris }
    foreach ($c in $Cartes.Values) { Update-Carte $c }
    if ($UI.OngletAlimentation.IsChecked) { Show-Alimentation }
    Update-Profils
    Update-Pied
}

function New-ElementVue($Profil, [string]$Note) {
    $contenu = [Windows.Controls.DockPanel]::new()
    if ($Note) {
        $fin = [Windows.Controls.TextBlock]@{ Text = $Note; FontSize = 12; FontWeight = 'Normal'; VerticalAlignment = 'Center'; Margin = '14,0,0,0' }
        $fin.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Discret')
        [Windows.Controls.DockPanel]::SetDock($fin, 'Right')
        [void]$contenu.Children.Add($fin)
    }
    [void]$contenu.Children.Add([Windows.Controls.TextBlock]@{ Text = $Profil.Nom; TextTrimming = 'CharacterEllipsis'; MaxWidth = 230 })
    $element = [Windows.Controls.ComboBoxItem]@{ Content = $contenu; Tag = $Profil.Id; HorizontalContentAlignment = 'Stretch' }
    [Windows.Controls.TextSearch]::SetText($element, $Profil.Nom)
    [Windows.Automation.AutomationProperties]::SetName($element, "$($Profil.Nom), $($NomsModes[$Profil.Mode])$(if ($Note) { ", $Note" })")
    $element
}

# Le menu : les profils de chaque mode, puis « Nouveau profil ». Reconstruit seulement quand la liste a changé, sinon il se fermerait.
function Update-ChoixVue {
    $menu = $UI.ChoixVue
    $vu = Get-ProfilVu
    $actuel = Get-ModeActuel
    $signature = "$actuel $($script:Profils.Choix.Bureau) $($script:Profils.Choix.Jeu) " + (($script:Profils.Liste | ForEach-Object { "$($_.Id) $($_.Mode) $($_.Nom)" }) -join '|')
    $avant = $script:Affichage
    $script:Affichage = $true
    if ($menu.Tag -ne $signature) {
        $menu.Items.Clear()
        foreach ($mode in 'Bureau', 'Jeu') {
            [void]$menu.Items.Add([Windows.Controls.ComboBoxItem]@{ Content = "Mode $($NomsModes[$mode])"; Style = $Fenetre.FindResource('EnTeteChoix') })
            foreach ($p in Get-ProfilsMode $mode) { [void]$menu.Items.Add((New-ElementVue $p $(if ($p.Id -eq $script:Profils.Choix[$mode]) { if ($mode -eq $actuel) { 'actif' } else { 'choisi' } }))) }
        }
        [void]$menu.Items.Add([Windows.Controls.ComboBoxItem]@{ Content = '+ Nouveau profil'; Tag = '+' })
        $menu.Tag = $signature
    }
    $menu.SelectedItem = $menu.Items | Where-Object { $_.Tag -eq $vu.Id } | Select-Object -First 1
    $script:Affichage = $avant

    $UI.ModeVu.Text = "$(@{ Bureau = 'Bureau'; Jeu = 'Jeu' }[$vu.Mode]) : "
    $UI.NomVu.Text = $vu.Nom
    foreach ($mode in 'Bureau', 'Jeu') { $UI["Icone${mode}Vu"].Visibility = if ($vu.Mode -eq $mode) { 'Visible' } else { 'Collapsed' } }
    $actif = Test-VueActive
    $UI.CadreVu.Visibility = if ($actif) { 'Collapsed' } else { 'Visible' }
    $menu.ToolTip = "Profil affiché : $($vu.Nom), mode $($NomsModes[$vu.Mode])$(if ($actif) { ' (actif)' } else { ' (ton PC utilise « ' + (Get-ProfilActif).Nom + ' »)' })"
}

# ----------------------------------------------------------- Bandeau du bas ------

# Les changements qui attendent, ou le profil regardé quand ce n'est pas celui du PC. L'onglet Périphériques et la vue Services ont leurs propres choix, sans profil.
function Update-PiedVue {
    $libre = -not $script:Occupe -and -not $script:Essai
    $lignes = @(Get-ChangementsAttente)
    # Tant qu'un changement attend, le profil affiché ne bouge plus, même si un jeu change de mode entre-temps.
    if ($lignes) { if (-not $script:ProfilVu) { $script:ProfilVu = (Get-ProfilActif).Id } } elseif (Test-VueActive) { $script:ProfilVu = $null }
    $actif = Test-VueActive
    $profil = Get-ProfilVu
    $suit = @($OngletsProfil | Where-Object { $UI[$_].IsChecked }).Count -gt 0
    $appareils = [bool]$UI.OngletPeripheriques.IsChecked
    $services = Test-VueServices
    $nombre = if ($appareils) { @($LignesPeripheriques.Values | Where-Object { $_.Voulu }).Count } elseif ($services) { @(Get-ServicesVoulus).Count } elseif ($suit) { $lignes.Count } else { 0 }
    $modifie = -not $nombre -and $UI.OngletProfils.IsChecked -and $script:ProfilModifie -eq (Get-ProfilActif).Id

    $UI.ChoixReglages.Visibility = if (-not $script:Essai -and ($nombre -or $modifie)) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonAnnuler.Visibility = if ($modifie) { 'Collapsed' } else { 'Visible' }
    $UI.BoutonAppliquer.Content = if (-not $appareils -and -not $services) { 'Appliquer les paramètres' } elseif ($nombre -gt 1) { "Appliquer $nombre changements" } else { 'Appliquer 1 changement' }
    foreach ($nom in 'BoutonAnnuler', 'BoutonAppliquer', 'BoutonRetourVue', 'BoutonUtiliser', 'ChoixVue') { $UI[$nom].IsEnabled = $libre }
    $UI.ChoixAutreVue.Visibility = if (-not $script:Essai -and $suit -and -not $actif -and -not $nombre) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonRetourVue.Content = "Revenir à « $((Get-ProfilActif).Nom) »"
    $UI.PointVu.Visibility = if ($lignes) { 'Visible' } else { 'Collapsed' }

    $quoi = if ($lignes.Count -gt 1) { "$($lignes.Count) changements" } elseif ($lignes) { "$($lignes[0].Nom) : $($lignes[0].Avant) → $($lignes[0].Apres)" }
    $script:TexteVue = if ($modifie) { "« $((Get-ProfilActif).Nom) » a changé, mais pas encore ton PC." }
    elseif (-not $suit) { '' }
    elseif ($nombre -and $actif) { "$quoi$(if ($nombre -gt 1) { ' pas encore appliqués' })." }
    elseif ($nombre) { "$quoi, dans « $($profil.Nom) » seulement : ton PC ne change pas." }
    elseif (-not $actif) { "Tu regardes « $($profil.Nom) », en mode $($NomsModes[$profil.Mode]). Ton PC ne change pas." }
}

function Connect-Vue {
    $UI.ChoixVue.Add_SelectionChanged({ param($source)
            if ($script:Affichage -or -not $source.SelectedItem) { return }
            $id = [string]$source.SelectedItem.Tag
            if ($id -ne '+') { return Set-Vue $id }
            Update-ChoixVue
            $UI.OngletProfils.IsChecked = $true
            Show-Saisie (Get-ProfilVu).Mode $false
        })
    $UI.ChoixVue.Add_PreviewMouseWheel({ param($source, $e) if (-not $source.IsDropDownOpen) { $e.Handled = $true } })   # la molette ne change pas de profil au passage
    $UI.BoutonRetourVue.Add_Click({ Set-Vue (Get-ProfilActif).Id })
    $UI.BoutonUtiliser.Add_Click({ Invoke-UtiliserVu })
    $UI.RetirerSouris.Add_Click({ Set-EnAttente Souris '' 'Souris' $null $script:Souris.Frequence; Update-CarteSouris })
    $UI.RetirerDpi.Add_Click({ Set-EnAttente Dpi '' 'DPI de la souris' $null $script:Souris.Dpi; Update-CarteDpi })
}
