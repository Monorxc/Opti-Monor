// Toutes les couleurs de l'application, pour chaque thème, sauf celles des logos de la barre des tâches (Batteries.cs).
// Apparence.ps1 demande une palette et la pose sur la fenêtre. Compilé dans Opti Monor.exe.
using System;
using System.Collections;
using System.Globalization;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

public static class Palette
{
    static Color Lire(string couleur) { return (Color)ColorConverter.ConvertFromString(couleur); }
    static double Borner(double v) { return Math.Max(0, Math.Min(1, v)); }

    public static Brush Pinceau(string couleur)
    {
        var p = (Brush)new BrushConverter().ConvertFromString(couleur);
        if (p.CanFreeze) p.Freeze();
        return p;
    }

    // La même couleur, plus ou moins transparente. force : de 0 (invisible) à 1.
    public static string Alpha(string couleur, double force) { return "#" + ((int)Math.Round(255 * Borner(force))).ToString("X2", CultureInfo.InvariantCulture) + couleur.Substring(couleur.Length - 6); }

    // dessus posé sur dessous, en une seule couleur. Un dégradé entre deux transparences différentes serait plus clair au milieu.
    public static string Ajouter(string dessous, string dessus)
    {
        Color a = Lire(dessous), b = Lire(dessus);
        double reste = a.ScA * (1 - b.ScA), total = b.ScA + reste;
        if (total <= 0) return "#00000000";
        Func<byte, byte, int> meler = (x, y) => (int)Math.Round((y * b.ScA + x * reste) / total);
        return string.Format(CultureInfo.InvariantCulture, "#{0:X2}{1:X2}{2:X2}{3:X2}", (int)Math.Round(255 * total), meler(a.R, b.R), meler(a.G, b.G), meler(a.B, b.B));
    }

    // Une grande tache de lumière. x, y : son centre, de 0 à 1.
    public static Brush Halo(string couleur, double force, double x, double y, double largeur, double hauteur)
    {
        var h = new RadialGradientBrush { Center = new Point(x, y), GradientOrigin = new Point(x, y), RadiusX = largeur, RadiusY = hauteur };
        foreach (var e in new[] { new[] { 0.0, 1.0 }, new[] { 0.4, 0.62 }, new[] { 0.72, 0.2 }, new[] { 1.0, 0.0 } }) h.GradientStops.Add(new GradientStop(Lire(Alpha(couleur, force * e[1])), e[0]));
        h.Freeze();
        return h;
    }

    public static Brush Degrade(string debut, string fin, double ou)
    {
        var d = new LinearGradientBrush(Lire(debut), Lire(fin), new Point(0, 0), new Point(1, 1));
        d.GradientStops[1].Offset = ou;
        d.Freeze();
        return d;
    }

