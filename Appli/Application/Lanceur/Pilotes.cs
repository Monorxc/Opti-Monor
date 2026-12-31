// Batterie des appareils que Battery Hub sait lire (github.com/battery-hub/battery-hub, licence MIT). Compilé avec Batteries.cs.
// Ses pilotes sont pris tels quels, réunis dans Pilotes.js, et exécutés par le moteur JavaScript de Windows (chakra.dll).
// Ils ne voient que les fonctions données ici : ouvrir un appareil HID, lui parler, l'écouter. Ni fichiers, ni Internet, ni programmes.
// Rien n'est chargé tant qu'aucun appareil connu n'est branché.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using Microsoft.Win32.SafeHandles;

// Ce que les pilotes peuvent faire. Les tests le remplacent par de faux appareils.
interface ITransport
{
    List<Dictionary<string, object>> Lister();
    int Ouvrir(string chemin);                          // -1 : refusé
    string Lire(int canal);                             // un caractère par octet, vide si rien n'est arrivé, null si l'appareil est parti
    bool Ecrire(int canal, string octets);
    string LireFonction(int canal, int numero, int taille);
    bool EcrireFonction(int canal, string octets);
    string LireEntree(string chemin, int numero, int taille);
    bool EcrireSortie(string chemin, string octets);
    void Fermer(int canal);
}

// --------------------------------------------------------------- Appareils HID ------

