// Lit ce que Windows sait, sans rien changer et sans droits administrateur. Fabriqué par Fabriquer.ps1.
//   Lecture.exe graphique          les programmes qui utilisent la carte graphique en ce moment
//   Lecture.exe graphique <pid>    pareil, un relevé par seconde, tant que le programme <pid> est ouvert
//   Lecture.exe peripheriques      audio, vidéo et jeux, périphériques système, sorties son et micros
// Une ligne par élément, colonnes séparées par des tabulations. Chaque relevé se termine par FIN.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace OptiMonor
{
    static class Programme
    {
        static int Main(string[] a)
        {
            Console.OutputEncoding = new UTF8Encoding(false);
            try
            {
                if (a.Length > 0 && a[0] == "peripheriques") { Peripheriques.Ecrire(); return 0; }
                using (var g = new Graphique())
                {
                    if (a.Length < 2) { Thread.Sleep(600); g.Ecrire(); return 0; }
                    IntPtr parent = Windows.OpenProcess(0x00100000, false, int.Parse(a[1], CultureInfo.InvariantCulture));   // SYNCHRONIZE
                    if (parent == IntPtr.Zero) return 1;
                    // Attend une seconde, ou s'arrête tout de suite si l'application se ferme.
                    while (Windows.WaitForSingleObject(parent, 1000) == 258) g.Ecrire();
                }
                return 0;
            }
            catch (System.IO.IOException) { return 0; }   // plus personne ne lit
            catch (Exception e) { Console.WriteLine("ERREUR\t" + e.Message); return 1; }
        }

        public static string Propre(string texte) { return (texte ?? "").Replace('\t', ' ').Replace('\r', ' ').Replace('\n', ' ').Trim(); }
        public static void Ligne(params object[] valeurs)
        {
            var textes = new string[valeurs.Length];
            for (int i = 0; i < valeurs.Length; i++) textes[i] = Propre(Convert.ToString(valeurs[i], CultureInfo.InvariantCulture));
            Console.WriteLine(string.Join("\t", textes));
        }
    }

    static class Windows
    {
        [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint acces, bool herite, int pid);
        [DllImport("kernel32.dll")] public static extern uint WaitForSingleObject(IntPtr objet, uint ms);
        [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr objet);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr processus, uint options, StringBuilder nom, ref uint taille);
        [DllImport("ntdll.dll")] static extern int NtQueryInformationProcess(IntPtr processus, int classe, IntPtr donnees, int taille, out int utile);

        delegate bool Enumere(IntPtr fenetre, IntPtr rien);
        [DllImport("user32.dll")] static extern bool EnumWindows(Enumere action, IntPtr rien);
        [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr fenetre, int numero);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr fenetre);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr fenetre, out uint pid);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr fenetre, out Cadre cadre);
        [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr fenetre, int numero, out int valeur, int taille);
        [StructLayout(LayoutKind.Sequential)] struct Cadre { public int Gauche, Haut, Droite, Bas; }

        // Chemin et ligne de commande. Vides pour les programmes de Windows qui refusent d'être ouverts.
        public static void Decrire(int pid, out string chemin, out string commande)
        {
            chemin = ""; commande = "";
            IntPtr p = OpenProcess(0x1000, false, pid);   // lecture limitée
            if (p == IntPtr.Zero) return;
            try
            {
                var nom = new StringBuilder(1024); uint n = 1024;
                if (QueryFullProcessImageName(p, 0, nom, ref n)) chemin = nom.ToString();
                int utile;
                NtQueryInformationProcess(p, 60, IntPtr.Zero, 0, out utile);
                if (utile <= 0 || utile > 1 << 20) return;
                IntPtr b = Marshal.AllocHGlobal(utile);
                try
                {
                    if (NtQueryInformationProcess(p, 60, b, utile, out utile) == 0)
                        commande = Marshal.PtrToStringUni(Marshal.ReadIntPtr(b, IntPtr.Size), Marshal.ReadInt16(b) / 2);
                }
                finally { Marshal.FreeHGlobal(b); }
            }
            finally { CloseHandle(p); }
        }

        // Les programmes qui affichent quelque chose par-dessus tout le reste, et que la souris traverse :
        // c'est ce qui distingue un overlay d'une fenêtre normale.
        public static HashSet<int> ParDessus()
        {
            var trouves = new HashSet<int>();
            EnumWindows(delegate(IntPtr f, IntPtr rien)
            {
                int style = GetWindowLong(f, -20);
                if ((style & 0x8) == 0 || (style & 0x20) == 0 || !IsWindowVisible(f)) return true;
                int cachee; if (DwmGetWindowAttribute(f, 14, out cachee, 4) == 0 && cachee != 0) return true;
                Cadre c;
                if (!GetWindowRect(f, out c) || c.Droite - c.Gauche < 40 || c.Bas - c.Haut < 20) return true;
                uint pid; GetWindowThreadProcessId(f, out pid); trouves.Add((int)pid);
                return true;
            }, IntPtr.Zero);
            return trouves;
        }
    }

    // Les mêmes compteurs que le Gestionnaire des tâches.
    sealed class Graphique : IDisposable
    {
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhOpenQuery(string source, IntPtr rien, out IntPtr demande);
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhAddEnglishCounter(IntPtr demande, string chemin, IntPtr rien, out IntPtr compteur);
        [DllImport("pdh.dll")] static extern uint PdhCollectQueryData(IntPtr demande);
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhGetFormattedCounterArray(IntPtr compteur, uint format, ref uint taille, out uint nombre, IntPtr valeurs);
        [DllImport("pdh.dll")] static extern uint PdhCloseQuery(IntPtr demande);

        class Programme1
        {
            public Dictionary<string, double> Memoire = new Dictionary<string, double>(), Moteurs = new Dictionary<string, double>();
            public double Total, Partagee;
        }

        class Carte { public string Nom; public long Memoire; }

        readonly IntPtr demande, usage, locale, autre, occupee;
        readonly Dictionary<string, Carte> cartes = new Dictionary<string, Carte>();

        public Graphique()
        {
            if (PdhOpenQuery(null, IntPtr.Zero, out demande) != 0) throw new Exception("Les compteurs de Windows ne répondent pas.");
            if (PdhAddEnglishCounter(demande, @"\GPU Engine(*)\Utilization Percentage", IntPtr.Zero, out usage) != 0
                // Pas « Dedicated Usage » : ce compteur annonce parfois plusieurs Go de trop (dwm surtout). « Local Usage » retombe sur le total de la carte.
                || PdhAddEnglishCounter(demande, @"\GPU Process Memory(*)\Local Usage", IntPtr.Zero, out locale) != 0
                || PdhAddEnglishCounter(demande, @"\GPU Process Memory(*)\Non Local Usage", IntPtr.Zero, out autre) != 0
                || PdhAddEnglishCounter(demande, @"\GPU Adapter Memory(*)\Dedicated Usage", IntPtr.Zero, out occupee) != 0)
                throw new Exception("Cette version de Windows ne dit pas quels programmes utilisent la carte graphique.");
            PdhCollectQueryData(demande);
            LireCartes();
        }
        public void Dispose() { PdhCloseQuery(demande); }

        void LireCartes()
        {
            using (var racine = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\DirectX"))
            {
                if (racine == null) return;
                foreach (string nom in racine.GetSubKeyNames())
                    using (var cle = racine.OpenSubKey(nom))
                    {
                        object numero = cle.GetValue("AdapterLuid"), texte = cle.GetValue("Description"), memoire = cle.GetValue("DedicatedVideoMemory");
                        if (numero is long && texte is string) cartes[((long)numero & 0xFFFFFFFF).ToString("X8")] = new Carte { Nom = (string)texte, Memoire = memoire is long ? (long)memoire : 0 };
                    }
            }
        }

        static IEnumerable<KeyValuePair<string, double>> Valeurs(IntPtr compteur)
        {
            var liste = new List<KeyValuePair<string, double>>();
            uint taille = 0, nombre;
            PdhGetFormattedCounterArray(compteur, 0x8200, ref taille, out nombre, IntPtr.Zero);   // nombres à virgule, sans plafond à 100
            if (taille == 0) return liste;
            IntPtr b = Marshal.AllocHGlobal((int)taille);
            try
            {
                if (PdhGetFormattedCounterArray(compteur, 0x8200, ref taille, out nombre, b) != 0) return liste;
                for (int i = 0; i < nombre; i++)
                {
                    IntPtr v = new IntPtr(b.ToInt64() + i * 24);   // nom, état, valeur
                    if ((uint)Marshal.ReadInt32(v, 8) > 1) continue;
                    liste.Add(new KeyValuePair<string, double>(Marshal.PtrToStringUni(Marshal.ReadIntPtr(v)), BitConverter.Int64BitsToDouble(Marshal.ReadInt64(v, 16))));
                }
            }
            finally { Marshal.FreeHGlobal(b); }
            return liste;
        }

        // pid_1234_luid_0x00000000_0x0000ECCB_phys_0_eng_0_engtype_3D
        static bool Decouper(string nom, out int pid, out string carte, out string moteur)
        {
            pid = 0; carte = Numero(nom); moteur = "";
            string[] m = nom.Split('_');
            if (carte == "" || m[0] != "pid" || !int.TryParse(m[1], out pid)) return false;
            int t = nom.IndexOf("engtype_", StringComparison.Ordinal);
            if (t >= 0) moteur = nom.Substring(t + 8);
            return true;
        }

        static string Numero(string nom)
        {
            int i = nom.IndexOf("luid_0x", StringComparison.Ordinal);
            return i >= 0 && nom.Length >= i + 26 ? nom.Substring(i + 18, 8).ToUpperInvariant() : "";
        }

        public void Ecrire()
        {
            PdhCollectQueryData(demande);
            var tous = new Dictionary<int, Programme1>();
            var charges = new Dictionary<string, double>();   // carte et moteur -> utilisation
            int pid; string carte, moteur;
            foreach (var v in Valeurs(locale))
                if (Decouper(v.Key, out pid, out carte, out moteur) && v.Value > 0) { var p = Trouver(tous, pid); Ajouter(p.Memoire, carte, v.Value); }
            foreach (var v in Valeurs(autre))
                if (Decouper(v.Key, out pid, out carte, out moteur) && v.Value > 0) Trouver(tous, pid).Partagee += v.Value;
            foreach (var v in Valeurs(usage))
            {
                if (v.Value < 0.05 || !Decouper(v.Key, out pid, out carte, out moteur)) continue;
                var p = Trouver(tous, pid);
                Ajouter(p.Moteurs, moteur, v.Value);
                Ajouter(charges, carte + moteur, v.Value);
                p.Total = Math.Max(p.Total, p.Moteurs[moteur]);   // comme le Gestionnaire des tâches : le moteur le plus chargé
                if (!p.Memoire.ContainsKey(carte)) p.Memoire[carte] = 0;
            }
            var dessus = Windows.ParDessus();
            foreach (int d in dessus) Trouver(tous, d);

            var noms = new Dictionary<int, string>();
            foreach (Process p in Process.GetProcesses()) { noms[p.Id] = p.ProcessName; p.Dispose(); }

            foreach (var v in Valeurs(occupee))
            {
                Carte c; string numero = Numero(v.Key);
                if (!cartes.TryGetValue(numero, out c) || c.Memoire == 0) continue;   // sans mémoire à elle : le rendu de base de Windows
                double charge = 0;
                foreach (var m in charges) if (m.Key.StartsWith(numero)) charge = Math.Max(charge, m.Value);
                Programme.Ligne("C", c.Nom, (long)v.Value, c.Memoire, Math.Min(100, charge).ToString("0.0", CultureInfo.InvariantCulture));
            }

            foreach (var t in tous)
            {
                string nom; Programme1 p = t.Value;
                if (t.Key <= 4 || !noms.TryGetValue(t.Key, out nom)) continue;   // fermé entre-temps
                double memoire = 0, plus = -1; string principale = "";
                foreach (var m in p.Memoire) { memoire += m.Value; if (m.Value > plus) { plus = m.Value; principale = m.Key; } }
                if (memoire + p.Partagee < 1048576 && p.Total < 0.1 && !dessus.Contains(t.Key)) continue;
                string chemin, commande; Windows.Decrire(t.Key, out chemin, out commande);
                var moteurs = new List<string>();
                foreach (var m in p.Moteurs) moteurs.Add(m.Key + "=" + m.Value.ToString("0.0", CultureInfo.InvariantCulture));
                Carte la; string nomCarte = cartes.TryGetValue(principale, out la) ? la.Nom : "";
                Programme.Ligne("P", t.Key, nom, chemin, Option(commande, "--webview-exe-name="), nomCarte, (long)memoire, (long)p.Partagee, p.Total.ToString("0.0", CultureInfo.InvariantCulture), string.Join(";", moteurs.ToArray()), dessus.Contains(t.Key) ? 1 : 0);
            }
            Console.WriteLine("FIN");
            Console.Out.Flush();
        }

        static Programme1 Trouver(Dictionary<int, Programme1> tous, int pid)
        {
            Programme1 p;
            if (!tous.TryGetValue(pid, out p)) tous[pid] = p = new Programme1();
            return p;
        }
        static void Ajouter(Dictionary<string, double> table, string cle, double valeur) { double v; table.TryGetValue(cle, out v); table[cle] = v + valeur; }

        // Le programme qui se sert d'une page Edge WebView2 : --webview-exe-name=SearchHost.exe
        static string Option(string commande, string nom)
        {
            int i = commande.IndexOf(nom, StringComparison.Ordinal);
            if (i < 0) return "";
            string reste = commande.Substring(i + nom.Length);
            if (reste.StartsWith("\"")) { int g = reste.IndexOf('"', 1); return g > 0 ? reste.Substring(1, g - 1) : ""; }
            int fin = reste.IndexOf(' ');
            return (fin < 0 ? reste : reste.Substring(0, fin)).TrimEnd('"');
        }
    }

    static class Peripheriques
    {
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] static extern IntPtr SetupDiGetClassDevs(ref Guid classe, string enumerateur, IntPtr fenetre, uint options);
        [DllImport("setupapi.dll")] static extern bool SetupDiEnumDeviceInfo(IntPtr liste, uint rang, ref Info info);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] static extern bool SetupDiGetDeviceInstanceId(IntPtr liste, ref Info info, StringBuilder id, int taille, IntPtr utile);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, EntryPoint = "SetupDiGetDevicePropertyW")] static extern bool SetupDiGetDeviceProperty(IntPtr liste, ref Info info, ref Cle cle, out uint type, IntPtr donnees, int taille, out int utile, uint options);
        [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr liste);
        [DllImport("cfgmgr32.dll")] static extern int CM_Get_DevNode_Status(out uint etat, out uint probleme, uint noeud, uint options);
        [StructLayout(LayoutKind.Sequential)] struct Info { public int Taille; public Guid Classe; public uint Noeud; public IntPtr Reserve; }
        [StructLayout(LayoutKind.Sequential)] struct Cle { public Guid Famille; public uint Numero; }

        static readonly Guid Audio = new Guid("4d36e96c-e325-11ce-bfc1-08002be10318"), Systeme = new Guid("4d36e97d-e325-11ce-bfc1-08002be10318"),
            Sorties = new Guid("c166523c-fe0c-4a94-a586-f1a80cfbbf3e"), Ecran = new Guid("4d36e968-e325-11ce-bfc1-08002be10318");
        const string General = "a45c254e-df1c-4efd-8020-67d146a850e0", Lien = "4340a6c5-93fa-4706-972c-7b648008a5a7";

        class Appareil { public string Id, Nom, Fabricant, Service, Parent, Bus; public uint Probleme; public int NumeroBus, Adresse, Config; }

        static List<Appareil> Lire(Guid classe)
        {
            var resultat = new List<Appareil>();
            IntPtr liste = SetupDiGetClassDevs(ref classe, null, IntPtr.Zero, 2);   // seulement ceux qui sont branchés
            if (liste == new IntPtr(-1)) return resultat;
            try
            {
                var info = new Info(); info.Taille = Marshal.SizeOf(typeof(Info));
                for (uint i = 0; SetupDiEnumDeviceInfo(liste, i, ref info); i++)
                {
                    var id = new StringBuilder(400);
                    if (!SetupDiGetDeviceInstanceId(liste, ref info, id, 400, IntPtr.Zero)) continue;
                    var a = new Appareil { Id = id.ToString() };
                    a.Nom = Texte(liste, ref info, General, 14); if (a.Nom == "") a.Nom = Texte(liste, ref info, General, 2);
                    a.Fabricant = Texte(liste, ref info, General, 13);
                    a.Service = Texte(liste, ref info, General, 6);
                    a.Parent = Texte(liste, ref info, Lien, 8);
                    a.Bus = Texte(liste, ref info, "540b947e-8b40-45bc-a8a2-6a0b894cbda2", 4);
                    a.NumeroBus = Nombre(liste, ref info, General, 23);
                    a.Adresse = Nombre(liste, ref info, General, 30);
                    a.Config = Math.Max(0, Nombre(liste, ref info, General, 12));   // 1 = désactivé, même si ça attend un redémarrage
                    uint etat; CM_Get_DevNode_Status(out etat, out a.Probleme, info.Noeud, 0);
                    resultat.Add(a);
                }
            }
            finally { SetupDiDestroyDeviceInfoList(liste); }
            return resultat;
        }

        static byte[] Propriete(IntPtr liste, ref Info info, string famille, uint numero)
        {
            var cle = new Cle { Famille = new Guid(famille), Numero = numero };
            uint type; int utile;
            SetupDiGetDeviceProperty(liste, ref info, ref cle, out type, IntPtr.Zero, 0, out utile, 0);
            if (utile <= 0) return new byte[0];
            IntPtr b = Marshal.AllocHGlobal(utile);
            try
            {
                if (!SetupDiGetDeviceProperty(liste, ref info, ref cle, out type, b, utile, out utile, 0)) return new byte[0];
                var t = new byte[utile]; Marshal.Copy(b, t, 0, utile); return t;
            }
            finally { Marshal.FreeHGlobal(b); }
        }
        static string Texte(IntPtr liste, ref Info info, string famille, uint numero)
        {
            string t = Encoding.Unicode.GetString(Propriete(liste, ref info, famille, numero));
            int fin = t.IndexOf('\0');
            return fin >= 0 ? t.Substring(0, fin) : t;
        }
        static int Nombre(IntPtr liste, ref Info info, string famille, uint numero)
        {
            byte[] t = Propriete(liste, ref info, famille, numero);
            return t.Length >= 4 ? BitConverter.ToInt32(t, 0) : -1;
        }

        public static void Ecrire()
        {
            List<Appareil> systeme = Lire(Systeme), ecrans = Lire(Ecran);
            foreach (Appareil a in Lire(Audio))
            {
                // Le son d'une carte graphique vient du même fabricant qu'elle. S'il y en a deux, on compare l'emplacement PCI.
                string marque = Fabricant(a.Id);
                List<Appareil> cartes = marque == "" || !a.Id.StartsWith("HDAUDIO", StringComparison.OrdinalIgnoreCase) ? new List<Appareil>() : ecrans.FindAll(delegate(Appareil x) { return Fabricant(x.Id) == marque; });
                Appareil carte = cartes.Count == 1 ? cartes[0] : null;
                Appareil controleur = systeme.Find(delegate(Appareil s) { return string.Equals(s.Id, a.Parent, StringComparison.OrdinalIgnoreCase); });
                if (cartes.Count > 1 && controleur != null) carte = cartes.Find(delegate(Appareil x) { return x.NumeroBus == controleur.NumeroBus && x.Adresse >> 16 == controleur.Adresse >> 16; });
                Programme.Ligne("A", a.Id, a.Nom, a.Probleme, a.Fabricant, a.Service, a.Config, a.Bus, carte == null ? "" : carte.Nom);
            }
            foreach (Appareil a in systeme) if (a.Id.StartsWith("ROOT\\", StringComparison.OrdinalIgnoreCase)) Programme.Ligne("S", a.Id, a.Nom, a.Probleme, a.Fabricant, a.Service, a.Config);
            foreach (Appareil a in Lire(Sorties)) Programme.Ligne("E", a.Id, a.Nom, a.Probleme, a.Parent);
            Programme.Ligne("D", "sortie", SortieActuelle(0));
            Programme.Ligne("D", "micro", SortieActuelle(1));
            Console.WriteLine("FIN");
        }

        // PCI\VEN_1002&DEV_744C... ou HDAUDIO\FUNC_01&VEN_1002... : 1002
        static string Fabricant(string id)
        {
            int i = id.IndexOf("VEN_", StringComparison.OrdinalIgnoreCase);
            return i >= 0 && id.Length >= i + 8 ? id.Substring(i + 4, 4).ToUpperInvariant() : "";
        }

        // Sortie (0) ou micro (1) choisi dans Windows, sous la forme SWD\MMDEVAPI\{...}
        static string SortieActuelle(int sens)
        {
            try
            {
                var liste = (IListe)new Liste();
                IAppareil a; string id;
                if (liste.GetDefaultAudioEndpoint(sens, 1, out a) != 0 || a.GetId(out id) != 0) return "";
                return "SWD\\MMDEVAPI\\" + id;
            }
            catch (COMException) { return ""; }
        }
        [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Liste { }
        [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IListe { [PreserveSig] int EnumAudioEndpoints(int sens, uint etats, out IntPtr liste); [PreserveSig] int GetDefaultAudioEndpoint(int sens, int role, out IAppareil appareil); }
        [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IAppareil { [PreserveSig] int Activate(ref Guid id, uint contexte, IntPtr rien, out IntPtr objet); [PreserveSig] int OpenPropertyStore(uint acces, out IntPtr objet); [PreserveSig] int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id); }
    }
}
