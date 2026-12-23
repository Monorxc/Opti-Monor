// Compte les images par seconde d'un jeu avec le suivi de Windows (ETW), comme PresentMon : rien n'est lu ni ajouté dans le jeu.
//   Fps.exe peut                                  code 0 : Windows laisse mesurer sans autorisation administrateur
//   Fps.exe mesurer <tube> <parent> [secondes] [attente] [processus]
//   Fps.exe liste [secondes]                      ce qui affiche des images en ce moment, pour vérifier à la main
// « mesurer » écrit dans le tube de l'application, une ligne par étape, séparée par des tabulations :
//   Attente | Jeu <chemin> | Mesure <secondes> | Resultat <moyenne> <1 %> <0,1 %> <images> <incertitude en %> <chemin> | Arret <raison> | Erreur <texte>
// parent = Opti Monor : la mesure commence quand un autre programme qui affiche des images reste devant, et s'arrête s'il ne l'est plus.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

// Les calculs seuls : les tests les appellent directement.
static class Calcul
{
    // temps : les moments où chaque image a été affichée, en dixièmes de microseconde. Rend moyenne, 1 % et 0,1 % les plus lentes, incertitude en %.
    public static double[] Resumer(IList<long> temps)
    {
        if (temps.Count < 100) return null;
        var t = temps.OrderBy(x => x).ToArray();
        double duree = (t[t.Length - 1] - t[0]) / 1e7;
        if (duree <= 0) return null;
        var ecarts = new double[t.Length - 1];
        for (int i = 1; i < t.Length; i++) ecarts[i - 1] = (t[i] - t[i - 1]) / 1e7;
        Array.Sort(ecarts); Array.Reverse(ecarts);
        return new[] { ecarts.Length / duree, 1 / Pires(ecarts, 0.01), 1 / Pires(ecarts, 0.001), Incertitude(t, duree) };
    }
    static double Pires(double[] ecarts, double part) { return ecarts.Take(Math.Max(1, (int)Math.Round(ecarts.Length * part))).Average(); }

    // La mesure est coupée en six : plus les morceaux diffèrent, moins la moyenne est sûre.
    static double Incertitude(long[] t, double duree)
    {
        const int N = 6;
        var parts = new double[N];
        foreach (var x in t) parts[Math.Min(N - 1, (int)((x - t[0]) / 1e7 / duree * N))]++;
        double m = parts.Average();
        return 100 * Math.Sqrt(parts.Sum(p => (p - m) * (p - m)) / (N - 1) / N) / m;
    }
}

static class Fps
{
    const string Seance = "Opti Monor FPS";
    const int DejaOuverte = 183;
    static readonly Guid Dxgi = new Guid("CA11C036-0102-4A2D-A6AD-F03CFED5D3C9");    // Direct3D 10, 11 et 12
    static readonly Guid D3d9 = new Guid("783ACA0A-790E-4D7F-8451-AA850511C6B9");
    static readonly Guid Noyau = new Guid("802EC45A-1E99-4B83-9920-87C98277BA9D");   // tout le reste : Vulkan et OpenGL
    static readonly Dictionary<Tuple<uint, char, ulong>, List<long>> images = new Dictionary<Tuple<uint, char, ulong>, List<long>>();   // programme, moyen d'affichage, surface
    static ulong seance, lecture;
    static Thread lecteur;
    static ParEvenement parEvenement;   // gardé ici : Windows l'appelle tant que la lecture dure
    static StreamWriter sortie;

