// Les barres des tâches cachées, écran par écran. Fait partie de Batteries.exe.
// Windows ne sait cacher que toutes les barres des autres écrans à la fois. Ici, la fenêtre de la barre choisie est découpée jusqu'au vide, et sa place rendue aux autres fenêtres.
// Pour l'Explorateur, elle est toujours là : il n'a rien à remontrer. Avant la 1.3.2, elle était cachée tout à fait et sa place rendue en prévenant tout Windows :
// l'Explorateur la remontrait 0,3 seconde après, sans fin, et avec Wallpaper Engine le fond d'origine clignotait en même temps.
// S'il change lui-même la découpe (écran rebranché, taille changée), elle est refaite aussitôt. Il n'est ni modifié, ni relancé.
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
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr f, out Win.Rect r);
    [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr f, IntPtr decoupe, bool redessiner);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int g, int h, int d, int b);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr f);
    [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint quoi, uint n, ref Win.Rect r, uint options);
    delegate void Vu(IntPtr h, uint quoi, IntPtr f, int objet, int enfant, uint fil, uint quand);
    [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint de, uint a, IntPtr module, Vu f, uint processus, uint fil, uint options);
    [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr f, out uint processus);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(System.Drawing.Point p, int options);
    [StructLayout(LayoutKind.Sequential)] struct Appel { public int Taille; public IntPtr Fenetre; public uint Message, Bord; public Win.Rect R; public IntPtr L; }
    [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint quoi, ref Appel a);

    // Tout ce qui touche Windows passe par là : les tests les remplacent.
    static Func<IntPtr, bool> Visible = f => Win.IsWindowVisible(f) && !Vide(f);
    static Action<IntPtr, bool> Montrer = (f, oui) =>
    {
        Decouper(f, oui);
        if (oui && !Win.IsWindowVisible(f)) ShowWindowAsync(f, 8);   // cachée par une version d'avant la 1.3.2
    };
    static Func<IntPtr, Win.Rect[]> Mesurer = Mesures;
    // La place laissée aux fenêtres agrandies. Sans l'annoncer à tout Windows : l'Explorateur remontrerait la barre et reprendrait sa place, et un fond d'écran animé se rechargerait.
    static Action<IntPtr, Win.Rect, Win.Rect> Placer = (barre, avant, r) => { if (SystemParametersInfo(0x2F, 0, ref r, 0)) Ajuster(barre, avant, r); };
    static Func<bool> Escamotable = () => { var a = new Appel { Taille = Marshal.SizeOf(typeof(Appel)) }; return ((int)SHAppBarMessage(4, ref a) & 1) != 0; };

    static Func<bool> Gardee = () => gardien != null && !gardien.HasExited;

    // $Quand : la dernière fois que sa place a été regardée. $Prises : combien de fois de suite il a fallu la rendre aux fenêtres.
    class Etat { public DateTime Quand = DateTime.MinValue; public int Prises; }
    static readonly Dictionary<IntPtr, Etat> cachees = new Dictionary<IntPtr, Etat>();   // les barres cachées
    static readonly Dictionary<IntPtr, bool> voulues = new Dictionary<IntPtr, bool>();   // les découpes que l'Explorateur n'a pas encore faites : entière ou vide
    static DateTime depuis;   // recachées tout de suite : pas plus de cinq fois en dix secondes, sinon c'est un bras de fer avec un autre programme
    static int reprises;
    static readonly Vu regard = Regarder;
    static IntPtr crochet;
    static uint explorateur;
    static Process gardien;
    static string note = "";

    public static bool Une { get { return cachees.Count > 0; } }
    public static bool EstCachee(IntPtr barre) { return cachees.ContainsKey(barre); }
    public static bool Vide(IntPtr barre) { Win.Rect r; return GetWindowRgnBox(barre, out r) == 1; }

    // L'Explorateur doit répondre pour changer la découpe : jamais plus d'une demi-seconde d'attente ici, et une seule demande à la fois par barre.
    // La dernière volonté compte : remise pendant qu'il était occupé, la barre revient dès qu'il répond.
    static void Decouper(IntPtr barre, bool entiere)
    {
        lock (voulues) { bool deja = voulues.ContainsKey(barre); voulues[barre] = entiere; if (deja) return; }
        ThreadPool.QueueUserWorkItem(rien =>
        {
            for (bool voulue, encore = true; encore;)
            {
                lock (voulues) voulue = voulues[barre];
                try { Tailler(barre, voulue); }
                finally { lock (voulues) if (voulues[barre] == voulue) { voulues.Remove(barre); encore = false; } }
            }
        });
        Finir(500);
    }
    static void Tailler(IntPtr barre, bool entiere)
    {
        var r = new Win.Rect();
        if (entiere && !Win.GetWindowRect(barre, out r)) return;   // elle n'existe plus
        // Entière : la même découpe que celle de l'Explorateur, tout le tour de la fenêtre.
        var d = CreateRectRgn(0, 0, r.D - r.G, r.B - r.H);
        if (SetWindowRgn(barre, d, true) == 0) DeleteObject(d);   // sinon elle est à Windows
    }
    // Attend que l'Explorateur ait tout fait. Non : il ne répond pas.
    static bool Finir(int duree)
    {
        for (var c = Stopwatch.StartNew(); ; Thread.Sleep(10))
        {
            lock (voulues) if (voulues.Count == 0) return true;
            if (c.ElapsedMilliseconds >= duree) return false;
        }
    }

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

    static bool Etendre(IntPtr barre, bool avecBarre)
    {
        var m = Mesurer(barre);
        if (m == null || Escamotable()) return false;   // réglée pour se cacher toute seule, elle ne prend déjà aucune place
        var voulue = Place(m[0], m[1], m[2], avecBarre);
        if (Memes(voulue, m[1])) return false;
        Placer(barre, m[1], voulue);
        return true;
    }
    // Une fenêtre agrandie déborde un peu de sa place : chaque bord qui suivait l'ancienne place suit la nouvelle, du même débord.
    public static Win.Rect Suivante(Win.Rect f, Win.Rect avant, Win.Rect apres)
    {
        Func<int, int, int, int> bord = (b, a, n) => Math.Abs(b - a) <= 24 ? b + n - a : b;
        return new Win.Rect { G = bord(f.G, avant.G, apres.G), H = bord(f.H, avant.H, apres.H), D = bord(f.D, avant.D, apres.D), B = bord(f.B, avant.B, apres.B) };
    }
    // Les fenêtres agrandies de cet écran, une par une, sans attendre leur réponse. Une fenêtre en plein écran n'est pas « agrandie », elle n'est pas touchée.
    static void Ajuster(IntPtr barre, Win.Rect avant, Win.Rect apres)
    {
        var ecran = Win.MonitorFromWindow(barre, 2);
        Win.EnumWindows((f, p) =>
        {
            Win.Rect r;
            if (!Win.IsWindowVisible(f) || !IsZoomed(f) || Win.MonitorFromWindow(f, 2) != ecran || !Win.GetWindowRect(f, out r)) return true;
            var n = Suivante(r, avant, apres);
            if (!Memes(n, r)) Win.SetWindowPos(f, IntPtr.Zero, n.G, n.H, n.D - n.G, n.B - n.H, 0x4214);   // ni devant, ni active, sans attendre
            return true;
        }, IntPtr.Zero);
    }
    // Windows reprend parfois la place de la barre. Si un autre programme la lui rend sans arrêt, ne pas se battre :
    // dix secondes après la première fois, puis une minute, puis six, puis dix. Dès que la place tient, de nouveau dix secondes.
    public static double Patience(int prises) { return prises == 0 ? 0 : Math.Min(600, 10 * Math.Pow(6, prises - 1)); }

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
            if (!connue) { cachees[b.Key] = new Etat(); Noter(donnees); }
            var e = cachees[b.Key];
            if (Visible(b.Key)) Montrer(b.Key, false);
            else if ((DateTime.UtcNow - e.Quand).TotalSeconds > Patience(e.Prises)) { e.Quand = DateTime.UtcNow; e.Prises = Etendre(b.Key, false) ? e.Prises + 1 : 1; }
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
        var restees = cachees.Keys.ToList();
        foreach (var b in restees) Rendre(b);
        Ecouter(new IntPtr[0]);
        // L'Explorateur ne répond pas : la liste et le gardien restent, il les remettra.
        if (Finir(2000)) Noter(donnees);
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
        Finir(60000);
    }

    // L'Explorateur refait la découpe d'une barre : recachée tout de suite, sans attendre la prochaine seconde.
    static void Ecouter(IEnumerable<IntPtr> barres)
    {
        uint qui = 0;
        if (cachees.Count > 0) GetWindowThreadProcessId(barres.FirstOrDefault(), out qui);
        if (qui == explorateur) return;
        if (crochet != IntPtr.Zero) UnhookWinEvent(crochet);
        crochet = qui == 0 ? IntPtr.Zero : SetWinEventHook(0x8002, 0x800B, IntPtr.Zero, regard, qui, 0, 0);   // montrée, déplacée ou changée de taille
        explorateur = qui;
    }
    static void Regarder(IntPtr h, uint quoi, IntPtr f, int objet, int enfant, uint fil, uint quand) 
    {
        if (objet != 0 || enfant != 0 || !cachees.ContainsKey(f) || !Visible(f)) return;
        if ((DateTime.UtcNow - depuis).TotalSeconds > 10) { depuis = DateTime.UtcNow; reprises = 0; }
        if (++reprises <= 5) Montrer(f, false);
    }
}
