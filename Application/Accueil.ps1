# Page d'accueil : les deux modes avec leur profil, un résumé des autres onglets, et le menu de gauche.
# Chargé par Application.ps1.

$MenusProfil = @{}             # mode -> menu déroulant de ses profils
$script:MenuEtroit = $null     # $true quand le menu de gauche ne montre que ses icônes
$script:LuAccueil = [datetime]::MaxValue   # rien à relire tant que la fenêtre ne s'est pas affichée une première fois

# ------------------------------------------------------------------ Modes ------

# La carte du mode en cours prend sa couleur ; l'autre propose d'y passer. Appelé par Update-Mode.
function Update-CartesModes {
    $UI.TitreAccueil.Text = if ($script:EnJeu) { 'Tu es en mode Jeu' } else { 'Tu es en Bureautique' }
    $UI.TexteAccueil.Text = 'Un clic change de mode. Le profil choisi règle alors la souris, les écrans et Windows d''un coup.'
    $aRetablir = -not $script:EnJeu -and ($script:AppliARouvrir -or (Test-Avant))
    foreach ($mode in 'Bureau', 'Jeu') {
        $actif = ($mode -eq 'Jeu') -eq [bool]$script:EnJeu
        $UI["Carte$mode"].SetResourceReference([Windows.Controls.Border]::BackgroundProperty, $(if ($actif) { "Fond$mode" } else { 'Panneau' }))
        $UI["Carte$mode"].SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, $(if ($actif) { 'Accent' } else { 'Trait' }))
        $UI["Badge$mode"].Visibility = if ($actif) { 'Visible' } else { 'Collapsed' }
        $UI["Petit$mode"].Tag = if ($actif) { 'Actif' }
        $enAvant = -not $actif -or ($mode -eq 'Bureau' -and $aRetablir)
        $UI["Mode$mode"].Style = $Fenetre.FindResource($(if ($enAvant) { 'Principal' } else { [Windows.Controls.Button] }))
        $UI["Mode$mode"].Content = if (-not $actif) { "Passer en $(@{ Bureau = 'Bureautique'; Jeu = 'mode Jeu' }[$mode])" }
        elseif ($enAvant) { if ($script:AppliARouvrir) { 'Rouvrir mes applis' } else { 'Remettre mes réglages de bureau' } }
        else { 'Réappliquer ce profil' }
    }
}

# Les mêmes profils que dans l'onglet Profils. Appelé par Update-Profils.
function Update-MenusProfil {
    foreach ($mode in @($MenusProfil.Keys)) { Set-Choix $MenusProfil[$mode] @(Get-ProfilsMode $mode | ForEach-Object { @{ Texte = $_.Nom; Valeur = $_.Id } }) (Get-ProfilChoisi $mode).Id }
}

# ----------------------------------------------------------------- Tuiles ------

function Update-TuileSouris {
    $s = $script:Souris
    $UI.ValeurSouris.Text = if ($s) { "$($s.Frequence) Hz" } else { switch ($script:EtatSouris) { 'Ferme' { 'G HUB fermé' } 'SansGHub' { 'Pas de G HUB' } 'Absente' { 'En veille' } 'Muette' { 'Illisible' } default { '...' } } }
    $UI.DetailTuileSouris.Text = if ($s) { $s.Nom } else { switch ($script:EtatSouris) { 'Ferme' { 'Clique pour le démarrer.' } 'SansGHub' { 'Marche avec les souris Logitech.' } 'Absente' { 'Bouge la souris pour la réveiller.' } 'Muette' { 'G HUB ne répond pas.' } default { '' } } }
}

function Update-TuileEcrans {
    $liste = @($script:OrdreEcrans | ForEach-Object { $Cartes[$_] } | Where-Object { $_ })
    $UI.ValeurEcrans.Text = if ($liste) { "$(($liste | ForEach-Object { $_.Ecran.Frequence }) -join ' / ') Hz" } else { '...' }
    $hdr = @($liste | Where-Object { $_.Ecran.Hdr })
    $UI.DetailTuileEcrans.Text = if (-not $liste) { '' }
    elseif ($liste.Count -eq 1) { "$($liste[0].Ecran.Largeur) × $($liste[0].Ecran.Hauteur)$(if ($hdr) { ', HDR activé' })" }
    elseif (-not $hdr) { "$($liste.Count) écrans, de gauche à droite" }
    else { "De gauche à droite, HDR sur $(if ($hdr.Count -eq $liste.Count) { "les $($liste.Count)" } else { ($hdr | ForEach-Object { $_.Titre }) -join ', ' })" }
}

