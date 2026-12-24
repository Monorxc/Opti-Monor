// Le cadre de la fenêtre : sans barre de titre de Windows, donc avec nos propres boutons, mais avec tout ce que Windows sait faire
// (choix de disposition en survolant « Agrandir », ombre, coins arrondis, plein écran qui respecte la barre des tâches).
// Compilé dans Opti Monor.exe ; Apparence.ps1 s'en sert.
using System;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;

public static class Cadre
{
    static Window fenetre;
    static FrameworkElement agrandir;

    public static void Poser(Window f, FrameworkElement boutonAgrandir)
    {
        fenetre = f;
        agrandir = boutonAgrandir;
        HwndSource.FromHwnd(new WindowInteropHelper(f).Handle).AddHook(Ecouter);
    }

    // Le liseré et l'ombre que Windows dessine autour.
    public static void Colorer(bool sombre)
    {
        if (fenetre == null) return;
        int valeur = sombre ? 1 : 0;
        try { DwmSetWindowAttribute(new WindowInteropHelper(fenetre).Handle, 20, ref valeur, 4); } catch { }
    }

    static void Etat(string valeur) { if (!Equals(agrandir.Tag, valeur)) agrandir.Tag = valeur; }

    static bool SurAgrandir(IntPtr lParam)
    {
        if (!agrandir.IsVisible || PresentationSource.FromVisual(agrandir) == null) return false;
        long l = lParam.ToInt64();
        var p = agrandir.PointFromScreen(new Point((short)(l & 0xFFFF), (short)((l >> 16) & 0xFFFF)));
        return p.X >= 0 && p.Y >= 0 && p.X < agrandir.ActualWidth && p.Y < agrandir.ActualHeight;
    }

    static IntPtr Ecouter(IntPtr h, int message, IntPtr wParam, IntPtr lParam, ref bool traite)
    {
        switch (message)
        {
            case 0x0084:   // où est la souris ? Répondre « Agrandir » fait apparaître les dispositions de Windows 11
                if (SurAgrandir(lParam)) { if (!Equals(agrandir.Tag, "Appui")) Etat("Survol"); traite = true; return new IntPtr(9); }
                Etat(null);
                break;
            case 0x02A2: Etat(null); break;
            case 0x00A1: if (wParam.ToInt64() == 9) { Etat("Appui"); traite = true; } break;
            case 0x00A2:
                if (wParam.ToInt64() != 9) break;
                traite = true;
                if (Equals(agrandir.Tag, "Appui")) Basculer();
                Etat(null);
                break;
            case 0x0024: Limiter(h, lParam); break;
            case 0x001A: if (wParam.ToInt64() == 0x2F && DateTime.UtcNow < suivi) fenetre.Dispatcher.BeginInvoke(new Action(Ranger)); break;   // la barre des tâches se replace un peu après l'écran
        }
        return IntPtr.Zero;
    }

    public static void Basculer() { fenetre.WindowState = fenetre.WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized; }

    // De combien la fenêtre agrandie dépasse de l'écran : Windows y range ses bords, le contenu doit s'écarter d'autant.
    public static double Debord()
    {
        var h = new WindowInteropHelper(fenetre).Handle;
        var ecran = new Ecran { Taille = Marshal.SizeOf(typeof(Ecran)) };
        Zone r;
        if (fenetre.WindowState != WindowState.Maximized || !GetWindowRect(h, out r) || !GetMonitorInfo(MonitorFromWindow(h, 2), ref ecran)) return 0;
        return Math.Max(0, ecran.Travail.Gauche - r.Gauche) / PresentationSource.FromVisual(fenetre).CompositionTarget.TransformToDevice.M11;
    }

    // Barre des tâches masquée automatiquement : la fenêtre agrandie lui laisse un pixel pour revenir.
    static void Limiter(IntPtr h, IntPtr lParam)
    {
        var ecran = new Ecran { Taille = Marshal.SizeOf(typeof(Ecran)) };
        if (!GetMonitorInfo(MonitorFromWindow(h, 2), ref ecran) || ecran.Travail.Bas != ecran.Tout.Bas || ecran.Travail.Haut != ecran.Tout.Haut) return;
        var t = (Tailles)Marshal.PtrToStructure(lParam, typeof(Tailles));
        t.Position.X = ecran.Travail.Gauche - ecran.Tout.Gauche;
        t.Position.Y = ecran.Travail.Haut - ecran.Tout.Haut;
        t.Taille.X = ecran.Travail.Droite - ecran.Travail.Gauche;
        t.Taille.Y = ecran.Travail.Bas - ecran.Travail.Haut - 1;
        Marshal.StructureToPtr(t, lParam, true);
    }

    // ---- Tenir dans l'écran ----
    // Dans une petite résolution, la fenêtre peut dépasser de l'écran : « Garder » et « Revenir », tout en bas, seraient hors de vue.
    // Retenir, avant le changement, note sa place. Ranger, après, la fait tenir, et lui rend sa place quand l'écran est de nouveau assez grand.

