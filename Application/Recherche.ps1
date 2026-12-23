# Recherche : un champ pour tout Opti Monor, dans le menu, et un dans chaque section qui a une liste.
# Un résultat dit où se trouve le réglage ; « Aller » ouvre la bonne section et le fait briller un instant.
# Les lignes se reconnaissent à leur marque Uid = "Ligne" (New-Ligne, New-Rangee, cartes, Interface.xaml). Recherche.psd1
# ajoute des mots, et ce qui doit se trouver avant même que sa section ait été ouverte. Chargé par Application.ps1.

$VuesApplis = @{ PanneauAcceleration = 'VueAcceleration'; PanneauOverlays = 'VueOverlays'; PanneauDemarrage = 'VueDemarrage'; PanneauDirect = 'VueDirect' }
$SansFiltre = 'OngletAccueil', 'OngletRecherche', 'OngletSouris', 'OngletEcrans', 'OngletFps'   # tout y tient sur un écran, ou il n'y a rien à régler
$SansIndex = 'OngletAccueil', 'OngletRecherche', 'OngletSouris', 'OngletEcrans', 'OngletProfils', 'OngletFps'   # décrits dans Recherche.psd1
$MotsVides = 'a', 'au', 'aux', 'avec', 'ce', 'ces', 'c', 'comment', 'd', 'dans', 'de', 'des', 'du', 'en', 'est', 'et', 'j', 'l', 'la', 'le', 'les', 'ma', 'mes', 'mettre', 'mon', 'n', 'ne', 'ou', 'par', 'pas', 'plus', 'pour', 'qu', 'que', 'qui', 's', 'se', 'ses', 'son', 'sur', 'un', 'une'
$MaximumTrouves = 25
$Filtres = @{}                 # onglet -> @{ Champ; Message; Texte; Partout; Caches; Empreinte }
$PagesSuivies = @{}
$script:IndexRecherche = @()
$script:DateIndex = [datetime]::MinValue
$script:Trouves = @()
$script:OngletAvant = 'OngletAccueil'   # où revenir quand le champ se vide
$script:Visee = $null          # le réglage à montrer : @{ Entree; Fin }

# ------------------------------------------------------------------- Mots ------

# « Écran » et « ecran » sont le même mot.
function Get-TexteSimple([string]$Texte) {
    $t = $Texte.ToLowerInvariant().Replace([string][char]0x153, 'oe').Normalize([Text.NormalizationForm]::FormD)
    [regex]::Replace([regex]::Replace($t, '\p{Mn}', ''), '[^a-z0-9+]+', ' ').Trim()
}
# « Wi-Fi » se trouve aussi en tapant « wifi ».
function Get-TexteCherche([string]$Texte) {
    $colle = [regex]::Replace($Texte, "(?<=\w)[-.'\u2019](?=\w)", '')
    if ($colle -ceq $Texte) { Get-TexteSimple $Texte } else { "$(Get-TexteSimple $Texte) $(Get-TexteSimple $colle)" }
}
function Get-MotsCherches([string]$Texte) {
    $mots = @((Get-TexteSimple $Texte) -split ' ' | Where-Object { $_ })
    $utiles = @($mots | Where-Object { $_ -notin $MotsVides })
    # Le pluriel trouve aussi le singulier.
    foreach ($m in $(if ($utiles) { $utiles } else { $mots })) { if ($m.Length -gt 4 -and $m[-1] -in 's', 'x') { $m.Substring(0, $m.Length - 1) } else { $m } }
}
function Test-Mots([string]$Texte, [string[]]$Mots) { foreach ($m in $Mots) { if (-not $Texte.Contains($m)) { return $false } }; $true }

