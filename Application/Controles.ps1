# Éléments communs aux onglets : une ligne, un menu déroulant, un interrupteur, et la petite fenêtre « avant → après ».
# Chargé par Application.ps1.

$ModeleLigne = @'
<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        BorderBrush="{DynamicResource Trait}" BorderThickness="0,1,0,0" Padding="0,12,0,13">
  <DockPanel x:Name="Contenu">
    <TextBlock x:Name="Icone" DockPanel.Dock="Left" Style="{DynamicResource Icone}" FontSize="20" Width="38" Visibility="Collapsed"/>
    <StackPanel x:Name="Droite" DockPanel.Dock="Right" VerticalAlignment="Center" Margin="20,0,0,0"/>
    <StackPanel VerticalAlignment="Center">
      <TextBlock x:Name="Titre" FontWeight="SemiBold" TextWrapping="Wrap"/>
      <TextBlock x:Name="Detail" FontSize="13" TextWrapping="Wrap" Foreground="{DynamicResource Discret}" Margin="0,2,0,0"/>
    </StackPanel>
  </DockPanel>
</Border>
'@

# $Controles : ce qui va à droite de la ligne. Côte à côte avec -Horizontal, sinon l'un sous l'autre.
function New-Ligne([string]$Titre, [string]$Detail, $Controles, [switch]$Horizontal) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleLigne)
    $bloc.Uid = 'Ligne'   # pour la recherche
    $ligne = @{ Bloc = $bloc; Titre = $bloc.FindName('Titre'); Detail = $bloc.FindName('Detail'); Droite = $bloc.FindName('Droite') }
    $ligne.Titre.Text = $Titre
    Set-Detail $ligne $Detail
    if ($Horizontal) { $ligne.Droite.Orientation = 'Horizontal' }
    foreach ($c in $Controles) {
        if (-not $c) { continue }
        if ($ligne.Droite.Children.Count) { $c.Margin = if ($Horizontal) { '8,0,0,0' } else { '0,6,0,0' } }
        [void]$ligne.Droite.Children.Add($c)
    }
    $ligne
}

function Set-Icone($Ligne, [string]$Icone, [string]$Couleur) {
    $bloc = $Ligne.Bloc.FindName('Icone')
    Set-Texte $bloc $Icone
    $bloc.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $Couleur)
}

# Le dessin d'un appareil en trait lumineux, le même que dans la barre des tâches. $Type : souris, clavier, casque, manette, autre. $Teinte : un pinceau d'Interface.xaml.
function New-Forme([string]$Type, [double]$Taille, [string]$Teinte, [string]$Marge = '0') {
    $forme = [Windows.Controls.Grid]@{ Width = 24; Height = 24; Margin = $Marge; VerticalAlignment = 'Center'; LayoutTransform = [Windows.Media.ScaleTransform]::new($Taille / 24, $Taille / 24) }
    # Un voile à l'intérieur (pas dans l'arceau du casque, qui est ouvert), puis le tracé, puis ce qui est rempli.
    foreach ($partie in $(if ($Type -ne 'casque') { 'Voile' }), 'Trait', 'Plein') {
        $cle = if ($partie -eq 'Voile') { "Trait-$Type" } else { "$partie-$Type" }
        if (-not $partie -or -not $Fenetre.Resources.Contains($cle)) { continue }
        $dessin = [Windows.Shapes.Path]@{ StrokeThickness = 1.65; StrokeLineJoin = 'Round'; StrokeStartLineCap = 'Round'; StrokeEndLineCap = 'Round'; Tag = $partie }
        if ($partie -eq 'Voile') { $dessin.Opacity = 0.14 }
        $dessin.SetResourceReference([Windows.Shapes.Path]::DataProperty, $cle)
        $dessin.SetResourceReference($(if ($partie -eq 'Trait') { [Windows.Shapes.Shape]::StrokeProperty } else { [Windows.Shapes.Shape]::FillProperty }), $Teinte)
        [void]$forme.Children.Add($dessin)
    }
    $forme.Effect = [Windows.Media.Effects.DropShadowEffect]@{ ShadowDepth = 0; BlurRadius = 9; Color = $Fenetre.FindResource($Teinte).Color }
    $forme
}