$ModelePile = @'
<DockPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="0,2,0,3">
  <TextBlock x:Name="Niveau" DockPanel.Dock="Right" FontFamily="Bahnschrift, Segoe UI" FontSize="16" Margin="8,0,0,0"/>
  <TextBlock x:Name="Nom" FontSize="13" VerticalAlignment="Center" TextTrimming="CharacterEllipsis"/>
</DockPanel>
'@

function Update-TuileBatteries {
    $UI.PilesAccueil.Children.Clear()
    foreach ($b in @($script:Batteries | Select-Object -First 4)) {
        $bloc = [Windows.Markup.XamlReader]::Parse($ModelePile)
        $bloc.Children.Insert(0, (New-Forme $b.Type 17 (Get-TeinteDessin $b) '0,0,8,0'))
        $bloc.FindName('Nom').Text = $b.Nom
        $bloc.FindName('Niveau').Text = "$($b.Pourcent) %"
        $bloc.FindName('Niveau').SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, (Get-TeinteBatterie $b))
        if ($b.Veille) { $bloc.Opacity = 0.55 }
        $bloc.ToolTip = "$($b.Nom)`n$(Format-Mesure $b)"   # le nom est souvent coupé
        [void]$UI.PilesAccueil.Children.Add($bloc)
    }
    Set-Texte $UI.DetailTuileBatteries $(if ($null -eq $script:Batteries) { 'Lecture en cours...' } elseif ($script:ErreurBatteries) { $script:ErreurBatteries } elseif (-not $script:Batteries) { 'Aucun appareil sans fil trouvé.' } elseif ($script:Batteries.Count -gt 4) { "et $($script:Batteries.Count - 4) de plus" })
}

function Update-TuileMaj {
    $etats = [ordered]@{ "Pilote $($script:Carte.Marque)" = Get-EtatMaj Pilote; 'Revo Uninstaller' = Get-EtatMaj Revo; 'Battery Hub' = Get-EtatMaj BatteryHub }
    $nouveaux = @($etats.Keys | Where-Object { $etats[$_].Nouveau })
    $rates = @($etats.Keys | Where-Object { $etats[$_].Installee -and $etats[$_].Erreur })
    $UI.ValeurMaj.Text = if ($script:Recherche) { 'Recherche...' } elseif ($nouveaux.Count -gt 1) { "$($nouveaux.Count) disponibles" } elseif ($nouveaux) { '1 disponible' } elseif (-not $script:Maj) { 'Pas vérifié' } elseif ($rates) { 'À vérifier' } else { 'À jour' }
    $UI.DetailTuileMaj.Text = if ($nouveaux) { $nouveaux -join ', ' } elseif ($rates) { "Pas de réponse : $($rates -join ', ')" } elseif ($script:Maj.Date) { 'Vérifié le {0:dd/MM à HH:mm}' -f [datetime]::Parse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture) } else { 'Pilote graphique, BIOS et logiciels' }
}

function Update-Tuiles { Update-TuileSouris; Update-TuileEcrans; Update-TuileBatteries; Update-TuileMaj }

# La page s'affiche tout de suite avec ce qui est déjà connu ; la souris, les écrans et les batteries sont lus juste après.
function Show-Accueil {
    Update-Tuiles
    if ($Fenetre.IsVisible) { [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action] { Read-Accueil }) }
}

function Read-Accueil {
    if ($script:Occupe -or $script:Essai -or -not $UI.OngletAccueil.IsChecked) { return }
    $script:LuAccueil = [datetime]::Now
    if (-not $script:Maj) { Read-Maj; [void](Update-OngletMateriel) }
    Update-Souris
    Show-Ecrans
    Update-Profils
    Update-Tuiles
    Read-Batteries
}

# ----------------------------------------------------------- Menu de gauche ------

