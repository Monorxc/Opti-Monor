# Onglet Écrans : choisir la résolution (Resolutions.ps1), la fréquence et le HDR de chaque écran branché, quel que soit le PC.
# Chargé par Application.ps1. Indépendant du Mode Jeu, et sans droits administrateur.
# Une nouvelle fréquence ou résolution s'essaie 15 secondes : sans confirmation, l'ancienne revient toute seule.

$FichierEcrans = Join-Path $Donnees 'ecrans.json'   # fréquence habituelle de chaque écran
$DureeEssai = 15
$Cartes = [ordered]@{}        # Id de l'écran -> écran lu, titre, contrôles
$script:Habituelles = $null
$script:Essai = $null         # fréquence en attente de confirmation
$script:Changement = $null    # demande en cours auprès de Windows
$script:OrdreEcrans = @()     # Id des écrans, de gauche à droite comme sur le bureau
$script:Secondes = 0

# ------------------------------------------------------------ API Windows ------

# Le code qui parle à Windows est dans Lanceur\Affichage.cs.

# Les quatre seuls points de contact avec Windows : les tests les remplacent par de faux écrans.
function Read-Ecrans { [OptiMonor.Affichage]::Lire() }
# $Taille : la résolution à prendre en même temps ; vide, elle ne change pas.
function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives, [string]$Taille) {
    $largeur, $hauteur = Split-Resolution $Taille
    [OptiMonor.Affichage]::AppliquerAsync($Peripherique, $largeur, $hauteur, $Frequence, $Memoriser, $Tentatives)
}
function Start-Hdr([string]$Peripherique, [bool]$Actif) { [OptiMonor.Affichage]::ReglerHdrAsync($Peripherique, $Actif) }
function Set-FrequenceDirecte([string]$Peripherique, [int]$Frequence, [string]$Taille) { $largeur, $hauteur = Split-Resolution $Taille; [void][OptiMonor.Affichage]::Appliquer($Peripherique, $largeur, $hauteur, $Frequence, $false) }

# -------------------------------------------------- Fréquences habituelles ------

function Read-Habituelles {
    # Fichier absent ou abîmé : on repart des fréquences actuelles.
    try { ConvertTo-Table (Get-Content -LiteralPath $FichierEcrans -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json) } catch { @{} }
}

function Set-Habituelle([string]$Id, [int]$Frequence) {
    $script:Habituelles[$Id] = $Frequence
    Write-Json $FichierEcrans $script:Habituelles
}

# ----------------------------------------------------------------- Cartes ------