function Set-Detail($Ligne, [string]$Texte, [switch]$Alerte) {
    $Ligne.Detail.Text = $Texte
    $Ligne.Detail.Visibility = if ($Texte) { 'Visible' } else { 'Collapsed' }
    $Ligne.Detail.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Alerte) { 'Alerte' } else { 'Discret' }))
}

# Une ligne complète : nom, explication, état, interrupteur. $Action reçoit ($Tag, $true ou $false). Sans action, pas d'interrupteur.
$ModeleRangee = @'
<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        BorderBrush="{DynamicResource Trait}" BorderThickness="0,1,0,0">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="190"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <Border x:Name="Marque" Width="3" HorizontalAlignment="Left" Margin="-12,10,0,10" CornerRadius="1.5" Background="{DynamicResource Accent}" Visibility="Hidden"/>
    <StackPanel Margin="0,12,20,13">
      <TextBlock x:Name="Nom" FontWeight="SemiBold" TextWrapping="Wrap"/>
      <TextBlock x:Name="Description" Foreground="{DynamicResource Discret}" FontSize="13" TextWrapping="Wrap" Margin="0,2,0,0"/>
    </StackPanel>
    <StackPanel Grid.Column="1" VerticalAlignment="Center" Margin="0,0,16,0">
      <TextBlock x:Name="Etat" TextAlignment="Right" FontSize="13" TextWrapping="Wrap"/>
      <TextBlock x:Name="Conseil" TextAlignment="Right" FontSize="12" Foreground="{DynamicResource Discret}"/>
    </StackPanel>
    <ToggleButton x:Name="Bascule" Grid.Column="2" Style="{DynamicResource Bascule}" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@

function New-Rangee([string]$Nom, [string]$Description, $Tag, [scriptblock]$Action) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleRangee)
    $bloc.Uid = 'Ligne'   # pour la recherche
    $c = @{ Bloc = $bloc; Lu = $null; Voulu = $null; Attente = $false }
    foreach ($n in 'Marque', 'Nom', 'Description', 'Etat', 'Conseil', 'Bascule') { $c[$n] = $bloc.FindName($n) }
    $c.Nom.Text = $Nom
    $c.Description.Text = $Description
    foreach ($n in 'Etat', 'Conseil') { Set-Texte $c[$n] '' }
    $c.Bascule.Tag = @{ Donnee = $Tag; Action = $Action }
    if (-not $Action) { $c.Bascule.Visibility = 'Hidden' }   # garde sa place, pour que les textes restent alignés
    [Windows.Automation.AutomationProperties]::SetName($c.Bascule, $Nom)
    # Checked/Unchecked plutôt que Click : marche aussi au clavier et avec un lecteur d'écran.
    $c.Bascule.Add_Checked({ param($source) if (-not $script:Affichage) { Invoke-Apres $source.Tag.Action @($source.Tag.Donnee, $true) } })
    $c.Bascule.Add_Unchecked({ param($source) if (-not $script:Affichage) { Invoke-Apres $source.Tag.Action @($source.Tag.Donnee, $false) } })
    $c
}

# Un texte vide ne prend pas de place.
function Set-Texte($Bloc, [string]$Texte) {
    if ($Bloc.Text -cne $Texte) { $Bloc.Text = $Texte }
    $Bloc.Visibility = if ($Texte) { 'Visible' } else { 'Collapsed' }
}

