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
    $UI.DetailTuileSouris.Text = if ($s) { "$($s.Nom)$(if ($s.Dpi) { ", $($s.Dpi) DPI" })" } else { switch ($script:EtatSouris) { 'Ferme' { 'Clique pour le démarrer.' } 'SansGHub' { 'Marche avec les souris Logitech.' } 'Absente' { 'Bouge la souris pour la réveiller.' } 'Muette' { 'G HUB ne répond pas.' } default { '' } } }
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
        $bloc.FindName('Nom').Text = [Langue]::Lire($b.Nom)
        $bloc.FindName('Niveau').Text = "$($b.Pourcent) %"
        $bloc.FindName('Niveau').SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, (Get-TeinteBatterie $b))
        if ($b.Veille) { $bloc.Opacity = 0.55 }
        $bloc.ToolTip = "$([Langue]::Lire($b.Nom))`n$(Format-Mesure $b)"   # le nom est souvent coupé
        [void]$UI.PilesAccueil.Children.Add($bloc)
    }
    Set-Texte $UI.DetailTuileBatteries $(if ($null -eq $script:Batteries) { 'Lecture en cours...' } elseif ($script:ErreurBatteries) { $script:ErreurBatteries } elseif (-not $script:Batteries) { 'Aucun appareil sans fil trouvé.' } elseif ($script:Batteries.Count -gt 4) { "et $($script:Batteries.Count - 4) de plus" })
}

function Update-TuileMaj {
    $suivis = @(Get-SuivisMaj)
    $nouveaux = @($suivis | Where-Object { $_.Section -eq 'Dispo' } | ForEach-Object { $_.Nom })
    $rates = @($suivis | Where-Object { $_.Genre -in 'OptiMonor', 'Pilote', 'Revo' -and $_.Etat.Installee -and $_.Etat.Erreur } | ForEach-Object { $_.Nom })
    $UI.ValeurMaj.Text = if ($script:Recherche) { 'Recherche...' } elseif ($nouveaux.Count -gt 1) { "$($nouveaux.Count) disponibles" } elseif ($nouveaux) { '1 disponible' } elseif (-not $script:Maj) { 'Pas vérifié' } elseif ($rates) { 'À vérifier' } else { 'À jour' }
    $UI.DetailTuileMaj.Text = if ($nouveaux.Count -gt 3) { "$($nouveaux[0..1] -join ', ') et $($nouveaux.Count - 2) autres" } elseif ($nouveaux) { $nouveaux -join ', ' } elseif ($rates) { "Pas de réponse : $($rates -join ', ')" } elseif ($script:Maj.Date) { 'Vérifié le {0:dd/MM à HH:mm}' -f [datetime]::Parse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture) } else { 'Pilote graphique et logiciels' }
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
    if (-not $script:Maj) { Read-Maj; Update-OngletMaj }
    Open-Souris { Complete-Accueil }
    Open-Ecrans { Complete-Accueil }
    Read-Batteries
}

# Chaque lecture remet la page à jour dès qu'elle arrive.
function Complete-Accueil {
    if (-not $UI.OngletAccueil.IsChecked) { return }
    Update-Profils
    Update-Tuiles
    Update-CartesModes   # une valeur d'avant le jeu peut maintenant être remise (Test-Avant)
    if ($script:MaterielPc) { Update-LienPc }
}

# ----------------------------------------------------------- Menu de gauche ------

# Selon la taille de la fenêtre : menu complet ou seulement ses icônes, tuiles et profils côte à côte ou empilés.
function Update-Menu {
    $largeur = $UI.Racine.ActualWidth
    if ($largeur -le 0) { return }
    $basse = $UI.Racine.ActualHeight -lt 660
    $UI.BasMenu.Visibility = if ($basse) { 'Collapsed' } else { 'Visible' }   # la place va aux onglets
    $UI.Enseigne.Height = if ($basse) { 46 } else { 56 }
    $UI.Enseigne.Visibility = if ($UI.Racine.ActualHeight -lt 540) { 'Collapsed' } else { 'Visible' }   # très petit écran : le nom laisse sa place aux derniers onglets
    $etroit = $largeur -lt 1060
    $page = $largeur - $(if ($etroit) { 74 } else { 234 }) - 82   # sans les marges ni l'ascenseur
    foreach ($nom in 'Tuiles', 'TuilesStabilite') { $UI[$nom].Columns = if ($page -ge 780) { 4 } else { 2 } }
    $cote = if ($page -ge 740) { 2 } else { 1 }
    if ($UI.ListeProfils.Columns -ne $cote) {
        $UI.ListeProfils.Columns = $cote
        $Colonnes.Bureau.Bloc.Margin = if ($cote -eq 2) { '0,14,14,0' } else { '0,14,0,0' }
        $Colonnes.Jeu.Bloc.Margin = if ($cote -eq 2) { '14,14,0,0' } else { '0,14,0,0' }
    }
    foreach ($f in $Filtres.Values) { $f.Champ.Width = if ($page -ge 780) { 220 } elseif ($page -ge 660) { 170 } else { 140 } }
    foreach ($nom in 'NomBureau', 'NomJeu') { $UI[$nom].FontSize = if ($page -ge 650) { 25 } else { 20 } }
    foreach ($nom in 'TexteVersion', 'TexteMajApp') { $UI[$nom].Visibility = if ($etroit) { 'Collapsed' } else { 'Visible' } }
    $UI.IconeMajApp.Visibility = if ($etroit) { 'Visible' } else { 'Collapsed' }
    $UI.LigneVersion.HorizontalAlignment = if ($etroit) { 'Center' } else { 'Left' }
    if ($etroit -eq $script:MenuEtroit) { return }
    $script:MenuEtroit = $etroit
    $UI.Menu.Width = if ($etroit) { 64 } else { 224 }
    $UI.Nom.Visibility = if ($etroit) { 'Collapsed' } else { 'Visible' }
    $UI.Logo.Visibility = if ($etroit) { 'Visible' } else { 'Collapsed' }
    $UI.PetitsModes.Columns = if ($etroit) { 1 } else { 2 }
    foreach ($nom in 'TexteVu', 'FlecheVu') { $UI[$nom].Visibility = if ($etroit) { 'Collapsed' } else { 'Visible' } }   # du profil affiché, il ne reste que l'icône
    Update-PlaceRecherche $etroit
    foreach ($nom in $Pages.Keys) { [Windows.Controls.ToolTipService]::SetIsEnabled($UI[$nom], $etroit) }   # le nom de l'onglet au survol
}

