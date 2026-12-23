# L'apparence : thème sombre ou clair, dégradé, transparence, flou, et le cadre de la fenêtre. Chargé par Application.ps1.
# Toutes les couleurs de l'application sont ici, sauf celles des logos de la barre des tâches (Lanceur\Batteries.cs).
# Le choix est dans Donnees\apparence.json ; Lanceur\Ouverture.cs y lit « Ouverture ».

$FichierApparence = Join-Path $Donnees 'apparence.json'
$ApparenceDepart = @{ Theme = 'Sombre'; Degrade = 'Orange'; Transparence = 45; Flou = 16; FondEcran = $false; Ouverture = $true }
$script:Apparence = $ApparenceDepart.Clone()
$BoutonsApparence = @{}        # valeur -> bouton, pour le thème et le dégradé
$Couleurs = @{ Bureau = '#6FB1EA'; Jeu = '#FF8A5B' }   # les deux modes ; suivent le thème

function New-Pinceau([string]$Couleur) { $p = [Windows.Media.BrushConverter]::new().ConvertFromString($Couleur); if ($p.CanFreeze) { $p.Freeze() }; $p }

# La même couleur, plus ou moins transparente. $Force : de 0 (invisible) à 1.
function Set-Alpha([string]$Couleur, [double]$Force) { '#{0:X2}{1}' -f [int](255 * [math]::Max(0.0, [math]::Min(1.0, $Force))), $Couleur.Substring($Couleur.Length - 6) }

# $Dessus posé sur $Dessous, en une seule couleur. Un dégradé entre deux transparences différentes serait plus clair au milieu.
function Add-Couleur([string]$Dessous, [string]$Dessus) {
    $a = [Windows.Media.ColorConverter]::ConvertFromString($Dessous); $b = [Windows.Media.ColorConverter]::ConvertFromString($Dessus)
    $reste = $a.ScA * (1 - $b.ScA); $total = $b.ScA + $reste
    '#{0:X2}{1:X2}{2:X2}{3:X2}' -f [int](255 * $total), [int](($b.R * $b.ScA + $a.R * $reste) / $total), [int](($b.G * $b.ScA + $a.G * $reste) / $total), [int](($b.B * $b.ScA + $a.B * $reste) / $total)
}

# Une grande tache de lumière. $X, $Y : son centre, de 0 à 1.
function New-Halo([string]$Couleur, [double]$Force, [double]$X, [double]$Y, [double]$Largeur, [double]$Hauteur) {
    $h = [Windows.Media.RadialGradientBrush]@{ Center = [Windows.Point]::new($X, $Y); GradientOrigin = [Windows.Point]::new($X, $Y); RadiusX = $Largeur; RadiusY = $Hauteur }
    foreach ($e in @(0, 1), @(0.4, 0.62), @(0.72, 0.2), @(1, 0)) { $h.GradientStops.Add([Windows.Media.GradientStop]::new([Windows.Media.ColorConverter]::ConvertFromString((Set-Alpha $Couleur ($Force * $e[1]))), $e[0])) }
    $h.Freeze()
    $h
}

function New-Degrade([string]$Debut, [string]$Fin, [double]$Ou = 1) {
    $d = [Windows.Media.LinearGradientBrush]::new([Windows.Media.ColorConverter]::ConvertFromString($Debut), [Windows.Media.ColorConverter]::ConvertFromString($Fin), [Windows.Point]::new(0, 0), [Windows.Point]::new(1, 1))
    $d.GradientStops[1].Offset = $Ou
    $d.Freeze()
    $d
}