# Range des lignes déjà créées : un titre et un cadre par partie, avec des sous-titres s'il en faut. Une partie vide ne se montre pas.
# $Parties : @{ Nom; Groupes = @(@{ Nom; Cles }) }. Rien ne bouge tant que l'ordre est le même : une ligne ne saute pas sous la souris.
function Set-Parties($Panneau, $Parties, $Lignes) {
    $ordre = @($Parties | ForEach-Object { $_.Nom; $_.Groupes | ForEach-Object { $_.Nom; $_.Cles } }) -join '|'
    if ($Panneau.Tag -ceq $ordre) { return }
    $Panneau.Tag = $ordre
    foreach ($e in $Panneau.Children) { if ($e -is [Windows.Controls.Border]) { $e.Child.Children.Clear() } }
    $Panneau.Children.Clear()
    foreach ($p in $Parties) {
        $nombre = @($p.Groupes | ForEach-Object { $_.Cles } | Where-Object { $_ }).Count
        if (-not $nombre) { continue }
        $liste = [Windows.Controls.StackPanel]@{ Style = $Fenetre.FindResource('Liste') }
        foreach ($g in $p.Groupes) {
            if (-not $g.Cles) { continue }
            if ($g.Nom) { [void]$liste.Children.Add([Windows.Controls.TextBlock]@{ Text = $g.Nom; Style = $Fenetre.FindResource('SousTitre') }) }
            foreach ($cle in $g.Cles) { [void]$liste.Children.Add($Lignes[$cle].Bloc) }
        }
        [void]$Panneau.Children.Add([Windows.Controls.TextBlock]@{ Text = "$($p.Nom) ($nombre)"; Style = $Fenetre.FindResource('TitreBloc'); Uid = 'Partie' })
        [void]$Panneau.Children.Add([Windows.Controls.Border]@{ Child = $liste; Style = $Fenetre.FindResource('Bloc') })
    }
}

# Met une liste à jour sans la reconstruire. L'ordre ne change que si une ligne arrive ou part : rien ne saute sous la souris.
function Sync-Lignes($Panneau, $Lignes, $Elements, [scriptblock]$Creer, [scriptblock]$Remplir) {
    $cles = @($Elements | ForEach-Object { $_.Cle })
    if ($cles.Count -ne $Lignes.Count -or @($cles | Where-Object { -not $Lignes.Contains($_) }).Count) {
        foreach ($c in @($Lignes.Keys)) { if ($c -notin $cles) { $Lignes.Remove($c) } }
        foreach ($e in $Elements) { if (-not $Lignes.Contains($e.Cle)) { $Lignes[$e.Cle] = & $Creer $e } }
        $Panneau.Children.Clear()
        foreach ($c in $cles) { [void]$Panneau.Children.Add($Lignes[$c].Bloc) }
    }
    foreach ($e in $Elements) { & $Remplir $Lignes[$e.Cle] $e }
}

# Menu déroulant. $Action reçoit ($Tag, valeur choisie) quand c'est l'utilisateur qui change.
function New-Choix([string]$Nom, $Options, $Valeur, $Tag, [scriptblock]$Action, [double]$Largeur = 188) {
    $menu = [Windows.Controls.ComboBox]@{ Width = $Largeur; Tag = @{ Donnee = $Tag; Action = $Action; Options = '' } }
    [Windows.Automation.AutomationProperties]::SetName($menu, $Nom)
    Set-Choix $menu $Options $Valeur
    $menu.Add_SelectionChanged({ param($source)
            if ($script:Affichage -or -not $source.SelectedItem) { return }
            Invoke-Apres $source.Tag.Action @($source.Tag.Donnee, $source.SelectedItem.Tag)
        })
    # La molette fait défiler la page : sans ça, elle changerait le réglage au passage.
    $menu.Add_PreviewMouseWheel({ param($source, $e)
            if ($source.IsDropDownOpen) { return }
            $e.Handled = $true
            $suite = [Windows.Input.MouseWheelEventArgs]::new($e.MouseDevice, $e.Timestamp, $e.Delta)
            $suite.RoutedEvent = [Windows.UIElement]::MouseWheelEvent
            $source.Parent.RaiseEvent($suite)
        })
    $menu
}