$ModeleCarte = @'
<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
      Margin="0,14,20,0" VerticalAlignment="Top" HorizontalAlignment="Center">
  <Grid.RowDefinitions>
    <RowDefinition Height="Auto"/><RowDefinition Height="Auto" SharedSizeGroup="Frequences"/>
    <RowDefinition Height="Auto" SharedSizeGroup="Dessin"/><RowDefinition Height="Auto"/>
  </Grid.RowDefinitions>
  <TextBlock x:Name="Titre" FontFamily="Bahnschrift, Segoe UI" FontSize="20" Margin="0,0,0,10"/>
  <WrapPanel x:Name="Frequences" Grid.Row="1" Margin="0,0,-8,8"/>
  <!-- Le dessin garde les proportions du vrai écran : large, ultra-large ou vertical. -->
  <StackPanel Grid.Row="2" VerticalAlignment="Bottom" HorizontalAlignment="Center">
    <Border x:Name="Cadre" Background="{DynamicResource Trait}" CornerRadius="7" Padding="6" HorizontalAlignment="Center">
      <Border x:Name="Dalle" Background="{DynamicResource Dalle}" CornerRadius="2">
        <Viewbox x:Name="Image" StretchDirection="DownOnly" Margin="8">
          <StackPanel Orientation="Horizontal">
            <TextBlock x:Name="Nombre" FontFamily="Bahnschrift, Segoe UI" FontSize="56"/>
            <TextBlock Text="Hz" FontSize="20" VerticalAlignment="Bottom" Margin="8,0,0,10" Foreground="{DynamicResource Discret}"/>
          </StackPanel>
        </Viewbox>
      </Border>
    </Border>
    <Rectangle Width="34" Height="12" Fill="{DynamicResource Trait}" HorizontalAlignment="Center"/>
    <Rectangle Width="104" Height="5" RadiusX="2.5" RadiusY="2.5" Fill="{DynamicResource Trait}" HorizontalAlignment="Center"/>
  </StackPanel>
  <StackPanel Grid.Row="3" Margin="0,12,0,0">
    <TextBlock x:Name="Nom" FontWeight="SemiBold" TextAlignment="Center" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Resolution" FontSize="13" TextAlignment="Center" Margin="0,2,0,0" Foreground="{DynamicResource Discret}"/>
    <Border x:Name="PlaceTaille" Margin="0,8,0,4" HorizontalAlignment="Center"/>
    <StackPanel Orientation="Horizontal" HorizontalAlignment="Center" Height="28">
      <TextBlock x:Name="Habituelle" FontSize="13" VerticalAlignment="Center" Foreground="{DynamicResource Discret}"/>
      <Button x:Name="LienHabituelle" Style="{DynamicResource Lien}" Content="En faire l'habituelle" Margin="12,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
    <StackPanel Orientation="Horizontal" HorizontalAlignment="Center" Margin="0,8,0,0" Height="28">
      <TextBlock x:Name="TexteHdr" VerticalAlignment="Center"/>
      <ToggleButton x:Name="Hdr" Style="{DynamicResource Bascule}" Foreground="{DynamicResource Discret}" Margin="12,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </StackPanel>
</Grid>
'@

function Get-TitreEcran([int]$Index) {
    $rangs = 'First', 'Second', 'Third', 'Fourth', 'Fifth', 'Sixth'
    if ($Index -lt $rangs.Count) { "$($rangs[$Index]) screen" } else { "Screen $($Index + 1)" }
}

function New-Carte($Ecran, [string]$Titre) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleCarte)
    $c = @{ Ecran = $null; Titre = $Titre; Bloc = $bloc; Attente = $false }
    foreach ($nom in 'Frequences', 'Cadre', 'Dalle', 'Image', 'Nombre', 'Nom', 'Resolution', 'Habituelle', 'LienHabituelle', 'TexteHdr', 'Hdr') { $c[$nom] = $bloc.FindName($nom) }
    $bloc.FindName('Titre').Text = $Titre
    $c.Taille = New-MenuResolution $Ecran $Titre
    $bloc.FindName('PlaceTaille').Child = $c.Taille
    $c.LienHabituelle.Tag = $Ecran.Id
    $c.LienHabituelle.Add_Click({ param($source)
            $carte = $Cartes[[string]$source.Tag]
            if (-not (Test-VueActive)) {   # « Retirer de ce profil »
                foreach ($partie in 'Resolution', 'Frequence', 'Hdr') { Set-EnAttente $partie $carte.Ecran.Id (Get-NomPartie $carte $partie) $null $null $carte.Titre }
                return Update-Carte $carte
            }
            Set-Habituelle $carte.Ecran.Id $carte.Ecran.Frequence
            Update-Carte $carte
            Update-Pied
            Set-Statut "$($carte.Titre) : $($carte.Ecran.Frequence) Hz est maintenant la fréquence habituelle."
        })
    $c.Hdr.Tag = $Ecran.Id
    [Windows.Automation.AutomationProperties]::SetName($c.Hdr, "HDR, $Titre")
    $c.Hdr.Add_Checked({ param($source) if (-not $script:Affichage) { Select-Hdr $source.Tag $true } })
    $c.Hdr.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-Hdr $source.Tag $false } })
    $c
}