    static int Main(string[] a)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        Func<int, int, int> nombre = (i, sinon) => a.Length > i ? int.Parse(a[i]) : sinon;
        try
        {
            switch (a.Length > 0 ? a[0] : "")
            {
                case "peut": try { Ouvrir(); } finally { Fermer(); } return 0;
                case "liste": try { Ouvrir(); Lister(nombre(1, 5)); } finally { Fermer(); } return 0;
                case "mesurer": return Mesurer(a[1], (uint)nombre(2, 0), nombre(3, 60), nombre(4, 10), (uint)nombre(5, 0));
            }
            Console.Error.WriteLine("peut, mesurer ou liste");
            return 2;
        }
        catch (Exception e) { Console.WriteLine(e.Message); return 1; }
    }

    // ---- La mesure ----

    static int Mesurer(string nom, uint parent, int secondes, int attente, uint impose)
    {
        using (var tube = new NamedPipeClientStream(".", nom, PipeDirection.Out))
        {
            tube.Connect(5000);
            sortie = new StreamWriter(tube, new UTF8Encoding(false)) { AutoFlush = true };
            // L'application ferme le tube pour annuler : la ligne suivante ne passe plus, et tout s'arrête ici.
            try
            {
                Ouvrir();
                var jeu = Attendre(parent, attente, impose);
                if (jeu == 0) { Dire("Arret", "attente"); return 0; }
                var chemin = Chemin(jeu);
                Oublier(long.MaxValue);
                Son(880, 350);
                long debut = DateTime.UtcNow.ToFileTimeUtc(), fin = debut + secondes * 10000000L;
                DateTime dit = DateTime.MinValue, perdu = DateTime.MaxValue;
                while (DateTime.UtcNow.ToFileTimeUtc() < fin)
                {
                    if (impose != 0 ? !Existe(jeu) : Devant() != jeu)
                    {
                        if (perdu == DateTime.MaxValue) perdu = DateTime.UtcNow;
                        if ((DateTime.UtcNow - perdu).TotalSeconds > 1.5) { Son(220, 500); Dire("Arret", "quitte"); Thread.Sleep(600); return 0; }
                    }
                    else perdu = DateTime.MaxValue;
                    if ((DateTime.UtcNow - dit).TotalSeconds >= 1) { dit = DateTime.UtcNow; Dire("Mesure", (fin - dit.ToFileTimeUtc() + 9999999) / 10000000); }
                    Thread.Sleep(100);
                }
                Son(880, 150); Son(1175, 250);
                Livrer();
                var vues = Images(jeu, debut, fin);
                var r = Calcul.Resumer(vues);
                if (r == null) Dire("Arret", "images");
                else Dire("Resultat", r[0], r[1], r[2], vues.Count, r[3], chemin);
                return 0;
            }
            catch (IOException) { return 3; }
            catch (Win32Exception e) { Dire("Erreur", e.NativeErrorCode == 5 ? "acces" : e.Message); return 1; }
            finally { Fermer(); }
        }
    }

    // Le programme à mesurer : un autre qu'Opti Monor, qui affiche des images et reste devant assez longtemps pour s'y installer.
    static uint Attendre(uint parent, int attente, uint impose)
    {
        uint vu = 0;
        DateTime depuis = DateTime.UtcNow, fin = depuis.AddMinutes(3), dit = DateTime.MinValue;
        while (DateTime.UtcNow < fin)
        {
            var devant = impose != 0 ? impose : Devant();
            var passe = DateTime.UtcNow.AddSeconds(-5).ToFileTimeUtc();   // Windows livre les images par paquets, parfois 2 secondes après
            if (devant == 0 || devant == parent || Images(devant, passe, long.MaxValue).Count < 40) vu = 0;
            else if (devant != vu) { vu = devant; depuis = DateTime.UtcNow; Son(440, 120); Dire("Jeu", Chemin(vu)); }
            else if ((DateTime.UtcNow - depuis).TotalSeconds >= attente) return vu;
            if ((DateTime.UtcNow - dit).TotalSeconds >= 1)
            {
                dit = DateTime.UtcNow;
                Dire("Attente", vu == 0 ? 0 : Math.Max(1, attente - (int)(dit - depuis).TotalSeconds));
                if (vu == 0) Oublier(passe);
            }
            Thread.Sleep(200);
        }
        return 0;
    }

    static void Dire(params object[] morceaux) { sortie.WriteLine(string.Join("\t", morceaux.Select(m => Convert.ToString(m, CultureInfo.InvariantCulture)))); }

    static readonly Queue<int[]> sons = new Queue<int[]>();
    static void Son(int note, int duree)
    {
        lock (sons) { sons.Enqueue(new[] { note, duree }); if (sons.Count > 1) return; }
        new Thread(() =>
        {
            while (true)
            {
                int[] s;
                lock (sons) s = sons.Peek();
                try { Console.Beep(s[0], s[1]); } catch (Exception) { }
                lock (sons) { sons.Dequeue(); if (sons.Count == 0) return; }
            }
        }) { IsBackground = true }.Start();
    }

    static void Lister(int secondes)
    {
        Thread.Sleep(secondes * 1000);
        Livrer();
        lock (images)
            foreach (var p in images.GroupBy(i => i.Key.Item1).OrderByDescending(g => g.Max(i => i.Value.Count)))
                Console.WriteLine("{0}\t{1}\t{2}", p.Key, Path.GetFileName(Chemin(p.Key) ?? "?"), string.Join("\t", p.OrderBy(i => i.Key.Item2).Select(i => string.Format("{0}:{1:x}={2}", i.Key.Item2, i.Key.Item3 & 0xFFFFFF, i.Value.Count))));
    }

    // ---- Les images vues ----

    static void Oublier(long avant) { lock (images) foreach (var liste in images.Values) liste.RemoveAll(t => t < avant); }

    // Celles d'un programme entre deux moments. Un jeu peut dessiner sur plusieurs surfaces : on garde la plus active.
    // Le noyau voit aussi celles de Direct3D : il ne sert que si Direct3D n'a presque rien dit, donc pour Vulkan et OpenGL.
    static List<long> Images(uint programme, long debut, long fin)
    {
        lock (images)
        {
            var listes = images.Where(i => i.Key.Item1 == programme).Select(i => new { Noyau = i.Key.Item2 == 'N', Temps = i.Value.Where(t => t >= debut && t <= fin).ToList() }).ToList();
            var direct = listes.Where(l => !l.Noyau).OrderByDescending(l => l.Temps.Count).Select(l => l.Temps).FirstOrDefault() ?? new List<long>();
            var noyau = listes.Where(l => l.Noyau).Select(l => l.Temps).FirstOrDefault() ?? new List<long>();
            return direct.Count * 2 >= noyau.Count ? direct : noyau;
        }
    }

    // EVENT_RECORD : 4 = Flags, 12 = ProcessId, 16 = TimeStamp, 24 = ProviderId, 40 = Id, 86 = UserDataLength, 96 = UserData
    static void Recevoir(IntPtr e)
    {
        var fournisseur = (Guid)Marshal.PtrToStructure(IntPtr.Add(e, 24), typeof(Guid));
        int id = (ushort)Marshal.ReadInt16(e, 40);
        char source; ulong surface = 0;
        if (fournisseur == Noyau) { if (id != 184) return; source = 'N'; }
        else
        {
            if (fournisseur == Dxgi ? id != 42 && id != 55 : fournisseur != D3d9 || id != 1) return;
            source = fournisseur == Dxgi ? 'X' : '9';
            // Surface puis options : une adresse fait 4 octets dans un jeu 32 bits.
            int adresse = (Marshal.ReadInt16(e, 4) & 0x20) != 0 ? 4 : 8;
            if (Marshal.ReadInt16(e, 86) < adresse + 4) return;
            var donnees = Marshal.ReadIntPtr(e, 96);
            surface = adresse == 4 ? (uint)Marshal.ReadInt32(donnees) : (ulong)Marshal.ReadInt64(donnees);
            if (source == 'X' && (Marshal.ReadInt32(donnees, adresse) & 1) != 0) return;   // un essai (DXGI_PRESENT_TEST), pas une image
        }
        var cle = Tuple.Create((uint)Marshal.ReadInt32(e, 12), source, surface);
        lock (images)
        {
            List<long> liste;
            if (!images.TryGetValue(cle, out liste)) images[cle] = liste = new List<long>();
            liste.Add(Marshal.ReadInt64(e, 16));
        }
    }

    // ---- Le suivi de Windows ----

    static void Ouvrir()
    {
        var p = Proprietes();
        try
        {
            int code = StartTrace(out seance, Seance, p);
            // Restée ouverte après un arrêt brutal : Windows la garde jusqu'au redémarrage.
            if (code == DejaOuverte) { ControlTrace(0, Seance, p, 1); Marshal.FreeHGlobal(p); p = Proprietes(); code = StartTrace(out seance, Seance, p); }
            if (code != 0) { seance = 0; throw new Win32Exception(code); }
        }
        finally { Marshal.FreeHGlobal(p); }
        Suivre(Dxgi, 0x8000000000000002, 42, 55);
        Suivre(D3d9, 0x8000000000000002, 1);
        Suivre(Noyau, 0x8000001, 184);   // sans son mot-clé « Performance », qui peut ralentir le PC sur certaines versions de Windows

        parEvenement = Recevoir;
        var journal = Marshal.AllocHGlobal(448);   // EVENT_TRACE_LOGFILEW
        for (int i = 0; i < 448; i += 8) Marshal.WriteInt64(journal, i, 0);
        Marshal.WriteIntPtr(journal, 8, Marshal.StringToHGlobalUni(Seance));
        Marshal.WriteInt32(journal, 28, 0x10000100);   // en direct, un EVENT_RECORD par événement
        Marshal.WriteIntPtr(journal, 424, Marshal.GetFunctionPointerForDelegate(parEvenement));
        lecture = OpenTrace(journal);
        if (lecture == ulong.MaxValue) { int code = Marshal.GetLastWin32Error(); lecture = 0; throw new Win32Exception(code); }
        lecteur = new Thread(() => ProcessTrace(new[] { lecture }, 1, IntPtr.Zero, IntPtr.Zero)) { IsBackground = true, Priority = ThreadPriority.BelowNormal };
        lecteur.Start();
    }

    // Windows garde les dernières images un moment : on les réclame, puis on leur laisse le temps d'arriver.
    static void Livrer() { var p = Proprietes(); ControlTrace(seance, null, p, 3); Marshal.FreeHGlobal(p); Thread.Sleep(1500); }

    static void Fermer()
    {
        if (seance != 0) { var p = Proprietes(); ControlTrace(seance, null, p, 1); Marshal.FreeHGlobal(p); seance = 0; }
        if (lecture != 0) { CloseTrace(lecture); lecteur.Join(2000); lecture = 0; }
    }

    // EVENT_TRACE_PROPERTIES, puis la place pour son nom.
    static IntPtr Proprietes()
    {
        const int Taille = 120, Total = Taille + 256;
        var p = Marshal.AllocHGlobal(Total);
        for (int i = 0; i < Total; i += 8) Marshal.WriteInt64(p, i, 0);
        Marshal.WriteInt32(p, 0, Total);
        Marshal.WriteInt32(p, 40, 1);            // horloge précise
        Marshal.WriteInt32(p, 44, 0x20000);      // WNODE_FLAG_TRACED_GUID
        Marshal.WriteInt32(p, 48, 64);           // taille d'un tampon, en Ko
        Marshal.WriteInt32(p, 52, 16); Marshal.WriteInt32(p, 56, 128);
        Marshal.WriteInt32(p, 64, 0x100);        // en direct, sans fichier
        Marshal.WriteInt32(p, 68, 1);            // livré chaque seconde
        Marshal.WriteInt32(p, 116, Taille);      // où écrire le nom
        return p;
    }

    // Demande à Windows ces événements-là, et rien d'autre.
    static void Suivre(Guid fournisseur, ulong motsCles, params int[] numeros)
    {
        int taille = 4 + 2 * numeros.Length;
        IntPtr liste = Marshal.AllocHGlobal(taille), filtre = Marshal.AllocHGlobal(16), options = Marshal.AllocHGlobal(48);
        try
        {
            Marshal.WriteInt32(liste, 1 | numeros.Length << 16);   // EVENT_FILTER_EVENT_ID : garder, nombre, numéros
            for (int i = 0; i < numeros.Length; i++) Marshal.WriteInt16(liste, 4 + 2 * i, (short)numeros[i]);
            Marshal.WriteInt64(filtre, liste.ToInt64()); Marshal.WriteInt32(filtre, 8, taille); Marshal.WriteInt32(filtre, 12, unchecked((int)0x80000200));
            for (int i = 0; i < 48; i += 8) Marshal.WriteInt64(options, i, 0);
            Marshal.WriteInt32(options, 2);                        // ENABLE_TRACE_PARAMETERS, version 2 : 32 = EnableFilterDesc, 40 = FilterDescCount
            Marshal.WriteIntPtr(options, 32, filtre); Marshal.WriteInt32(options, 40, 1);
            int code = EnableTraceEx2(seance, ref fournisseur, 1, 4, motsCles, motsCles, 0, options);
            if (code != 0) throw new Win32Exception(code);
        }
        finally { Marshal.FreeHGlobal(liste); Marshal.FreeHGlobal(filtre); Marshal.FreeHGlobal(options); }
    }

    // ---- Windows ----

    // Un jeu du Microsoft Store peut vivre dans une fenêtre de Windows : c'est celle qu'elle contient qui compte.
    static uint Devant()
    {
        uint p;
        var f = GetForegroundWindow();
        if (f == IntPtr.Zero) return 0;
        var dedans = FindWindowEx(f, IntPtr.Zero, "Windows.UI.Core.CoreWindow", null);
        GetWindowThreadProcessId(dedans == IntPtr.Zero ? f : dedans, out p);
        return p;
    }
    static bool Existe(uint programme) { return Chemin(programme) != null; }
    static string Chemin(uint programme)
    {
        var h = OpenProcess(0x1000, false, programme);   // le droit le plus faible : lire le nom du programme
        if (h == IntPtr.Zero) return null;
        try { uint fin; var texte = new StringBuilder(1024); int taille = texte.Capacity; return GetExitCodeProcess(h, out fin) && fin == 259 && QueryFullProcessImageName(h, 0, texte, ref taille) ? texte.ToString() : null; }
        finally { CloseHandle(h); }
    }

    delegate void ParEvenement(IntPtr e);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] static extern int StartTrace(out ulong seance, string nom, IntPtr proprietes);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] static extern int ControlTrace(ulong seance, string nom, IntPtr proprietes, uint action);
    [DllImport("advapi32.dll")] static extern int EnableTraceEx2(ulong seance, ref Guid fournisseur, uint action, byte niveau, ulong unDes, ulong tous, uint delai, IntPtr options);
    [DllImport("advapi32.dll", EntryPoint = "OpenTraceW", SetLastError = true)] static extern ulong OpenTrace(IntPtr journal);
    [DllImport("advapi32.dll")] static extern int ProcessTrace(ulong[] lectures, uint nombre, IntPtr debut, IntPtr fin);
    [DllImport("advapi32.dll")] static extern int CloseTrace(ulong lecture);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr f, out uint p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr apres, string classe, string titre);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint droits, bool heritage, uint p);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int options, StringBuilder texte, ref int taille);
}