# $Options : liste de @{ Texte; Valeur }. Une valeur absente de la liste y est ajoutée, pour ne rien cacher.
function Set-Choix($Menu, $Options, $Valeur) {
    $avant = $script:Affichage
    $script:Affichage = $true
    $liste = @($Options)
    if (-not @($liste | Where-Object { "$($_.Valeur)" -eq "$Valeur" })) { $liste += @{ Texte = "$Valeur (indisponible)"; Valeur = $Valeur } }
    $signature = ($liste | ForEach-Object { "$($_.Texte)=$($_.Valeur)" }) -join '|'
    if ($Menu.Tag.Options -ne $signature) {
        $Menu.Items.Clear()
        foreach ($o in $liste) { [void]$Menu.Items.Add([Windows.Controls.ComboBoxItem]@{ Content = $o.Texte; Tag = $o.Valeur }) }
        $Menu.Tag.Options = $signature
    }
    $Menu.SelectedIndex = @(0..($liste.Count - 1) | Where-Object { "$($liste[$_].Valeur)" -eq "$Valeur" })[0]
    $script:Affichage = $avant
}

function New-Bascule([string]$Nom, [bool]$Actif, $Tag, [scriptblock]$Action) {
    $bouton = [Windows.Controls.Primitives.ToggleButton]@{ IsChecked = $Actif; Tag = @{ Donnee = $Tag; Action = $Action }; Style = $Fenetre.FindResource('Bascule'); HorizontalAlignment = 'Right'; VerticalAlignment = 'Center' }
    [Windows.Automation.AutomationProperties]::SetName($bouton, $Nom)
    $bouton.Add_Checked({ param($source) if (-not $script:Affichage) { Invoke-Apres $source.Tag.Action @($source.Tag.Donnee, $true) } })
    $bouton.Add_Unchecked({ param($source) if (-not $script:Affichage) { Invoke-Apres $source.Tag.Action @($source.Tag.Donnee, $false) } })
    $bouton
}

# Une ligne à faire glisser, avec sa valeur à droite. $Action reçoit la valeur, seulement quand elle a changé.
$ModeleCurseur = @'
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Orientation="Horizontal" HorizontalAlignment="Right">
  <StackPanel.Resources>
    <Style x:Key="Rail" TargetType="RepeatButton">
      <Setter Property="Focusable" Value="False"/><Setter Property="IsTabStop" Value="False"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RepeatButton">
        <Border Background="Transparent"><Border Height="4" CornerRadius="2" Background="{TemplateBinding Background}"/></Border>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
  </StackPanel.Resources>
  <StackPanel.Style><Style TargetType="StackPanel"><Style.Triggers><Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.4"/></Trigger></Style.Triggers></Style></StackPanel.Style>
  <Slider x:Name="Ligne" Width="200" Height="26" VerticalAlignment="Center" IsSnapToTickEnabled="True" TickFrequency="1" SmallChange="1" LargeChange="2" IsMoveToPointEnabled="True" FocusVisualStyle="{x:Null}">
    <Slider.Template><ControlTemplate TargetType="Slider">
      <Grid Background="Transparent">
        <Track x:Name="PART_Track">
          <Track.DecreaseRepeatButton><RepeatButton Style="{StaticResource Rail}" Command="Slider.DecreaseLarge" Background="{DynamicResource Accent}"/></Track.DecreaseRepeatButton>
          <Track.IncreaseRepeatButton><RepeatButton Style="{StaticResource Rail}" Command="Slider.IncreaseLarge" Background="{DynamicResource Bord}"/></Track.IncreaseRepeatButton>
          <Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType="Thumb">
            <Ellipse x:Name="Rond" Width="18" Height="18" Fill="{DynamicResource Texte}" Stroke="{DynamicResource Flottant}" StrokeThickness="3"/>
          </ControlTemplate></Thumb.Template></Thumb></Track.Thumb>
        </Track>
        <Border x:Name="Cadre" BorderThickness="1" BorderBrush="{DynamicResource Accent}" CornerRadius="6" Margin="-4,-2" Visibility="Hidden"/>
      </Grid>
      <ControlTemplate.Triggers><Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="Cadre" Property="Visibility" Value="Visible"/></Trigger></ControlTemplate.Triggers>
    </ControlTemplate></Slider.Template>
  </Slider>
  <TextBlock x:Name="Valeur" Width="46" TextAlignment="Right" VerticalAlignment="Center" FontWeight="SemiBold"/>