# Montre l'état de l'écran, ou ce que retient le profil affiché s'il n'est pas actif (Vue.ps1).
function Update-Carte($c) {
    $e = $c.Ecran
    $actif = Test-VueActive
    $frequence = Get-ValeurVue Frequence $e.Id $e.Frequence
    $hdr = Get-ValeurVue Hdr $e.Id ([bool]$e.Hdr)
    $ici = Get-ResolutionEcran $e
    $taille = Get-ValeurVue Resolution $e.Id $ici
    $proposees = if ($taille) { Get-FrequencesResolution $e $taille }   # celles de la résolution choisie
    if (-not $proposees) { $proposees = $e.Frequences }
    if ("$($c.Frequences.Children | ForEach-Object { $_.Tag.Frequence })" -ne "$proposees") {
        $c.Frequences.Children.Clear()
        foreach ($f in $proposees) {
            $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = "$f Hz"; Tag = @{ Id = $e.Id; Frequence = $f }; Style = $Fenetre.FindResource('Frequence') }
            # Checked/Unchecked plutôt que Click : marche aussi avec un lecteur d'écran, comme les interrupteurs.
            $bouton.Add_Checked({ param($source) if (-not $script:Affichage) { Select-Frequence $source.Tag.Id $source.Tag.Frequence } })
            $bouton.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-Frequence $source.Tag.Id $source.Tag.Frequence } })
            [void]$c.Frequences.Children.Add($bouton)
        }
    }
    $script:Affichage = $true   # changement fait par le programme, pas par un clic
    foreach ($bouton in $c.Frequences.Children) { $bouton.IsChecked = $bouton.Tag.Frequence -eq $frequence }
    $c.Hdr.IsChecked = $hdr
    $script:Affichage = $false
    Update-MenuResolution $c $taille
    $c.Hdr.Visibility = if ($e.HdrPossible) { 'Visible' } else { 'Collapsed' }
    $c.TexteHdr.Text = if (-not $e.HdrPossible) { 'Pas de HDR sur cet écran' } elseif ($null -eq $hdr) { 'HDR : pas dans ce profil' } else { 'HDR' }
    $c.TexteHdr.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($e.HdrPossible) { 'Texte' } else { 'Discret' }))

    $nombre = if ($frequence) { "$frequence" } else { '–' }
    if ($c.Nombre.Text -and $c.Nombre.Text -ne $nombre -and [Windows.SystemParameters]::ClientAreaAnimation) {
        $c.Image.BeginAnimation([Windows.UIElement]::OpacityProperty, [Windows.Media.Animation.DoubleAnimation]::new(0, 1, [Windows.Duration]::new([timespan]::FromMilliseconds(350))))
    }
    $c.Nombre.Text = $nombre
    $c.Image.Visibility = if ($c.Attente) { 'Hidden' } else { 'Visible' }
    $enEssai = $script:Essai -and $script:Essai.Id -eq $e.Id
    $c.Cadre.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, $(if ($enEssai) { 'Accent' } else { 'Trait' }))

    $c.Nom.Text = $e.Nom
    $c.Resolution.Text = if ($e.Principal) { 'Écran principal' } else { '' }
    $habituelle = $script:Habituelles[$e.Id]
    $c.Habituelle.Text = if (-not $actif) { if ($frequence) { '' } else { 'Pas dans ce profil' } } elseif ($taille -ne $ici) { "Encore en $(Format-ModeEcran $ici $e.Frequence) pour l'instant" } elseif ($frequence -ne $e.Frequence) { "Encore à $($e.Frequence) Hz pour l'instant" } elseif ($e.Frequence -eq $habituelle) { 'Fréquence habituelle' } else { "Habituelle : $habituelle Hz" }
    $c.LienHabituelle.Content = if ($actif) { 'En faire l''habituelle' } else { 'Retirer de ce profil' }
    $c.LienHabituelle.Margin = if ($c.Habituelle.Text) { '12,0,0,0' } else { '0' }
    $lien = if ($actif) { $taille -eq $ici -and $frequence -eq $e.Frequence -and $e.Frequence -ne $habituelle -and -not $script:Essai } else { $frequence -or $taille -or $null -ne $hdr }
    $c.LienHabituelle.Visibility = if ($lien) { 'Visible' } else { 'Collapsed' }
}

