// Batterie lue directement auprès des appareils, sans le logiciel de leur marque. Compilé avec Batteries.cs.
// Rien n'est jamais réglé : on pose deux questions aux casques HyperX (niveau, charge) et on écoute le reste. Le casque RIG est dans Rig.cs, les autres marques passent par Pilotes.cs.
//   Casques HyperX   messages décrits par github.com/auto94/HyperX-Cloud-2-Battery-Monitor et github.com/LennardKittner/HyperHeadset
//   PlayStation      la batterie est dans les messages que la manette envoie déjà
//   Xbox             XInput : quatre niveaux seulement
//   Bluetooth        le niveau que Windows affiche dans ses Paramètres
// Essayés pour de vrai : HyperX Cloud II Wireless et DualSense Edge. Les autres suivent ces descriptions publiques.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32.SafeHandles;

// Un appareil USB ou Bluetooth de type HID (casque, manette, souris...).
class Hid
{
    public string Chemin = "", Nom = "";
    public int Vendeur, Produit, Page, Usage, Entree, Sortie;

    [StructLayout(LayoutKind.Sequential)]
    struct Capacites { public ushort Usage, Page, Entree, Sortie, Fonction; [MarshalAs(UnmanagedType.ByValArray, SizeConst = 27)] public ushort[] Reste; }
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr d);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr d);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr d, out Capacites c);
    [DllImport("hid.dll")] static extern bool HidD_GetInputReport(SafeFileHandle h, byte[] b, int n);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)] static extern bool HidD_GetProductString(SafeFileHandle h, StringBuilder b, int octets);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_Size(out int n, ref Guid g, string id, int f);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List(ref Guid g, string id, char[] b, int n, int f);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFile(string n, uint acces, uint partage, IntPtr s, uint creation, uint options, IntPtr t);

    // En USB « vid_0951&pid_1718 », en Bluetooth « vid&0002054c_pid&0df2 », en Bluetooth basse consommation « vid&02045e_pid&0b13 ».
    static readonly Regex Identite = new Regex(@"vid[_&](?:[0-9a-f]{2}|[0-9a-f]{4})?([0-9a-f]{4})[_&]pid[_&]([0-9a-f]{4})", RegexOptions.IgnoreCase);

    public static bool Identifier(string chemin, out int vendeur, out int produit)
    {
        var m = Identite.Match(chemin);
        vendeur = m.Success ? Convert.ToInt32(m.Groups[1].Value, 16) : 0;
        produit = m.Success ? Convert.ToInt32(m.Groups[2].Value, 16) : 0;
        return m.Success;
    }

    // Seuls les appareils voulus sont interrogés.
    public static List<Hid> Chercher(Func<int, int, bool> voulu)
    {
        var trouves = new List<Hid>();
        Guid classe; HidD_GetHidGuid(out classe);
        int n;
        if (CM_Get_Device_Interface_List_Size(out n, ref classe, null, 0) != 0 || n < 2) return trouves;
        var tampon = new char[n];
        if (CM_Get_Device_Interface_List(ref classe, null, tampon, n, 0) != 0) return trouves;
        foreach (var chemin in new string(tampon).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries))
        {
            int v, p;
            if (!Identifier(chemin, out v, out p) || !voulu(v, p)) continue;
            using (var h = CreateFile(chemin, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
            {
                IntPtr d; Capacites c;
                if (h.IsInvalid || !HidD_GetPreparsedData(h, out d)) continue;
                HidP_GetCaps(d, out c); HidD_FreePreparsedData(d);
                var nom = new StringBuilder(127);
                if (!HidD_GetProductString(h, nom, 252)) nom.Clear();
                trouves.Add(new Hid { Chemin = chemin, Nom = nom.ToString().Trim(), Vendeur = v, Produit = p, Page = c.Page, Usage = c.Usage, Entree = c.Entree, Sortie = c.Sortie });
            }
        }
        return trouves;
    }

    FileStream Ouvrir(bool ecrire)
    {
        var h = CreateFile(Chemin, ecrire ? 0xC0000000 : 0x80000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        if (h.IsInvalid) { h.Dispose(); return null; }
        return new FileStream(h, ecrire ? FileAccess.ReadWrite : FileAccess.Read, 1, true);   // sans tampon : une question part tout de suite
    }

    // Pour une vraie conversation (Rig.cs). null : un autre programme garde l'appareil pour lui.
    public LigneHid Converser() { var f = Ouvrir(true); return f == null ? null : new LigneHid(f, Entree, Sortie); }

    static byte[] Recevoir(FileStream f, int taille, int attente)
    {
        var r = new byte[taille];
        var t = f.ReadAsync(r, 0, taille);
        t.ContinueWith(x => x.Exception);   // une lecture abandonnée finit en erreur : on la laisse passer
        return t.Wait(attente) ? r : null;
    }

    // Un message que l'appareil envoie de lui-même. null s'il est éteint.
    public byte[] Ecouter(int attente)
    {
        using (var f = Ouvrir(false)) return f == null ? null : Recevoir(f, Entree, attente);
    }

    // Pose les questions l'une après l'autre. Une question sans réponse arrête tout : l'appareil est éteint.
    public byte[][] Demander(byte[][] questions, Func<int, byte[], bool> reconnue, bool prelecture)
    {
        var reponses = new byte[questions.Length][];
        using (var f = Ouvrir(true))
        {
            if (f == null) return reponses;
            for (int i = 0; i < questions.Length; i++)
            {
                if (i > 0) Thread.Sleep(60);   // plus vite, le casque refuse la seconde question
                if (prelecture) { var avant = new byte[Math.Max(Entree, 64)]; avant[0] = questions[i][0]; HidD_GetInputReport(f.SafeFileHandle, avant, avant.Length); }
                var envoi = new byte[Sortie];
                Array.Copy(questions[i], envoi, questions[i].Length);
                var ecriture = f.WriteAsync(envoi, 0, envoi.Length);
                ecriture.ContinueWith(x => x.Exception);
                if (!ecriture.Wait(1000)) return reponses;   // récepteur bloqué : sans cette limite, plus aucune batterie ne serait lue
                var fin = DateTime.UtcNow.AddMilliseconds(900);
                while (reponses[i] == null)
                {
                    int reste = (int)(fin - DateTime.UtcNow).TotalMilliseconds;
                    var r = reste > 0 ? Recevoir(f, Entree, reste) : null;
                    if (r == null) return reponses;
                    if (reconnue(i, r)) reponses[i] = r;   // le reste : volume, micro coupé...
                }
            }
        }
        return reponses;
    }
}

class Casque
{
    public string Nom;
    public int Vendeur, Place, PlaceReponse, OctetNiveau, OctetCharge;   // Place : où écrire le numéro de la question
    public int[] Produits;
    public byte[] Question, Debut, Niveau, Charge;                       // Niveau, Charge : numéro de la question, puis celui des annonces spontanées
    public bool Prelecture;
}

static class Appareils
{
    // ------------------------------------------------------------- Casques HyperX ------

    public static readonly Casque[] Modeles =
    {
        new Casque { Nom = "HyperX Cloud II Wireless", Vendeur = 0x0951, Produits = new[] { 0x1718 }, Question = new byte[] { 6, 0, 2, 0, 0x9A, 0, 0, 0x68, 0x4A, 0x8E, 0x0A, 0, 0, 0, 0xBB, 0 }, Place = 15, Prelecture = true,
            Debut = new byte[] { 0x0B, 0, 0xBB }, PlaceReponse = 3, Niveau = new byte[] { 2 }, Charge = new byte[] { 3 }, OctetNiveau = 7, OctetCharge = 4 },
        new Casque { Nom = "HyperX Cloud II Wireless", Vendeur = 0x03F0, Produits = new[] { 0x1718, 0x018B, 0x0D93, 0x0696 }, Question = new byte[] { 6, 0xFF, 0xBB, 0 }, Place = 3,
            Debut = new byte[] { 6, 0xFF, 0xBB }, PlaceReponse = 3, Niveau = new byte[] { 2 }, Charge = new byte[] { 3 }, OctetNiveau = 7, OctetCharge = 4 },
        new Casque { Nom = "HyperX Cloud III Wireless", Vendeur = 0x03F0, Produits = new[] { 0x05B7, 0x0C9D, 0x069F, 0x0995 }, Question = new byte[] { 0x66, 0 }, Place = 1,   // et Cloud II Core
            Debut = new byte[] { 0x66 }, PlaceReponse = 1, Niveau = new byte[] { 0x89, 0x0D }, Charge = new byte[] { 0x8A, 0x0C }, OctetNiveau = 4, OctetCharge = 2 },
        new Casque { Nom = "HyperX Cloud Alpha Wireless", Vendeur = 0x03F0, Produits = new[] { 0x1743, 0x1765, 0x098D }, Question = new byte[] { 0x21, 0xBB, 0 }, Place = 2,
            Debut = new byte[] { 0x21, 0xBB }, PlaceReponse = 2, Niveau = new byte[] { 0x0B, 0x25 }, Charge = new byte[] { 0x0C, 0x26 }, OctetNiveau = 3, OctetCharge = 3 },
        new Casque { Nom = "HyperX Cloud III S Wireless", Vendeur = 0x03F0, Produits = new[] { 0x06BE, 0x02CC }, Question = new byte[] { 0x0C, 2, 3, 1, 0, 0 }, Place = 5,
            Debut = new byte[] { 0x0C }, PlaceReponse = 5, Niveau = new byte[] { 6 }, Charge = new byte[] { 0x48 }, OctetNiveau = 6, OctetCharge = 6 }
    };

    // Lus ici : les pilotes de Pilotes.cs n'y touchent pas.
    public static bool Connu(int vendeur, int produit) { return Modeles.Any(m => m.Vendeur == vendeur && m.Produits.Contains(produit)) || vendeur == 0x054C && Manettes.ContainsKey(produit); }

    public static byte[] QuestionPour(Casque c, byte numero) { var q = (byte[])c.Question.Clone(); q[c.Place] = numero; return q; }

    public static bool EstReponse(Casque c, byte[] numeros, byte[] r)
    {
        if (r.Length <= Math.Max(c.OctetNiveau, c.PlaceReponse)) return false;
        for (int i = 0; i < c.Debut.Length; i++) if (r[i] != c.Debut[i]) return false;
        return numeros.Contains(r[c.PlaceReponse]);
    }

    // État de charge : 0 non, 1 en charge, 2 pleine. Casque éteint : niveau 0, ou impossible.
    public static Batterie DecoderCasque(Casque c, string nom, byte[] niveau, byte[] charge)
    {
        if (niveau == null) return null;
        int pourcent = niveau[c.OctetNiveau], etat = charge != null ? charge[c.OctetCharge] : 0;
        if (pourcent > 100 || (pourcent == 0 && etat != 1)) return null;
        return new Batterie { Nom = nom.StartsWith("HyperX", StringComparison.OrdinalIgnoreCase) ? nom : c.Nom, Type = "casque", Source = "Opti Monor", Pourcent = pourcent, Charge = etat == 1 || etat == 2 };
    }

    public static IEnumerable<Batterie> Casques()
    {
        foreach (var modele in Hid.Chercher((v, p) => Modeles.Any(m => m.Vendeur == v && m.Produits.Contains(p))).GroupBy(h => new { h.Vendeur, h.Produit }))
        {
            var c = Modeles.First(m => m.Vendeur == modele.Key.Vendeur && m.Produits.Contains(modele.Key.Produit));
            foreach (var h in modele.Where(h => h.Page >= 0xFF00 && h.Sortie >= c.Question.Length))
            {
                Batterie b = null;
                try
                {
                    var r = h.Demander(new[] { QuestionPour(c, c.Niveau[0]), QuestionPour(c, c.Charge[0]) }, (i, x) => EstReponse(c, i == 0 ? c.Niveau : c.Charge, x), c.Prelecture);
                    b = DecoderCasque(c, h.Nom, r[0], r[1]);
                }
                catch (Exception) { }   // débranché pendant la lecture
                if (b == null) continue;
                yield return b;
                break;
            }
        }
    }

    // --------------------------------------------------------- Manettes PlayStation ------

    static readonly Dictionary<int, string> Manettes = new Dictionary<int, string> { { 0x0CE6, "Manette DualSense" }, { 0x0DF2, "Manette DualSense Edge" }, { 0x05C4, "Manette DualShock 4" }, { 0x09CC, "Manette DualShock 4" } };

    public static string NomManette(int vendeur, int produit) { string nom; return vendeur == 0x054C && Manettes.TryGetValue(produit, out nom) ? nom : null; }

    public static Batterie DecoderManette(int produit, byte[] r)
    {
        bool ancienne = produit == 0x05C4 || produit == 0x09CC, usb = r.Length == 64 && r[0] == 1, sansFil = r.Length >= 78 && r[0] == (ancienne ? 0x11 : 0x31);
        if (!usb && !sansFil) return null;   // message court du Bluetooth : la batterie n'y est pas
        int octet = r[ancienne ? (usb ? 30 : 32) : (usb ? 53 : 54)], niveau = octet & 15, etat = octet >> 4;
        if (!ancienne && etat > 2) return null;   // trop chaud, ou erreur
        bool charge = ancienne ? (etat & 1) == 1 : etat > 0;
        return new Batterie { Nom = Manettes[produit], Type = "manette", Source = "Opti Monor", Pourcent = niveau >= 10 || (!ancienne && etat == 2) ? 100 : niveau * 10 + 5, Charge = charge };
    }

    public static IEnumerable<Batterie> PlayStation()
    {
        foreach (var h in Hid.Chercher((v, p) => v == 0x054C && Manettes.ContainsKey(p)))
        {
            if (h.Page != 1 || h.Usage != 5) continue;
            Batterie b = null;
            try { var r = h.Ecouter(400); if (r != null) b = DecoderManette(h.Produit, r); } catch (Exception) { }
            if (b != null) yield return b;
        }
    }

    // ---------------------------------------------------------------- Manettes Xbox ------

    [StructLayout(LayoutKind.Sequential)] struct Pile { public byte Type, Niveau; }
    [DllImport("xinput1_4.dll")] static extern int XInputGetBatteryInformation(int numero, byte appareil, out Pile pile);

    public static IEnumerable<Batterie> Xbox()
    {
        for (int i = 0; i < 4; i++)
        {
            Pile p;
            if (XInputGetBatteryInformation(i, 0, out p) != 0 || (p.Type != 2 && p.Type != 3) || p.Niveau > 3) continue;   // 2 et 3 : piles ou batterie
            yield return new Batterie { Nom = i == 0 ? "Manette Xbox" : "Manette Xbox " + (i + 1), Type = "manette", Source = "Windows", Pourcent = new[] { 5, 25, 60, 100 }[p.Niveau], Environ = true };
        }
    }

    // ------------------------------------------------------- Bluetooth, vu par Windows ------

    [StructLayout(LayoutKind.Sequential)] struct Cle { public Guid Groupe; public uint Numero; }
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List_Size(out int n, string filtre, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List(string filtre, char[] b, int n, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNode(out uint noeud, string id, uint options);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_DevNode_PropertyW")] static extern int CM_Get_DevNode_Property(uint noeud, ref Cle cle, out uint type, byte[] b, ref int n, uint options);

    static readonly Cle CleNiveau = new Cle { Groupe = new Guid("104EA319-6EE2-4701-BD47-8DDBF425BBE5"), Numero = 2 }, CleConnecte = new Cle { Groupe = new Guid("83DA6326-97A6-4088-9453-A1923F573B29"), Numero = 15 };
    static readonly Cle CleNom = new Cle { Groupe = new Guid("A45C254E-DF1C-4EFD-8020-67D146A850E0"), Numero = 14 };

    static byte[] Propriete(uint noeud, Cle cle)
    {
        uint type; int n = 1024;
        var b = new byte[n];
        return CM_Get_DevNode_Property(noeud, ref cle, out type, b, ref n, 0) == 0 && n > 0 ? b.Take(n).ToArray() : null;
    }

    static readonly Cle CleContenant = new Cle { Groupe = new Guid("8C7ED206-3F8A-4827-B3AB-AE9E1FAEFC6C"), Numero = 2 };
    // Le même pour toutes les parties d'un appareil : deux souris identiques restent ainsi deux souris.
    public static string ContenantDe(string chemin)
    {
        var morceaux = chemin.Split('#');
        uint noeud;
        if (morceaux.Length < 3 || CM_Locate_DevNode(out noeud, @"HID\" + morceaux[1] + @"\" + morceaux[2], 0) != 0) return null;
        var c = Propriete(noeud, CleContenant);
        return c != null && c.Length == 16 ? new Guid(c).ToString() : null;
    }

    // Un casque apparaît plusieurs fois (musique, appels...), avec la même adresse à la fin de son identifiant.
    public static string AdresseDe(string id) { return Regex.Match(id, @"([0-9A-F]{12})(?:_C[0-9A-F]{8})?$", RegexOptions.IgnoreCase).Groups[1].Value.ToUpperInvariant(); }
    public static string NomBluetooth(string nom) { return Regex.Replace(nom, @"\s*(Hands-Free( AG)?( Audio)?|Avrcp Transport|Stereo)$", "", RegexOptions.IgnoreCase).Trim(); }

    public static IEnumerable<Batterie> Bluetooth()
    {
        var connectes = new HashSet<string>();
        var lues = new Dictionary<string, Batterie>();
        foreach (var source in new[] { "BTHLE", "BTHENUM" })
        {
            int n;
            if (CM_Get_Device_ID_List_Size(out n, source, 0x101) != 0 || n < 2) continue;   // présents, de cette famille
            var tampon = new char[n];
            if (CM_Get_Device_ID_List(source, tampon, n, 0x101) != 0) continue;
            foreach (var id in new string(tampon).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries))
            {
                uint noeud;
                var adresse = AdresseDe(id);
                if (adresse.Length == 0 || CM_Locate_DevNode(out noeud, id, 0) != 0) continue;
                var connecte = Propriete(noeud, CleConnecte);
                if (connecte != null && connecte[0] != 0) connectes.Add(adresse);
                var niveau = Propriete(noeud, CleNiveau);
                if (niveau == null || niveau[0] > 100 || lues.ContainsKey(adresse)) continue;
                var nom = Propriete(noeud, CleNom);
                var texte = nom == null ? "Appareil Bluetooth" : NomBluetooth(Encoding.Unicode.GetString(nom).TrimEnd('\0'));
                lues[adresse] = new Batterie { Nom = texte, Type = Sources.GenreDe(texte), Source = "Windows", Pourcent = niveau[0] };
            }
        }
        // Débranché, Windows garde l'ancien niveau : on ne le montre pas.
        return lues.Where(l => connectes.Contains(l.Key)).Select(l => l.Value).ToList();
    }
}