</StackPanel>
'@
function New-Curseur([string]$Nom, [int]$Mini, [int]$Maxi, [int]$Valeur, [string]$Unite, [scriptblock]$Action) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleCurseur)
    $ligne = $bloc.FindName('Ligne'); $texte = $bloc.FindName('Valeur')
    $ligne.Minimum = $Mini; $ligne.Maximum = $Maxi; $ligne.Value = $Valeur
    $texte.Text = "$([int]$ligne.Value) $Unite"
    $ligne.Tag = @{ Action = $Action; Texte = $texte; Unite = $Unite; Avant = [int]$ligne.Value }
    [Windows.Automation.AutomationProperties]::SetName($ligne, $Nom)
    $ligne.Add_ValueChanged({ param($source)
            $v = [int]$source.Value
            if ($v -eq $source.Tag.Avant) { return }
            $source.Tag.Avant = $v
            $source.Tag.Texte.Text = "$v $($source.Tag.Unite)"
            if (-not $script:Affichage) { & $source.Tag.Action $v }
        })
    $bloc
}

# $Actif : $true, $false, ou $null pour « en partie ». Ne déclenche pas l'action.
function Set-Bascule($Bouton, $Actif) {
    $avant = $script:Affichage
    $script:Affichage = $true; $Bouton.IsChecked = $Actif; $script:Affichage = $avant
}

function New-Bouton([string]$Texte, $Tag, [scriptblock]$Action, [switch]$Principal) {
    $bouton = [Windows.Controls.Button]@{ Content = $Texte; Tag = @{ Donnee = $Tag; Action = $Action }; VerticalAlignment = 'Center' }
    if ($Principal) { $bouton.Style = $Fenetre.FindResource('Principal') }
    $bouton.Add_Click({ param($source) & $source.Tag.Action $source.Tag.Donnee })
    $bouton
}

# ------------------------------------------- Petite fenêtre « avant → après » ------

$ModeleChange = @'
<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        BorderBrush="{DynamicResource Trait}" BorderThickness="0,1,0,0" Padding="0,9,10,10">
  <StackPanel>
    <DockPanel>
      <StackPanel x:Name="Droite" DockPanel.Dock="Right" Orientation="Horizontal" VerticalAlignment="Center"/>
      <Grid>
        <Grid.ColumnDefinitions><ColumnDefinition Width="1.6*"/><ColumnDefinition Width="*"/><ColumnDefinition Width="30"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
        <StackPanel x:Name="Libelle" Margin="0,0,12,0" VerticalAlignment="Center">
          <TextBlock x:Name="Nom" TextWrapping="Wrap"/>
          <TextBlock x:Name="Detail" TextWrapping="Wrap" FontSize="13" Margin="0,1,0,0" Foreground="{DynamicResource Discret}"/>
        </StackPanel>
        <TextBlock x:Name="Avant" Grid.Column="1" TextWrapping="Wrap" TextAlignment="Right" VerticalAlignment="Center" Foreground="{DynamicResource Discret}"/>
        <TextBlock x:Name="Fleche" Grid.Column="2" Text="→" TextAlignment="Center" VerticalAlignment="Center" Foreground="{DynamicResource Discret}"/>
        <TextBlock x:Name="Apres" Grid.Column="3" TextWrapping="Wrap" FontWeight="SemiBold" VerticalAlignment="Center" Foreground="{DynamicResource Accent}"/>
      </Grid>
    </DockPanel>
    <TextBlock x:Name="Souci" TextWrapping="Wrap" FontSize="13" Margin="0,3,0,0" Foreground="{DynamicResource Alerte}"/>
  </StackPanel>
</Border>
'@