    static string ecranRetenu;
    static Rect depart, place = Rect.Empty, rangee = Rect.Empty;   // la zone libre de l'écran avant ; la vraie place, depuis le coin de cette zone ; celle donnée en attendant
    static Size zonePlace, mini = Size.Empty;
    static DateTime suivi;

    static bool Pres(double a, double b) { return Math.Abs(a - b) < 2; }

    public static void Retenir()
    {
        string nom = null; Rect zone;
        if (fenetre == null || !Libre(ref nom, out zone)) return;
        var ici = fenetre.RestoreBounds;
        if (ici.IsEmpty) return;
        if (mini.IsEmpty) mini = new Size(fenetre.MinWidth, fenetre.MinHeight);
        // Déjà rétrécie par nous, et pas retaillée depuis : sa vraie place est celle d'avant.
        var deja = !rangee.IsEmpty && nom == ecranRetenu && Pres(ici.Width, rangee.Width) && Pres(ici.Height, rangee.Height)
            && (rangee.Size != place.Size || (Pres(ici.X, rangee.X) && Pres(ici.Y, rangee.Y)));
        if (!deja) { place = new Rect(ici.X - zone.X, ici.Y - zone.Y, ici.Width, ici.Height); zonePlace = zone.Size; }
        ecranRetenu = nom;
        depart = zone;
    }

    public static void Ranger()
    {
        Rect zone;
        if (fenetre == null || place.IsEmpty || !Libre(ref ecranRetenu, out zone) || zone == depart) return;
        suivi = DateTime.UtcNow.AddSeconds(3);
        rangee = Placer(place, zonePlace, zone);
        fenetre.MinWidth = Math.Min(mini.Width, rangee.Width); fenetre.MinHeight = Math.Min(mini.Height, rangee.Height);
        fenetre.Width = rangee.Width; fenetre.Height = rangee.Height;
        fenetre.Left = rangee.X; fenetre.Top = rangee.Y;
    }

    // Dans une zone de la même taille qu'avant, exactement au même endroit. Sinon au plus près, sans dépasser.
    public static Rect Placer(Rect place, Size avant, Rect zone)
    {
        if (zone.Size == avant) return new Rect(zone.X + place.X, zone.Y + place.Y, place.Width, place.Height);
        double l = Math.Min(place.Width, zone.Width), h = Math.Min(place.Height, zone.Height);
        return new Rect(zone.X + Math.Max(0, Math.Min(place.X, zone.Width - l)), zone.Y + Math.Max(0, Math.Min(place.Y, zone.Height - h)), l, h);
    }

    // L'écran de ce nom, ou celui de la fenêtre si aucun n'est donné, sans la barre des tâches. Faux s'il n'est plus branché.
    static bool Libre(ref string nom, out Rect zone)
    {
        zone = Rect.Empty;
        var source = PresentationSource.FromVisual(fenetre);
        if (source == null) return false;
        var ecran = new EcranNomme { Taille = Marshal.SizeOf(typeof(EcranNomme)) };
        if (nom == null) { if (!GetMonitorInfo(MonitorFromWindow(new WindowInteropHelper(fenetre).Handle, 2), ref ecran)) return false; }
        else
        {
            var cherche = nom; var trouve = false;
            EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr e, IntPtr dessin, IntPtr bords, IntPtr rien) { trouve = GetMonitorInfo(e, ref ecran) && ecran.Nom == cherche; return !trouve; }, IntPtr.Zero);
            if (!trouve) return false;
        }
        nom = ecran.Nom;
        var echelle = source.CompositionTarget.TransformToDevice;
        var t = ecran.Travail;
        zone = new Rect(t.Gauche / echelle.M11, t.Haut / echelle.M22, (t.Droite - t.Gauche) / echelle.M11, (t.Bas - t.Haut) / echelle.M22);
        return true;
    }

    [StructLayout(LayoutKind.Sequential)] struct Coin { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct Tailles { public Coin Reserve, Taille, Position, Mini, Maxi; }
    [StructLayout(LayoutKind.Sequential)] struct Zone { public int Gauche, Haut, Droite, Bas; }
    [StructLayout(LayoutKind.Sequential)] struct Ecran { public int Taille; public Zone Tout, Travail; public int Options; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct EcranNomme { public int Taille; public Zone Tout, Travail; public int Options; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom; }
    delegate bool UnEcran(IntPtr ecran, IntPtr dessin, IntPtr bords, IntPtr rien);
    [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr dessin, IntPtr zone, UnEcran action, IntPtr rien);
    [DllImport("user32.dll", EntryPoint = "GetMonitorInfoW", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr ecran, ref EcranNomme infos);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, int options);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Zone r);
    [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr ecran, ref Ecran infos);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int numero, ref int valeur, int taille);
}