# Range les écrans comme sur le bureau : l'écran principal au milieu, les autres à sa gauche ou à sa droite.
# Renvoie leurs Id de gauche à droite, et combien de places laisser vides pour que le principal soit au centre.
function Get-Placement($Ecrans) {
    $principal = $Ecrans | Where-Object { $_.Principal } | Select-Object -First 1
    if (-not $principal) { $principal = $Ecrans | Select-Object -First 1 }
    $centre = { param($e) $e.X + $e.Largeur / 2 }
    $gauche = @($Ecrans | Where-Object { $_.Id -ne $principal.Id -and (& $centre $_) -lt (& $centre $principal) } | Sort-Object X, Y)
    $droite = @($Ecrans | Where-Object { $_.Id -ne $principal.Id -and (& $centre $_) -ge (& $centre $principal) } | Sort-Object X, Y)
    $cote = [math]::Max($gauche.Count, $droite.Count)
    @{ Ordre = @(@($gauche) + @($principal) + @($droite) | Where-Object { $_ } | ForEach-Object { $_.Id }); Vides = $cote - $gauche.Count; Colonnes = 2 * $cote + 1 }
}

# Relit les écrans branchés, ou montre ceux qui viennent d'être lus. Le principal porte le numéro 1, les autres suivent de gauche à droite.
function Update-Ecrans($Lus) {
    if ($null -eq $Lus) { Stop-Lectures Read-EcransApart; $Lus = @(Read-Ecrans) }
    $ecrans = @($Lus | Sort-Object @{ Expression = { -not $_.Principal } }, X, Y)
    foreach ($e in $ecrans) {
        # Dossier en lecture seule (clé USB protégée...) : le choix vaut quand même jusqu'à la fermeture.
        if (-not $script:Habituelles.ContainsKey($e.Id)) { try { Set-Habituelle $e.Id $e.Frequence } catch { } }
    }

    $placement = Get-Placement $ecrans
    if (($ecrans.Id -join '|') -ne ($Cartes.Keys -join '|') -or ($placement.Ordre -join '|') -ne ($script:OrdreEcrans -join '|')) {
        $Cartes.Clear()
        $UI.ListeEcrans.Children.Clear()
        for ($i = 0; $i -lt $ecrans.Count; $i++) {
            $c = New-Carte $ecrans[$i] (Get-TitreEcran $i)
            $Cartes[$ecrans[$i].Id] = $c
        }
        foreach ($id in $placement.Ordre) { [void]$UI.ListeEcrans.Children.Add($Cartes[$id].Bloc) }
    }
    $script:OrdreEcrans = $placement.Ordre
    $script:Placement = $placement
    foreach ($e in $ecrans) { $Cartes[$e.Id].Ecran = $e; Update-Carte $Cartes[$e.Id] }
    $UI.AucunEcran.Visibility = if ($ecrans) { 'Collapsed' } else { 'Visible' }
    Update-TailleCartes
    if ($UI.OngletAccueil.IsChecked) { Update-TuileEcrans }   # écran branché, ou fréquence changée ailleurs
    Update-Pied
}

# Autant de cartes côte à côte que la fenêtre le permet, et des dessins à la bonne taille.
function Update-TailleCartes {
    $largeur = $UI.ListeEcrans.ActualWidth
    if (-not $Cartes.Count -or $largeur -le 0) { return }
    # Le principal au centre si la place le permet, sinon côte à côte dans le même ordre.
    $centre = $largeur / $script:Placement.Colonnes -ge 270
    $colonnes = if ($centre) { $script:Placement.Colonnes } else { [math]::Max(1, [math]::Min($Cartes.Count, [math]::Floor($largeur / 290))) }
    $UI.ListeEcrans.FirstColumn = 0   # doit toujours rester plus petit que Columns
    $UI.ListeEcrans.Columns = $colonnes
    if ($centre) { $UI.ListeEcrans.FirstColumn = $script:Placement.Vides }
    $carte = [math]::Min(400, $largeur / $colonnes - 20)
    $max = [math]::Min(320, $carte - 20)
    foreach ($c in $Cartes.Values) {
        $c.Bloc.Width = $carte
        $l, $h = Split-Resolution $c.Ecran.Native   # la forme de l'écran ne change pas avec la résolution
        if (-not $l) { $l, $h = $c.Ecran.Largeur, $c.Ecran.Hauteur }
        $echelle = [math]::Min($max / $l, $max * 9 / 16 / $h)
        $c.Dalle.Width = $l * $echelle
        $c.Dalle.Height = $h * $echelle
    }
}