# Clé -> couleur ou pinceau. $t : la transparence, de 0 à 0,8.
function Get-Palette([bool]$Clair, [string]$Degrade, [double]$t) {
    $chaud = if ($Degrade -eq 'Rouge') { if ($Clair) { '#FF5E70' } else { '#F0384E' } } else { if ($Clair) { '#FF9450' } else { '#FF7430' } }
    $lumiere = if ($Degrade -eq 'Aucun') { 0 } else { 1 }
    $p = if ($Clair) {
        @{
            Fond = '#E8EDF3'; FondMenu = Set-Alpha '#FFFFFF' (1 - $t * 0.9); Panneau = Set-Alpha '#FFFFFF' (1 - $t * 0.75); Flottant = '#FFFFFF'; Creux = '#D9FFFFFF'; Dalle = '#F2FFFFFF'; Voile = '#6B1B2433'
            Survol = '#101E2D46'; SurvolFort = '#1E1E2D46'; Choisi = '#241E2D46'; OngletSurvol = '#0D1E2D46'; OngletChoisi = '#171E2D46'
            Trait = '#1C1E2D46'; Bord = '#4D1E2D46'; BordBouton = '#2B1E2D46'; BordFort = '#801E2D46'
            Texte = '#1B1D22'; Discret = '#4B505A'; SurAccent = '#FFFFFF'; AccentBureau = '#1C67B8'; AccentJeu = '#B93C0C'
            Alerte = '#774B00'; Haute = '#006DB5'; Charge = '#2A762F'; Basse = '#9A5200'; Critique = '#C0261B'
            Encre = New-Degrade '#1C6FD0' '#D9480F'
            HaloHaut = New-Halo '#6C98FF' (0.42 * $lumiere) 0 0 0.8 0.75; HaloBas = New-Halo $chaud (0.32 * $lumiere) 1 1 0.75 0.7
        }
    }
    else {
        @{
            Fond = '#101218'; FondMenu = Set-Alpha '#171A21' (1 - $t); Panneau = Set-Alpha '#1F232C' (1 - $t); Flottant = '#20242D'; Creux = '#4D000000'; Dalle = '#C7080A0E'; Voile = '#A806080C'
            Survol = '#17FFFFFF'; SurvolFort = '#26FFFFFF'; Choisi = '#30FFFFFF'; OngletSurvol = '#0FFFFFFF'; OngletChoisi = '#1FFFFFFF'
            Trait = '#1AFFFFFF'; Bord = '#42FFFFFF'; BordBouton = '#24FFFFFF'; BordFort = '#73FFFFFF'
            Texte = '#F1F2F4'; Discret = '#B4B8C2'; SurAccent = '#14151A'; AccentBureau = '#6FB1EA'; AccentJeu = '#FF8A5B'
            Alerte = '#E9B44C'; Haute = '#00B4FF'; Charge = '#6CCB5F'; Basse = '#FFB03A'; Critique = '#FF6F64'
            Encre = New-Degrade '#5DB2FF' '#FF7A3D'
            HaloHaut = New-Halo '#2F7DF2' (0.42 * $lumiere) 0 0 0.8 0.75; HaloBas = New-Halo $chaud (0.3 * $lumiere) 1 1 0.75 0.7
        }
    }
    foreach ($mode in 'Bureau', 'Jeu') { $p["Fond$mode"] = New-Degrade (Add-Couleur $p.Panneau (Set-Alpha $p["Accent$mode"] $(if ($Clair) { 0.2 } else { 0.3 }))) $p.Panneau 0.85 }
    $p.FondEcran = 'Transparent'
    $p
}

# ---------------------------------------------------- Le fond d'écran, flouté ------