# Selon la taille de la fenêtre : menu complet ou seulement ses icônes, tuiles et profils côte à côte ou empilés.
function Update-Menu {
    $largeur = $Fenetre.Content.ActualWidth
    if ($largeur -le 0) { return }
    $UI.BasMenu.Visibility = if ($Fenetre.Content.ActualHeight -lt 630) { 'Collapsed' } else { 'Visible' }   # la place va aux onglets
    $etroit = $largeur -lt 1060
    # Les onglets se resserrent pour tenir tous dans une fenêtre basse. 145 : le logo, les marges et les traits ; 100 : le bas du menu.
    $place = $Fenetre.Content.ActualHeight - 145 - $(if ($UI.BasMenu.Visibility -eq 'Visible') { 100 } else { 0 })
    $hauteur = [math]::Max(24, [math]::Min(38, [math]::Floor($place / $Pages.Count) - 2))
    foreach ($nom in $Pages.Keys) { $UI[$nom].Height = $hauteur }
    $page = $largeur - $(if ($etroit) { 64 } else { 224 }) - 90   # sans les marges ni l'ascenseur
    foreach ($nom in 'Tuiles', 'TuilesStabilite') { $UI[$nom].Columns = if ($page -ge 780) { 4 } else { 2 } }
    $cote = if ($page -ge 740) { 2 } else { 1 }
    if ($UI.ListeProfils.Columns -ne $cote) {
        $UI.ListeProfils.Columns = $cote
        $Colonnes.Bureau.Bloc.Margin = if ($cote -eq 2) { '0,14,14,0' } else { '0,14,0,0' }
        $Colonnes.Jeu.Bloc.Margin = if ($cote -eq 2) { '14,14,0,0' } else { '0,14,0,0' }
    }
    foreach ($nom in 'NomBureau', 'NomJeu') { $UI[$nom].FontSize = if ($page -ge 650) { 25 } else { 20 } }
    if ($etroit -eq $script:MenuEtroit) { return }
    $script:MenuEtroit = $etroit
    $UI.Menu.Width = if ($etroit) { 64 } else { 224 }
    $UI.PetitsModes.Columns = if ($etroit) { 1 } else { 2 }
    $UI.TexteVersion.Visibility = if ($etroit) { 'Collapsed' } else { 'Visible' }
    foreach ($nom in $Pages.Keys) { [Windows.Controls.ToolTipService]::SetIsEnabled($UI[$nom], $etroit) }   # le nom de l'onglet au survol
}

function Update-PiedAccueil {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($nom in 'PetitBureau', 'PetitJeu', 'PlaceProfilBureau', 'PlaceProfilJeu') { $UI[$nom].IsEnabled = $libre }
}

function Connect-Accueil {
    foreach ($mode in 'Bureau', 'Jeu') {
        $MenusProfil[$mode] = New-Choix "Profil du mode $($NomsModes[$mode])" @(@{ Texte = ''; Valeur = '' }) '' $mode { param($m, $id) Select-Profil $m $id } ([double]::NaN)
        $UI["PlaceProfil$mode"].Child = $MenusProfil[$mode]
    }

    foreach ($nom in 'Souris', 'Ecrans', 'Batteries') { $UI["Tuile$nom"].Tag = "Onglet$nom" }
    $UI.TuileMaj.Tag = 'OngletMateriel'
    foreach ($nom in 'TuileSouris', 'TuileEcrans', 'TuileBatteries', 'TuileMaj') { $UI[$nom].Add_Click({ param($source) $UI[$source.Tag].IsChecked = $true }) }
    $Fenetre.Content.Add_SizeChanged({ Update-Menu })
    # De retour sur la fenêtre : la fréquence a pu être changée dans G HUB, une batterie s'être vidée.
    $Fenetre.Add_Activated({ if (([datetime]::Now - $script:LuAccueil).TotalSeconds -gt 5) { Read-Accueil } })
}

# Tant que la fenêtre est devant : une souris réveillée est vue en quelques secondes, les batteries sont relues chaque minute.
function Start-Veille {
    $script:Battements = 0
    $script:MinuteurVeille = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(4) }
    $script:MinuteurVeille.Add_Tick({
            if (-not $Fenetre.IsActive -or $script:Occupe -or $script:Essai) { return }
            $script:Battements++
            if ($script:EtatSouris -eq 'Absente' -and ($UI.OngletAccueil.IsChecked -or $UI.OngletSouris.IsChecked)) { Update-Souris; Update-TuileSouris }
            if ($script:Battements % 15 -eq 0 -and ($UI.OngletAccueil.IsChecked -or $UI.OngletBatteries.IsChecked)) { Read-Batteries }
        })
    $script:MinuteurVeille.Start()
}