// Les mêmes gestes que hidapi, la bibliothèque de Battery Hub : ses pilotes comptent sur sa façon de ranger les octets.
class TransportHid : ITransport
{
    [StructLayout(LayoutKind.Sequential)]
    struct Capacites { public ushort Usage, Page, Entree, Sortie, Fonction; [MarshalAs(UnmanagedType.ByValArray, SizeConst = 27)] public ushort[] Reste; }
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr d);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr d);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr d, out Capacites c);
    [DllImport("hid.dll")] static extern bool HidD_SetNumInputBuffers(SafeFileHandle h, int n);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)] static extern bool HidD_GetProductString(SafeFileHandle h, StringBuilder b, int octets);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)] static extern bool HidD_GetManufacturerString(SafeFileHandle h, StringBuilder b, int octets);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)] static extern bool HidD_GetSerialNumberString(SafeFileHandle h, StringBuilder b, int octets);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_Size(out int n, ref Guid g, string id, int f);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List(ref Guid g, string id, char[] b, int n, int f);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFile(string n, uint acces, uint partage, IntPtr s, uint creation, uint options, IntPtr t);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool ReadFile(SafeFileHandle h, IntPtr b, int n, IntPtr lus, IntPtr attente);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool WriteFile(SafeFileHandle h, IntPtr b, int n, IntPtr ecrits, IntPtr attente);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool DeviceIoControl(SafeFileHandle h, uint code, IntPtr entree, int n, IntPtr sortie, int m, IntPtr rendus, IntPtr attente);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetOverlappedResult(SafeFileHandle h, IntPtr attente, out int octets, bool attendre);
    [DllImport("kernel32.dll")] static extern bool CancelIoEx(SafeFileHandle h, IntPtr attente);

    const uint LireF = 0xB0192, EcrireF = 0xB0191, LireE = 0xB01A2, EcrireS = 0xB0195;   // IOCTL_HID_GET_FEATURE, SET_FEATURE, GET_INPUT_REPORT, SET_OUTPUT_REPORT
    const int EnCours = 997;

    // Une opération confiée à Windows, qu'on peut abandonner : sa mémoire n'est rendue qu'une fois l'opération finie.
    sealed class Operation : IDisposable
    {
        readonly SafeFileHandle fichier;
        readonly ManualResetEvent signal = new ManualResetEvent(false);
        readonly IntPtr attente = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(NativeOverlapped)));
        public readonly IntPtr Tampon;
        public readonly int Taille;
        public bool Lancee;

        public Operation(SafeFileHandle h, int taille) { fichier = h; Taille = taille; Tampon = Marshal.AllocHGlobal(Math.Max(1, taille)); }

        public bool Lancer(Func<IntPtr, bool> geste)
        {
            signal.Reset();
            Marshal.StructureToPtr(new NativeOverlapped { EventHandle = signal.SafeWaitHandle.DangerousGetHandle() }, attente, false);
            return Lancee = geste(attente) || Marshal.GetLastWin32Error() == EnCours;
        }
        // Les octets reçus ou écrits, -1 en cas d'erreur, -2 si ce n'est pas encore fini.
        public int Finir(int delai)
        {
            if (!signal.WaitOne(delai)) return -2;
            int n;
            bool reussi = GetOverlappedResult(fichier, attente, out n, true);
            Lancee = false;
            return reussi ? n : -1;
        }
        public void Remplir(byte[] o) { Marshal.Copy(new byte[Taille], 0, Tampon, Taille); Marshal.Copy(o, 0, Tampon, Math.Min(o.Length, Taille)); }
        public byte[] Contenu(int n) { var o = new byte[n]; Marshal.Copy(Tampon, o, 0, n); return o; }
        public void Dispose()
        {
            if (Lancee) { int n; CancelIoEx(fichier, attente); GetOverlappedResult(fichier, attente, out n, true); }
            Marshal.FreeHGlobal(attente); Marshal.FreeHGlobal(Tampon); signal.Dispose();
        }
    }

    class Canal { public string Chemin; public SafeFileHandle Fichier; public Capacites Tailles; public Operation Ecoute; }
    readonly Dictionary<int, Canal> canaux = new Dictionary<int, Canal>();
    int numero;

    static Canal OuvrirCanal(string chemin)
    {
        // Souris et claviers : Windows se les réserve, mais leurs réglages restent lisibles sans droit d'accès.
        var h = CreateFile(chemin, 0xC0000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        if (h.IsInvalid) h = CreateFile(chemin, 0, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        IntPtr d; Capacites c;
        if (h.IsInvalid || !HidD_GetPreparsedData(h, out d)) { h.Dispose(); return null; }
        HidP_GetCaps(d, out c); HidD_FreePreparsedData(d);
        return new Canal { Fichier = h, Tailles = c };
    }

    static string Chaine(Func<StringBuilder, bool> lire) { var s = new StringBuilder(127); return lire(s) ? s.ToString().Trim() : ""; }

    // Une partie déjà lue n'est pas rouverte : il suffit de voir qu'elle est toujours là.
    readonly Dictionary<string, Dictionary<string, object>> connus = new Dictionary<string, Dictionary<string, object>>();

    public List<Dictionary<string, object>> Lister()
    {
        var trouves = new List<Dictionary<string, object>>();
        Guid classe; int n;
        HidD_GetHidGuid(out classe);
        if (CM_Get_Device_Interface_List_Size(out n, ref classe, null, 0) != 0 || n < 2) return trouves;
        var tampon = new char[n];
        if (CM_Get_Device_Interface_List(ref classe, null, tampon, n, 0) != 0) return trouves;
        foreach (var chemin in new string(tampon).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries))
        {
            int v, p;
            Dictionary<string, object> connu;
            if (!Pilotes.Confie(chemin, out v, out p)) continue;   // jamais ouvert
            if (connus.TryGetValue(chemin, out connu)) { trouves.Add(connu); continue; }
            using (var h = CreateFile(chemin, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
            {
                IntPtr d; Capacites c;
                if (h.IsInvalid || !HidD_GetPreparsedData(h, out d)) continue;
                HidP_GetCaps(d, out c); HidD_FreePreparsedData(d);
                var partie = Regex.Match(chemin, "&mi_([0-9a-f]{2})", RegexOptions.IgnoreCase);
                trouves.Add(connus[chemin] = new Dictionary<string, object> {
                    { "path", chemin }, { "vendorId", v }, { "productId", p }, { "usagePage", (int)c.Page }, { "usage", (int)c.Usage },
                    { "interface", partie.Success ? Convert.ToInt32(partie.Groups[1].Value, 16) : -1 },
                    { "product", Chaine(s => HidD_GetProductString(h, s, 252)) }, { "manufacturer", Chaine(s => HidD_GetManufacturerString(h, s, 252)) }, { "serialNumber", Chaine(s => HidD_GetSerialNumberString(h, s, 252)) },
                    { "contenant", Appareils.ContenantDe(chemin) } });
            }
        }
        foreach (var parti in connus.Keys.Except(trouves.Select(t => (string)t["path"])).ToList()) connus.Remove(parti);
        return trouves;
    }

    public int Ouvrir(string chemin)
    {
        int v, p;
        var c = Pilotes.Confie(chemin, out v, out p) ? OuvrirCanal(chemin) : null;
        if (c == null) return -1;
        // Les pilotes laissent de côté, sans le fermer, un canal qui attendait encore une réponse. Ils n'en utilisent qu'un par appareil : l'ancien ne sert plus.
        foreach (var ancien in canaux.Where(x => x.Value.Chemin == chemin).Select(x => x.Key).ToList()) Fermer(ancien);
        c.Chemin = chemin;
        HidD_SetNumInputBuffers(c.Fichier, 64);
        canaux[++numero] = c;
        return numero;
    }

    static string Texte(byte[] o, int debut) { var s = new StringBuilder(o.Length); for (int i = debut; i < o.Length; i++) s.Append((char)o[i]); return s.ToString(); }
    static byte[] Octets(string t, int minimum) { var o = new byte[Math.Max(t.Length, minimum)]; for (int i = 0; i < t.Length; i++) o[i] = (byte)t[i]; return o; }

    public string Lire(int canal)
    {
        Canal c;
        if (!canaux.TryGetValue(canal, out c)) return null;
        if (c.Tailles.Entree == 0) return "";
        if (c.Ecoute == null) c.Ecoute = new Operation(c.Fichier, c.Tailles.Entree);
        if (!c.Ecoute.Lancee && !c.Ecoute.Lancer(a => ReadFile(c.Fichier, c.Ecoute.Tampon, c.Ecoute.Taille, IntPtr.Zero, a))) return null;
        int n = c.Ecoute.Finir(0);
        if (n < 0) return n == -2 ? "" : null;
        var o = c.Ecoute.Contenu(n);
        return n == 0 ? "" : Texte(o, o[0] == 0 ? 1 : 0);   // sans numéro de message, hidapi ne donne pas le zéro du début
    }

    public bool Ecrire(int canal, string octets)
    {
        Canal c;
        if (!canaux.TryGetValue(canal, out c)) return false;
        var o = Octets(octets, c.Tailles.Sortie);
        using (var e = new Operation(c.Fichier, o.Length)) { e.Remplir(o); return e.Lancer(a => WriteFile(c.Fichier, e.Tampon, o.Length, IntPtr.Zero, a)) && e.Finir(1000) >= 0; }
    }

    // Une demande sans réponse est abandonnée : un appareil bloqué ne doit pas bloquer les autres.
    static byte[] Commander(SafeFileHandle h, uint code, byte[] o, bool lire, out int rendus)
    {
        using (var e = new Operation(h, o.Length))
        {
            e.Remplir(o);
            bool parti = e.Lancer(a => DeviceIoControl(h, code, e.Tampon, o.Length, lire ? e.Tampon : IntPtr.Zero, lire ? o.Length : 0, IntPtr.Zero, a));
            rendus = parti ? e.Finir(1500) : -1;
            return rendus < 0 ? null : e.Contenu(o.Length);
        }
    }

    public string LireFonction(int canal, int numero, int taille)
    {
        Canal c; int n;
        if (taille < 1 || taille > 4096 || !canaux.TryGetValue(canal, out c)) return null;
        var question = new byte[taille]; question[0] = (byte)numero;
        var o = Commander(c.Fichier, LireF, question, true, out n);
        if (o == null) return null;
        if (o[0] == 0) n++;   // sans numéro de message, Windows ne compte pas le premier octet
        return Texte(o.Take(Math.Min(n, o.Length)).ToArray(), 0);
    }

    public bool EcrireFonction(int canal, string octets)
    {
        Canal c; int n;
        return canaux.TryGetValue(canal, out c) && Commander(c.Fichier, EcrireF, Octets(octets, c.Tailles.Fonction), false, out n) != null;
    }

    public string LireEntree(string chemin, int numero, int taille)
    {
        int v, p, n;
        var c = taille > 0 && taille <= 4096 && Pilotes.Confie(chemin, out v, out p) ? OuvrirCanal(chemin) : null;
        if (c == null) return null;
        using (c.Fichier)
        {
            var question = new byte[taille]; question[0] = (byte)numero;
            var o = Commander(c.Fichier, LireE, question, true, out n);
            return o == null ? null : Texte(o, 0);
        }
    }

    public bool EcrireSortie(string chemin, string octets)
    {
        int v, p, n;
        var c = Pilotes.Confie(chemin, out v, out p) ? OuvrirCanal(chemin) : null;
        if (c == null) return false;
        using (c.Fichier) return Commander(c.Fichier, EcrireS, Octets(octets, 0), false, out n) != null;
    }

    // Quand le moteur s'arrête, plus personne ne fermera ce qu'il avait ouvert.
    public void ToutFermer() { foreach (var canal in canaux.Keys.ToList()) Fermer(canal); }

    public void Fermer(int canal)
    {
        Canal c;
        if (!canaux.TryGetValue(canal, out c)) return;
        canaux.Remove(canal);
        if (c.Ecoute != null) c.Ecoute.Dispose();
        c.Fichier.Dispose();
    }
}

// ------------------------------------------------------------- Moteur JavaScript ------

// Le strict nécessaire de JsRT. À n'utiliser que depuis un seul fil.
sealed class Moteur : IDisposable
{
    delegate IntPtr Fonction(IntPtr appelee, [MarshalAs(UnmanagedType.U1)] bool construire, IntPtr arguments, ushort combien, IntPtr etat);
    delegate void Suite(IntPtr tache, IntPtr etat);
    [DllImport("chakra.dll")] static extern int JsCreateRuntime(int options, IntPtr service, out IntPtr moteur);
    [DllImport("chakra.dll")] static extern int JsDisposeRuntime(IntPtr moteur);
    [DllImport("chakra.dll")] static extern int JsCreateContext(IntPtr moteur, out IntPtr contexte);
    [DllImport("chakra.dll")] static extern int JsSetCurrentContext(IntPtr contexte);
    [DllImport("chakra.dll", CharSet = CharSet.Unicode)] static extern int JsRunScript(string code, IntPtr source, string adresse, out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsGetGlobalObject(out IntPtr objet);
    [DllImport("chakra.dll")] static extern int JsGetUndefinedValue(out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsCreateObject(out IntPtr objet);
    [DllImport("chakra.dll")] static extern int JsCreateFunction(Fonction f, IntPtr etat, out IntPtr fonction);
    [DllImport("chakra.dll", CharSet = CharSet.Unicode)] static extern int JsGetPropertyIdFromName(string nom, out IntPtr id);
    [DllImport("chakra.dll")] static extern int JsSetProperty(IntPtr objet, IntPtr id, IntPtr valeur, [MarshalAs(UnmanagedType.U1)] bool strict);
    [DllImport("chakra.dll")] static extern int JsGetProperty(IntPtr objet, IntPtr id, out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsCallFunction(IntPtr f, IntPtr[] arguments, ushort combien, out IntPtr valeur);
    [DllImport("chakra.dll", CharSet = CharSet.Unicode)] static extern int JsPointerToString(string texte, UIntPtr taille, out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsStringToPointer(IntPtr valeur, out IntPtr texte, out UIntPtr taille);
    [DllImport("chakra.dll")] static extern int JsConvertValueToString(IntPtr valeur, out IntPtr texte);
    [DllImport("chakra.dll")] static extern int JsConvertValueToNumber(IntPtr valeur, out IntPtr nombre);
    [DllImport("chakra.dll")] static extern int JsNumberToDouble(IntPtr valeur, out double nombre);
    [DllImport("chakra.dll")] static extern int JsDoubleToNumber(double nombre, out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsBoolToBoolean([MarshalAs(UnmanagedType.U1)] bool b, out IntPtr valeur);
    [DllImport("chakra.dll")] static extern int JsGetAndClearException(out IntPtr erreur);
    [DllImport("chakra.dll")] static extern int JsSetPromiseContinuationCallback(Suite s, IntPtr etat);
    [DllImport("chakra.dll")] static extern int JsAddRef(IntPtr valeur, out uint combien);
    [DllImport("chakra.dll")] static extern int JsRelease(IntPtr valeur, out uint combien);

    readonly IntPtr moteur, rien;
    readonly Queue<IntPtr> taches = new Queue<IntPtr>();
    readonly List<Delegate> gardes = new List<Delegate>();   // Chakra les appelle : ils doivent rester en vie

    public Moteur()
    {
        IntPtr contexte;
        Verifier(JsCreateRuntime(1, IntPtr.Zero, out moteur));   // 1 : sans travail en arrière-plan
        Verifier(JsCreateContext(moteur, out contexte));
        Verifier(JsSetCurrentContext(contexte));
        Verifier(JsGetUndefinedValue(out rien));
        Suite suite = (tache, etat) => { uint n; JsAddRef(tache, out n); taches.Enqueue(tache); };
        gardes.Add(suite);
        Verifier(JsSetPromiseContinuationCallback(suite, IntPtr.Zero));
    }

    static void Verifier(int code)
    {
        if (code == 0) return;
        IntPtr erreur;
        throw new InvalidOperationException(code == 0x30001 && JsGetAndClearException(out erreur) == 0 ? EnTexte(erreur) : "JavaScript : erreur 0x" + code.ToString("X"));
    }

    static string EnTexte(IntPtr valeur)
    {
        IntPtr t, p; UIntPtr n;
        return JsConvertValueToString(valeur, out t) == 0 && JsStringToPointer(t, out p, out n) == 0 ? Marshal.PtrToStringUni(p, (int)n) : "";
    }
    static double EnNombre(IntPtr valeur) { IntPtr v; double d; return JsConvertValueToNumber(valeur, out v) == 0 && JsNumberToDouble(v, out d) == 0 ? d : 0; }

    IntPtr DeNet(object o)
    {
        IntPtr v = rien;
        if (o is string) JsPointerToString((string)o, (UIntPtr)((string)o).Length, out v);
        else if (o is bool) JsBoolToBoolean((bool)o, out v);
        else if (o is int) JsDoubleToNumber((int)o, out v);
        return v;
    }

    static IntPtr Propriete(IntPtr objet, string nom) { IntPtr id, v; Verifier(JsGetPropertyIdFromName(nom, out id)); Verifier(JsGetProperty(objet, id, out v)); return v; }

    // Donne à JavaScript un objet « nom » avec ces fonctions. Aucune erreur de notre côté ne traverse Chakra.
    public void Donner(string nom, Dictionary<string, Func<Func<int, string>, Func<int, int>, object>> fonctions)
    {
        IntPtr objet, id, general;
        Verifier(JsCreateObject(out objet));
        foreach (var f in fonctions)
        {
            IntPtr v; var geste = f.Value;
            Fonction pont = (appelee, construire, arguments, combien, etat) =>
            {
                try
                {
                    Func<int, IntPtr> argument = i => i + 1 < combien ? Marshal.ReadIntPtr(arguments, (i + 1) * IntPtr.Size) : rien;
                    return DeNet(geste(i => EnTexte(argument(i)), i => (int)EnNombre(argument(i))));
                }
                catch (Exception) { return rien; }
            };
            gardes.Add(pont);
            Verifier(JsCreateFunction(pont, IntPtr.Zero, out v)); Verifier(JsGetPropertyIdFromName(f.Key, out id)); Verifier(JsSetProperty(objet, id, v, true));
        }
        Verifier(JsGetGlobalObject(out general)); Verifier(JsGetPropertyIdFromName(nom, out id)); Verifier(JsSetProperty(general, id, objet, true));
    }

    public void Executer(string code, string nom) { IntPtr v; Verifier(JsRunScript(code, IntPtr.Zero, nom, out v)); Vider(); }

    // Appelle « fonction », ou « objet.fonction ».
    public string Appeler(string chemin, params string[] arguments)
    {
        IntPtr objet, v;
        Verifier(JsGetGlobalObject(out objet));
        var noms = chemin.Split('.');
        foreach (var nom in noms.Take(noms.Length - 1)) objet = Propriete(objet, nom);
        var tous = new[] { objet }.Concat(arguments.Select(a => DeNet(a))).ToArray();
        Verifier(JsCallFunction(Propriete(objet, noms.Last()), tous, (ushort)tous.Length, out v));
        var texte = EnTexte(v);
        Vider();
        return texte;
    }

    void Vider()
    {
        while (taches.Count > 0)
        {
            var t = taches.Dequeue(); IntPtr v; uint n;
            int code = JsCallFunction(t, new[] { rien }, 1, out v);
            JsRelease(t, out n);
            if (code != 0) { IntPtr erreur; JsGetAndClearException(out erreur); }
        }
    }

    public void Dispose() { JsSetCurrentContext(IntPtr.Zero); JsDisposeRuntime(moteur); }
}

// --------------------------------------------------------------------- Lecture ------

static class Pilotes
{
    const int Rythme = 55;   // secondes entre deux lectures d'un même appareil, comme Battery Hub

    static readonly object verrou = new object();
    static readonly AutoResetEvent demande = new AutoResetEvent(false);
    static readonly ManualResetEvent premier = new ManualResetEvent(false);
    static List<Batterie> lues = new List<Batterie>();
    static Thread fil;
    static bool gHub;
    public static string Notes = "";   // ce qui n'a pas répondu, pour les essais

    // Les appareils laissés à ces pilotes. Les autres ne sont même pas ouverts.
    public static bool Confie(string chemin, out int vendeur, out int produit)
    {
        if (!Hid.Identifier(chemin, out vendeur, out produit)) return false;
        int v = vendeur, p = produit;
        if (v == 0x3285) return false;                                      // casques RIG et Nacon : rien ne leur est envoyé d'ici. Le RIG 800 a sa propre lecture, sur accord (Rig.cs)
        if (v == 0x046D && gHub) return false;                              // G HUB les lit déjà
        if (Appareils.Connu(v, p)) return false;                            // lus par Appareils.cs
        return v == 0x057E || chemin.IndexOf("vid&", StringComparison.OrdinalIgnoreCase) < 0;   // en Bluetooth, Windows donne déjà le niveau, sauf pour les manettes Nintendo
    }

    // Les derniers niveaux lus. Attend au plus « attente » millisecondes la première lecture ; ensuite, elle se fait en arrière-plan.
    public static List<Batterie> Lire(string code, bool avecGHub, int attente)
    {
        gHub = avecGHub;
        if (!File.Exists(code)) return new List<Batterie>();
        if (fil == null) { fil = new Thread(() => Tourner(code)) { IsBackground = true, Name = "Pilotes" }; fil.Start(); }
        demande.Set();
        premier.WaitOne(attente);
        lock (verrou) return lues.Where(b => !(avecGHub && b.Logitech)).Select(b => b.Copie()).ToList();
    }

    static void Tourner(string code)
    {
        var transport = new TransportHid();
        Moteur moteur = null;
        string inconnus = null;   // rien à lire parmi ces appareils-là : inutile de garder le moteur
        var dernier = DateTime.MinValue;
        while (true)
        {
            demande.WaitOne();
            if ((DateTime.UtcNow - dernier).TotalSeconds < Rythme) continue;
            dernier = DateTime.UtcNow;
            try
            {
                var bruts = transport.Lister();
                var branches = string.Join("|", bruts.Select(b => (string)b["path"]));
                if (bruts.Count == 0 || branches == inconnus) lock (verrou) lues = new List<Batterie>();
                else using (var tour = Verrou.Partager("OptiMonor.Pilotes"))   // l'application et les logos ne parlent pas à un appareil en même temps
                {
                    bool aMoi = false;
                    try { aMoi = tour.WaitOne(4000); } catch (AbandonedMutexException) { aMoi = true; }
                    if (aMoi) try
                    {
                        if (moteur == null) moteur = Charger(code, transport);
                        if (Tour(moteur, bruts, 25000, l => { lock (verrou) lues = Garder(lues, l); })) inconnus = null;
                        else { inconnus = branches; moteur.Dispose(); moteur = null; transport.ToutFermer(); }
                    }
                    finally { tour.ReleaseMutex(); }
                }
            }
            catch (Exception e) { Notes = e.Message; if (moteur != null) { try { moteur.Dispose(); } catch (Exception) { } moteur = null; } try { transport.ToutFermer(); } catch (Exception) { } }
            premier.Set();
        }
    }

    // Un appareil éteint garde sa dernière mesure, qui vieillit.
    static List<Batterie> Garder(List<Batterie> avant, List<Batterie> neuves) { return avant.Where(a => !neuves.Any(n => n.Modele == a.Modele)).Concat(neuves).ToList(); }

    public static Moteur Charger(string code, ITransport t)
    {
        var m = new Moteur();
        m.Donner("natif", new Dictionary<string, Func<Func<int, string>, Func<int, int>, object>> {
            { "ouvrir", (s, n) => t.Ouvrir(s(0)) }, { "lire", (s, n) => t.Lire(n(0)) }, { "ecrire", (s, n) => t.Ecrire(n(0), s(1)) },
            { "lireFonction", (s, n) => t.LireFonction(n(0), n(1), n(2)) }, { "ecrireFonction", (s, n) => t.EcrireFonction(n(0), s(1)) },
            { "lireEntree", (s, n) => t.LireEntree(s(0), n(1), n(2)) }, { "ecrireSortie", (s, n) => t.EcrireSortie(s(0), s(1)) },
            { "fermer", (s, n) => { t.Fermer(n(0)); return null; } } });
        m.Executer(File.ReadAllText(code, Encoding.UTF8), "Pilotes.js");
        return m;
    }

    // Une lecture de tous les appareils. Faux si aucun n'est reconnu.
    public static bool Tour(Moteur m, List<Dictionary<string, object>> bruts, int limite, Action<List<Batterie>> publier)
    {
        var json = new JavaScriptSerializer { MaxJsonLength = 16 * 1024 * 1024 };
        var fin = DateTime.UtcNow.AddMilliseconds(limite);
        m.Appeler("pilotes.commencer", json.Serialize(bruts));
        int publies = 0, vides = 0;
        while (true)
        {
            bool fini = m.Appeler("pilotes.fini") == "true";
            var r = json.Deserialize<Dictionary<string, object>>(m.Appeler("pilotes.resultat"));
            var lus = ((System.Collections.IEnumerable)r["lus"]).Cast<Dictionary<string, object>>().ToList();
            if (lus.Count > publies)
            {
                publier(lus.Skip(publies).Select(l => new Batterie { Nom = Sources.Texte(l, "nom"), Type = Sources.Texte(l, "genre"), Source = "Opti Monor", Modele = Sources.Texte(l, "modele"), Pourcent = (int)Sources.Nombre(l, "pourcent"), Charge = Sources.Texte(l, "charge") == "True", Logitech = Sources.Texte(l, "pilote").StartsWith("hidpp") }).ToList());
                publies = lus.Count;
            }
            Notes = string.Join("\n", ((System.Collections.IEnumerable)r["notes"]).Cast<Dictionary<string, object>>().Select(n => Sources.Texte(n, "nom") + " (" + Sources.Texte(n, "pilote") + ") : " + Sources.Texte(n, "erreur"))) + Sources.Texte(r, "erreur");
            if (fini) return Sources.Nombre(r, "reconnus") > 0;
            if (DateTime.UtcNow > fin) throw new TimeoutException("Lecture trop longue");   // un appareil bloqué : on repart de zéro la prochaine fois
            int attente = (int)double.Parse(m.Appeler("avancer"), System.Globalization.CultureInfo.InvariantCulture);
            if (attente > 0) Thread.Sleep(Math.Min(attente, 15));
            vides = attente < 0 ? vides + 1 : 0;   // plus rien de prévu : la suite vient d'être lancée, ou rien ne viendra plus
            if (vides > 3) throw new InvalidOperationException("Lecture arrêtée en route");
        }
    }
}
