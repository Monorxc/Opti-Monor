// Déconnecter une manette, la remettre, et la garder déconnectée si on le veut. Fait partie de Batteries.exe.
//   Bluetooth   la liaison est coupée : la manette s'éteint, un appui sur son bouton la ramène
//   Xbox        avec l'adaptateur sans fil, XInput sait l'éteindre
//   Câble       elle est éjectée comme une clé USB : elle revient en la rebranchant, ou avec l'autorisation de Windows.
//               Si un programme s'en sert, Windows refuse : avec son autorisation, elle est désactivée puis sa prise est redémarrée
// Jamais autre chose qu'une manette : un appareil qui est aussi une souris ou un clavier n'est pas proposé.
//   Batteries.exe manettes                    « revient », puis une ligne par manette : id, nom, lien, là ou coupée ou débranchée, gardée coupée
//   Batteries.exe manette couper <id>         forcer <id> : la même chose, avec l'autorisation. remettre <id>. revient 0 ou 1
// Ce qui est coupé est noté dans ..\Donnees\manettes.tsv. Seul ce programme y écrit.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

class Manette
{
    public string Id = "", Nom = "Manette", Lien = "", Etat = "la";   // Lien : usb, bluetooth ou xbox. Etat : la, coupee, debranchee
    public bool Garder;                                               // coupée jusqu'à ce qu'on la remette dans l'application
    public int Vendeur;
}

static class Manettes
{
    // Le résultat d'une demande ; sa place dans la liste est aussi le code de sortie du programme.
    public static readonly string[] Mots = { "fait", "occupee", "droits", "refus", "introuvable", "impossible", "rate" };
    public static string Detail = "";   // ce que Windows a répondu, pour comprendre un échec

    // ------------------------------------------------------------- Les trouver ------

