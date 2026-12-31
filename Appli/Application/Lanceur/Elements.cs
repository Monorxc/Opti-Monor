// Les briques de la fenêtre : une ligne, une rangée avec son interrupteur, un menu déroulant, un bouton, un dessin, un champ de recherche.
// Controles.ps1 et Recherche.ps1 les demandent, puis y mettent ce qu'il faut. Compilé dans Opti Monor.exe.
// Chaque brique est rendue comme une table de PowerShell : $ligne.Titre, $rangee.Bascule...
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Management.Automation;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Effects;
using Trace = System.Windows.Shapes.Path;
using Forme = System.Windows.Shapes.Shape;

public static class Elements
{
    // Ce que PowerShell fait d'un clic. Agir : action, donnée, nouvelle valeur. Cliquer : action, donnée. Filtrer : onglet, texte cherché.
    public static Action<object, object, object> Agir;
    public static Action<object, object> Cliquer;
    public static Action<string, string> Filtrer;

    static Window fenetre;
    static bool enAffichage;   // un changement fait par le programme n'est pas un clic

    // Tous les éléments nommés de la fenêtre. Ceux qui sont à l'intérieur des styles n'en font pas partie : FindName les ignore.
    public static Hashtable Nommes(Window f, string xaml)
    {
        fenetre = f;
        var table = Table();
        foreach (Match m in Regex.Matches(xaml, "x:Name=\"(\\w+)\"")) { var e = f.FindName(m.Groups[1].Value); if (e != null) table[m.Groups[1].Value] = e; }
        // Le style « Bloc » cache les listes vides en regardant leur hauteur. Posé avant que la liste existe, il ne la voit pas : on le repose.
        var bloc = (Style)f.FindResource("Bloc");
        foreach (var e in table.Values)
        {
            var panneau = e as Panel;
            var cadre = panneau == null ? null : panneau.Parent as Border;
            if (cadre != null && cadre.Style == bloc) { cadre.Style = null; cadre.Style = bloc; }
        }
        return table;
    }

    // ------------------------------------------------------------ Outils ------

    static Hashtable Table() { return new Hashtable(StringComparer.CurrentCultureIgnoreCase); }
    static object Nu(object o) { var p = o as PSObject; return p == null || p.BaseObject is PSCustomObject ? o : p.BaseObject; }
    static string Texte(object o) { return o == null ? "" : LanguagePrimitives.ConvertTo<string>(o); }

    // La valeur d'une table ou d'un objet de PowerShell, sans distinction.
    static object Lire(object o, string nom)
    {
        var table = Nu(o) as IDictionary;
        if (table != null) return table[nom];
        var p = o == null ? null : PSObject.AsPSObject(o).Properties[nom];
        return p == null ? null : p.Value;
    }

    // Rien, un seul élément ou une liste : comme foreach dans PowerShell.
    static IEnumerable<object> Suite(object o)
    {
        var nu = Nu(o);
        if (nu == null) yield break;
        if (nu is IEnumerable && !(nu is string) && !(nu is IDictionary) && !(nu is UIElement)) { foreach (var e in (IEnumerable)nu) yield return e; }
        else yield return o;
    }

    static Visibility Si(bool visible) { return visible ? Visibility.Visible : Visibility.Collapsed; }
    static void Couleur(FrameworkElement e, DependencyProperty quoi, string cle) { e.SetResourceReference(quoi, cle); }

    // Avec un nom, un élément se retrouve depuis son bloc avec FindName.
    static T Nommer<T>(FrameworkElement bloc, string nom, T element) where T : FrameworkElement
    {
        if (NameScope.GetNameScope(bloc) == null) NameScope.SetNameScope(bloc, new NameScope());
        element.Name = nom;
        bloc.RegisterName(nom, element);
        return element;
    }

    static TextBlock Bloc(double taille, bool gras, string couleur)
    {
        var t = new TextBlock { TextWrapping = TextWrapping.Wrap };
        if (taille > 0) t.FontSize = taille;
        if (gras) t.FontWeight = FontWeights.SemiBold;
        if (couleur != null) Couleur(t, TextBlock.ForegroundProperty, couleur);
        return t;
    }

    static Border Cadre() { var b = new Border { BorderThickness = new Thickness(0, 1, 0, 0) }; Couleur(b, Border.BorderBrushProperty, "Trait"); return b; }