# ------------------------------------------------------- Changer et essayer ------

# Demande le changement sans figer la fenêtre, puis appelle $Ensuite avec l'erreur éventuelle.
function Start-Changement([string]$Id, [string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [scriptblock]$Ensuite, [int]$Tentatives = 1, [string]$Taille) {
    Wait-Changement $Id { Start-Frequence $Peripherique $Frequence $Memoriser $Tentatives $Taille } $Ensuite
}
function Start-ChangementHdr([string]$Id, [string]$Peripherique, [bool]$Actif, [scriptblock]$Ensuite) { Wait-Changement $Id { Start-Hdr $Peripherique $Actif } $Ensuite }

function Wait-Changement([string]$Id, [scriptblock]$Demande, [scriptblock]$Ensuite) {
    $script:Occupe = $true
    if ($Cartes[$Id]) { $Cartes[$Id].Attente = $true; Update-Carte $Cartes[$Id] }
    Update-Pied
    if ('Cadre' -as [type]) { [Cadre]::Retenir() }   # dans un écran devenu plus petit, la fenêtre devra se faire plus petite aussi
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(100) }
    $script:Changement = @{ Id = $Id; Tache = (& $Demande); Ensuite = $Ensuite; Minuteur = $minuteur }
    $minuteur.Add_Tick({
            $fini = $script:Changement
            if (-not $fini.Tache.IsCompleted) { return }
            $fini.Minuteur.Stop()
            $script:Occupe = $false
            if ('Cadre' -as [type]) { [Cadre]::Ranger() }
            $erreur = if ($fini.Tache.IsFaulted) { $fini.Tache.Exception.InnerException.Message } else { $fini.Tache.Result }
            if ($Cartes[$fini.Id]) { $Cartes[$fini.Id].Attente = $false }
            & $fini.Ensuite $erreur
            Update-Ecrans
        })
    $minuteur.Start()
}

# Un clic prépare le changement : « Appliquer les paramètres » le fera (Vue.ps1).
function Get-NomPartie($Carte, [string]$Partie) { "$($Carte.Titre)$(@{ Hdr = ', HDR'; Resolution = ', résolution' }[$Partie])" }
function Select-Frequence([string]$Id, [int]$Frequence) {
    $c = $Cartes[$Id]
    if (-not $script:Occupe -and -not $script:Essai) { Switch-EnAttente Frequence $Id $c.Titre $Frequence $c.Ecran.Frequence $c.Titre; Update-FrequenceSuivie $c }
    Update-Carte $c
}
function Select-Hdr([string]$Id, [bool]$Actif) {
    $c = $Cartes[$Id]
    if ($null -eq (Get-ValeurVue Hdr $Id ([bool]$c.Ecran.Hdr))) { $Actif = $true }   # pas dans le profil affiché : le premier clic propose de l'activer
    if (-not $script:Occupe -and -not $script:Essai) { Set-EnAttente Hdr $Id (Get-NomPartie $c Hdr) $Actif ([bool]$c.Ecran.Hdr) $c.Titre }
    Update-Carte $c
}