function New-LigneFiche($Ligne) {
    if ($Ligne.Groupe) { return [Windows.Controls.TextBlock]@{ Text = $Ligne.Groupe; FontWeight = 'SemiBold'; TextWrapping = 'Wrap'; Margin = '0,18,0,8'; Tag = 'Groupe' } }
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleChange)
    foreach ($nom in 'Nom', 'Detail', 'Avant', 'Apres', 'Souci') { Set-Texte $bloc.FindName($nom) "$($Ligne.$nom)" }
    if (-not $Ligne.Apres) { foreach ($nom in 'Avant', 'Fleche') { $bloc.FindName($nom).Visibility = 'Collapsed' }; [Windows.Controls.Grid]::SetColumnSpan($bloc.FindName('Libelle'), 4) }
    foreach ($c in $Ligne.Controle) { if ($c) { [void]$bloc.FindName('Droite').Children.Add($c) } }
    $bloc
}

# Affiche les lignes d'un onglet, ou celles de toute la fenêtre. Créées une seule fois : les interrupteurs gardent leur position.
function Show-LignesFiche($Partie) {
    if (-not $Partie.Blocs) {
        if ($Partie.Lignes -is [scriptblock]) { $Partie.Lignes = @(& $Partie.Lignes); Update-CompteFiche $Partie }
        $Partie.Blocs = @(foreach ($l in $Partie.Lignes) { if ($l) { New-LigneFiche $l } })
        if (-not $Partie.Blocs -and $Partie.Vide) { $Partie.Blocs = @([Windows.Controls.TextBlock]@{ Text = $Partie.Vide; TextWrapping = 'Wrap'; Margin = '0,18,0,0'; Tag = 'Vide' }) }
    }
    $UI.LignesFiche.Children.Clear()
    foreach ($b in $Partie.Blocs) { [void]$UI.LignesFiche.Children.Add($b) }
    $UI.DefilementFiche.ScrollToTop()
}

# Le nombre de lignes à côté du nom de l'onglet, en orange s'il y a un souci. Inconnu tant que l'onglet n'a pas été ouvert.
function Update-CompteFiche($Onglet) {
    if ($Onglet.Lignes -is [scriptblock]) { return Set-Texte $Onglet.Compte '' }
    $lignes = @($Onglet.Lignes | Where-Object { $_ -and -not $_.Groupe })
    Set-Texte $Onglet.Compte $(if ($lignes) { "$($lignes.Count)" })
    $Onglet.Compte.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if (@($lignes | Where-Object { $_.Souci })) { 'Alerte' } else { 'Discret' }))
}

function New-OngletFiche($Onglet) {
    $contenu = [Windows.Controls.StackPanel]@{ Orientation = 'Horizontal' }
    [void]$contenu.Children.Add([Windows.Controls.TextBlock]@{ Text = $Onglet.Icone; Style = $Fenetre.FindResource('Icone'); Margin = '0,0,9,0' })
    [void]$contenu.Children.Add([Windows.Controls.TextBlock]@{ Text = $Onglet.Nom; VerticalAlignment = 'Center' })
    $Onglet.Compte = [Windows.Controls.TextBlock]@{ FontSize = 13; VerticalAlignment = 'Center'; Margin = '8,0,0,0' }
    [void]$contenu.Children.Add($Onglet.Compte)
    Update-CompteFiche $Onglet
    $Onglet.Bouton = [Windows.Controls.RadioButton]@{ Content = $contenu; Tag = $Onglet; GroupName = 'OngletsFiche'; Style = $Fenetre.FindResource('OngletFiche') }
    [Windows.Automation.AutomationProperties]::SetName($Onglet.Bouton, $Onglet.Nom)
    $Onglet.Bouton.Add_Checked({ param($source) Show-LignesFiche $source.Tag })
    $Onglet.Bouton
}

