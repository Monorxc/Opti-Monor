# Éléments communs aux onglets : une ligne, un menu déroulant, un interrupteur, et la petite fenêtre « avant → après ».
# Chargé par Application.ps1.

# Les briques elles-mêmes sont en C# (Lanceur\Elements.cs). Un clic revient ici. $Action reçoit la donnée posée avec la brique, puis sa nouvelle valeur.
[Elements]::Agir = { param($action, $donnee, $valeur) if (-not $script:Affichage) { Invoke-Apres $action @($donnee, $valeur) } }
[Elements]::Cliquer = { param($action, $donnee) & $action $donnee }

# $Controles : ce qui va à droite de la ligne. Côte à côte avec -Horizontal, sinon l'un sous l'autre.
function New-Ligne([string]$Titre, [string]$Detail, $Controles, [switch]$Horizontal) { [Elements]::Ligne($Titre, $Detail, $Controles, $Horizontal) }

function Set-Icone($Ligne, [string]$Icone, [string]$Couleur) {
    $bloc = $Ligne.Bloc.FindName('Icone')
    Set-Texte $bloc $Icone
    $bloc.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $Couleur)
}

# Le dessin d'un appareil en trait lumineux, le même que dans la barre des tâches. $Type : souris, clavier, casque, manette, autre. $Teinte : un pinceau d'Interface.xaml.
function New-Forme([string]$Type, [double]$Taille, [string]$Teinte, [string]$Marge = '0') { [Elements]::Dessin($Type, $Taille, $Teinte, $Marge) }

function Set-Detail($Ligne, [string]$Texte, [switch]$Alerte) { [Elements]::Detail($Ligne.Detail, $Texte, $Alerte) }

# Une ligne complète : nom, explication, état, interrupteur. $Action reçoit ($Tag, $true ou $false). Sans action, pas d'interrupteur.
function New-Rangee([string]$Nom, [string]$Description, $Tag, [scriptblock]$Action) { [Elements]::Rangee($Nom, $Description, $Tag, $Action) }

# Un texte vide ne prend pas de place.
function Set-Texte($Bloc, [string]$Texte) { [Elements]::MettreTexte($Bloc, $Texte) }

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
function New-Choix([string]$Nom, $Options, $Valeur, $Tag, [scriptblock]$Action, [double]$Largeur = 188) { [Elements]::Menu($Nom, $Options, $Valeur, $Tag, $Action, $Largeur) }

# $Options : liste de @{ Texte; Valeur }. Une valeur absente de la liste y est ajoutée, pour ne rien cacher.
function Set-Choix($Menu, $Options, $Valeur) { [Elements]::Remplir($Menu, $Options, $Valeur) }

function New-Bascule([string]$Nom, [bool]$Actif, $Tag, [scriptblock]$Action) { [Elements]::Bascule($Nom, $Actif, $Tag, $Action) }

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
function Set-Bascule($Bouton, $Actif) { [Elements]::PoserBascule($Bouton, $Actif) }

function New-Bouton([string]$Texte, $Tag, [scriptblock]$Action, [switch]$Principal) { [Elements]::Bouton($Texte, $Tag, $Action, $Principal) }

# ------------------------------------------- Petite fenêtre « avant → après » ------

function New-LigneFiche($Ligne) { [Elements]::LigneFiche($Ligne) }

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
    $lignes = @($Onglet.Lignes | Where-Object { $_ -and -not $_.Groupe -and -not $_.HorsCompte })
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