    static Hashtable Reperes(object donnee, object action) { var t = Table(); t["Donnee"] = donnee; t["Action"] = action; return t; }

    // Un texte vide ne prend pas de place.
    public static void MettreTexte(TextBlock bloc, string texte)
    {
        texte = Langue.Lire(texte ?? "");
        if (!string.Equals(bloc.Text, texte, StringComparison.Ordinal)) bloc.Text = texte;
        bloc.Visibility = Si(texte.Length > 0);
    }

    // ------------------------------------------------------------ Lignes ------

    // controles : ce qui va à droite. Côte à côte, ou l'un sous l'autre.
    public static Hashtable Ligne(string titre, string detail, object controles, bool coteACote)
    {
        var bloc = Cadre();
        bloc.Uid = "Ligne";   // pour la recherche
        bloc.Padding = new Thickness(0, 12, 0, 13);
        var contenu = Nommer(bloc, "Contenu", new DockPanel());
        var icone = Nommer(bloc, "Icone", new TextBlock { FontSize = 20, Width = 38, Visibility = Visibility.Collapsed });
        Couleur(icone, FrameworkElement.StyleProperty, "Icone");
        DockPanel.SetDock(icone, Dock.Left);
        var droite = Nommer(bloc, "Droite", new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(20, 0, 0, 0) });
        DockPanel.SetDock(droite, Dock.Right);
        var textes = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        var leTitre = Nommer(bloc, "Titre", Bloc(0, true, null));
        var leDetail = Nommer(bloc, "Detail", Bloc(13, false, "Discret"));
        leDetail.Margin = new Thickness(0, 2, 0, 0);
        leTitre.Text = Langue.Lire(titre ?? "");
        MettreTexte(leDetail, detail);
        textes.Children.Add(leTitre); textes.Children.Add(leDetail);
        contenu.Children.Add(icone); contenu.Children.Add(droite); contenu.Children.Add(textes);
        bloc.Child = contenu;