# $Contenu : Titre, Texte, Lignes, Vide (texte quand il n'y a pas de ligne), Valider + Action, Autre + ActionAutre, Fermer,
# Sauver (changements déjà faits, à proposer pour un profil : voir Profils.ps1), Garde (le profil qui les a déjà).
# Une ligne : @{ Nom; Detail; Avant; Apres; Souci; Controle }, ou un titre : @{ Groupe }.
# Onglets remplace Lignes : liste de @{ Nom; Icone; Lignes; Vide; Ouvert }. Un bloc de code dans Lignes n'est exécuté qu'en ouvrant l'onglet.
function Show-Fiche($Contenu) {
    $script:ActionsFiche = @{ Valider = $Contenu.Action; Autre = $Contenu.ActionAutre }
    $UI.TitreFiche.Text = $Contenu.Titre
    $onglets = @($Contenu.Onglets | Where-Object { $_ })
    $lignes = @($Contenu.Lignes | Where-Object { $_ })
    Set-Texte $UI.TexteFiche $(if (-not $onglets -and -not $lignes -and $Contenu.Vide) { "$($Contenu.Texte) $($Contenu.Vide)".Trim() } else { "$($Contenu.Texte)" })
    $UI.OngletsFiche.Children.Clear()
    foreach ($o in $onglets) { [void]$UI.OngletsFiche.Children.Add((New-OngletFiche $o)) }
    $UI.OngletsFiche.Visibility = if ($onglets) { 'Visible' } else { 'Collapsed' }
    $UI.CadreFiche.VerticalAlignment = if ($onglets) { 'Stretch' } else { 'Center' }   # avec des onglets, la fenêtre garde la même taille de l'un à l'autre
    # Ouverte sur l'onglet demandé, sinon sur le premier qui a quelque chose à montrer.
    if ($onglets) { $ouvert = @($onglets | Where-Object { $_.Ouvert }) + @($onglets | Where-Object { $_.Lignes }) + $onglets | Select-Object -First 1; $ouvert.Bouton.IsChecked = $true } else { Show-LignesFiche @{ Lignes = $lignes } }
    foreach ($nom in 'Valider', 'Autre') {
        $UI["${nom}Fiche"].Content = $Contenu.$nom
        $UI["${nom}Fiche"].Visibility = if ($Contenu.$nom) { 'Visible' } else { 'Collapsed' }
    }
    $UI.ValiderFiche.IsEnabled = $true   # Adaptation.ps1 le grise quand rien n'est coché
    $UI.FermerFiche.Content = if ($Contenu.Fermer) { $Contenu.Fermer } else { 'Fermer' }
    Show-Sauver $Contenu.Sauver '' $Contenu.Garde
    $UI.Fiche.Visibility = 'Visible'
    $Fenetre.UpdateLayout()
    [void]$(if ($Contenu.Valider) { $UI.ValiderFiche } else { $UI.FermerFiche }).Focus()
}

function Close-Fiche([string]$Bouton) {
    $UI.Fiche.Visibility = 'Collapsed'
    $action = if ($Bouton) { $script:ActionsFiche[$Bouton] }
    if ($action) { & $action }
}

function Connect-Fiche {
    $UI.ValiderFiche.Add_Click({ Close-Fiche Valider })
    $UI.AutreFiche.Add_Click({ Close-Fiche Autre })
    $UI.FermerFiche.Add_Click({ Close-Fiche })
    $Fenetre.Add_PreviewKeyDown({ param($source, $e)
            if ($e.Key -ne 'Escape' -or $UI.Fiche.Visibility -ne 'Visible') { return }
            $e.Handled = $true
            if ($UI.SaisieSauver.IsVisible) { Switch-SaisieSauver $false } else { Close-Fiche }   # d'abord la saisie du nom, puis la fenêtre
        })
}

function Format-EtatReglage([string]$Etat) {
    switch ($Etat) { 'Active' { 'activé' } 'Desactive' { 'désactivé' } 'Partiel' { 'activé en partie' } 'Absent' { 'absent' } default { 'inconnu' } }
}
function Format-Hdr([bool]$Actif) { if ($Actif) { 'HDR activé' } else { 'HDR désactivé' } }