# Les onglets se partagent la hauteur que le reste du menu leur laisse : ils doivent tous se voir, même dans une petite fenêtre.
function Update-HauteurOnglets {
    $place = $UI.DefilementMenu.ActualHeight
    if ($place -le 0) { return }
    $traits = @($UI.ListeOnglets.Children | Where-Object { $_.Uid -eq 'Separation' })
    $marge = if ($place -lt 370) { 0 } elseif ($place -lt 560) { 2 } else { 8 }
    foreach ($t in $traits) { $t.Margin = "12,$marge" }
    $nombre = @($UI.ListeOnglets.Children | Where-Object { $_ -is [Windows.Controls.RadioButton] -and $_.Visibility -eq 'Visible' }).Count
    $hauteur = [math]::Max(15, [math]::Min(38, [math]::Floor(($place - $traits.Count * (2 * $marge + 1)) / $nombre) - 2))
    foreach ($nom in $Pages.Keys) { $UI[$nom].Height = $hauteur }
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
    $UI.TuileMaj.Tag = 'OngletMaj'
    foreach ($nom in 'TuileSouris', 'TuileEcrans', 'TuileBatteries', 'TuileMaj') { $UI[$nom].Add_Click({ param($source) $UI[$source.Tag].IsChecked = $true }) }
    $UI.Racine.Add_SizeChanged({ Update-Menu })
    $UI.DefilementMenu.Add_SizeChanged({ Update-HauteurOnglets })
    # De retour sur la fenêtre : la fréquence a pu être changée dans G HUB, une batterie s'être vidée.
    $Fenetre.Add_Activated({ if ($script:Fluide -and ([datetime]::Now - $script:LuAccueil).TotalSeconds -gt 5) { Read-Accueil } })   # avant, Show-Accueil s'en charge
}

# Des données abîmées par un arrêt brusque du PC : dit une fois ce qui a été repris, ou perdu.
$NomsDonnees = @{ profils = 'tes profils'; suivi = 'l''état d''origine de tes réglages'; jeux = 'le profil choisi pour chaque jeu'; batteries = 'tes choix pour les logos'; conseils = 'le suivi de tes essais'; peripheriques = 'l''état d''origine de tes périphériques'; services = 'la liste des services coupés'; fps = 'tes mesures de FPS' }
function Get-TexteAbimes {
    $noms = @{ $true = @(); $false = @() }
    foreach ($a in $script:Abimes) { $nom = [IO.Path]::GetFileNameWithoutExtension($a.Fichier); $noms[$a.Repris] += $(if ($NomsDonnees[$nom]) { $NomsDonnees[$nom] } else { $nom }) }
    if ($noms[$true]) { "Le PC s'est sans doute arrêté au mauvais moment : la dernière copie a été reprise pour $(@($noms[$true] | Select-Object -Unique) -join ', ')." }
    if ($noms[$false]) { "Le PC s'est sans doute arrêté au mauvais moment, et une partie de tes données n'a pas pu être relue : $(@($noms[$false] | Select-Object -Unique) -join ', ')." }
}
function Show-Abimes { if ($script:Abimes) { Set-Statut (@(Get-TexteAbimes) -join ' '); $script:Abimes = @() } }

# Tant que la fenêtre est devant : une souris réveillée est vue en quelques secondes, les batteries sont relues chaque minute.
function Start-Veille {
    $script:Battements = 0
    $script:MinuteurVeille = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(4) }
    $script:MinuteurVeille.Add_Tick({
            if (-not $Fenetre.IsActive -or $script:Occupe -or $script:Essai) { return }
            $script:Battements++
            if ($script:EtatSouris -eq 'Absente' -and ($UI.OngletAccueil.IsChecked -or $UI.OngletSouris.IsChecked)) { Update-Souris; Update-TuileSouris; Update-CartesModes }
            if ($script:Battements % 15 -eq 0 -and ($UI.OngletAccueil.IsChecked -or $UI.OngletBatteries.IsChecked)) { Read-Batteries }
        })
    $script:MinuteurVeille.Start()
}