function Get-Paires([string]$Mot) { $p = [Collections.Generic.HashSet[string]]::new(); for ($i = 0; $i -lt $Mot.Length - 1; $i++) { [void]$p.Add($Mot.Substring($i, 2)) }; , $p }
# Le mot connu qui ressemble le plus à un mot mal tapé, ou rien.
function Find-MotProche([string]$Mot) {
    if ($Mot.Length -lt 4) { return }
    if (-not $script:Vocabulaire) {
        $script:Vocabulaire = @{}
        foreach ($e in $script:IndexRecherche) { foreach ($m in "$($e.Simple) $($e.Mots)" -split ' ') { if ($m.Length -ge 4 -and -not $script:Vocabulaire[$m]) { $script:Vocabulaire[$m] = Get-Paires $m } } }
    }
    $paires = Get-Paires $Mot
    $meilleur = 0.6; $trouve = $null
    foreach ($m in $script:Vocabulaire.Keys) {
        if ([math]::Abs($m.Length - $Mot.Length) -gt 3) { continue }
        $communes = 0; foreach ($p in $paires) { if ($script:Vocabulaire[$m].Contains($p)) { $communes++ } }
        $note = 2 * $communes / ($paires.Count + $script:Vocabulaire[$m].Count)
        if ($note -gt $meilleur) { $meilleur = $note; $trouve = $m }
    }
    $trouve
}

# ------------------------------------------------- Les lignes d'une section ------

function Get-Textes($Element) {
    foreach ($e in [Windows.LogicalTreeHelper]::GetChildren($Element)) {
        if ($e -is [string]) { $e }
        elseif ($e -is [Windows.Controls.TextBlock]) { if ($e.Text) { $e.Text } }
        elseif ($e -is [Windows.DependencyObject] -and $e -isnot [Windows.Controls.Primitives.ButtonBase]) { Get-Textes $e }   # « Site », « Guide »... ne décrivent pas la ligne
    }
}
# Les textes d'une ligne : son titre, son explication, puis le reste (les choix d'un menu, par exemple). Une icône ne compte pas.
function Get-TextesLigne($Element) {
    $debut = @(if ($Element.Uid -eq 'Ligne') { foreach ($nom in 'Titre', 'Nom', 'Detail', 'Description') { $t = $Element.FindName($nom); if ($t -is [Windows.Controls.TextBlock]) { $t.Text } } })
    $suite = @(@(Get-Textes $Element) + $(if ($Element.Tag -is [string]) { $Element.Tag }) | Where-Object { $_ -notin $debut })
    @($debut + $suite | Where-Object { $_ -match '\w{2}' })
}

# Parcourt une section de haut en bas. Donne ses titres, ses textes, ses lignes et ses boutons ; $Panneaux reçoit les listes.
function Get-Lignes($Element, $Etat, $Panneaux) {
    if ($Element.Name -and $VuesApplis[$Element.Name]) { $Etat.Vue = $VuesApplis[$Element.Name]; $Etat.Groupe = ''; $Etat.Numero++ }
    elseif ($Element.Visibility -ne 'Visible' -and $Etat.Niveau -and $Element.Name -notin 'ResultatEvenements', 'BlocNormaux') { return }
    if ($Element.Uid -eq 'Ligne') { return @{ Type = 'Ligne'; Element = $Element; Groupe = $Etat.Groupe; Numero = $Etat.Numero; Partie = $Etat.Partie; Vue = $Etat.Vue } }
    if ($Element -is [Windows.Controls.TextBlock]) {
        $titre = $Element.Style -in $StylesTitre
        if ($titre) { $Etat.Groupe = $Element.Text -replace ' \(\d+\)$'; $Etat.Numero++ }
        if ($Element.Uid -eq 'Partie') { $Etat.Partie++; return @{ Type = 'Partie'; Element = $Element; Partie = $Etat.Partie } }   # « Sur ton PC » : reste tant qu'une de ses lignes reste
        return @{ Type = $(if ($titre) { 'Titre' } else { 'Texte' }); Element = $Element; Groupe = $Etat.Groupe; Numero = $Etat.Numero; Vue = $Etat.Vue }
    }
    if ($Element -is [Windows.Controls.Primitives.ButtonBase]) { return @{ Type = $(if ($Element -is [Windows.Controls.Button]) { 'Bouton' } else { 'Vue' }); Element = $Element; Groupe = $Etat.Groupe; Numero = $Etat.Numero; Vue = $Etat.Vue } }
    $Etat.Niveau++
    if ($Element -is [Windows.Controls.Panel]) { $Panneaux.Add($Element); foreach ($e in $Element.Children) { Get-Lignes $e $Etat $Panneaux } }
    elseif ($Element -is [Windows.Controls.Border] -and $Element.Child) { Get-Lignes $Element.Child $Etat $Panneaux }
    $Etat.Niveau--
}
function Read-Section([string]$Onglet) {
    $StylesTitre = @('TitreBloc', 'SousTitre' | ForEach-Object { $Fenetre.FindResource($_) })
    $panneaux = [Collections.Generic.List[object]]::new()
    $lignes = @(Get-Lignes $UI[$Pages[$Onglet].Page].Content @{ Groupe = ''; Numero = 0; Partie = 0; Vue = ''; Niveau = 0 } $panneaux)
    @{ Lignes = $lignes; Panneaux = $panneaux }
}
function Get-NomOnglet([string]$Onglet) { "$($UI[$Onglet].Content)" -replace ' \(\d+\)$' }

