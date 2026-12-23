// La petite fenêtre d'ouverture : le M du logo s'écrit pendant que l'application se charge, puis s'efface. Elle ne fait jamais attendre.
// Elle a son propre fil : le chargement ne la saccade pas. Rien ne s'affiche si Windows a ses animations coupées, ou si elle est coupée dans « Apparence ».
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using Trace = System.Windows.Shapes.Path;
using System.Windows.Threading;

public static class Ouverture
{
    const double Cote = 132;
    static Window fenetre;
    static bool finie;

    public static bool Voulue(string dossier)
    {
        if (!SystemParameters.ClientAreaAnimation) return false;
        try { return !Regex.IsMatch(File.ReadAllText(Path.Combine(dossier, @"Application\Donnees\apparence.json")), "\"Ouverture\"\\s*:\\s*false"); }
        catch { return true; }   // pas encore de choix enregistré
    }

    public static void Commencer()
    {
        var fil = new Thread(() =>
        {
            try { Montrer(); Dispatcher.Run(); }
            catch { }   // une décoration ne doit jamais empêcher l'application de s'ouvrir
        });
        fil.SetApartmentState(ApartmentState.STA);
        fil.IsBackground = true;
        fil.Start();
    }

    // La fenêtre principale est là, ou une erreur va s'afficher.
    public static void Finir()
    {
        finie = true;
        var f = fenetre;
        if (f != null) f.Dispatcher.BeginInvoke(new Action(Effacer));
    }

    // La tuile et la signature. passage : le trait à dérouler pour l'écrire.
    static Grid Scene(out Trace passage)
    {
        var tuile = new DrawingVisual();
        using (var d = tuile.RenderOpen()) Logo.Dessiner(d, Cote, false, false);
        var fond = new System.Windows.Shapes.Rectangle { Width = Cote, Height = Cote, Fill = new VisualBrush(tuile) { Viewbox = new Rect(0, 0, Cote, Cote), ViewboxUnits = BrushMappingMode.Absolute } };

        // L'encre n'apparaît que là où la plume est passée : un trait large suit la ligne et sert de masque.
        const double plume = 34;
        passage = new Trace
        {
            Data = Geometry.Parse(Logo.Ligne), Stroke = Brushes.Black, StrokeThickness = plume, StrokeLineJoin = PenLineJoin.Round, StrokeStartLineCap = PenLineCap.Round,
            StrokeDashArray = new DoubleCollection { Logo.Longueur * 1.1 / plume, 1000 }, StrokeDashOffset = Logo.Longueur * 1.1 / plume, Width = 256, Height = 256
        };
        var encre = new Trace { Data = Geometry.Parse(Logo.Signature), Fill = Brushes.White, Width = 256, Height = 256 };
        encre.OpacityMask = new VisualBrush(passage) { Viewbox = new Rect(0, 0, 256, 256), ViewboxUnits = BrushMappingMode.Absolute, Viewport = new Rect(0, 0, 256, 256), ViewportUnits = BrushMappingMode.Absolute };
        encre.LayoutTransform = new ScaleTransform(Cote / 256, Cote / 256);

        var scene = new Grid { Opacity = 0 };
        scene.Children.Add(fond);
        scene.Children.Add(encre);
        return scene;
    }

    static void Montrer()
    {
        Trace passage;
        var scene = Scene(out passage);
        fenetre = new Window
        {
            WindowStyle = WindowStyle.None, AllowsTransparency = true, Background = Brushes.Transparent, ResizeMode = ResizeMode.NoResize, ShowInTaskbar = false, ShowActivated = false,
            Topmost = true, IsHitTestVisible = false, Focusable = false, SizeToContent = SizeToContent.WidthAndHeight, WindowStartupLocation = WindowStartupLocation.CenterScreen, Title = "", Content = scene
        };
        fenetre.SourceInitialized += (s, e) =>
        {
            var h = new WindowInteropHelper(fenetre).Handle;
            SetWindowLong(h, -20, GetWindowLong(h, -20) | 0x80 | 0x20 | 0x08000000);   // hors de Alt+Tab, traversée par la souris, jamais active
        };
        fenetre.Show();
        scene.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(1, TimeSpan.FromMilliseconds(140)));
        passage.BeginAnimation(System.Windows.Shapes.Shape.StrokeDashOffsetProperty, new DoubleAnimation(0, TimeSpan.FromMilliseconds(720)) { EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } });
        if (finie) Effacer();
        // Au cas où : l'application n'a jamais répondu.
        var limite = new DispatcherTimer { Interval = TimeSpan.FromSeconds(25) };
        limite.Tick += (s, e) => { limite.Stop(); Effacer(); };
        limite.Start();
    }

    static void Effacer()
    {
        var f = fenetre;
        if (f == null) return;
        fenetre = null;
        var fondu = new DoubleAnimation(0, TimeSpan.FromMilliseconds(200));
        fondu.Completed += (s, e) => { f.Close(); f.Dispatcher.BeginInvokeShutdown(DispatcherPriority.Background); };
        ((UIElement)f.Content).BeginAnimation(UIElement.OpacityProperty, fondu);
    }

    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int n);
    [DllImport("user32.dll")] static extern int SetWindowLong(IntPtr h, int n, int v);
}