# Essaie une fréquence, et une résolution si $Taille est donnée : sans confirmation, les anciennes reviennent toutes seules. $Ensuite reçoit ce qui a empêché de les garder, ou rien.
function Start-Essai([string]$Id, [int]$Frequence, [scriptblock]$Ensuite, [string]$Taille) {
    $c = $Cartes[$Id]
    $ici = if ($Taille) { Get-ResolutionEcran $c.Ecran }
    $script:Demande = @{
        Id = $Id; Peripherique = $c.Ecran.Peripherique; Titre = $c.Titre; Ensuite = $Ensuite
        Ancienne = $c.Ecran.Frequence; AncienneTaille = "$ici"; Avant = Format-ModeEcran $ici $c.Ecran.Frequence
        Nouvelle = $Frequence; NouvelleTaille = $Taille; Apres = Format-ModeEcran $Taille $Frequence
    }
    Start-Changement $Id $c.Ecran.Peripherique $Frequence $false {
        param($erreur)
        if ($erreur) { return & $script:Demande.Ensuite $erreur }
        $script:Essai = $script:Demande
        $script:Secondes = $DureeEssai
        Set-Statut "Garder $($script:Essai.Apres) sur $($script:Essai.Titre) ?"
        $MinuteurEssai.Start()
        Update-Pied
        [void]$UI.BoutonRevenir.Focus()
    } -Taille $Taille
}

$MinuteurEssai = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(1) }
$MinuteurEssai.Add_Tick({
        $script:Secondes--
        if ($script:Secondes -le 0) { Undo-Essai } else { Update-PiedEcrans }
    })

# $Raison : ce qui a empêché de garder le nouveau mode, s'il y a lieu.
function Undo-Essai([string]$Raison) {
    if (-not $script:Essai -or $script:Occupe) { return }
    $MinuteurEssai.Stop()
    $script:Essai.Raison = $Raison
    Start-Changement $script:Essai.Id $script:Essai.Peripherique $script:Essai.Ancienne $false {
        param($erreur)
        $e = $script:Essai
        $script:Essai = $null
        $retour = if ($erreur) { "retour à $($e.Avant) impossible : $erreur" } else { "retour à $($e.Avant)." }
        & $e.Ensuite $(if ($e.Raison) { "$($e.Raison.TrimEnd('.')), $retour" } else { $retour })
    } -Tentatives 4 -Taille $script:Essai.AncienneTaille
}

function Save-Essai {
    if (-not $script:Essai -or $script:Occupe) { return }
    $MinuteurEssai.Stop()
    Start-Changement $script:Essai.Id $script:Essai.Peripherique $script:Essai.Nouvelle $true {
        param($erreur)
        if ($erreur) { return Undo-Essai $erreur }   # Windows ne veut pas le garder : ne pas rester entre les deux
        $e = $script:Essai
        $script:Essai = $null
        & $e.Ensuite
    } -Taille $script:Essai.NouvelleTaille
}

# Dans une autre résolution, la fréquence habituelle n'existe pas forcément : rien à remettre alors.
function Get-EcransChanges { @($Cartes.Values | Where-Object { $h = $script:Habituelles[$_.Ecran.Id]; $_.Ecran.Frequence -ne $h -and @($_.Ecran.Frequences | Where-Object { [math]::Abs($_ - $h) -le 1 }) }) }

# Remet chaque écran à sa fréquence habituelle, l'un après l'autre.
function Restore-Habituelles {
    if ($script:Occupe -or $script:Essai) { return }
    foreach ($id in $Cartes.Keys) { $ChoixEnAttente.Remove("Frequence $id") }
    $script:ARemettre = [Collections.Queue]::new(@(Get-EcransChanges | ForEach-Object { $_.Ecran.Id }))
    $script:ErreursRetour = @()
    Start-RetourSuivant
}

function Start-RetourSuivant {
    if (-not $script:ARemettre.Count) {
        return Set-Statut $(if ($script:ErreursRetour) { $script:ErreursRetour -join ' ' } else { 'Tes écrans sont à leur fréquence habituelle.' })
    }
    $script:EnRetour = $Cartes[$script:ARemettre.Dequeue()]
    if (-not $script:EnRetour) { return Start-RetourSuivant }   # débranché entre-temps
    $e = $script:EnRetour.Ecran
    Start-Changement $e.Id $e.Peripherique $script:Habituelles[$e.Id] $true {
        param($erreur)
        if ($erreur) { $script:ErreursRetour += "$($script:EnRetour.Titre) : $erreur" }
        Start-RetourSuivant
    }
}

# ------------------------------------------------------------ Onglet et pied ------