        if (coteACote) droite.Orientation = Orientation.Horizontal;
        foreach (var c in Suite(controles))
        {
            var e = Nu(c) as FrameworkElement;
            if (e == null) continue;
            if (droite.Children.Count > 0) e.Margin = coteACote ? new Thickness(8, 0, 0, 0) : new Thickness(0, 6, 0, 0);
            droite.Children.Add(e);
        }
        var l = Table();
        l["Bloc"] = bloc; l["Titre"] = leTitre; l["Detail"] = leDetail; l["Droite"] = droite;
        return l;
    }

    public static void Detail(TextBlock bloc, string texte, bool alerte)
    {
        MettreTexte(bloc, texte);
        Couleur(bloc, TextBlock.ForegroundProperty, alerte ? "Alerte" : "Discret");
    }

    // Nom, explication, état, interrupteur. Sans action, pas d'interrupteur.
    public static Hashtable Rangee(string nom, string description, object donnee, object action)
    {
        var bloc = Cadre();
        bloc.Uid = "Ligne";
        var grille = new Grid();
        grille.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grille.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto, MinWidth = 120 });   // juste la place de l'état : le reste va à l'explication
        grille.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var marque = Nommer(bloc, "Marque", new Border { Width = 3, HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(-12, 10, 0, 10), CornerRadius = new CornerRadius(1.5), Visibility = Visibility.Hidden });
        Couleur(marque, Border.BackgroundProperty, "Accent");

        var gauche = new StackPanel { Margin = new Thickness(0, 12, 20, 13) };
        var leNom = Nommer(bloc, "Nom", Bloc(0, true, null));
        var laDescription = Nommer(bloc, "Description", Bloc(13, false, "Discret"));
        laDescription.Margin = new Thickness(0, 2, 0, 0);
        leNom.Text = Langue.Lire(nom ?? ""); laDescription.Text = Langue.Lire(description ?? "");
        gauche.Children.Add(leNom); gauche.Children.Add(laDescription);

        var milieu = new StackPanel { MaxWidth = 174, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
        var etat = Nommer(bloc, "Etat", Bloc(13, false, null));
        var conseil = Nommer(bloc, "Conseil", new TextBlock { FontSize = 12 });
        Couleur(conseil, TextBlock.ForegroundProperty, "Discret");
        etat.TextAlignment = conseil.TextAlignment = TextAlignment.Right;
        etat.Visibility = conseil.Visibility = Visibility.Collapsed;
        milieu.Children.Add(etat); milieu.Children.Add(conseil);
        Grid.SetColumn(milieu, 1);

        var bascule = Nommer(bloc, "Bascule", new ToggleButton { VerticalAlignment = VerticalAlignment.Center });
        Couleur(bascule, FrameworkElement.StyleProperty, "Bascule");
        Brancher(bascule, nom, donnee, action);
        if (Nu(action) == null) bascule.Visibility = Visibility.Hidden;   // garde sa place, pour que les textes restent alignés
        Grid.SetColumn(bascule, 2);

        grille.Children.Add(marque); grille.Children.Add(gauche); grille.Children.Add(milieu); grille.Children.Add(bascule);
        bloc.Child = grille;

        var r = Table();
        r["Bloc"] = bloc; r["Lu"] = null; r["Voulu"] = null; r["Attente"] = false;
        r["Marque"] = marque; r["Nom"] = leNom; r["Description"] = laDescription; r["Etat"] = etat; r["Conseil"] = conseil; r["Bascule"] = bascule;
        return r;
    }

    // Une ligne de la petite fenêtre « avant → après », ou un titre.
    public static FrameworkElement LigneFiche(object ligne)
    {
        var groupe = Texte(Lire(ligne, "Groupe"));
        if (groupe.Length > 0) return new TextBlock { Text = Langue.Lire(groupe), FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 18, 0, 8), Tag = "Groupe" };

        var bloc = Cadre();
        bloc.Padding = new Thickness(0, 9, 10, 10);
        var tout = new StackPanel();
        var rang = new DockPanel();
        var droite = Nommer(bloc, "Droite", new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center });
        DockPanel.SetDock(droite, Dock.Right);
        var grille = new Grid();
        foreach (var largeur in new[] { new GridLength(2.2, GridUnitType.Star), new GridLength(1, GridUnitType.Star), new GridLength(30), new GridLength(1, GridUnitType.Star) }) grille.ColumnDefinitions.Add(new ColumnDefinition { Width = largeur });

        var libelle = Nommer(bloc, "Libelle", new StackPanel { Margin = new Thickness(0, 0, 12, 0), VerticalAlignment = VerticalAlignment.Center });
        var nom = Nommer(bloc, "Nom", Bloc(0, false, null));
        var detail = Nommer(bloc, "Detail", Bloc(13, false, "Discret"));
        detail.Margin = new Thickness(0, 1, 0, 0);
        libelle.Children.Add(nom); libelle.Children.Add(detail);
        var avant = Nommer(bloc, "Avant", Bloc(0, false, "Discret"));
        avant.TextAlignment = TextAlignment.Right;
        var fleche = Nommer(bloc, "Fleche", new TextBlock { Text = "→", TextAlignment = TextAlignment.Center });
        Couleur(fleche, TextBlock.ForegroundProperty, "Discret");
        var apres = Nommer(bloc, "Apres", Bloc(0, true, "Accent"));
        avant.VerticalAlignment = fleche.VerticalAlignment = apres.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(avant, 1); Grid.SetColumn(fleche, 2); Grid.SetColumn(apres, 3);
        foreach (var e in new UIElement[] { libelle, avant, fleche, apres }) grille.Children.Add(e);
        var souci = Nommer(bloc, "Souci", Bloc(13, false, "Alerte"));
        souci.Margin = new Thickness(0, 3, 0, 0);
        rang.Children.Add(droite); rang.Children.Add(grille);
        tout.Children.Add(rang); tout.Children.Add(souci);
        bloc.Child = tout;

        MettreTexte(nom, Texte(Lire(ligne, "Nom"))); MettreTexte(detail, Texte(Lire(ligne, "Detail"))); MettreTexte(souci, Texte(Lire(ligne, "Souci")));
        MettreTexte(avant, Texte(Lire(ligne, "Avant"))); MettreTexte(apres, Texte(Lire(ligne, "Apres")));
        if (apres.Text.Length == 0) { avant.Visibility = fleche.Visibility = Visibility.Collapsed; Grid.SetColumnSpan(libelle, 4); }
        foreach (var c in Suite(Lire(ligne, "Controle"))) { var e = Nu(c) as UIElement; if (e != null) droite.Children.Add(e); }
        return bloc;
    }

    // ---------------------------------------------- Interrupteur, bouton, menu ------

    // Checked et Unchecked plutôt que Click : marche aussi au clavier et avec un lecteur d'écran.
    static void Brancher(ToggleButton bouton, string nom, object donnee, object action)
    {
        bouton.Tag = Reperes(donnee, action);
        AutomationProperties.SetName(bouton, nom ?? "");
        bouton.Checked += Bascule_;
        bouton.Unchecked += Bascule_;
    }
    static void Bascule_(object source, RoutedEventArgs e)
    {
        var bouton = (ToggleButton)source;
        if (!enAffichage && Agir != null) Agir(Lire(bouton.Tag, "Action"), Lire(bouton.Tag, "Donnee"), bouton.IsChecked == true);
    }

    public static ToggleButton Bascule(string nom, bool actif, object donnee, object action)
    {
        var bouton = new ToggleButton { IsChecked = actif, Style = (Style)fenetre.FindResource("Bascule"), HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
        Brancher(bouton, nom, donnee, action);
        return bouton;
    }

    // etat : vrai, faux, ou rien pour « en partie ». Ne déclenche pas l'action.
    public static void PoserBascule(ToggleButton bouton, object etat)
    {
        var avant = enAffichage;
        enAffichage = true;
        try { bouton.IsChecked = Nu(etat) == null ? (bool?)null : LanguagePrimitives.IsTrue(etat); }
        finally { enAffichage = avant; }
    }

    public static Button Bouton(string texte, object donnee, object action, bool principal)
    {
        var bouton = new Button { Content = texte ?? "", Tag = Reperes(donnee, action), VerticalAlignment = VerticalAlignment.Center };
        if (principal) bouton.Style = (Style)fenetre.FindResource("Principal");
        bouton.Click += (s, e) => { var b = (Button)s; if (Cliquer != null) Cliquer(Lire(b.Tag, "Action"), Lire(b.Tag, "Donnee")); };
        return bouton;
    }

    public static ComboBox Menu(string nom, object options, object valeur, object donnee, object action, double largeur)
    {
        var reperes = Reperes(donnee, action);
        reperes["Options"] = "";
        var menu = new ComboBox { Width = largeur, Tag = reperes };
        AutomationProperties.SetName(menu, nom ?? "");
        Remplir(menu, options, valeur);
        menu.SelectionChanged += (s, e) =>
        {
            var m = (ComboBox)s;
            var choisi = m.SelectedItem as ComboBoxItem;
            if (!enAffichage && choisi != null && Agir != null) Agir(Lire(m.Tag, "Action"), Lire(m.Tag, "Donnee"), choisi.Tag);
        };
        // La molette fait défiler la page : sans ça, elle changerait le réglage au passage.
        menu.PreviewMouseWheel += (s, e) =>
        {
            var m = (ComboBox)s;
            if (m.IsDropDownOpen) return;
            e.Handled = true;
            var parent = m.Parent as UIElement;
            if (parent != null) parent.RaiseEvent(new MouseWheelEventArgs(e.MouseDevice, e.Timestamp, e.Delta) { RoutedEvent = UIElement.MouseWheelEvent });
        };
        return menu;
    }

    // options : liste de @{ Texte; Valeur }. Une valeur absente de la liste y est ajoutée, pour ne rien cacher.
    public static void Remplir(ComboBox menu, object options, object valeur)
    {
        var voulue = Texte(valeur);
        var liste = new List<KeyValuePair<string, object>>();
        var rang = -1;
        foreach (var o in Suite(options))
        {
            var v = Lire(o, "Valeur");
            if (rang < 0 && Pareil(Texte(v), voulue)) rang = liste.Count;
            liste.Add(new KeyValuePair<string, object>(Texte(Lire(o, "Texte")), v));
        }
        if (rang < 0) { rang = liste.Count; liste.Add(new KeyValuePair<string, object>(Langue.Dire("%1 (indisponible)", voulue), valeur)); }
        var signature = new StringBuilder();
        foreach (var o in liste) signature.Append(o.Key).Append('=').Append(Texte(o.Value)).Append('|');

        var avant = enAffichage;
        enAffichage = true;
        try
        {
            var reperes = Nu(menu.Tag) as IDictionary;
            if (reperes == null || Texte(reperes["Options"]) != signature.ToString())
            {
                menu.Items.Clear();
                foreach (var o in liste) menu.Items.Add(new ComboBoxItem { Content = o.Key, Tag = o.Value });
                if (reperes != null) reperes["Options"] = signature.ToString();
            }
            menu.SelectedIndex = rang;
        }
        finally { enAffichage = avant; }
    }
    static bool Pareil(string a, string b) { return string.Compare(a, b, CultureInfo.InvariantCulture, CompareOptions.IgnoreCase) == 0; }

    // ------------------------------------------------------------ Dessins ------

    // Un appareil, comme dans la barre des tâches. type : souris, clavier, casque, manette, autre. teinte : un pinceau du thème.
    public static Grid Dessin(string type, double taille, string teinte, Thickness marge)
    {
        var forme = new Grid { Width = 24, Height = 24, Margin = marge, VerticalAlignment = VerticalAlignment.Center, LayoutTransform = new ScaleTransform(taille / 24, taille / 24) };
        // Un voile à l'intérieur (pas dans l'arceau du casque, qui est ouvert), puis le tracé, puis ce qui est rempli.
        foreach (var partie in new[] { "Voile", "Trait", "Plein" })
        {
            var voile = partie == "Voile";
            if (voile && Pareil(type, "casque")) continue;
            var cle = (voile ? "Trait" : partie) + "-" + type;
            if (!fenetre.Resources.Contains(cle)) continue;
            var dessin = new Trace { StrokeThickness = 1.65, StrokeLineJoin = PenLineJoin.Round, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, Tag = partie };
            if (voile) dessin.Opacity = 0.14;
            Couleur(dessin, Trace.DataProperty, cle);
            Couleur(dessin, partie == "Trait" ? Forme.StrokeProperty : Forme.FillProperty, teinte);
            forme.Children.Add(dessin);
        }
        forme.Effect = new DropShadowEffect { ShadowDepth = 0, BlurRadius = 9, Color = ((SolidColorBrush)fenetre.FindResource(teinte)).Color };
        return forme;
    }

    // ------------------------------------------------------ Champs de recherche ------

    // Le champ en haut d'une section, et le message quand rien ne correspond.
    public static Hashtable ChampSection(Panel racine, string onglet, string nom, object boutonPartout)
    {
        var champ = new TextBox { Style = (Style)fenetre.FindResource("Recherche"), Tag = Langue.Dire("Rechercher ici"), Width = 220, Margin = new Thickness(16, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center, Uid = onglet };
        AutomationProperties.SetName(champ, Langue.Dire("Rechercher dans %1", nom));
        DockPanel.SetDock(champ, Dock.Right);
        var premier = racine.Children[0];
        var rang = premier as DockPanel;
        if (rang != null) { champ.Margin = new Thickness(16, 0, 12, 0); rang.Children.Insert(rang.Children.Count - 1, champ); }   // à gauche des boutons
        else
        {
            rang = new DockPanel();
            racine.Children.RemoveAt(0);
            rang.Children.Add(champ); rang.Children.Add(premier);
            racine.Children.Insert(0, rang);
        }
        var message = new DockPanel { Margin = new Thickness(0, 14, 0, 4), Visibility = Visibility.Collapsed, LastChildFill = false };
        var texte = new TextBlock { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
        var partout = (Button)Nu(boutonPartout);
        message.Children.Add(texte); message.Children.Add(partout);
        racine.Children.Insert(1, message);
        champ.TextChanged += (s, e) => { var c = (TextBox)s; if (Filtrer != null) Filtrer(c.Uid, c.Text); };
        Effacer(champ);

        var f = Table();
        f["Champ"] = champ; f["Message"] = message; f["Texte"] = texte; f["Partout"] = partout;
        f["Caches"] = new object[0]; f["Panneaux"] = null; f["Empreinte"] = "";
        return f;
    }

    // La croix du champ, et la touche Échap.
    public static void Effacer(TextBox champ)
    {
        // La croix n'existe qu'une fois le champ dessiné : on l'attend sans le dessiner d'avance.
        champ.AddHandler(ButtonBase.ClickEvent, new RoutedEventHandler((s, e) =>
        {
            var croix = e.OriginalSource as FrameworkElement;
            if (croix == null || croix.Name != "Effacer") return;
            e.Handled = true;
            champ.Text = ""; champ.Focus();
        }));
        champ.PreviewKeyDown += (s, e) => { if (e.Key == Key.Escape && champ.Text.Length > 0) { e.Handled = true; champ.Text = ""; } };
    }
}
