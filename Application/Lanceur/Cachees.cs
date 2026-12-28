// Les barres des tâches cachées, écran par écran. Fait partie de Batteries.exe.
// Windows ne sait cacher que toutes les barres des autres écrans à la fois. Ici, la fenêtre de la barre choisie est cachée, et sa place rendue aux autres fenêtres.
// L'Explorateur la remontre parfois (menu Démarrer, écran rebranché) : elle est recachée aussitôt. Il n'est ni modifié, ni prévenu, ni relancé.
// Personne ne reste sans barre : elle revient quand ce programme s'arrête. S'il est arrêté de force, un gardien, le même programme en plus petit, la remet.
//   Batteries.exe gardien <numéro>   attend la fin de ce programme, puis remet les barres notées dans ..\Donnees\barres.txt
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

static class Cachees
{
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr f, int quoi);
    [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint quoi, uint n, ref Win.Rect r, uint options);
    delegate void Vu(IntPtr h, uint quoi, IntPtr f, int objet, int enfant, uint fil, uint quand);
    [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint de, uint a, IntPtr module, Vu f, uint processus, uint fil, uint options);
    [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr f, out uint processus);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(System.Drawing.Point p, int options);
    [StructLayout(LayoutKind.Sequential)] struct Appel { public int Taille; public IntPtr Fenetre; public uint Message, Bord; public Win.Rect R; public IntPtr L; }
    [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint quoi, ref Appel a);

    // Tout ce qui touche Windows passe par là : les tests les remplacent.
    static Func<IntPtr, bool> Visible = Win.IsWindowVisible;
    static Action<IntPtr, bool> Montrer = (f, oui) => ShowWindowAsync(f, oui ? 8 : 0);   // sans jamais attendre l'Explorateur, ni prendre la main
    static Func<IntPtr, Win.Rect[]> Mesurer = Mesures;
    static Action<Win.Rect> Placer = r => SystemParametersInfo(0x2F, 0, ref r, 2);       // la place laissée aux fenêtres agrandies
    static Func<bool> Escamotable = () => { var a = new Appel { Taille = Marshal.SizeOf(typeof(Appel)) }; return ((int)SHAppBarMessage(4, ref a) & 1) != 0; };

    static Func<bool> Gardee = () => gardien != null && !gardien.HasExited;

    static readonly Dictionary<IntPtr, DateTime> cachees = new Dictionary<IntPtr, DateTime>();   // les barres cachées, et quand leur place a été rendue
    static readonly Vu regard = Regarder;
    static IntPtr crochet;
    static uint explorateur;
    static Process gardien;
    static string note = "";

    public static bool Une { get { return cachees.Count > 0; } }
    public static bool EstCachee(IntPtr barre) { return cachees.ContainsKey(barre); }

    // Le point d'une barre qui reste sur son écran, même quand elle se cache toute seule : elle glisse alors presque entière sur l'écran d'à côté.
    // $bord : 0 à gauche, 1 en haut, 2 à droite, 3 en bas.
    public static System.Drawing.Point Ancre(Win.Rect r, int bord)
    {
        int x = (r.G + r.D) / 2, y = (r.H + r.B) / 2;
        return bord == 0 ? new System.Drawing.Point(r.D - 1, y) : bord == 1 ? new System.Drawing.Point(x, r.B - 1) : bord == 2 ? new System.Drawing.Point(r.G, y) : new System.Drawing.Point(x, r.H);
    }
    public static string Ecran(IntPtr barre)
    {
        Win.Rect r;
        if (!Escamotable() || !Win.GetWindowRect(barre, out r)) return Win.EcranDe(barre);
        var a = new Appel { Taille = Marshal.SizeOf(typeof(Appel)) };
        return Win.EcranDe(barre, MonitorFromPoint(Ancre(r, SHAppBarMessage(5, ref a) == IntPtr.Zero ? 3 : (int)a.Bord), 2));
    }

    // L'écran, la place des fenêtres, la barre.
    static Win.Rect[] Mesures(IntPtr barre)
    {
        Win.Rect r;
        var info = new Win.Moniteur { Taille = Marshal.SizeOf(typeof(Win.Moniteur)) };
        return Win.GetWindowRect(barre, out r) && Win.GetMonitorInfo(Win.MonitorFromWindow(barre, 2), ref info) ? new[] { info.Ecran, info.Travail, r } : null;
    }

    // La place des fenêtres, avec ou sans celle de la barre. Seul le bord où elle est posée change : une autre barre, ailleurs, garde sa place.
    public static Win.Rect Place(Win.Rect ecran, Win.Rect travail, Win.Rect barre, bool avecBarre)
    {
        bool couchee = barre.D - barre.G >= barre.B - barre.H;
        if (couchee && barre.H - ecran.H > ecran.B - barre.B) { if (avecBarre ? travail.B == ecran.B : travail.B >= barre.H) travail.B = avecBarre ? barre.H : ecran.B; }
        else if (couchee) { if (avecBarre ? travail.H == ecran.H : travail.H <= barre.B) travail.H = avecBarre ? barre.B : ecran.H; }
        else if (barre.G - ecran.G > ecran.D - barre.D) { if (avecBarre ? travail.D == ecran.D : travail.D >= barre.G) travail.D = avecBarre ? barre.G : ecran.D; }
        else if (avecBarre ? travail.G == ecran.G : travail.G <= barre.D) travail.G = avecBarre ? barre.D : ecran.G;
        return travail;
    }
    static bool Memes(Win.Rect a, Win.Rect b) { return a.G == b.G && a.H == b.H && a.D == b.D && a.B == b.B; }

    static void Etendre(IntPtr barre, bool avecBarre)
    {
        var m = Mesurer(barre);
        if (m == null || Escamotable()) return;   // réglée pour se cacher toute seule, elle ne prend déjà aucune place
        var voulue = Place(m[0], m[1], m[2], avecBarre);
        if (!Memes(voulue, m[1])) Placer(voulue);
    }

    // Chaque seconde : $barres, avec leur écran, la principale d'abord, et les écrans où elle ne doit pas être.
    // $toutes : c'est bien sur tous les écrans qu'elle a été cachée. Sinon il en reste toujours une : un écran débranché déplace la barre principale sur un écran où elle était cachée,
    // et il n'y aurait plus ni barre, ni horloge.
    public static void Suivre(IList<KeyValuePair<IntPtr, string>> barres, HashSet<string> ecrans, bool toutes, string donnees)
    {
        var laissee = !toutes && barres.Count > 0 && barres.All(b => ecrans.Contains(b.Value)) ? barres[0].Key : IntPtr.Zero;
        foreach (var partie in cachees.Keys.Where(c => !barres.Any(b => b.Key == c)).ToList()) cachees.Remove(partie);   // l'Explorateur a refait ses barres
        foreach (var b in barres)
        {
            bool cacher = b.Key != laissee && ecrans.Contains(b.Value), connue = cachees.ContainsKey(b.Key);
            if (!cacher) { if (connue) Rendre(b.Key); continue; }
            if (!connue) { cachees[b.Key] = DateTime.MinValue; Noter(donnees); }
            if (Visible(b.Key)) Montrer(b.Key, false);
            // Windows reprend parfois la place de la barre. Pas plus d'une fois toutes les dix secondes : les autres fenêtres sont prévenues à chaque fois.
            else if ((DateTime.UtcNow - cachees[b.Key]).TotalSeconds > 10) { cachees[b.Key] = DateTime.UtcNow; Etendre(b.Key, false); }
        }
        Noter(donnees);
        if (cachees.Count > 0 && !Gardee()) Garder(true);
        Ecouter(barres.Select(b => b.Key));
    }
    static void Rendre(IntPtr barre)
    {
        cachees.Remove(barre);
        Montrer(barre, true);
        Etendre(barre, true);
    }
    public static void RendreTout(string donnees)
    {
        foreach (var b in cachees.Keys.ToList()) Rendre(b);
        Noter(donnees);
        Ecouter(new IntPtr[0]);
    }

    // Les barres cachées, pour que le gardien ou l'application les retrouvent. Le gardien n'est là que tant qu'il y en a une.
    static void Noter(string donnees)
    {
        var texte = string.Join("\n", cachees.Keys.Select(b => b.ToInt64().ToString()));
        if (texte == note) return;
        var f = Path.Combine(donnees, "barres.txt");
        // Pas écrit : réessayé à la seconde suivante.
        try { if (texte.Length > 0) File.WriteAllText(f, texte); else File.Delete(f); note = texte; } catch (IOException) { } catch (UnauthorizedAccessException) { }
        if (texte.Length == 0) Garder(false);
    }
    static Action<bool> Garder = oui =>
    {
        try
        {
            if (gardien != null && (!oui || gardien.HasExited)) { if (!gardien.HasExited) gardien.Kill(); gardien.Dispose(); gardien = null; }
            if (oui && gardien == null) gardien = Process.Start(new ProcessStartInfo(Application.ExecutablePath, "gardien " + Process.GetCurrentProcess().Id) { UseShellExecute = false });
        }
        catch (Exception) { }
    };
    // Les barres laissées cachées par un programme arrêté de force. Une fenêtre qui n'est plus une barre n'est pas touchée.
    public static void Reprendre(string donnees, IEnumerable<IntPtr> barres)
    {
        var f = Path.Combine(donnees, "barres.txt");
        if (!File.Exists(f)) return;
        HashSet<string> notees = null;
        for (int i = 0; notees == null && i < 10; i++)
            try { notees = new HashSet<string>(File.ReadAllText(f).Split('\n')); }
            catch (IOException) { Thread.Sleep(100); }
            catch (UnauthorizedAccessException) { Thread.Sleep(100); }
        // La liste reste illisible : toutes celles qui sont cachées. Mieux vaut une barre de trop que pas de barre.
        foreach (var b in barres.Where(b => notees == null ? !Visible(b) : notees.Contains(b.ToInt64().ToString())).ToList()) Rendre(b);
        try { File.Delete(f); } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }
    public static void Attendre(string donnees, string numero, Func<IEnumerable<IntPtr>> barres)
    {
        int n;
        if (!int.TryParse(numero, out n)) return;
        try { using (var p = Process.GetProcessById(n)) p.WaitForExit(); } catch (ArgumentException) { }   // déjà parti
        Thread.Sleep(200);
        Reprendre(donnees, barres());
    }

    // L'Explorateur remontre une barre : recachée tout de suite, sans attendre la prochaine seconde.
    static void Ecouter(IEnumerable<IntPtr> barres)
    {
        uint qui = 0;
        if (cachees.Count > 0) GetWindowThreadProcessId(barres.FirstOrDefault(), out qui);
        if (qui == explorateur) return;
        if (crochet != IntPtr.Zero) UnhookWinEvent(crochet);
        crochet = qui == 0 ? IntPtr.Zero : SetWinEventHook(0x8002, 0x8002, IntPtr.Zero, regard, qui, 0, 0);
        explorateur = qui;
    }
    static void Regarder(IntPtr h, uint quoi, IntPtr f, int objet, int enfant, uint fil, uint quand) { if (objet == 0 && enfant == 0 && cachees.ContainsKey(f)) Montrer(f, false); }
}
