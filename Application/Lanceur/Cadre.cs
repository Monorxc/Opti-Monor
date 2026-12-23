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

    [StructLayout(LayoutKind.Sequential)] struct Coin { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct Tailles { public Coin Reserve, Taille, Position, Mini, Maxi; }
    [StructLayout(LayoutKind.Sequential)] struct Zone { public int Gauche, Haut, Droite, Bas; }
    [StructLayout(LayoutKind.Sequential)] struct Ecran { public int Taille; public Zone Tout, Travail; public int Options; }
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, int options);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Zone r);
    [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr ecran, ref Ecran infos);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int numero, ref int valeur, int taille);
}