# Le fond d'écran de Windows, réduit et flouté : une petite image fixe, sans coût une fois faite. $null s'il n'y en a pas.
function Get-ImageFondEcran {
    $choisi = (Get-ItemProperty -LiteralPath 'HKCU:\Control Panel\Desktop' -ErrorAction SilentlyContinue).WallPaper
    if (-not $choisi) { return }   # une couleur unie
    foreach ($chemin in $choisi, (Join-Path $env:APPDATA 'Microsoft\Windows\Themes\TranscodedWallpaper')) {
        if (-not [IO.File]::Exists($chemin)) { continue }
        try {
            $flux = [IO.MemoryStream]::new([IO.File]::ReadAllBytes($chemin))
            $source = [Windows.Media.Imaging.BitmapImage]::new()
            $source.BeginInit(); $source.CacheOption = 'OnLoad'; $source.DecodePixelWidth = 160; $source.StreamSource = $flux; $source.EndInit()
            $haut = [int][math]::Max(1, 160 * $source.PixelHeight / $source.PixelWidth)
            $dessin = [Windows.Media.DrawingVisual]@{ Effect = [Windows.Media.Effects.BlurEffect]@{ Radius = 16 } }
            $d = $dessin.RenderOpen(); $d.DrawImage($source, [Windows.Rect]::new(-16, -16, 192, $haut + 32)); $d.Close()
            $image = [Windows.Media.Imaging.RenderTargetBitmap]::new(160, $haut, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
            $image.Render($dessin); $image.Freeze()
            return $image
        }
        catch { }
    }
}

# Jusqu'où l'image peut se voir sans gêner la lecture : le point le plus gênant de l'image décide.
function Get-ForceFondEcran($Image, [bool]$Clair) {
    $petite = [Windows.Media.Imaging.TransformedBitmap]::new($Image, [Windows.Media.ScaleTransform]::new(0.1, 0.1))
    $points = [byte[]]::new($petite.PixelWidth * $petite.PixelHeight * 4)
    $petite.CopyPixels($points, $petite.PixelWidth * 4, 0)
    $gris = for ($i = 0; $i -lt $points.Count; $i += 4) { 0.114 * $points[$i] + 0.587 * $points[$i + 1] + 0.299 * $points[$i + 2] }
    $mesure = $gris | Measure-Object -Minimum -Maximum
    $ecart = if ($Clair) { (236 - 204) / [math]::Max(1, 236 - $mesure.Minimum) } else { (72 - 18) / [math]::Max(1, $mesure.Maximum - 18) }
    [math]::Max(0.1, [math]::Min(0.7, $ecart))
}

# Le thème de Windows, pour « Comme Windows ». Sans réponse : sombre.
function Get-ThemeWindows { if ((Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -ErrorAction SilentlyContinue).AppsUseLightTheme) { 'Clair' } else { 'Sombre' } }
function Test-ThemeClair { $(if ($script:Apparence.Theme -eq 'Windows') { Get-ThemeWindows } else { $script:Apparence.Theme }) -eq 'Clair' }

# Remplace toutes les couleurs d'un coup. Rien n'est recréé : chaque élément suit tout seul.
function Set-Couleurs {
    $clair = Test-ThemeClair
    $palette = Get-Palette $clair $script:Apparence.Degrade ($script:Apparence.Transparence / 100)
    if ($script:Apparence.FondEcran) {
        if (-not $script:ImageFond) { $script:ImageFond = Get-ImageFondEcran }
        if ($script:ImageFond) { $palette.FondEcran = [Windows.Media.ImageBrush]@{ ImageSource = $script:ImageFond; Stretch = 'UniformToFill'; Opacity = Get-ForceFondEcran $script:ImageFond $clair } }
    }
    $livre = [Windows.ResourceDictionary]::new()
    foreach ($cle in $palette.Keys) { $livre[$cle] = if ($palette[$cle] -is [string]) { New-Pinceau $palette[$cle] } else { $palette[$cle] } }
    $Fenetre.Resources.MergedDictionaries.Clear()
    $Fenetre.Resources.MergedDictionaries.Add($livre)
    foreach ($mode in 'Bureau', 'Jeu') {
        $Couleurs[$mode] = $palette["Accent$mode"]
        foreach ($bloc in $UI["Carte$mode"], $Colonnes[$mode].Bloc) { if ($bloc) { $bloc.Resources['Accent'] = $livre["Accent$mode"] } }
    }
    $script:ThemeClairAffiche = $clair
    Set-Accent
    if ('Cadre' -as [type]) { [Cadre]::Colorer(-not $clair) }
}

# La couleur du mode en cours, reprise par tous les boutons.
function Set-Accent { $Fenetre.Resources['Accent'] = New-Pinceau $(if ($script:EnJeu) { $Couleurs.Jeu } else { $Couleurs.Bureau }) }

# ------------------------------------------------------- Lire, enregistrer ------

function Read-Apparence {
    $lu = ConvertTo-Table (Read-JsonGarde $FichierApparence)
    $a = $ApparenceDepart.Clone()
    if ($lu.Theme -in 'Sombre', 'Clair', 'Windows') { $a.Theme = $lu.Theme }
    if ($lu.Degrade -in 'Orange', 'Rouge', 'Aucun') { $a.Degrade = $lu.Degrade }
    foreach ($cle in 'Transparence', 'Flou') { if ($lu[$cle] -is [ValueType] -and $lu[$cle] -isnot [bool]) { $a[$cle] = [int][math]::Max(0, [math]::Min(@{ Transparence = 80; Flou = 40 }[$cle], $lu[$cle])) } }
    foreach ($cle in 'FondEcran', 'Ouverture') { if ($lu[$cle] -is [bool]) { $a[$cle] = $lu[$cle] } }
    $a
}

# Pendant qu'on fait glisser un curseur, le fichier n'est écrit qu'à la fin.
function Set-Apparence([string]$Cle, $Valeur) {
    $script:Apparence[$Cle] = $Valeur
    if ($Cle -eq 'FondEcran') { $script:ImageFond = $null }   # relu : il a pu changer
    if ($Cle -ne 'Ouverture' -and $Cle -ne 'Flou') { Set-Couleurs }
    if ($Cle -in 'Theme', 'Degrade') { Update-DessinsApparence }
    $script:MinuteurApparence.Stop(); $script:MinuteurApparence.Start()
    Update-Apparence
}

# Les dessins lumineux gardent la couleur de leur lueur : à refaire quand le thème change.
function Update-DessinsApparence { Update-TuileBatteries; if ($UI.OngletBatteries.IsChecked) { Show-Batteries } }

function Update-Apparence {
    $a = $script:Apparence
    foreach ($cle in $BoutonsApparence.Keys) { $partie, $valeur = $cle -split ' '; $BoutonsApparence[$cle].IsChecked = $a[$partie] -eq $valeur }
    $avant = $script:Affichage; $script:Affichage = $true
    foreach ($cle in 'Transparence', 'Flou') { $script:ReglagesApparence[$cle].FindName('Ligne').Value = $a[$cle] }
    $script:Affichage = $avant
    foreach ($cle in 'FondEcran', 'Ouverture') { Set-Bascule $script:ReglagesApparence[$cle].Bouton $a[$cle] }
    Set-Detail $script:ReglagesApparence.FondEcran $(if ($a.FondEcran -and -not $script:ImageFond) { 'Windows n''a pas d''image de fond en ce moment.' } else { 'Flouté, derrière l''application.' })
}

function New-LigneApparence([string]$Titre, [string]$Detail, [string]$Cle) {
    $bouton = New-Bascule $Titre $false $Cle { param($c, $actif) Set-Apparence $c $actif }
    $ligne = New-Ligne $Titre $Detail $bouton
    $ligne.Bloc.Padding = '0,9,0,10'; $ligne.Bouton = $bouton
    $ligne
}

# ------------------------------------------------------ La fenêtre elle-même ------

# Derrière une petite fenêtre, la page devient floue. Sans carte graphique (accès à distance), le flou serait lent : le voile suffit.
function Update-Flou {
    $voulu = $UI.Fiche.IsVisible -and $script:Apparence.Flou -and ([Windows.Media.RenderCapability]::Tier -shr 16) -ge 2
    $UI.Corps.Effect = if ($voulu) { [Windows.Media.Effects.BlurEffect]@{ Radius = $script:Apparence.Flou; RenderingBias = 'Performance' } }
}

function Update-Cadre {
    $grande = $Fenetre.WindowState -eq 'Maximized'
    if ('Cadre' -as [type]) { $Fenetre.Content.Margin = [Cadre]::Debord() }
    $UI.BoutonAgrandir.Content = [string][char]$(if ($grande) { 0xE923 } else { 0xE922 })
    [Windows.Automation.AutomationProperties]::SetName($UI.BoutonAgrandir, $(if ($grande) { 'Restaurer' } else { 'Agrandir' }))
}

# Le logo s'efface (Lanceur\Ouverture.cs) pendant que la fenêtre se dessine : un fondu et un léger glissement, un quart de seconde.
function Start-Fondu {
    if ('Ouverture' -as [type]) { [Ouverture]::Finir() }
    if (-not $script:Apparence.Ouverture -or -not [Windows.SystemParameters]::ClientAreaAnimation) { return }
    $duree = [timespan]::FromMilliseconds(260)
    $doux = [Windows.Media.Animation.CubicEase]@{ EasingMode = 'EaseOut' }
    $glisse = [Windows.Media.TranslateTransform]::new()
    $UI.Corps.RenderTransform = $glisse
    $UI.Corps.BeginAnimation([Windows.UIElement]::OpacityProperty, [Windows.Media.Animation.DoubleAnimation]@{ From = 0; To = 1; Duration = $duree; EasingFunction = $doux; FillBehavior = 'Stop' })
    $glisse.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, [Windows.Media.Animation.DoubleAnimation]@{ From = 10; To = 0; Duration = $duree; EasingFunction = $doux; FillBehavior = 'Stop' })
}