    // Clé -> couleur ou pinceau. t : la transparence, de 0 à 0,8.
    public static Hashtable Creer(bool clair, string degrade, double t)
    {
        var rouge = string.Equals(degrade, "Rouge", StringComparison.OrdinalIgnoreCase);
        var lumiere = string.Equals(degrade, "Aucun", StringComparison.OrdinalIgnoreCase) ? 0 : 1;
        var chaud = rouge ? (clair ? "#FF5E70" : "#F0384E") : (clair ? "#FF9450" : "#FF7430");
        var p = new Hashtable(StringComparer.CurrentCultureIgnoreCase);
        if (clair)
        {
            p["Fond"] = "#E8EDF3"; p["FondMenu"] = Alpha("#FFFFFF", 1 - t * 0.9); p["Panneau"] = Alpha("#FFFFFF", 1 - t * 0.75); p["Flottant"] = "#FFFFFF"; p["Creux"] = "#D9FFFFFF"; p["Dalle"] = "#F2FFFFFF"; p["Voile"] = "#6B1B2433";
            p["Survol"] = "#101E2D46"; p["SurvolFort"] = "#1E1E2D46"; p["Choisi"] = "#241E2D46"; p["OngletSurvol"] = "#0D1E2D46"; p["OngletChoisi"] = "#171E2D46";
            p["Trait"] = "#1C1E2D46"; p["Bord"] = "#4D1E2D46"; p["BordBouton"] = "#2B1E2D46"; p["BordFort"] = "#801E2D46";
            p["Texte"] = "#1B1D22"; p["Discret"] = "#4B505A"; p["SurAccent"] = "#FFFFFF"; p["AccentBureau"] = "#1C67B8"; p["AccentJeu"] = "#B93C0C";
            p["Alerte"] = "#774B00"; p["Haute"] = "#006DB5"; p["Charge"] = "#2A762F"; p["Moyenne"] = "#7A6500"; p["Basse"] = "#9A5200"; p["Critique"] = "#C0261B";
            p["Encre"] = Degrade("#1C6FD0", "#D9480F", 1);
            p["HaloHaut"] = Halo("#6C98FF", 0.42 * lumiere, 0, 0, 0.8, 0.75); p["HaloBas"] = Halo(chaud, 0.32 * lumiere, 1, 1, 0.75, 0.7);
        }
        else
        {
            p["Fond"] = "#101218"; p["FondMenu"] = Alpha("#171A21", 1 - t); p["Panneau"] = Alpha("#1F232C", 1 - t); p["Flottant"] = "#20242D"; p["Creux"] = "#4D000000"; p["Dalle"] = "#C7080A0E"; p["Voile"] = "#A806080C";
            p["Survol"] = "#17FFFFFF"; p["SurvolFort"] = "#26FFFFFF"; p["Choisi"] = "#30FFFFFF"; p["OngletSurvol"] = "#0FFFFFFF"; p["OngletChoisi"] = "#1FFFFFFF";
            p["Trait"] = "#1AFFFFFF"; p["Bord"] = "#42FFFFFF"; p["BordBouton"] = "#24FFFFFF"; p["BordFort"] = "#73FFFFFF";
            p["Texte"] = "#F1F2F4"; p["Discret"] = "#B4B8C2"; p["SurAccent"] = "#14151A"; p["AccentBureau"] = "#6FB1EA"; p["AccentJeu"] = "#FF8A5B";
            p["Alerte"] = "#E9B44C"; p["Haute"] = "#00B4FF"; p["Charge"] = "#6CCB5F"; p["Moyenne"] = "#FFE23C"; p["Basse"] = "#FFB03A"; p["Critique"] = "#FF6F64";
            p["Encre"] = Degrade("#5DB2FF", "#FF7A3D", 1);
            p["HaloHaut"] = Halo("#2F7DF2", 0.42 * lumiere, 0, 0, 0.8, 0.75); p["HaloBas"] = Halo(chaud, 0.3 * lumiere, 1, 1, 0.75, 0.7);
        }
        foreach (var mode in new[] { "Bureau", "Jeu" }) p["Fond" + mode] = Degrade(Ajouter((string)p["Panneau"], Alpha((string)p["Accent" + mode], clair ? 0.2 : 0.3)), (string)p["Panneau"], 0.85);
        p["FondEcran"] = "Transparent";
        return p;
    }

    // Les mêmes couleurs, prêtes à être posées sur la fenêtre.
    public static ResourceDictionary Livre(Hashtable palette)
    {
        var livre = new ResourceDictionary();
        foreach (DictionaryEntry e in palette) { var texte = e.Value as string; livre[(string)e.Key] = texte == null ? e.Value : Pinceau(texte); }
        return livre;
    }

    // Jusqu'où une image de fond peut se voir sans gêner la lecture : son point le plus gênant décide.
    public static double ForceFond(BitmapSource image, bool clair)
    {
        var petite = new TransformedBitmap(image, new ScaleTransform(0.1, 0.1));
        var points = new byte[petite.PixelWidth * petite.PixelHeight * 4];
        petite.CopyPixels(points, petite.PixelWidth * 4, 0);
        double mini = 255, maxi = 0;
        for (var i = 0; i < points.Length; i += 4)
        {
            var gris = 0.114 * points[i] + 0.587 * points[i + 1] + 0.299 * points[i + 2];
            mini = Math.Min(mini, gris); maxi = Math.Max(maxi, gris);
        }
        var force = clair ? (236 - 204) / Math.Max(1, 236 - mini) : (72 - 18) / Math.Max(1, maxi - 18);
        return Math.Max(0.1, Math.Min(0.7, force));
    }
}