# Appelé par Update-Pied : pendant un essai, le pied ne propose que garder ou revenir.
function Update-PiedEcrans {
    $e = $script:Essai
    $UI.ChoixEssai.Visibility = if ($e) { 'Visible' } else { 'Collapsed' }
    $UI.Decompte.Visibility = $UI.ChoixEssai.Visibility
    if ($e) {
        $UI.Decompte.Text = "Retour à $($e.Avant) dans $([math]::Max(0, $script:Secondes)) s"
        $UI.BoutonRevenir.Content = "Revenir à $($e.Avant)"
        $UI.BoutonGarder.Content = "Garder $($e.Apres)"
    }
    $libre = -not $script:Occupe
    $UI.BoutonRevenir.IsEnabled = $libre
    $UI.BoutonGarder.IsEnabled = $libre
    $UI.ListeEcrans.IsEnabled = $libre -and -not $e
    $UI.BoutonHabituel.IsEnabled = $libre -and -not $e -and @(Get-EcransChanges).Count
    $UI.BoutonHabituel.Visibility = if (Test-VueActive) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonHabituel.Content = if ($Cartes.Count) { "Remettre l'habituel ($(($script:OrdreEcrans | ForEach-Object { $script:Habituelles[$_] }) -join ' / ') Hz)" } else { "Remettre l'habituel" }
}

function Initialize-Affichage {
    if ('OptiMonor.Affichage' -as [type]) { return }
    $refs = 'System.Core', [Windows.Interop.HwndSource].Assembly.Location, [Windows.Threading.Dispatcher].Assembly.Location
    Add-Type -LiteralPath (Join-Path $PSScriptRoot 'Lanceur\Affichage.cs'), (Join-Path $PSScriptRoot 'Lanceur\Langue.cs') -ReferencedAssemblies $refs   # seulement hors de l'application
}
function Read-EcransApart { Initialize-Affichage; Read-Ecrans }

# À la première lecture : la fenêtre sera prévenue quand un écran change.
function Connect-Affichage {
    if ($null -eq $script:Habituelles) {
        Initialize-Affichage
        $poignee = [Windows.Interop.WindowInteropHelper]::new($Fenetre).Handle
        if ($poignee -ne [IntPtr]::Zero) { [OptiMonor.Affichage]::Surveiller($poignee, [Action] { if (-not $script:Occupe) { Update-Ecrans } }) }
        $script:Habituelles = Read-Habituelles
    }
}

# Les écrans ne sont lus qu'à la première ouverture de l'onglet, pour ne pas ralentir le démarrage.
function Show-Ecrans { Connect-Affichage; Update-Ecrans }

# Pareil, sans attendre : les cartes déjà là restent affichées pendant la lecture. $Ensuite : ce qui dépend des écrans.
function Open-Ecrans([scriptblock]$Ensuite) {
    $script:SuiteEcrans = $Ensuite
    Read-Apart Read-EcransApart { param($lecture)
        if ($lecture.Erreur) { throw $lecture.Erreur }
        if ($script:Changement -and $script:Occupe) { return }   # un changement est en cours : il relira tout à la fin
        Connect-Affichage
        Update-Ecrans $lecture.Lu
        if ($script:SuiteEcrans) { & $script:SuiteEcrans }
    }
}

# Fenêtre fermée pendant un essai : on remet l'ancien réglage avant de partir.
function Close-Ecrans {
    $MinuteurEssai.Stop()
    if ($script:Essai) { Set-FrequenceDirecte $script:Essai.Peripherique $script:Essai.Ancienne $script:Essai.AncienneTaille }
}

function Connect-Ecrans {
    $UI.BoutonHabituel.Add_Click({ Restore-Habituelles })
    $UI.BoutonRevenir.Add_Click({ Undo-Essai })
    $UI.BoutonGarder.Add_Click({ Save-Essai })
    $UI.ListeEcrans.Add_SizeChanged({ Update-TailleCartes })
    $Fenetre.Add_PreviewKeyDown({ param($source, $e) if ($e.Key -eq 'Escape' -and $script:Essai) { $e.Handled = $true; Undo-Essai } })
}