function Connect-Apparence {
    $script:Apparence = Read-Apparence
    $script:MinuteurApparence = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(400) }
    $script:MinuteurApparence.Add_Tick({ $script:MinuteurApparence.Stop(); Write-Json $FichierApparence $script:Apparence })
    foreach ($c in @{ Hote = 'ChoixTheme'; Partie = 'Theme'; Valeurs = [ordered]@{ Sombre = 'Sombre'; Clair = 'Clair'; Windows = 'Windows' } }, @{ Hote = 'ChoixDegrade'; Partie = 'Degrade'; Valeurs = [ordered]@{ Orange = 'Orange'; Rouge = 'Rouge'; Aucun = 'Aucun' } }) {
        foreach ($valeur in $c.Valeurs.Keys) {
            $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = $c.Valeurs[$valeur]; Tag = @{ Cle = $c.Partie; Valeur = $valeur }; Style = $Fenetre.FindResource('Frequence') }
            [Windows.Automation.AutomationProperties]::SetName($bouton, "$(@{ Theme = 'Thème'; Degrade = 'Dégradé bleu et' }[$c.Partie]) $($c.Valeurs[$valeur])")
            $bouton.Add_Click({ param($source) Set-Apparence $source.Tag.Cle $source.Tag.Valeur })
            $BoutonsApparence["$($c.Partie) $valeur"] = $bouton
            [void]$UI[$c.Hote].Children.Add($bouton)
        }
    }
    $script:ReglagesApparence = @{
        Transparence = New-Curseur 'Transparence' 0 80 45 '%' { param($v) Set-Apparence Transparence $v }
        Flou         = New-Curseur 'Flou derrière les petites fenêtres' 0 40 16 'px' { param($v) Set-Apparence Flou $v }
        FondEcran    = New-LigneApparence 'Ton fond d''écran' '' 'FondEcran'
        Ouverture    = New-LigneApparence 'Animation d''ouverture' 'Le logo s''écrit pendant le chargement.' 'Ouverture'
    }
    foreach ($cle in 'Transparence', 'Flou') {
        $rangee = [Windows.Controls.DockPanel]@{ Margin = '0,3' }
        $curseur = $script:ReglagesApparence[$cle]
        $curseur.FindName('Ligne').Width = 150
        [Windows.Controls.DockPanel]::SetDock($curseur, 'Right')
        [void]$rangee.Children.Add($curseur)
        [void]$rangee.Children.Add([Windows.Controls.TextBlock]@{ Text = $cle; FontWeight = 'SemiBold'; VerticalAlignment = 'Center' })
        [void]$UI.CurseursApparence.Children.Add($rangee)
    }
    foreach ($cle in 'FondEcran', 'Ouverture') { [void]$UI.BasculesApparence.Children.Add($script:ReglagesApparence[$cle].Bloc) }
    $UI.ApparenceDepart.Add_Click({ $script:Apparence = $ApparenceDepart.Clone(); Set-Apparence Theme $script:Apparence.Theme })

    $UI.BoutonApparence.Add_Click({ Update-Apparence; $UI.PanneauApparence.IsOpen = $true })
    # Sans ça, un clic sur le bouton fermerait le panneau puis le rouvrirait aussitôt.
    $UI.PanneauApparence.Add_Opened({ $UI.BoutonApparence.IsHitTestVisible = $false })
    $UI.PanneauApparence.Add_Closed({ $UI.BoutonApparence.IsHitTestVisible = $true })
    $UI.BoutonReduire.Add_Click({ $Fenetre.WindowState = 'Minimized' })
    $UI.BoutonAgrandir.Add_Click({ $Fenetre.WindowState = if ($Fenetre.WindowState -eq 'Maximized') { 'Normal' } else { 'Maximized' } })
    $UI.BoutonFermer.Add_Click({ $Fenetre.Close() })
    $Fenetre.Add_StateChanged({ Update-Cadre })
    $UI.Fiche.Add_IsVisibleChanged({ Update-Flou })
    $Fenetre.Add_SourceInitialized({ if ('Cadre' -as [type]) { [Cadre]::Poser($Fenetre, $UI.BoutonAgrandir) }; Set-Couleurs })
    # « Comme Windows » : suit le changement de thème dès le retour sur la fenêtre.
    $Fenetre.Add_Activated({ if ($script:Apparence.Theme -eq 'Windows' -and (Test-ThemeClair) -ne $script:ThemeClairAffiche) { Set-Couleurs; Update-DessinsApparence } })
    Set-Couleurs
}