# ---------------------------------------------------------------- L'index ------

function New-Entree([string]$Titre, [string]$Detail, [string]$Onglet, [string]$Vue, [string]$Groupe, [string]$Mots, $Cible) {
    $lieu = @(Get-NomOnglet $Onglet; if ($Vue) { "$($UI[$Vue].Content)" }; if ($Groupe -and $Groupe -ne $Titre) { $Groupe }) -join ' › '
    $simples = Get-TexteCherche $Titre
    @{ Titre = $Titre; Detail = $Detail; Onglet = $Onglet; Vue = $Vue; Lieu = $lieu; Cible = $Cible; Simple = $simples; Mots = Get-TexteCherche $Mots; Tout = "$simples $(Get-TexteCherche "$Detail $lieu")" }
}

# Ce que contiendront les sections pas encore ouvertes, pour que leurs réglages se trouvent quand même.
function Get-EntreesAVenir {
    if (-not $LignesOutils.Count) {
        if (-not $script:Carte) { $script:Carte = Get-CarteGraphique }
        foreach ($c in (Get-CatalogueOutils).Categories) { foreach ($o in $c.Outils) { if (-not $o.Carte -or $o.Carte -eq $script:Carte.Marque) { @{ Titre = $o.Nom; Detail = $o.Texte; Onglet = 'OngletOutils'; Groupe = $c.Nom } } } }
    }
    if (-not @($LignesConseils.Values | Where-Object { $_.Count })) {
        if (-not $script:EtatPc) { $script:EtatPc = Read-EtatPc }
        foreach ($p in Get-Points $script:EtatPc) { @{ Titre = $p.Nom; Detail = $p.Texte; Onglet = 'OngletConseils'; Groupe = $UI["TitreConseils$($p.Groupe)"].Text } }
    }
}