    [StructLayout(LayoutKind.Sequential)] struct Pile { public byte Type, Niveau; }
    [StructLayout(LayoutKind.Sequential)] struct EtatX { public uint Numero; public ulong A, B; }
    [DllImport("xinput1_4.dll")] static extern int XInputGetBatteryInformation(int numero, byte appareil, out Pile pile);
    [DllImport("xinput1_4.dll")] static extern int XInputGetState(int numero, out EtatX etat);
    [DllImport("xinput1_4.dll", EntryPoint = "#103")] static extern int XInputPowerOffController(int numero);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNode(out uint noeud, string id, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_Parent(out uint parent, uint noeud, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID(uint noeud, StringBuilder id, int longueur, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_DevNode_Status(out uint etat, out uint probleme, uint noeud, uint options);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_DevNode_Registry_PropertyW")] static extern int LirePropriete(uint noeud, uint quoi, IntPtr type, out uint valeur, ref int taille, uint options);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Set_DevNode_Registry_PropertyW")] static extern int EcrirePropriete(uint noeud, uint quoi, ref uint valeur, int taille, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List_Size(out int n, string filtre, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List(string filtre, char[] b, int n, uint options);

    static uint Noeud(string id, bool debranchee = false) { uint n; return CM_Locate_DevNode(out n, id, debranchee ? 1u : 0) == 0 ? n : 0; }
    static string IdDe(uint noeud) { var b = new StringBuilder(260); return CM_Get_Device_ID(noeud, b, b.Capacity, 0) == 0 ? b.ToString() : ""; }
    static uint Propriete(uint noeud, uint quoi) { uint v; int t = 4; return LirePropriete(noeud, quoi, IntPtr.Zero, out v, ref t, 0) == 0 ? v : 0; }
    // Windows écrit le même identifiant tantôt en majuscules, tantôt en minuscules.
    static bool Meme(string a, string b) { return string.Equals(a, b, StringComparison.OrdinalIgnoreCase); }
    static bool Commence(string s, string debut) { return s.StartsWith(debut, StringComparison.OrdinalIgnoreCase); }

    // Les appareils au-dessus d'un autre, du plus proche au plus lointain : identifiant, puis s'il se débranche.
    static List<KeyValuePair<string, bool>> Lignee(string chemin)
    {
        var liste = new List<KeyValuePair<string, bool>>();
        var morceaux = chemin.Split('#');
        uint noeud = morceaux.Length < 3 ? 0 : Noeud(@"HID\" + morceaux[1] + @"\" + morceaux[2]), parent;
        for (int i = 0; i < 8 && noeud != 0; i++, noeud = CM_Get_Parent(out parent, noeud, 0) == 0 ? parent : 0) liste.Add(new KeyValuePair<string, bool>(IdDe(noeud), (Propriete(noeud, 0x10) & 4) != 0));
        return liste;
    }

    // Les adaptateurs sans fil Xbox : ce sont eux qui sont branchés en USB, pas la manette.
    static readonly Regex Adaptateur = new Regex(@"^USB\\VID_045E&PID_(0291|0719|02A9|02E6|02FE|02F9|091E)\b", RegexOptions.IgnoreCase);

    // L'appareil à couper : la liaison Bluetooth, ou ce qui est branché à la prise USB. null : une fausse manette créée par un programme, ou rien de sûr.
    // Jamais plus haut que le premier appareil USB : au-dessus, c'est un concentrateur, avec tout ce qui y est branché.
    public static KeyValuePair<string, string>? Racine(List<KeyValuePair<string, bool>> lignee)
    {
        for (int i = 0; i < lignee.Count; i++)
        {
            var id = lignee[i].Key;
            if (Commence(id, @"BTHENUM\") || Commence(id, @"BTHLE\")) return new KeyValuePair<string, string>("bluetooth", id);
            if (!Commence(id, @"USB\") || id.IndexOf("&MI_", StringComparison.OrdinalIgnoreCase) >= 0 || id.IndexOf("&IG_", StringComparison.OrdinalIgnoreCase) >= 0) continue;
            return lignee[i].Value && !Adaptateur.IsMatch(id) && i + 1 < lignee.Count && Commence(lignee[i + 1].Key, @"USB\") ? new KeyValuePair<string, string>("usb", id) : (KeyValuePair<string, string>?)null;
        }
        return null;
    }

    static bool SansFilXbox(int i) { Pile p; return XInputGetBatteryInformation(i, 0, out p) == 0 && (p.Type == 2 || p.Type == 3); }

    static List<Manette> Lister()
    {
        var tous = Hid.Chercher((v, p) => true).Where(h => h.Page == 1 && (h.Usage == 5 || h.Usage == 2 || h.Usage == 6)).ToList();
        var xbox = tous.Any(h => h.Vendeur == 0x045E) ? Enumerable.Range(0, 4).Where(SansFilXbox).ToList() : new List<int>();
        if (!tous.Any(h => h.Usage == 5)) return new List<Manette>();
        return Choisir(tous.Select(h => new Vue { Usage = h.Usage, Vendeur = h.Vendeur, Nom = Appareils.NomManette(h.Vendeur, h.Produit) ?? (h.Vendeur == 0x045E ? "Manette Xbox" : h.Nom), Racine = Racine(Lignee(h.Chemin)) }).ToList(), xbox);
    }
    public class Vue { public int Usage, Vendeur; public string Nom; public KeyValuePair<string, string>? Racine; }

    // $xbox : les places XInput des manettes Xbox sans fil. Elles s'éteignent par là : leur adaptateur USB, lui, reste en place.
    public static List<Manette> Choisir(List<Vue> vues, List<int> xbox)
    {
        var autres = new HashSet<string>(vues.Where(v => v.Usage != 5 && v.Racine != null).Select(v => v.Racine.Value.Value), StringComparer.OrdinalIgnoreCase);   // aussi souris ou clavier
        var liste = new List<Manette>();
        foreach (var v in vues.Where(v => v.Usage == 5 && v.Racine != null))
        {
            var r = v.Racine.Value;
            if (autres.Contains(r.Value) || liste.Any(m => Meme(m.Id, r.Value)) || v.Vendeur == 0x045E && r.Key == "usb" && xbox.Count > 0) continue;
            liste.Add(new Manette { Id = r.Value, Lien = r.Key, Vendeur = v.Vendeur, Nom = string.IsNullOrEmpty(v.Nom) ? "Manette" : v.Nom });
        }
        if (!liste.Any(m => m.Lien == "bluetooth" && m.Vendeur == 0x045E)) liste.AddRange(xbox.Select(i => new Manette { Id = "xinput:" + i, Lien = "xbox", Vendeur = 0x045E, Nom = "Manette Xbox" }));
        foreach (var memes in liste.GroupBy(m => m.Nom).Where(g => g.Count() > 1).ToList()) { int n = 0; foreach (var m in memes) if (++n > 1) m.Nom += " " + n; }
        return liste;
    }

    // Coupée par câble sans être notée (fichier perdu, application déplacée) : retrouvée ici, pour pouvoir la remettre.
    static IEnumerable<Manette> Oubliees()
    {
        int n;
        if (CM_Get_Device_ID_List_Size(out n, "USB", 0x101) != 0 || n < 2) yield break;
        var tampon = new char[n];
        if (CM_Get_Device_ID_List("USB", tampon, n, 0x101) != 0) yield break;
        foreach (var id in new string(tampon).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries))
        {
            int v, p;
            if (!Hid.Identifier(id, out v, out p) || id.IndexOf("&MI_", StringComparison.OrdinalIgnoreCase) >= 0) continue;
            var nom = Appareils.NomManette(v, p);
            int souci = nom == null ? 0 : Souci(id);
            if (souci == 22 || souci == 47) yield return new Manette { Id = id, Nom = nom, Lien = "usb", Etat = "coupee" };
        }
    }

    // 0 : elle marche. -1 : pas branchée. Sinon le numéro de Windows : 22 désactivée, 47 éjectée.
    static int Souci(string id)
    {
        uint n = Noeud(id), etat, probleme;
        if (n == 0 || CM_Get_DevNode_Status(out etat, out probleme, n, 0) != 0) return -1;
        return (etat & 0x400) != 0 ? (int)probleme : 0;
    }

    // --------------------------------------------------------------- Les gestes ------

    [DllImport("bthprops.cpl", SetLastError = true)] static extern IntPtr BluetoothFindFirstRadio(ref int taille, out IntPtr radio);
    [DllImport("bthprops.cpl", SetLastError = true)] static extern bool BluetoothFindNextRadio(IntPtr suite, out IntPtr radio);
    [DllImport("bthprops.cpl")] static extern bool BluetoothFindRadioClose(IntPtr suite);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool DeviceIoControl(IntPtr h, uint quoi, ref ulong entree, int tailleEntree, IntPtr sortie, int tailleSortie, out int rendu, IntPtr attente);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool DeviceIoControl(IntPtr h, uint quoi, uint[] entree, int tailleEntree, uint[] sortie, int tailleSortie, out int rendu, IntPtr attente);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFile(string n, uint acces, uint partage, IntPtr s, uint creation, uint options, IntPtr t);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Request_Device_Eject(uint noeud, out int veto, StringBuilder qui, int longueur, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Disable_DevNode(uint noeud, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Enable_DevNode(uint noeud, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_Size(out int n, ref Guid g, string id, int f);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List(ref Guid g, string id, char[] b, int n, int f);

    static bool Attendre(Func<bool> condition, int ms)
    {
        for (var debut = Stopwatch.StartNew(); ; Thread.Sleep(100)) { if (condition()) return true; if (debut.ElapsedMilliseconds > ms) return false; }
    }
    static bool Partie(Manette m) { return m.Lien == "usb" ? Souci(m.Id) != 0 : m.Lien == "xbox" ? !BrancheeX(m.Id) : !Lister().Any(x => Meme(x.Id, m.Id)); }
    static bool BrancheeX(string id) { EtatX e; return XInputGetState(id[id.Length - 1] - '0', out e) == 0; }

    static string CouperUsb(string id)
    {
        int r = 0, veto = 0;
        var qui = new StringBuilder(260);
        for (int i = 0; i < 4; i++)   // une lecture de batterie dure moins d'une seconde : elle ne doit pas compter comme un programme qui s'en sert
        {
            if (i > 0) Thread.Sleep(350);
            uint n = Noeud(id);
            if (n == 0) return "introuvable";
            r = CM_Request_Device_Eject(n, out veto, qui, qui.Capacity, 0);
            if (r != 0x17) break;
        }
        Detail = "éjection " + r + ", refus " + veto + " " + qui;
        return r == 0x17 ? "occupee" : r == 0x33 ? "droits" : r == 0 && Attendre(() => Souci(id) != 0, 3000) ? "fait" : "rate";
    }

    static string CouperBluetooth(Manette m)
    {
        ulong adresse;
        if (!ulong.TryParse(Appareils.AdresseDe(m.Id), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out adresse) && !ulong.TryParse(Regex.Match(m.Id, @"DEV_([0-9A-F]{12})", RegexOptions.IgnoreCase).Groups[1].Value, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out adresse)) return "introuvable";
        if (m.Vendeur == 0x045E) { var places = Enumerable.Range(0, 4).Where(SansFilXbox).ToList(); if (places.Count == 1) XInputPowerOffController(places[0]); }
        int taille = 4, rendu; bool fait = false;
        IntPtr radio, suite = BluetoothFindFirstRadio(ref taille, out radio);
        if (suite == IntPtr.Zero) { Detail = "pas de Bluetooth " + Marshal.GetLastWin32Error(); return "impossible"; }
        do { bool oui = DeviceIoControl(radio, 0x41000C, ref adresse, 8, IntPtr.Zero, 0, out rendu, IntPtr.Zero); Detail = "Bluetooth " + (oui ? 0 : Marshal.GetLastWin32Error()); fait |= oui; CloseHandle(radio); } while (!fait && BluetoothFindNextRadio(suite, out radio));
        BluetoothFindRadioClose(suite);
        return Attendre(() => Partie(m), 5000) ? "fait" : "impossible";
    }

    // Sans autorisation. « occupee » : un programme s'en sert.
    static string Doucement(Manette m)
    {
        if (m.Lien == "usb") return CouperUsb(m.Id);
        if (m.Lien == "bluetooth") return CouperBluetooth(m);
        Detail = "XInput " + XInputPowerOffController(m.Id[m.Id.Length - 1] - '0');
        return Attendre(() => Partie(m), 5000) ? "fait" : "impossible";
    }

    // ConfigFlags : le premier bit garde un appareil désactivé, même rebranché, après un redémarrage, ou sans Opti Monor. Il n'est posé que le temps de redémarrer la prise.
    static bool Marquee(string id) { uint n = Noeud(id, true); return n != 0 && (Propriete(n, 0x0B) & 1) != 0; }
    static void Marquer(uint noeud, bool coupe) { uint avant = Propriete(noeud, 0x0B), v = coupe ? avant | 1 : avant & ~1u; if (v != avant) EcrirePropriete(noeud, 0x0B, ref v, 4, 0); }

    // Le chemin d'un concentrateur USB. null : ce n'en est pas un.
    static string Concentrateur(string id, bool memeCoupe)
    {
        int n, options = memeCoupe ? 1 : 0;
        var classe = new Guid("f18a0e88-c30c-11d0-8815-00a0c906bed8");
        if (CM_Get_Device_Interface_List_Size(out n, ref classe, id, options) != 0 || n < 2) return null;
        var tampon = new char[n];
        return CM_Get_Device_Interface_List(ref classe, id, tampon, n, options) == 0 ? new string(tampon).Split('\0')[0] : null;
    }

    // Avant de remettre avec les droits : la liste vient d'un fichier que n'importe quel programme peut écrire. Un appareil USB branché à un concentrateur, et pas un concentrateur.
    static readonly Regex Entier = new Regex(@"^USB\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4}\\[^\\]+$", RegexOptions.IgnoreCase);
    static bool Sure(string id)
    {
        uint parent, n = Noeud(id, true);
        if (n == 0 || !Entier.IsMatch(id) || Concentrateur(id, true) != null) return false;
        return CM_Get_Parent(out parent, n, 0) != 0 || Concentrateur(IdDe(parent), true) != null;   // débranché, il n'a plus de parent
    }

    // Comme si on débranchait et rebranchait le câble : plus aucun programme ne la tient.
    static bool Redemarrer(uint noeud)
    {
        uint concentrateur; int rendu;
        uint prise = Propriete(noeud, 0x1D);
        if (prise == 0 || CM_Get_Parent(out concentrateur, noeud, 0) != 0) return false;
        var chemin = Concentrateur(IdDe(concentrateur), false);
        if (chemin == null) return false;
        var h = CreateFile(chemin, 0x40000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
        if (h == (IntPtr)(-1)) { Detail += ", prise " + Marshal.GetLastWin32Error(); return false; }
        var port = new uint[] { prise, 0 };
        bool fait = DeviceIoControl(h, 0x220444, port, 8, port, 8, out rendu, IntPtr.Zero);
        Detail += ", prise " + (fait ? 0 : Marshal.GetLastWin32Error()) + "/" + port[1];
        CloseHandle(h);
        return fait;
    }

    // Avec l'autorisation de Windows. Rien de définitif : rebranchée, ou une fois le PC redémarré, elle remarche. Si elle doit rester coupée, c'est Surveiller qui recommence :
    // sans Opti Monor, plus personne ne saurait la remettre.
    static string Fort(string id)
    {
        uint n = Noeud(id);
        if (n == 0) return "introuvable";
        int r = CM_Disable_DevNode(n, 4);
        Detail = "désactivation " + r;
        if (r == 0 && Attendre(() => Souci(id) > 0, 2000)) return "fait";
        try { Marquer(n, true); return Redemarrer(n) && Attendre(() => Souci(id) == 22, 6000) ? "fait" : "rate"; }
        finally { n = Noeud(id, true); if (n != 0) Marquer(n, false); }
    }
    static string Rallumer(string id)
    {
        if (!Sure(id)) return "introuvable";
        Marquer(Noeud(id, true), false);
        uint n = Noeud(id);
        if (n == 0) return Marquee(id) ? "rate" : "fait";   // pas branchée : plus rien ne la retient
        int r = CM_Enable_DevNode(n, 0);
        Detail = "activation " + r;
        if (Attendre(() => Souci(id) <= 0, 1500)) return "fait";
        r = CM_Disable_DevNode(n, 4); Detail += ", " + r;   // éjectée : Windows ne la reprend qu'après l'avoir désactivée
        r = CM_Enable_DevNode(n, 0); Detail += ", " + r;
        if (Attendre(() => Souci(id) <= 0, 1500)) return "fait";
        return Redemarrer(n) && Attendre(() => Souci(id) == 0, 6000) ? "fait" : "rate";
    }

    // Tout ce qui touche Windows passe par là : les tests les remplacent.
    static Func<List<Manette>> Presentes = Lister;
    static Func<IEnumerable<Manette>> Perdues = Oubliees;
    static Func<string, int> SouciDe = Souci;
    static Func<Manette, string> Couper1 = Doucement;
    static Func<string, bool> Retenue = Marquee;
    static Func<string, string> Couper2 = Fort;
    static Func<string, string> Remettre1 = Rallumer;
    static Func<bool> Administrateur = () => new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator);

    // ------------------------------------------------------- Ce qui est coupé ------

    static string Fichier(string donnees) { return Path.Combine(donnees, "manettes.tsv"); }
    class Notes { public bool Revient = true; public List<Manette> Coupees = new List<Manette>(); }

    // Occupé un instant par un antivirus ou une sauvegarde en ligne : on attend. Toujours occupé : une erreur, jamais une liste vide qui prendrait la place de la vraie.
    static void Insister(Action quoi, int fois = 20)
    {
        for (int i = 0; ; i++)
            try { quoi(); return; }
            catch (Exception e) { if (i >= fois || !(e is IOException || e is UnauthorizedAccessException) || e is FileNotFoundException || e is DirectoryNotFoundException) throw; Thread.Sleep(100); }
    }
    static Notes LireNotes(string donnees, int fois = 20)
    {
        var n = new Notes();
        string texte = "";
        try { Insister(() => texte = File.ReadAllText(Fichier(donnees)), fois); } catch (FileNotFoundException) { return n; } catch (DirectoryNotFoundException) { return n; }
        foreach (var c in texte.Split('\n').Select(l => l.TrimEnd('\r').Split('\t')))
            if (c[0] == "revient" && c.Length > 1) n.Revient = c[1] != "0";
            else if (c.Length >= 4 && Array.IndexOf(new[] { "usb", "bluetooth", "xbox" }, c[2]) >= 0 && !n.Coupees.Any(m => Meme(m.Id, c[0]))) n.Coupees.Add(new Manette { Id = c[0], Nom = c[1], Lien = c[2], Garder = c[3] == "1", Etat = "coupee" });
        return n;
    }
    static void Changer(string donnees, Action<Notes> quoi)
    {
        using (var tour = Verrou.Partager("OptiMonor.Manettes"))
        {
            bool pris = false;
            try { pris = tour.WaitOne(3000); } catch (AbandonedMutexException) { pris = true; }
            try
            {
                var n = LireNotes(donnees);
                quoi(n);
                string f = Fichier(donnees), provisoire = f + "." + Process.GetCurrentProcess().Id;
                try
                {
                    File.WriteAllText(provisoire, "revient\t" + (n.Revient ? 1 : 0) + "\n" + string.Concat(n.Coupees.Select(m => string.Join("\t", m.Id, m.Nom.Replace('\t', ' '), m.Lien, m.Garder ? 1 : 0) + "\n")), new UTF8Encoding(false));
                    Insister(() => { if (File.Exists(f)) File.Replace(provisoire, f, null); else File.Move(provisoire, f); });
                }
                finally { File.Delete(provisoire); }
            }
            finally { if (pris) tour.ReleaseMutex(); }
        }
    }
    static void Oublier(string donnees, string id) { Changer(donnees, n => n.Coupees.RemoveAll(m => Meme(m.Id, id))); }

    public static bool Revient(string donnees) { return LireNotes(donnees).Revient; }
    // Demandé par le fil des fenêtres : il n'attend pas. Illisible à cet instant : comme s'il y en avait une, le programme reste ouvert.
    public static bool AGarder(string donnees) { try { return LireNotes(donnees, 0).Coupees.Any(m => m.Garder); } catch (IOException) { return true; } catch (UnauthorizedAccessException) { return true; } }

    // Branchées ou coupées, avec leur état.
    public static List<Manette> Toutes(string donnees)
    {
        var presentes = Presentes();
        var liste = presentes.ToList();
        foreach (var c in LireNotes(donnees).Coupees.Concat(Perdues()))
        {
            if (liste.Any(m => Meme(m.Id, c.Id))) continue;
            int souci = c.Lien == "usb" ? SouciDe(c.Id) : 1;
            if (souci == 0 || souci < 0 && !c.Garder && !Retenue(c.Id)) continue;   // elle revient, ou elle est débranchée et rien ne la retient
            c.Etat = souci < 0 ? "debranchee" : "coupee";
            liste.Add(c);
        }
        return liste;
    }

    // ------------------------------------------------------------ Les demandes ------

    // Avec l'adaptateur Xbox, Windows ne connaît que des places de 1 à 4 : gardée coupée, ce serait aussi la manette de quelqu'un d'autre.
    static bool Gardable(Manette m) { return m.Lien != "xbox"; }

    public static string Demander(string donnees, string quoi, string id)
    {
        if (quoi == "revient") { bool oui = id != "0"; Changer(donnees, n => { n.Revient = oui; foreach (var m in n.Coupees) m.Garder = !oui && Gardable(m); }); return "fait"; }
        if (quoi == "remettre")
        {
            var c = Toutes(donnees).FirstOrDefault(m => Meme(m.Id, id));
            if (c == null || c.Lien != "usb" || c.Etat != "coupee" && !Retenue(id)) { Oublier(donnees, id); return "fait"; }   // sans fil : c'est son bouton qui la ramène
            if (!Administrateur()) return "droits";
            var r = Remettre1(id);
            if (r == "fait") Oublier(donnees, id);
            return r;
        }
        if (quoi != "couper" && quoi != "forcer") return "impossible";
        var la = Presentes().FirstOrDefault(m => Meme(m.Id, id));
        if (la == null) return "introuvable";
        la.Garder = !Revient(donnees) && Gardable(la);
        bool fort = quoi == "forcer" && la.Lien == "usb";
        if (fort && !Administrateur()) return "droits";
        Changer(donnees, n => { });   // si elle ne peut pas être notée, elle n'est pas coupée
        string mot = fort ? Couper2(id) : Couper1(la);
        if (mot == "fait") Changer(donnees, n => { n.Coupees.RemoveAll(m => Meme(m.Id, id)); n.Coupees.Add(la); });
        return mot;
    }

    public static void Ecrire(string donnees, TextWriter sortie)
    {
        sortie.WriteLine("revient\t" + (Revient(donnees) ? 1 : 0));
        foreach (var m in Toutes(donnees)) sortie.WriteLine(string.Join("\t", m.Id, m.Nom.Replace('\t', ' '), m.Lien, m.Etat, m.Garder ? 1 : 0));
    }

    // Pose la question de Windows, puis fait le travail dans un autre Batteries.exe.
    public static string AvecDroits(string quoi, string id)
    {
        try
        {
            using (var p = Process.Start(new ProcessStartInfo(Application.ExecutablePath, "manette " + quoi + " \"" + id + "\"") { UseShellExecute = true, Verb = "runas", WindowStyle = ProcessWindowStyle.Hidden }))
                return p.WaitForExit(40000) && p.ExitCode >= 0 && p.ExitCode < Mots.Length ? Mots[p.ExitCode] : "rate";
        }
        catch (System.ComponentModel.Win32Exception e) { return e.NativeErrorCode == 1223 ? "refus" : "rate"; }
    }

    // ------------------------------------------------------- Pendant ce temps ------

    static volatile string[] noms = new string[0];   // les manettes coupées, sauf si une autre du même nom marche encore
    static readonly Dictionary<string, int> essais = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
    static int tour;
    static string suivies = "";

    // Le même nom, à un numéro près (« Manette DualSense 2 ») : une DualSense Edge n'est pas une DualSense.
    public static bool Pareil(string logo, string nom) { return Regex.IsMatch(nom, "^" + Regex.Escape(logo) + @"( \d+)?$", RegexOptions.IgnoreCase) || logo.IndexOf("xbox", StringComparison.OrdinalIgnoreCase) >= 0 && nom.IndexOf("xbox", StringComparison.OrdinalIgnoreCase) >= 0; }
    public static bool EstCoupee(string logo) { return noms.Any(n => Pareil(logo, n)); }

    // Toutes les deux secondes s'il y en a une de coupée : revenue, elle est oubliée, ou coupée encore si c'est ce qui a été demandé.
    // Rend ce qu'il faut dire : une manette qui n'a pas pu rester coupée.
    static string Passer(string donnees)
    {
        var coupees = LireNotes(donnees).Coupees;
        // Par câble et débranchée : elle remarchera en la rebranchant, il n'y a plus rien à suivre.
        foreach (var c in coupees.Where(c => c.Lien == "usb" && !c.Garder && SouciDe(c.Id) < 0 && !Retenue(c.Id)).ToList()) { Oublier(donnees, c.Id); coupees.Remove(c); }
        if (coupees.Count == 0) { noms = new string[0]; essais.Clear(); tour = 0; return null; }
        var ids = string.Join("\n", coupees.Select(c => c.Id));
        if (ids != suivies) { suivies = ids; tour = 0; }
        // Chercher les manettes interroge tous les appareils : à chaque fois seulement s'il y en a peut-être une à recouper, sinon toutes les dix secondes.
        if (tour++ % 5 != 0 && !coupees.Any(c => c.Lien == "usb" ? SouciDe(c.Id) == 0 : c.Garder)) return null;
        string dire = null;
        var presentes = Presentes();
        foreach (var c in coupees)
        {
            var la = presentes.FirstOrDefault(m => Meme(m.Id, c.Id));
            if (la == null) continue;
            int n;
            if (!c.Garder) Oublier(donnees, c.Id);
            else if (!LireNotes(donnees).Coupees.Any(x => Meme(x.Id, c.Id) && x.Garder)) continue;   // remise pendant ce temps
            else if (Couper1(la) == "fait") { essais.Remove(c.Id); presentes.Remove(la); }
            else if ((essais[c.Id] = (essais.TryGetValue(c.Id, out n) ? n : 0) + 1) >= 5) { essais.Remove(c.Id); Oublier(donnees, c.Id); dire = c.Nom; }
        }
        Nommer(coupees, presentes);
        return dire;
    }
    static bool Perimee(Manette m) { return m.Lien == "xbox" || m.Lien == "bluetooth" && !m.Garder; }
    static void Nommer(List<Manette> coupees, List<Manette> presentes) { noms = coupees.Where(c => !presentes.Any(p => Pareil(c.Nom, p.Nom))).Select(c => c.Nom).ToArray(); }
    // Pour une seule lecture, sans rien couper.
    public static void Relever(string donnees) { var coupees = LireNotes(donnees).Coupees; if (coupees.Count > 0) Nommer(coupees, Presentes()); }
    public static readonly AutoResetEvent Vite = new AutoResetEvent(false);
    public static void Surveiller(string donnees, Action<string> revenue)
    {
        // Une manette sans fil qui revient par son bouton n'a pas à être suivie d'un jour sur l'autre. Une place Xbox, encore moins.
        try { if (LireNotes(donnees).Coupees.Any(Perimee)) Changer(donnees, n => n.Coupees.RemoveAll(Perimee)); } catch (Exception) { }
        for (; ; Vite.WaitOne(2000)) try { var nom = Passer(donnees); if (nom != null) revenue(nom); } catch (Exception) { }
    }
}

// Le clic droit sur le logo d'une manette.
class MenuManette
{
    readonly string donnees;
    readonly Action ouvrir;
    readonly Action<string, string> annoncer;
    public readonly ContextMenuStrip Menu = new ContextMenuStrip { ShowImageMargin = false, ShowCheckMargin = true, Font = new Font("Segoe UI", 9.5f), Padding = new Padding(2, 5, 2, 5) };
    int occupe;   // 1 pendant une demande : une seule à la fois

    public MenuManette(string dossierDonnees, Action ouvrirApplication, Action<string, string> annonce)
    {
        donnees = dossierDonnees; ouvrir = ouvrirApplication; annoncer = annonce;
        Raccourcis.Arrondir(Menu);
        var force = Menu.Handle;   // créée ici, sur le fil des fenêtres : les lectures y renvoient leur résultat
    }

    // Cherche la manette sans faire attendre la barre des tâches, puis montre le menu au-dessus d'elle.
    public void Montrer(string logo, Point place, bool clair, Action devant)
    {
        ThreadPool.QueueUserWorkItem(delegate
        {
            List<Manette> liste; bool revient;
            try { var toutes = Manettes.Toutes(donnees); liste = toutes.Where(m => Manettes.Pareil(logo, m.Nom)).ToList(); if (liste.Count == 0) liste = toutes; revient = Manettes.Revient(donnees); }
            catch (Exception) { return; }
            try { Menu.BeginInvoke((MethodInvoker)delegate { Remplir(logo, liste, revient, clair); devant(); Menu.Show(place, ToolStripDropDownDirection.AboveRight); }); }
            catch (InvalidOperationException) { }   // le programme se ferme
        });
    }

    public void Remplir(string logo, List<Manette> liste, bool revient, bool clair)
    {
        foreach (var ancien in Menu.Items.Cast<ToolStripItem>().ToList()) ancien.Dispose();
        var rendu = new Rendu(clair);
        Menu.Renderer = rendu; Menu.BackColor = rendu.Fond;
        foreach (var m in liste)
        {
            var ici = m;
            var titre = Ajouter(Langue.Lire(m.Nom).Replace("&", "&&"), null);
            titre.Font = new Font(Menu.Font, FontStyle.Bold); titre.Enabled = false;
            if (m.Etat == "la") Ajouter(Langue.Dire("Déconnecter la manette"), delegate { Demander(ici, "couper"); });
            else if (m.Lien == "usb" || m.Garder) Ajouter(Langue.Dire("Remettre la manette"), delegate { Demander(ici, "remettre"); });
            else Ajouter(Langue.Dire("Déconnectée : appuie sur son bouton pour la remettre"), null).Enabled = false;
        }
        if (liste.Count == 0) Ajouter(Langue.Dire("Cette manette n'est pas connectée"), null).Enabled = false;
        else if (liste.Any(m => m.Lien != "xbox"))
        {
            Menu.Items.Add(new ToolStripSeparator());
            bool cable = liste.All(m => m.Lien == "usb");
            var option = Ajouter(Langue.Dire(cable ? "Revient quand on rebranche son câble" : "Revient quand on appuie sur son bouton"), delegate { Choisir(!revient); });
            option.Checked = revient;
        }
        Menu.Items.Add(new ToolStripSeparator());
        Ajouter(Langue.Dire("Ouvrir Opti Monor"), delegate { ouvrir(); });
    }
    ToolStripMenuItem Ajouter(string texte, EventHandler clic)
    {
        var m = new ToolStripMenuItem(texte) { Padding = new Padding(0, 4, 0, 4) };
        if (clic != null) m.Click += clic;
        Menu.Items.Add(m);
        return m;
    }
    void Choisir(bool revient) { ThreadPool.QueueUserWorkItem(delegate { try { Manettes.Demander(donnees, "revient", revient ? "1" : "0"); } catch (Exception) { } }); }

    void Demander(Manette m, string quoi)
    {
        if (Interlocked.Exchange(ref occupe, 1) == 1) return;
        ThreadPool.QueueUserWorkItem(delegate
        {
            var mot = "rate";
            bool revient = true;
            try
            {
                revient = Manettes.Revient(donnees);
                mot = Manettes.Demander(donnees, quoi, m.Id);
                if (mot == "occupee" || mot == "droits")
                {
                    if (mot == "occupee") Dire(Langue.Dire("Un programme se sert de la manette"), Langue.Dire("Windows demande ton autorisation pour la déconnecter quand même."));
                    mot = Manettes.AvecDroits(quoi == "couper" ? "forcer" : quoi, m.Id);
                }
            }
            catch (Exception) { }
            Interlocked.Exchange(ref occupe, 0);
            Manettes.Vite.Set();
            var phrase = Phrase(m.Lien, quoi, mot, revient);
            Dire(phrase[0], phrase[1]);
        });
    }
    void Dire(string titre, string texte) { try { Menu.BeginInvoke((MethodInvoker)delegate { annoncer(titre, texte); }); } catch (InvalidOperationException) { } }

    // Le titre, puis ce qu'il faut faire.
    public static string[] Phrase(string lien, string quoi, string mot, bool revient)
    {
        bool cable = lien == "usb", couper = quoi == "couper";
        if (mot == "fait" && !couper) return new[] { Langue.Dire("Manette remise"), Langue.Dire(cable ? "Elle marche de nouveau." : "Appuie sur son bouton pour la rallumer.") };
        if (mot == "fait")
        {
            string suite = Langue.Dire("Elle le reste jusqu'à ce que tu la remettes : clic droit sur son logo, ou onglet Batteries.");
            if (revient || lien == "xbox") suite = Langue.Dire(cable ? "Pour la remettre : rebranche son câble, ou fais un clic droit sur son logo." : "Appuie sur son bouton pour la remettre.");
            return new[] { Langue.Dire("Manette déconnectée"), suite };
        }
        string raison = Langue.Dire("Débranche son câble, puis rebranche-le.");
        if (couper) raison = Langue.Dire(cable ? "Windows a refusé. Tu peux débrancher son câble." : "Cette manette ne s'éteint pas depuis le PC. Garde son bouton appuyé quelques secondes.");
        if (mot == "refus") raison = Langue.Dire("Windows n'a pas eu ton autorisation.");
        if (mot == "introuvable") raison = Langue.Dire("Elle n'est plus là.");
        return new[] { Langue.Dire(couper ? "La manette est restée connectée" : "La manette n'est pas revenue"), raison };
    }
}