# D'abord ce qui est à l'écran ou l'a été, puis la liste écrite. Un réglage présent dans les deux prend les mots de la liste.
function Update-Index {
    if (-not $script:TextesRecherche) { $script:TextesRecherche = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Recherche.psd1') }
    $mots = $script:TextesRecherche.Mots
    $index = [Collections.Generic.List[object]]::new(); $vus = @{}
    Add-Applis
    foreach ($onglet in $Pages.Keys) {
        if ($onglet -in $SansIndex) { continue }
        if ($Filtres[$onglet].Champ.Text) { Set-ChampFiltre $onglet '' }   # rien ne doit manquer
        foreach ($l in (Read-Section $onglet).Lignes) {
            if ($l.Vue -eq 'VueDirect' -or $l.Type -notin 'Ligne', 'Bouton' -or $l.Element.Visibility -ne 'Visible') { continue }
            $textes = @(Get-TextesLigne $l.Element)
            if (-not $textes) { continue }
            $cle = "$onglet|$($l.Vue)|$(Get-TexteSimple $textes[0])"
            if ($vus[$cle]) { continue }
            $vus[$cle] = $true
            $e = New-Entree $textes[0] $(if ($l.Type -eq 'Ligne') { "$($textes[1])" }) $onglet $l.Vue $l.Groupe "$($mots[$textes[0]])" $l.Element
            if ($l.Type -eq 'Bouton') { $e.Tout = $e.Simple }   # un bouton se cherche par son nom seulement
            $index.Add($e)
        }
    }
    foreach ($e in @(Get-EntreesAVenir) + $script:TextesRecherche.Entrees) {
        $cle = "$($e.Onglet)|$($e.Vue)|$(Get-TexteSimple $e.Titre)"
        if ($vus[$cle] -or ($e.Si -and -not (& ([scriptblock]::Create($e.Si))))) { continue }
        $vus[$cle] = $true
        $index.Add((New-Entree $e.Titre $e.Detail $e.Onglet $e.Vue $e.Groupe "$($e.Mots) $($mots[$e.Titre])" $e.Cible))
    }
    $script:IndexRecherche = $index.ToArray()
    $script:Vocabulaire = $null
    $script:DateIndex = [datetime]::Now
}

function Update-IndexAncien { if (([datetime]::Now - $script:DateIndex).TotalSeconds -gt 20) { Update-Index } }

function Get-NoteResultat($Entree, [string[]]$Mots) {
    $note = 0
    foreach ($m in $Mots) {
        $note += if ($Entree.Simple.StartsWith($m)) { 100 } elseif ($Entree.Simple.Contains(" $m")) { 70 } elseif (" $($Entree.Mots)".Contains(" $m")) { 45 } elseif ($Entree.Simple.Contains($m)) { 35 } elseif ($Entree.Tout.Contains($m)) { 10 } else { return 0 }
    }
    $note / @($Mots).Count - $Entree.Simple.Length / 100   # à égalité, le titre le plus court d'abord
}

# Les réglages qui correspondent, du plus proche au moins proche. $script:Corrige : ce qui a été cherché à la place d'un mot inconnu.
function Find-Reglages([string]$Texte) {
    $script:Corrige = ''
    $mots = @(Get-MotsCherches $Texte)
    if (-not $mots) { return }
    $chercher = { foreach ($e in $script:IndexRecherche) { $n = Get-NoteResultat $e $mots; if ($n -gt 0) { [pscustomobject]@{ Note = $n; Entree = $e } } } }
    $trouves = @(& $chercher)
    if (-not $trouves) {
        $proches = @(foreach ($m in $mots) { if (@($script:IndexRecherche | Where-Object { $_.Tout.Contains($m) -or $_.Mots.Contains($m) })) { $m } else { Find-MotProche $m } }) | Where-Object { $_ }
        $proches = @($proches)
        if ($proches.Count -eq $mots.Count) { $mots = $proches; $trouves = @(& $chercher); if ($trouves) { $script:Corrige = $proches -join ' ' } }
    }
    $trouves | Sort-Object Note -Descending | ForEach-Object { $_.Entree }
}

# --------------------------------------------------------- Page de résultats ------

function Show-PageRecherche {
    Update-IndexAncien
    Show-Trouves
    if ($script:MenuEtroit -and $Fenetre.IsVisible) { [void]$UI.ChampRecherche.Focus() }
}

function Show-Trouves {
    $texte = $UI.ChampRecherche.Text.Trim()
    $script:Trouves = @(if ($texte) { Find-Reglages $texte })
    $UI.ListeRecherche.Children.Clear()
    foreach ($e in $script:Trouves | Select-Object -First $MaximumTrouves) {
        $ligne = New-Ligne $e.Titre "$($e.Lieu)$(if ($e.Detail) { "`n$($e.Detail)" })" (New-Bouton 'Aller' $e { param($entree) Open-Trouve $entree })
        [Windows.Automation.AutomationProperties]::SetName($ligne.Droite.Children[0], "Aller à $($e.Titre)")
        Set-Icone $ligne $UI[$e.Onglet].Tag 'Discret'
        [void]$UI.ListeRecherche.Children.Add($ligne.Bloc)
    }
    $n = $script:Trouves.Count
    $UI.TexteRecherche.Text = if (-not $texte) { 'Tape un mot : bluetooth, HDR, 4000 Hz, démarrage, Discord... « Aller » t''emmène au réglage.' }
    elseif (-not $n) { "Rien pour « $texte ». Essaie un mot plus court, ou un autre mot pour la même chose." }
    elseif ($script:Corrige) { "Rien pour « $texte ». Voici les résultats pour « $($script:Corrige) »." }
    elseif ($n -gt $MaximumTrouves) { "$n résultats pour « $texte ». Voici les $MaximumTrouves premiers : ajoute un mot pour préciser." }
    else { "$n résultat$(if ($n -gt 1) { 's' }) pour « $texte »." }
}

# Ce qui est tapé dans le champ du menu. Les résultats attendent une courte pause, pour ne pas ralentir la frappe.
function Invoke-Frappe {
    if ($script:Affichage) { return }
    if (-not $UI.ChampRecherche.Text.Trim()) {
        $script:MinuteurFrappe.Stop()
        if (-not $UI.OngletRecherche.IsChecked) { return }
        if ($script:MenuEtroit) { return Show-Trouves }   # le champ est dans la page : on y reste
        $UI[$script:OngletAvant].IsChecked = $true
        return
    }
    if (-not $UI.OngletRecherche.IsChecked) { return $UI.OngletRecherche.IsChecked = $true }
    $script:MinuteurFrappe.Stop(); $script:MinuteurFrappe.Start()
}

# Appelé à chaque changement d'onglet. Le champ garde son texte après « Aller », pour revenir aux résultats d'un clic.
function Reset-Recherche([string]$Ouvert) {
    foreach ($onglet in $Filtres.Keys) { if ($onglet -ne $Ouvert -and $Filtres[$onglet].Champ.Text) { Set-ChampFiltre $onglet '' } }
    if ($Ouvert -eq 'OngletRecherche') { return }
    $script:OngletAvant = $Ouvert
    if (-not $script:Visee -and $UI.ChampRecherche.Text) { $avant = $script:Affichage; $script:Affichage = $true; $UI.ChampRecherche.Text = ''; $script:Affichage = $avant }
}

function Open-Recherche {
    if ($UI.Fiche.Visibility -eq 'Visible') { return }
    if ($script:MenuEtroit) { $UI.OngletRecherche.IsChecked = $true }
    [void]$UI.ChampRecherche.Focus(); $UI.ChampRecherche.SelectAll()
}

# ------------------------------------------------------------------- Aller ------

function Open-Trouve($Entree) {
    $script:Visee = @{ Entree = $Entree; Fin = [datetime]::Now.AddSeconds(8) }
    $UI[$Entree.Onglet].IsChecked = $true
    Complete-Onglet
    if ($Entree.Vue) { $UI[$Entree.Vue].IsChecked = $true }
    if (-not (Show-Visee)) { $script:MinuteurVisee.Start() }   # certaines sections se remplissent en une seconde ou deux
}

# Montre un réglage Windows depuis un autre onglet.
function Open-Reglage([string]$Id) { Open-Trouve @{ Titre = $Rangees[$Id].Reglage.Nom; Onglet = 'OngletReglages'; Vue = ''; Cible = $Rangees[$Id].Bloc } }

# La ligne du résultat : la même si elle est toujours là, sinon celle qui porte le même titre.
function Find-Visee($Entree) {
    if ($Entree.Cible -is [Windows.UIElement] -and $Fenetre.IsAncestorOf($Entree.Cible)) { return $Entree.Cible }
    if ($Entree.Cible -is [string] -and $UI[$Entree.Cible]) { return $UI[$Entree.Cible] }
    $titre = Get-TexteSimple $(if ($Entree.Cible -is [string] -and $Entree.Cible) { $Entree.Cible } else { $Entree.Titre })
    foreach ($l in (Read-Section $Entree.Onglet).Lignes) {
        if ($Entree.Vue -and $l.Vue -ne $Entree.Vue) { continue }
        $texte = if ($l.Type -eq 'Titre') { $l.Element.Text } else { @(Get-TextesLigne $l.Element)[0] }
        if ((Get-TexteSimple $texte) -eq $titre) { return $l.Element }
    }
}

function Show-Visee {
    if (-not $script:Visee) { return $true }
    $e = Find-Visee $script:Visee.Entree
    if (-not $e -or -not $e.IsVisible) {
        if ([datetime]::Now -lt $script:Visee.Fin) { return $false }
        $script:Visee = $null   # la section est ouverte, c'est déjà ça
        return $true
    }
    $page = $UI[$Pages[$script:Visee.Entree.Onglet].Page]
    $script:Visee = $null
    $Fenetre.UpdateLayout()
    $haut = $page.VerticalOffset + $e.TransformToAncestor($page).Transform([Windows.Point]::new(0, 0)).Y
    $page.ScrollToVerticalOffset([math]::Max(0, $haut - [math]::Max(60, ($page.ViewportHeight - $e.ActualHeight) / 3)))
    $Fenetre.UpdateLayout()
    [void]$e.MoveFocus([Windows.Input.TraversalRequest]::new([Windows.Input.FocusNavigationDirection]::First))
    Start-Lueur $e $page
    $true
}

# Un cadre lumineux autour de la ligne, qui s'efface tout seul.
function Start-Lueur($Element, $Page) {
    $coin = $Element.TransformToAncestor($Page).Transform([Windows.Point]::new(0, 0))
    $UI.Repere.Margin = [Windows.Thickness]::new($coin.X - 12, $coin.Y + 3, 0, 0)
    $UI.Repere.Width = $Element.ActualWidth + 24
    $UI.Repere.Height = [math]::Max(24, [math]::Min($Element.ActualHeight, $Page.ViewportHeight - $coin.Y) - 6)
    $UI.Repere.Visibility = 'Visible'
    # Le cadre ne suit pas la page : il s'éteint si on la fait défiler.
    if (-not $PagesSuivies[$Page.Name]) { $PagesSuivies[$Page.Name] = $true; $Page.Add_ScrollChanged({ param($source, $e) if ($e.VerticalChange) { $UI.Repere.Visibility = 'Collapsed' } }) }
    $effacer = [Windows.Media.Animation.DoubleAnimationUsingKeyFrames]::new()
    foreach ($image in @(0, 1.0), @(1500, 1.0), @(2300, 0.0)) { [void]$effacer.KeyFrames.Add([Windows.Media.Animation.LinearDoubleKeyFrame]::new($image[1], [timespan]::FromMilliseconds($image[0]))) }
    $effacer.Add_Completed({ $UI.Repere.Visibility = 'Collapsed' })
    $UI.Repere.BeginAnimation([Windows.UIElement]::OpacityProperty, $effacer)
}

# ------------------------------------------------- Le champ d'une section ------

function Set-ChampFiltre([string]$Onglet, [string]$Texte) { $Filtres[$Onglet].Champ.Text = $Texte }

# De quoi voir, à peu de frais, qu'une section a été remplie de nouveau.
function Get-EmpreinteSection($Panneaux) { ($Panneaux | ForEach-Object { "$($_.Children.Count):$(if ($_.Children.Count) { $_.Children[0].GetHashCode() })" }) -join ' ' }

# Ne garde que les lignes qui correspondent. Ce que l'application avait déjà caché le reste.
function Set-Filtre([string]$Onglet, [string]$Texte) {
    $f = $Filtres[$Onglet]
    foreach ($c in $f.Caches) { if ($c.Element.Visibility -eq 'Collapsed') { if ($c.Choisie) { $c.Element.Visibility = 'Visible' } else { $c.Element.ClearValue([Windows.UIElement]::VisibilityProperty) } } }
    $f.Caches = @(); $f.Panneaux = $null
    $f.Message.Visibility = 'Collapsed'
    $mots = @(Get-MotsCherches $Texte)
    if (-not $mots) { return }
    $section = Read-Section $Onglet
    $lignes = @($section.Lignes | Where-Object { $_.Type -eq 'Ligne' })
    $gardees = [Collections.Generic.HashSet[int]]::new()   # les groupes qui gardent au moins une ligne
    $parties = [Collections.Generic.HashSet[int]]::new()
    $enPlus = $script:TextesRecherche.Mots
    $cacher = @(
        foreach ($l in $lignes) {
            $textes = @(Get-TextesLigne $l.Element)
            if (Test-Mots (Get-TexteCherche "$($textes -join ' ') $($l.Groupe) $(if ($textes) { $enPlus[$textes[0]] })") $mots) { [void]$gardees.Add($l.Numero); [void]$parties.Add($l.Partie) } else { $l.Element }
        }
        foreach ($l in $section.Lignes) { if ($(if ($l.Type -eq 'Partie') { -not $parties.Contains($l.Partie) } else { $l.Type -in 'Titre', 'Texte' -and $l.Numero -and -not $gardees.Contains($l.Numero) })) { $l.Element } }
    )
    $cacheur = { param($e) @{ Element = $e; Choisie = $e.ReadLocalValue([Windows.UIElement]::VisibilityProperty) -ne [Windows.DependencyProperty]::UnsetValue }; $e.Visibility = 'Collapsed' }
    $f.Caches = @(foreach ($e in $cacher) { & $cacheur $e })
    # Le cadre d'une liste qui n'a plus de ligne disparaît avec elles.
    $listes = [Collections.Generic.HashSet[object]]::new()
    foreach ($l in $lignes) { if ($l.Element.Parent) { [void]$listes.Add($l.Element.Parent) } }
    $cadres = @($listes | Where-Object { $_.Parent -is [Windows.Controls.Border] -and -not @($_.Children | Where-Object { $_.Visibility -eq 'Visible' }) } | ForEach-Object { $_.Parent })
    $f.Caches += @(foreach ($e in $cadres) { & $cacheur $e })
    $f.Panneaux = $section.Panneaux
    $f.Empreinte = Get-EmpreinteSection $f.Panneaux
    $vue = if ($Onglet -eq 'OngletApplis') { $VuesApplis.Values | Where-Object { $UI[$_].IsChecked } | Select-Object -First 1 }
    if (-not @($lignes | Where-Object { $_.Element.Visibility -eq 'Visible' -and (-not $vue -or $_.Vue -eq $vue) })) {
        $f.Message.Visibility = 'Visible'
        $f.Texte.Text = "Rien ici pour « $($Texte.Trim()) »."
        $f.Partout.Tag.Donnee = $Texte.Trim()
    }
}

# Un champ à droite du titre de la section, et le message quand il ne trouve rien.
function Add-ChampSection([string]$Onglet) {
    $racine = $UI[$Pages[$Onglet].Page].Content
    $champ = [Windows.Controls.TextBox]@{ Style = $Fenetre.FindResource('Recherche'); Tag = 'Rechercher ici'; Width = 220; Margin = '16,0,0,0'; VerticalAlignment = 'Center' }
    [Windows.Automation.AutomationProperties]::SetName($champ, "Rechercher dans $(Get-NomOnglet $Onglet)")
    [Windows.Controls.DockPanel]::SetDock($champ, 'Right')
    $premier = $racine.Children[0]
    if ($premier -is [Windows.Controls.DockPanel]) { $champ.Margin = '16,0,12,0'; $premier.Children.Insert($premier.Children.Count - 1, $champ) }   # à gauche des boutons
    else {
        $rang = [Windows.Controls.DockPanel]::new()
        $racine.Children.RemoveAt(0)
        [void]$rang.Children.Add($champ); [void]$rang.Children.Add($premier)
        $racine.Children.Insert(0, $rang)
    }
    $message = [Windows.Controls.DockPanel]@{ Margin = '0,14,0,4'; Visibility = 'Collapsed'; LastChildFill = $false }
    $texte = [Windows.Controls.TextBlock]@{ VerticalAlignment = 'Center'; Margin = '0,0,16,0' }
    $partout = New-Bouton 'Chercher partout' '' { param($quoi) $UI.ChampRecherche.Text = $quoi; Open-Recherche }
    [void]$message.Children.Add($texte); [void]$message.Children.Add($partout)
    $racine.Children.Insert(1, $message)
    $Filtres[$Onglet] = @{ Champ = $champ; Message = $message; Texte = $texte; Partout = $partout; Caches = @(); Panneaux = $null; Empreinte = '' }
    $champ.Uid = $Onglet
    $champ.Add_TextChanged({ param($source)
            if (-not $script:TextesRecherche) { $script:TextesRecherche = Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Recherche.psd1') }
            Set-Filtre $source.Uid $source.Text
        })
    Connect-Effacer $champ
}

# La croix du champ, et la touche Échap.
function Connect-Effacer($Champ) {
    [void]$Champ.ApplyTemplate()
    $croix = $Champ.Template.FindName('Effacer', $Champ)
    if ($croix) { $croix.Tag = $Champ; $croix.Add_Click({ param($source) $source.Tag.Text = ''; [void]$source.Tag.Focus() }) }
    $Champ.Add_PreviewKeyDown({ param($source, $e) if ($e.Key -eq 'Escape' -and $source.Text) { $e.Handled = $true; $source.Text = '' } })
}

# Selon la place : le champ dans le menu, ou une icône qui ouvre la page de recherche. Appelé par Update-Menu.
function Update-PlaceRecherche([bool]$Etroit) {
    $UI.PlaceRechercheMenu.Child = $null; $UI.PlaceRecherchePage.Child = $null
    $UI[$(if ($Etroit) { 'PlaceRecherchePage' } else { 'PlaceRechercheMenu' })].Child = $UI.ChampRecherche
    $UI.PlaceRechercheMenu.Visibility = if ($Etroit) { 'Collapsed' } else { 'Visible' }
    $UI.PlaceRecherchePage.Visibility = if ($Etroit) { 'Visible' } else { 'Collapsed' }
    $UI.OngletRecherche.Visibility = if ($Etroit) { 'Visible' } else { 'Collapsed' }
}

function Connect-Recherche {
    foreach ($onglet in $Pages.Keys) { if ($onglet -notin $SansFiltre) { Add-ChampSection $onglet } }
    Connect-Effacer $UI.ChampRecherche
    $script:MinuteurFrappe = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(140) }
    $script:MinuteurFrappe.Add_Tick({ $script:MinuteurFrappe.Stop(); Show-Trouves })
    $script:MinuteurVisee = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(150) }
    $script:MinuteurVisee.Add_Tick({ if (Show-Visee) { $script:MinuteurVisee.Stop() } })
    # Une section remplie de nouveau pendant qu'elle est filtrée : le filtre repasse.
    $script:MinuteurFiltre = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300) }
    $script:MinuteurFiltre.Add_Tick({
            $f = $Filtres[$script:OngletAvant]
            if ($f.Panneaux -and $f.Empreinte -ne (Get-EmpreinteSection $f.Panneaux)) { Set-Filtre $script:OngletAvant $f.Champ.Text }
        })
    $script:MinuteurFiltre.Start()

    $UI.ChampRecherche.Add_TextChanged({ Invoke-Frappe })
    # De retour dans le champ avec un texte : les résultats reviennent. Vide : la liste se prépare avant la première lettre.
    $UI.ChampRecherche.Add_GotKeyboardFocus({
            if ($UI.ChampRecherche.Text.Trim() -and -not $UI.OngletRecherche.IsChecked) { $UI.OngletRecherche.IsChecked = $true }
            else { [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action] { Update-IndexAncien }) }
        })
    $UI.ChampRecherche.Add_PreviewKeyDown({ param($source, $e)
            if ($e.Key -eq 'Return' -and $script:Trouves) { $e.Handled = $true; $script:MinuteurFrappe.Stop(); Show-Trouves; if ($script:Trouves) { Open-Trouve $script:Trouves[0] } }
            elseif ($e.Key -eq 'Down' -and $UI.ListeRecherche.Children.Count) { $e.Handled = $true; [void]$UI.ListeRecherche.Children[0].FindName('Droite').Children[0].Focus() }
        })
    $Fenetre.Add_PreviewKeyDown({ param($source, $e) if ($e.Key -eq 'F' -and [Windows.Input.Keyboard]::Modifiers -eq 'Control') { $e.Handled = $true; Open-Recherche } })
}
