// Batterie des appareils sans fil. Fabriqué par Fabriquer.ps1, utilisé par l'onglet Batteries.
//   Batteries.exe             affiche les logos dans la barre des tâches de chaque écran, voit les jeux s'ouvrir (Jeux.cs) et montre l'icône d'Opti Monor (Raccourcis.cs), jusqu'à ce que l'application les coupe
//   Batteries.exe demarrage   la même chose, lancé par Windows : les logos attendent si l'application dit de ne pas les afficher au démarrage
//   Batteries.exe rig         essaie de lire le casque RIG, pose ce qui s'est dit dans ..\Donnees\essai-rig.txt : résultat, pourcentage, charge, approximatif
//   Batteries.exe manettes, manette, gardien : voir Manettes.cs et Cachees.cs
//   Batteries.exe lire        une ligne par appareil : nom, type, pourcentage, charge, minutes depuis la mesure, source, heures restantes, en veille, approximatif
// Lit les appareils connus d'Appareils.cs, le casque RIG si on l'a accepté (Rig.cs), G HUB, ceux que Battery Hub sait lire (Pilotes.cs), puis les fichiers de Battery Hub et de BatteryHub s'ils sont installés.
// Réglages dans ..\Donnees\batteries.json : { Actif, Demarrage, Prevenir, Gauche, Taille : 0 comme les icônes de la barre, sinon en pixels, Masques : [écrans sans logos], Places, Decalages, BarresCachees : [écrans sans barre des tâches], ToutesCachees : il ne doit en rester aucune, Jeux, Icones, Raccourcis, Rig }
//   Places : { écran : "horloge", "debut" (au début de la barre) ou "demarrer" (contre le bouton Démarrer) }. Un écran absent suit Gauche : au début si vrai, sinon près de l'horloge
//   Decalages : { écran : pixels à 100 % }, depuis cette place vers la place libre
//   Taille absente : comme les icônes si TrayCompact les règle, sinon 20 pixels. Raccourcis absent : l'icône d'Opti Monor est là si autre chose est activé
// Dernières mesures dans ..\Donnees\batteries.tsv, pour montrer aussi un appareil en veille.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.NetworkInformation;
using System.Net.WebSockets;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Automation;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("Opti Monor Batteries")]
[assembly: AssemblyProduct("Opti Monor")]
[assembly: AssemblyDescription("Batteries dans la barre des tâches (Opti Monor)")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.3.3.0")]   // 1.1 : une place par écran ; 1.2 : un clic ouvre la version en Rust si c'est elle qui sert ; 1.3 : déconnecter une manette, cacher la barre d'un écran
[assembly: TargetFramework(".NETFramework,Version=v4.8")]

class Batterie
{
    public string Nom = "", Type = "autre", Source = "", Modele = "";   // Modele : son nom de code chez Battery Hub, le seul à en avoir un
    public int Pourcent;
    public bool Charge, Logitech, Environ, Coupee;   // Environ : l'appareil ne donne que quelques niveaux. Coupee : une manette déconnectée d'ici (Manettes.cs)
    public double Heures;
    public DateTime Mesure = DateTime.UtcNow;
    public int Age { get { return Math.Max(0, (int)(DateTime.UtcNow - Mesure).TotalMinutes); } }
    public Batterie Copie() { return (Batterie)MemberwiseClone(); }
    public bool EnCharge { get { return Charge && !Veille; } }
    public bool Veille { get { return Coupee || Age > (Source == "BatteryHub" ? 75 : 5); } }   // en veille ou éteint. BatteryHub écrit une mesure par demi-heure environ
}

// ------------------------------------------------------------------ Lecture ------

static class Sources
{
    static readonly DateTime Origine = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    static readonly JavaScriptSerializer Json = new JavaScriptSerializer { MaxJsonLength = 64 * 1024 * 1024 };
    static readonly string[] Ordre = { "souris", "clavier", "casque", "manette", "autre" };

    // $memoire : fichier des dernières mesures. $seule : ne rien demander aux appareils (tests).
    public static List<Batterie> Lire(string memoire, bool seule)
    {
        var tout = new List<Batterie>();
        var choix = Path.ChangeExtension(memoire, ".json");
        bool gHub = !seule && GHubOuvert(), rig = Rig.Permis(choix);
        var sources = new List<Func<IEnumerable<Batterie>>> { () => Rappeler(memoire).Where(b => !Remplacee(b, tout, gHub) && (rig || !Rig.EstSienne(b))) };
        if (!seule)
        {
            var pilotes = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "Pilotes.js");
            var debut = Stopwatch.StartNew();
            Pilotes.Lire(pilotes, gHub, 0);   // part tout de suite : certains appareils mettent quelques secondes à répondre
            Rig.Batteries(choix, 0);
            sources.InsertRange(0, new Func<IEnumerable<Batterie>>[] { Appareils.Casques, Appareils.PlayStation, GHub, Appareils.Bluetooth, Appareils.Xbox, () => Rig.Batteries(choix, (int)Math.Max(0, 5000 - debut.ElapsedMilliseconds)), () => Pilotes.Lire(pilotes, gHub, (int)Math.Max(0, 5500 - debut.ElapsedMilliseconds)) });
            sources.AddRange(new Func<IEnumerable<Batterie>>[] { BatteryHub, Historique });
        }
        // Une source en panne ne doit pas cacher les autres.
        foreach (var source in sources) try { Fusionner(tout, source().ToList()); } catch (Exception) { }
        foreach (var b in tout.Where(b => b.Nom == SansNom)) { var noms = endormis.Where(e => e.Key == b.Type).ToList(); if (noms.Count == 1) b.Nom = noms[0].Value; }
        tout = tout.OrderBy(b => Array.IndexOf(Ordre, b.Type)).ThenBy(b => b.Nom).ToList();
        if (!seule) Retenir(memoire, tout);
        return tout;
    }

    // Le même appareil vu par deux sources ne compte qu'une fois : le nom de la première, la mesure la plus récente.
    public static void Fusionner(List<Batterie> tout, List<Batterie> lues)
    {
        var avant = tout.ToList();         // deux manettes identiques lues ensemble restent deux
        var pris = new List<Batterie>();   // un appareil connu ne peut pas être à la fois deux appareils aux noms différents
        foreach (var b in lues.Where(b => b.Age < 7 * 1440))   // les autres logiciels gardent des appareils oubliés depuis des mois
        {
            var x = avant.FirstOrDefault(t => MemeNom(t, b));
            if (x == null && (x = avant.FirstOrDefault(t => (b.Nom == SansNom || !pris.Contains(t)) && !lues.Any(l => MemeNom(l, t)) && Meme(t, b))) != null) pris.Add(x);
            if (x == null)
            {
                // BatteryHub ne dit pas quel appareil Logitech il a lu : s'il y en a déjà, on ne devine pas.
                if (!(b.Logitech && b.Source == "BatteryHub" && avant.Any(t => t.Logitech))) tout.Add(b);
            }
            else if (x.Nom == SansNom && b.Nom != SansNom) { tout[tout.IndexOf(x)] = b; if (x.Mesure > b.Mesure) { b.Pourcent = x.Pourcent; b.Charge = x.Charge; b.Mesure = x.Mesure; b.Source = x.Source; } }
            else if (b.Mesure > x.Mesure.AddMinutes(1)) { x.Pourcent = b.Pourcent; x.Charge = b.Charge; x.Mesure = b.Mesure; x.Heures = b.Heures; x.Source = b.Source; }
        }
    }

    // Une souris Logitech lue sans G HUB n'a pas toujours le même nom avec : l'ancienne mesure ne doit pas en faire deux.
    public static bool Remplacee(Batterie b, List<Batterie> tout, bool gHub) { return b.Logitech && b.Source == (gHub ? "Opti Monor" : "G HUB") && tout.Any(t => t.Logitech && t.Source == (gHub ? "G HUB" : "Opti Monor")); }

    const string SansNom = "Appareil Logitech";
    static readonly string[] Marques = { "hyperx", "dualsense", "dualshock", "xbox" };
    static bool MemeNom(Batterie a, Batterie b) { return a.Type == b.Type && string.Equals(a.Nom, b.Nom, StringComparison.OrdinalIgnoreCase); }
    static bool Meme(Batterie a, Batterie b)
    {
        if (a.Modele.Length > 0 && a.Modele == b.Modele) return true;
        if (a.Type != b.Type) return false;
        string x = a.Nom.ToLowerInvariant(), y = b.Nom.ToLowerInvariant();
        // En Bluetooth, Windows connaît le vrai nom d'une manette Xbox ; les autres lectures l'appellent seulement « Manette Xbox ».
        if (x.Contains("xbox") && y.Contains("xbox") && x.StartsWith("manette xbox") != y.StartsWith("manette xbox")) return true;
        // Les autres logiciels ne donnent pas toujours le même nom : la marque suffit. Entre nos propres mesures, deux noms sont deux appareils.
        if (a.Source != "Battery Hub" && b.Source != "Battery Hub" && a.Nom != SansNom && b.Nom != SansNom) return false;
        return a.Logitech && b.Logitech || Marques.Any(m => x.Contains(m) && y.Contains(m));
    }

    // Une souris en veille ne répond plus : sa dernière mesure reste affichée, en pâle.
    static IEnumerable<Batterie> Rappeler(string fichier)
    {
        if (!File.Exists(fichier)) yield break;
        foreach (var ligne in LireFichier(fichier, 0).Split('\n'))
        {
            var c = ligne.TrimEnd('\r').Split('\t');
            int pourcent; long secondes;
            if (c.Length < 7 || !int.TryParse(c[2], out pourcent) || !long.TryParse(c[4], out secondes)) continue;
            var b = new Batterie { Nom = c[0], Type = c[1], Pourcent = pourcent, Charge = c[3] == "1", Mesure = Origine.AddSeconds(secondes), Source = c[5], Logitech = c[6].Contains("L"), Environ = c[6].Contains("E") };
            if (b.Age < 7 * 1440 && Array.IndexOf(Ordre, b.Type) >= 0) yield return b;
        }
    }

    static void Retenir(string fichier, List<Batterie> tout)
    {
        var provisoire = fichier + "." + Process.GetCurrentProcess().Id;   // écrit à côté puis remplace : l'application lit aussi ce fichier
        try
        {
            var texte = string.Concat(tout.Select(b => string.Join("\t", b.Nom.Replace('\t', ' '), b.Type, b.Pourcent, b.Charge ? 1 : 0, (long)(b.Mesure - Origine).TotalSeconds, b.Source, (b.Logitech ? "L" : "") + (b.Environ ? "E" : "") + ".") + "\n").ToArray());
            if (tout.Count == 0 || !Directory.Exists(Path.GetDirectoryName(fichier))) return;
            File.WriteAllText(provisoire, texte, new UTF8Encoding(false));
            if (File.Exists(fichier)) File.Replace(provisoire, fichier, null); else File.Move(provisoire, fichier);
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        try { File.Delete(provisoire); } catch (Exception) { }   // rien à effacer, sauf si le remplacement a échoué
    }

    public static string Texte(IDictionary<string, object> o, string cle) { object v; return o != null && o.TryGetValue(cle, out v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : ""; }
    public static double Nombre(IDictionary<string, object> o, string cle) { double d; return double.TryParse(Texte(o, cle), NumberStyles.Float, CultureInfo.InvariantCulture, out d) ? d : 0; }
    static bool Vrai(IDictionary<string, object> o, string cle) { return Texte(o, cle) == "True"; }
    public static IDictionary<string, object> Objet(IDictionary<string, object> o, string cle) { object v; return o != null && o.TryGetValue(cle, out v) ? v as IDictionary<string, object> : null; }

    static string LireFichier(string chemin, int fin)
    {
        using (var f = new FileStream(chemin, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        {
            if (fin > 0 && f.Length > fin) f.Seek(-fin, SeekOrigin.End);
            using (var r = new StreamReader(f, Encoding.UTF8)) return r.ReadToEnd();
        }
    }

    static readonly KeyValuePair<string, string[]>[] Genres =
    {
        new KeyValuePair<string, string[]>("souris", new[] { "mouse", "souris" }),
        new KeyValuePair<string, string[]>("clavier", new[] { "keyboard", "clavier" }),
        new KeyValuePair<string, string[]>("manette", new[] { "gamepad", "controller", "manette", "xbox", "dualsense" }),
        new KeyValuePair<string, string[]>("casque", new[] { "head", "ear", "audio", "casque", "buds", "pods", "wh-", "wf-", "airpods" })
    };
    public static string GenreDe(string texte)
    {
        texte = texte.ToLowerInvariant();
        return Genres.Where(g => g.Value.Any(texte.Contains)).Select(g => g.Key).FirstOrDefault() ?? "autre";
    }

    // --- G HUB : la même interface locale que sa propre fenêtre
    static List<KeyValuePair<string, string>> endormis = new List<KeyValuePair<string, string>>();   // sans fil, connus mais éteints : type, nom
    static bool GHubOuvert() { return IPGlobalProperties.GetIPGlobalProperties().GetActiveTcpListeners().Any(p => p.Port == 9010); }
    static IEnumerable<Batterie> GHub()
    {
        if (!GHubOuvert()) yield break;
        using (var socket = new ClientWebSocket())
        {
            socket.Options.AddSubProtocol("json");
            socket.Options.SetRequestHeader("Origin", "file://");
            if (!socket.ConnectAsync(new Uri("ws://127.0.0.1:9010"), CancellationToken.None).Wait(2000)) yield break;
            endormis.Clear();
            var liste = Demander(socket, "/devices/list");
            var appareils = liste != null && liste.ContainsKey("deviceInfos") ? liste["deviceInfos"] as IEnumerable : null;
            if (appareils == null) yield break;
            foreach (var a in appareils.OfType<IDictionary<string, object>>())
            {
                var nom = Texte(a, "displayName");
                if (nom.Length == 0) nom = Texte(a, "extendedDisplayName");
                if (Texte(a, "state") != "ACTIVE") { if (Texte(a, "connectionType") == "WIRELESS") endormis.Add(new KeyValuePair<string, string>(GenreDe(Texte(a, "deviceType")), nom)); continue; }
                var e = Demander(socket, "/battery/" + Texte(a, "id") + "/state");
                if (e == null) yield break;   // G HUB ne répond plus : on garde ce qui est déjà lu
                if (!e.ContainsKey("percentage") || Vrai(e, "isBatteryRemoved")) continue;   // appareil sans batterie
                yield return new Batterie
                {
                    Nom = nom, Type = GenreDe(Texte(a, "deviceType")), Source = "G HUB", Logitech = true,
                    Pourcent = (int)Nombre(e, "percentage"), Charge = Vrai(e, "charging") || Vrai(e, "fullyCharged"), Heures = Nombre(e, "mileage")
                };
            }
        }
    }

    // null : pas de réponse, ou un changement refusé.
    static int numero;
    public static IDictionary<string, object> Demander(ClientWebSocket socket, string chemin, string verbe = "GET", object contenu = null)
    {
        var id = "batteries-" + Interlocked.Increment(ref numero);
        var message = new Dictionary<string, object> { { "msgId", id }, { "verb", verbe }, { "path", chemin } };
        if (contenu != null) message["payload"] = contenu;
        var envoi = Encoding.UTF8.GetBytes(Json.Serialize(message));
        if (!socket.SendAsync(new ArraySegment<byte>(envoi), WebSocketMessageType.Text, true, CancellationToken.None).Wait(2000)) return null;
        var limite = DateTime.UtcNow.AddSeconds(3);
        var tampon = new byte[65536];
        while (DateTime.UtcNow < limite)
        {
            var flux = new MemoryStream();
            WebSocketReceiveResult morceau;
            do
            {
                var lecture = socket.ReceiveAsync(new ArraySegment<byte>(tampon), CancellationToken.None);
                if (!lecture.Wait(3000)) return null;
                morceau = lecture.Result;
                flux.Write(tampon, 0, morceau.Count);
            } while (!morceau.EndOfMessage);
            var reponse = Json.DeserializeObject(Encoding.UTF8.GetString(flux.ToArray())) as IDictionary<string, object>;
            if (Texte(reponse, "msgId") != id) continue;   // des notifications
            if (verbe != "GET" && Texte(Objet(reponse, "result"), "code") != "SUCCESS") return null;
            return Objet(reponse, "payload") ?? new Dictionary<string, object>();
        }
        return null;
    }

    // --- Battery Hub (github.com/battery-hub/battery-hub)
    static IEnumerable<Batterie> BatteryHub()
    {
        var chemin = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"battery-hub\battery-hub.json");
        if (!File.Exists(chemin)) yield break;
        var appareils = Objet(Json.DeserializeObject(LireFichier(chemin, 0)) as IDictionary<string, object>, "devices");
        if (appareils == null) yield break;
        foreach (var x in appareils.Where(x => x.Value is IDictionary<string, object>))
        {
            var a = (IDictionary<string, object>)x.Value;
            var mesure = Objet(a, "lastReading");
            if (mesure == null || !mesure.ContainsKey("capacity") || Vrai(a, "hidden")) continue;
            var nom = Texte(a, "customName");
            yield return new Batterie
            {
                Nom = nom.Length > 0 ? nom : Texte(a, "product"), Type = GenreDe(Texte(a, "customIcon") + " " + Texte(a, "deviceType")), Source = "Battery Hub", Modele = x.Key,
                Logitech = Texte(a, "driverId").ToLowerInvariant().Contains("logi"),
                Pourcent = (int)Nombre(mesure, "capacity"), Charge = Vrai(mesure, "charging"), Mesure = Moment(Texte(a, "lastReadingAt"))
            };
        }
    }

    static DateTime Moment(string texte)
    {
        double ms; DateTime d;
        if (double.TryParse(texte, NumberStyles.Float, CultureInfo.InvariantCulture, out ms)) return Origine.AddMilliseconds(ms);
        return DateTime.TryParse(texte, CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out d) ? d : Origine;
    }

    // --- BatteryHub (Wireless Device Battery Monitor) : date, appareil, pourcentage, en charge
    static IEnumerable<Batterie> Historique()
    {
        var chemin = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"WirelessBattery\battery_history.tsv");
        if (!File.Exists(chemin)) yield break;
        var dernieres = new Dictionary<string, string[]>();
        foreach (var ligne in LireFichier(chemin, 65536).Split('\n'))
        {
            var c = ligne.TrimEnd('\r').Split('\t');
            if (c.Length >= 4) dernieres[c[1]] = c;
        }
        foreach (var c in dernieres.Values)
        {
            long secondes; int pourcent;
            if (!long.TryParse(c[0], out secondes) || !int.TryParse(c[2], out pourcent) || pourcent < 0 || pourcent > 100) continue;
            var id = Decoder(c[1]);
            yield return new Batterie { Nom = NomDe(id), Type = id.StartsWith("logi:") ? "souris" : id.StartsWith("ps:") || id.StartsWith("xbox") ? "manette" : GenreDe(id), Source = "BatteryHub", Logitech = id.StartsWith("logi:"), Pourcent = pourcent, Charge = c[3] == "1", Mesure = Origine.AddSeconds(secondes) };
        }
    }

    // L'appareil est écrit lettre par lettre, huit chiffres hexadécimaux chacune.
    static string Decoder(string hexa)
    {
        var s = new StringBuilder();
        int code;
        for (int i = 0; i + 8 <= hexa.Length; i += 8) if (int.TryParse(hexa.Substring(i, 8), NumberStyles.HexNumber, null, out code) && code > 31 && code < 65536) s.Append((char)code);
        return s.ToString();
    }

    static string NomDe(string id)
    {
        if (id.StartsWith("ps:0DF2")) return "Manette DualSense Edge";
        if (id.StartsWith("ps:0CE6")) return "Manette DualSense";
        if (id.StartsWith("ps:")) return "Manette PlayStation";
        if (id.StartsWith("xbox")) return "Manette Xbox";
        if (id.StartsWith("logi:")) return SansNom;
        return "Appareil sans fil";
    }
}

// ------------------------------------------------------- Barre des tâches ------

static class Win
{
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int G, H, D, B; }
    [StructLayout(LayoutKind.Sequential)] public struct Pt { public int X, Y; }
    [StructLayout(LayoutKind.Sequential, Pack = 1)] public struct Melange { public byte Op, Drapeaux, Alpha, Format; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Moniteur { public int Taille; public Rect Ecran, Travail; public int Drapeaux; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Affichage { public int Taille; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Texte; public int Etat; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Cle; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr apres, string classe, string titre);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr f, out Rect r);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr f);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr f);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr f);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr f, IntPtr apres, int x, int y, int l, int h, uint options);
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr f, uint options);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool GetMonitorInfo(IntPtr m, ref Moniteur info);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool EnumDisplayDevices(string nom, uint rang, ref Affichage a, uint options);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr f);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr f, IntPtr dc);
    [DllImport("user32.dll")] public static extern bool UpdateLayeredWindow(IntPtr f, IntPtr ecran, IntPtr place, ref Pt taille, IntPtr source, ref Pt depart, int cle, ref Melange m, int options);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
    [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr o);
    [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr dc);
    [DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);
    [StructLayout(LayoutKind.Sequential)] public struct Suivi { public int Taille, Options; public IntPtr Fenetre; public int Delai; }
    [DllImport("user32.dll")] public static extern bool TrackMouseEvent(ref Suivi s);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Pt p);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr f, uint quoi);
    [DllImport("gdi32.dll")] public static extern int GetPixel(IntPtr dc, int x, int y);
    public delegate bool Visite(IntPtr f, IntPtr p);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Visite v, IntPtr p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextLength(IntPtr f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr f, StringBuilder texte, int taille);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int RegisterWindowMessage(string nom);
    [DllImport("user32.dll")] public static extern bool RegisterShellHookWindow(IntPtr f);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr f, int message, IntPtr w, IntPtr l);

    // Un jeu ou une vidéo couvre tout son écran, barre comprise.
    public static bool PleinEcran()
    {
        Rect r;
        IntPtr f = GetForegroundWindow();
        var info = new Moniteur { Taille = Marshal.SizeOf(typeof(Moniteur)) };
        return f != IntPtr.Zero && GetWindowRect(f, out r) && GetMonitorInfo(MonitorFromWindow(f, 2), ref info) && r.G <= info.Ecran.G && r.H <= info.Ecran.H && r.D >= info.Ecran.D && r.B >= info.Ecran.B;
    }

    // Identifiant stable de l'écran qui porte cette fenêtre : le même que dans l'onglet Écrans.
    public static string EcranDe(IntPtr fenetre) { return EcranDe(fenetre, MonitorFromWindow(fenetre, 2)); }
    public static string EcranDe(IntPtr fenetre, IntPtr moniteur)
    {
        var info = new Moniteur { Taille = Marshal.SizeOf(typeof(Moniteur)) };
        if (!GetMonitorInfo(moniteur, ref info)) return "";
        var a = new Affichage { Taille = Marshal.SizeOf(typeof(Affichage)) };
        return EnumDisplayDevices(info.Nom, 0, ref a, 1) && a.Id.Length > 0 ? a.Id : info.Nom;
    }
}

// La taille des logos et leur écart, en pixels à 100 %.
class Allure
{
    public const int Mini = 14, Maxi = 32, Origine = 20;
    public int Icone = 16;      // les icônes de Windows près de l'horloge
    public float Vide = 14;     // entre deux logos
    public string Annonce = "";

    // $taille : celle choisie dans l'application, 0 pour suivre les icônes de la barre, -1 si rien n'est choisi.
    // TrayCompact, s'il est installé, change ces icônes et dit comment dans le titre de sa fenêtre cachée : « TC2 case barre icône même ».
    public static Allure EnCours(int taille)
    {
        IntPtr hote = Win.FindWindowEx((IntPtr)(-3), IntPtr.Zero, "TrayCompact.Host", null);
        var titre = new StringBuilder(64);
        if (hote != IntPtr.Zero) Win.GetWindowText(hote, titre, titre.Capacity);
        return Calculer(hote != IntPtr.Zero, titre.ToString(), taille);
    }

    public static Allure Calculer(bool present, string titre, int taille)
    {
        var a = new Allure { Annonce = present + titre };
        int place = present ? 24 : 32;   // d'une icône à la suivante. Ses premières versions ne disent pas leur réglage : c'était 24
        var lu = Regex.Match(titre, @"^TC2 (\d{1,3}) \d{1,3} (\d{1,3})\b");
        if (present && lu.Success) { place = int.Parse(lu.Groups[1].Value); a.Icone = int.Parse(lu.Groups[2].Value); }
        if (taille > 0 || taille < 0 && !present) a.Icone = taille > 0 ? taille : Origine;
        a.Icone = Math.Max(Mini, Math.Min(Maxi, a.Icone));
        a.Vide = Math.Max(4, 14 * (Math.Min(32, place) - 16) / 16f);
        return a;
    }
}

// Ce qui tient dans la barre : le dessin, le pourcentage dessous, puis la jauge. Tout en pixels à 100 %.
class Gabarit
{
    public float Icone, Chiffres, Epais = 3;
    public bool Logo = true;
    public float Haut { get { return (Logo ? Icone * 0.9f : 0) + Chiffres * 1.375f + Epais - 0.5f; } }   // le bas du dessin touche presque les chiffres
    public float Large { get { return Math.Max(Chiffres * 2.5f, Logo ? Icone : 0); } }

    // Quand la barre est trop basse, les chiffres rapetissent d'abord, puis la jauge, puis le dessin.
    public Gabarit(int icone, float hauteur)
    {
        Icone = icone;
        Chiffres = Math.Max(12, Math.Min(16, icone * 0.6f));   // 12, comme l'heure
        float place = hauteur - 1;                             // sous le trait du haut
        if (hauteur < 32) { Logo = false; Chiffres = 12; return; }   // petite barre de Windows 10 : le pourcentage seul
        while (Haut > place && Chiffres > 10) Chiffres = Math.Max(10, Chiffres - 0.5f);
        if (Haut > place) Epais = 2;
        while (Haut > place && Icone > 10) Icone--;
    }
}

// Les logos posés sur une barre des tâches.
class Logos : NativeWindow
{
    public readonly IntPtr Barre;
    string etat = "";
    List<Batterie> montrees = new List<Batterie>();
    int cellule = 44, decalage, survol = -1;   // decalage : le fondu, avant le premier logo
    float echelle = 1;
    bool themeClair;
    Color fond;
    DateTime lecture;

    public Logos(IntPtr barre)
    {
        Barre = barre;
        // Enfant de la barre, transparent, sans jamais prendre le clavier.
        CreateHandle(new CreateParams { Caption = "Opti Monor Batteries", Parent = barre, Style = 0x40000000, ExStyle = 0x00080000 | 0x08000000, Width = 1, Height = 1 });
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x21) { m.Result = (IntPtr)3; return; }      // un clic ne prend pas la main sur le jeu ou la fenêtre en cours
        if (m.Msg == 0x202) { Programme.OuvrirApplication(); return; }
        if (m.Msg == 0x204 || m.Msg == 0x205)                      // clic droit sur une manette : son menu. Ailleurs, celui de la barre des tâches
        {
            int i = Math.Max(0, (short)(m.LParam.ToInt64() & 0xFFFF) - decalage) / cellule;
            if (i < montrees.Count && montrees[i].Type == "manette") { if (m.Msg == 0x205) { Survoler(-1); Programme.OuvrirManette(this, montrees[i].Nom, themeClair); } return; }
        }
        if (m.Msg == 0x200) Survoler(Math.Max(0, (short)(m.LParam.ToInt64() & 0xFFFF) - decalage) / cellule);
        if (m.Msg == 0x2A3) Survoler(-1);                          // la souris est partie
        base.WndProc(ref m);
    }

    void Survoler(int i)
    {
        if (i == survol || i >= montrees.Count) return;
        survol = i;
        if (i < 0) { Programme.Bulle.Hide(this); return; }
        var suivi = new Win.Suivi { Taille = Marshal.SizeOf(typeof(Win.Suivi)), Options = 2, Fenetre = Handle };
        Win.TrackMouseEvent(ref suivi);
        Programme.Bulle.Montrer(this, Decrire(montrees[i]), decalage + i * cellule + cellule / 2, echelle, themeClair);
    }

    public static string Decrire(Batterie b)
    {
        var suite = b.EnCharge ? Langue.Dire(b.Pourcent >= 100 ? "chargé" : "en charge") : b.Heures >= 1 ? Langue.Dire("encore %1 h environ", b.Heures.ToString("0")) : "";
        if (b.Coupee) suite = Langue.Dire("déconnectée");
        else if (b.Veille) suite = Langue.Dire("mesuré il y a %1", b.Age < 90 ? b.Age + " min" : Math.Round(b.Age / 60.0) + " h");
        return Langue.Lire(b.Nom) + "\n" + (b.Environ ? Langue.Dire("environ ") : "") + b.Pourcent + (Langue.Traduite ? "%" : " %") + (suite.Length > 0 ? ", " + suite : "");
    }

    // Ce qui est dessiné sous les logos quand ils passent sur le dernier bouton : la couleur de la barre, lue dans un coin qu'aucun
    // bouton n'éclaire. On garde la dernière connue si une autre fenêtre (un jeu) couvre cet endroit.
    void LireFond(int x, int y, bool clair)
    {
        if (fond.IsEmpty || clair != themeClair)
        {
            fond = clair ? Color.FromArgb(238, 238, 238) : Color.FromArgb(28, 28, 28);
            if (clair != themeClair) lecture = DateTime.UtcNow.AddSeconds(-28);   // la barre se repeint un instant après le changement de thème
        }
        if ((DateTime.UtcNow - lecture).TotalSeconds < 30) return;
        lecture = DateTime.UtcNow;
        if (Win.GetAncestor(Win.WindowFromPoint(new Win.Pt { X = x, Y = y }), 2) != Barre) return;
        IntPtr ecran = Win.GetDC(IntPtr.Zero);
        int c = Win.GetPixel(ecran, x, y);
        Win.ReleaseDC(IntPtr.Zero, ecran);
        var lue = Color.FromArgb(c & 255, (c >> 8) & 255, (c >> 16) & 255);
        if (c != -1 && (clair ? lue.GetBrightness() > 0.5 : lue.GetBrightness() < 0.6)) fond = lue;   // toujours lisible sous le texte
    }

    // Bord gauche des logos : contre l'horloge ($droite), ou là où c'est demandé si la place est libre.
    // $decalage : de combien ils s'en éloignent, sans jamais passer sur un bouton.
    public static int Position(Win.Rect barre, Reperes reperes, int droite, int largeur, int marge, string place, int decalage)
    {
        int x, horloge = droite - largeur - marge;
        if (place == "debut" && reperes.Debut != int.MaxValue)
        {
            int debut = Math.Max(barre.G, reperes.Widgets) + 2 * marge, fin = reperes.Debut - marge - largeur;
            if (debut <= fin) return Math.Min(debut + decalage, fin);
        }
        if (place == "demarrer" && ContreDemarrer(barre, reperes, droite, largeur, marge, decalage, out x)) return x;
        if (place != "horloge") return horloge;   // pas de place là où c'est demandé
        int libre = reperes.Prises.Where(p => p[0] < horloge + largeur).Select(p => p[1]).Concat(new[] { barre.G }).Max() + marge;
        return Math.Max(horloge - decalage, Math.Min(horloge, libre));
    }

    // La place libre la plus proche du bouton Démarrer : à sa gauche, ou, s'il est au bord de l'écran, après la dernière application (avant elle s'il est tout à droite).
    static bool ContreDemarrer(Win.Rect barre, Reperes reperes, int droite, int largeur, int marge, int decalage, out int x)
    {
        x = 0;
        int g = reperes.DemarrerG != int.MaxValue ? reperes.DemarrerG : reperes.Debut, d = Math.Max(reperes.DemarrerD, g);
        if (g == int.MaxValue) return false;
        int fin = droite > g ? droite : barre.D, libre = barre.G, mieux = int.MaxValue;   // dans une langue écrite de droite à gauche, l'horloge est de l'autre côté
        foreach (var p in reperes.Prises.Where(p => p[0] < fin && p[1] > barre.G).OrderBy(p => p[0]).Concat(new[] { new[] { fin, fin } }))
        {
            int avant = libre, apres = p[0];
            libre = Math.Max(libre, p[1]);
            if (apres - avant < largeur + 2 * marge) continue;
            bool aGauche = apres <= g;
            int loin = aGauche ? g - apres : avant - d;
            if (loin < 0 || loin >= mieux) continue;
            mieux = loin;
            x = aGauche ? Math.Max(apres - marge - largeur - decalage, avant + marge) : Math.Min(avant + marge + decalage, apres - marge - largeur);
        }
        return mieux != int.MaxValue;
    }

    // Bord gauche de la zone de l'horloge. $zone : ce que Windows annonce. Sur certains PC, ses icônes dépassent à gauche, surtout avec une barre plus
    // haute ou des icônes écartées : on s'arrête à la première qu'on voit. Rien de connu : la place d'une horloge.
    public static int Bord(Win.Rect barre, int zone, int premiere, int secours)
    {
        bool annoncee = zone > barre.G && zone < barre.D, vue = premiere > barre.G && premiere < barre.D;
        return annoncee && vue ? Math.Min(zone, premiere) : annoncee ? zone : vue ? premiere : barre.D - secours;
    }

    // $droite : là où les logos doivent s'arrêter, $horloge : bord gauche de la zone de l'horloge (coordonnées écran).
    // Redessine seulement si quelque chose a changé.
    public void Placer(List<Batterie> batteries, Reperes reperes, int droite, int horloge, string place, int decale, bool clair, Allure allure)
    {
        Win.Rect r;
        if (!Win.GetWindowRect(Barre, out r)) return;
        int hauteur = r.B - r.H;
        float e = Win.GetDpiForWindow(Barre) / 96f;
        // D'abord à leur taille normale. S'ils cachent un bouton, ils se resserrent, et le fond couvre un peu plus à gauche pour le fondu.
        var gabarit = new Gabarit(allure.Icone, hauteur / e);
        int largeur = Cellule(gabarit, allure, e, false) * batteries.Count, x = Position(r, reperes, droite, largeur, (int)(4 * e), place, (int)Math.Round(decale * e));
        bool dessus = x < reperes.Fin && x + largeur > reperes.Debut;
        montrees = batteries; echelle = e; cellule = Cellule(gabarit, allure, e, dessus); decalage = Fondu(e, dessus);
        if (dessus) { largeur = decalage + cellule * batteries.Count; x = Math.Max(r.G, droite - largeur - (int)(4 * e)); }
        LireFond(horloge + (int)(2 * e), r.H + (int)(3 * e), clair);
        themeClair = clair;
        var nouvel = string.Join("|", batteries.Select(b => b.Type + b.Pourcent + b.Charge + b.Veille).ToArray()) + " " + x + " " + (dessus ? fond.ToArgb() : 0) + " " + r.G + " " + r.H + " " + r.D + " " + hauteur + " " + e + clair + allure.Icone + "/" + allure.Vide;
        if (nouvel == etat) return;
        etat = nouvel;
        if (batteries.Count == 0 || r.D - r.G < hauteur) { Win.SetWindowPos(Handle, IntPtr.Zero, 0, 0, 0, 0, 0x0080 | 0x0010 | 0x0003); return; }   // rien à montrer, ou barre verticale

        using (var image = Dessiner(batteries, hauteur, e, clair, dessus ? fond : Color.Empty, allure)) Afficher(image);
        Win.SetWindowPos(Handle, IntPtr.Zero, x - r.G, 0, largeur, hauteur, 0x0040 | 0x0010);
    }

    // Le dessin de chaque type d'appareil, sur une grille de 24 : ce qui est tracé, puis ce qui est rempli.
    // Les mêmes que les « Trait-... » et « Plein-... » d'Interface.xaml. Les bords droits tombent sur des pixels entiers à 100 %.
    static readonly Dictionary<string, string[]> Formes = new Dictionary<string, string[]>
    {
        { "souris", new[] { "M11.4,3 C14.9,3 17.4,5.6 17.4,9 L17.4,15 C17.4,18.4 14.9,21 11.4,21 C7.9,21 5.4,18.4 5.4,15 L5.4,9 C5.4,5.6 7.9,3 11.4,3 Z M11.4,6.6 L11.4,9.6", "" } },
        { "clavier", new[] { "M4.2,6.6 L19.8,6.6 C21.13,6.6 22.2,7.67 22.2,9 L22.2,15 C22.2,16.33 21.13,17.4 19.8,17.4 L4.2,17.4 C2.87,17.4 1.8,16.33 1.8,15 L1.8,9 C1.8,7.67 2.87,6.6 4.2,6.6 Z M8.4,14.1 L15.6,14.1", "M5.4,9.3 L7.2,9.3 L7.2,11.1 L5.4,11.1 Z M9.3,9.3 L11.1,9.3 L11.1,11.1 L9.3,11.1 Z M12.9,9.3 L14.7,9.3 L14.7,11.1 L12.9,11.1 Z M16.8,9.3 L18.6,9.3 L18.6,11.1 L16.8,11.1 Z" } },
        { "casque", new[] { "M4.2,12.6 L4.2,11.4 C4.2,7 7.3,3.6 11.4,3.6 C15.5,3.6 18.6,7 18.6,11.4 L18.6,12.6 M18.6,19.2 C18.6,20.9 17.2,21.6 15.4,21.6 L12.6,21.6", "M4.2,12 L5.7,12 C6.7,12 7.5,12.8 7.5,13.8 L7.5,17.7 C7.5,18.7 6.7,19.5 5.7,19.5 L5.4,19.5 C3.9,19.5 2.7,18.3 2.7,16.8 L2.7,13.5 C2.7,12.7 3.4,12 4.2,12 Z M18.6,12 L17.1,12 C16.1,12 15.3,12.8 15.3,13.8 L15.3,17.7 C15.3,18.7 16.1,19.5 17.1,19.5 L17.4,19.5 C18.9,19.5 20.1,18.3 20.1,16.8 L20.1,13.5 C20.1,12.7 19.4,12 18.6,12 Z" } },
        { "manette", new[] { "M7.2,5.4 L16.8,5.4 C19.4,5.4 20.6,7 21.1,9.2 C21.7,11.7 22.2,14 22.2,15.9 C22.2,17.6 21.2,18.6 19.9,18.6 C18.6,18.6 17.9,17.8 17.1,16.8 C16.4,15.8 15.7,15 14.4,15 L9.6,15 C8.3,15 7.6,15.8 6.9,16.8 C6.1,17.8 5.4,18.6 4.1,18.6 C2.8,18.6 1.8,17.6 1.8,15.9 C1.8,14 2.3,11.7 2.9,9.2 C3.4,7 4.6,5.4 7.2,5.4 Z M7.8,8.4 L7.8,12 M6,10.2 L9.6,10.2", "M13.8,11.4 C13.8,10.74 14.34,10.2 15,10.2 C15.66,10.2 16.2,10.74 16.2,11.4 C16.2,12.06 15.66,12.6 15,12.6 C14.34,12.6 13.8,12.06 13.8,11.4 Z M16.2,9 C16.2,8.34 16.74,7.8 17.4,7.8 C18.06,7.8 18.6,8.34 18.6,9 C18.6,9.66 18.06,10.2 17.4,10.2 C16.74,10.2 16.2,9.66 16.2,9 Z" } },
        { "autre", new[] { "M4.2,7.8 L17.4,7.8 C18.73,7.8 19.8,8.87 19.8,10.2 L19.8,13.8 C19.8,15.13 18.73,16.2 17.4,16.2 L4.2,16.2 C2.87,16.2 1.8,15.13 1.8,13.8 L1.8,10.2 C1.8,8.87 2.87,7.8 4.2,7.8 Z M22.2,10.8 L22.2,13.2", "M4.8,10.2 L12,10.2 L12,13.8 L4.8,13.8 Z" } }
    };
    static readonly Dictionary<string, GraphicsPath> traces = new Dictionary<string, GraphicsPath>();

    // Lit un dessin écrit comme dans WPF, avec seulement M, L, C et Z. $partie : 0 le tracé, 1 le rempli, 2 l'intérieur du tracé.
    static GraphicsPath Tracer(string type, int partie)
    {
        GraphicsPath p;
        if (traces.TryGetValue(type + partie, out p)) return p;
        p = new GraphicsPath(partie == 2 ? FillMode.Winding : FillMode.Alternate);
        var place = PointF.Empty;
        foreach (Match figure in Regex.Matches(Formes[type][partie % 2], "M[^M]*"))
        {
            if (partie == 2 && !figure.Value.Contains("Z")) continue;   // une ligne ouverte n'a pas d'intérieur
            foreach (Match m in Regex.Matches(figure.Value, "([MLCZ])([^MLCZ]*)"))
            {
                var n = new List<float>();
                foreach (Match v in Regex.Matches(m.Groups[2].Value, @"[\d.]+")) n.Add(float.Parse(v.Value, CultureInfo.InvariantCulture));
                var but = n.Count > 1 ? new PointF(n[n.Count - 2], n[n.Count - 1]) : place;
                if (m.Groups[1].Value == "M") p.StartFigure();
                else if (m.Groups[1].Value == "L") p.AddLine(place, but);
                else if (m.Groups[1].Value == "C") p.AddBezier(place, new PointF(n[0], n[1]), new PointF(n[2], n[3]), but);
                else p.CloseFigure();
                place = but;
            }
        }
        return traces[type + partie] = p;
    }

    // L'appareil en trait lumineux : le tracé, un voile à l'intérieur, et un halo autour. $x, $y : le coin du dessin, en pixels.
    // $taille : son côté, en pixels aussi.
    static void Lueur(Graphics g, string type, Color teinte, int x, int y, float taille, float force)
    {
        float e = taille / 20;
        int bord = (int)Math.Ceiling(9 * e), cote = (int)Math.Ceiling(taille) + 2 * bord;
        using (var net = new Bitmap(cote, cote, PixelFormat.Format32bppArgb))
        {
            using (var d = Graphics.FromImage(net))
            using (var plein = new SolidBrush(teinte))
            using (var plume = new Pen(teinte, Math.Max(1.65f, 30 / taille)) { LineJoin = LineJoin.Round, StartCap = LineCap.Round, EndCap = LineCap.Round })
            {
                d.SmoothingMode = SmoothingMode.AntiAlias;
                d.PixelOffsetMode = PixelOffsetMode.HighQuality;
                d.TranslateTransform(bord, bord);
                d.ScaleTransform(taille / 24, taille / 24);
                d.DrawPath(plume, Tracer(type, 0));
                d.FillPath(plein, Tracer(type, 1));
            }
            var place = new Rectangle(x - bord, y - bord, cote, cote);
            using (var large = Flouter(net, Math.Max(1, (int)Math.Ceiling(2.4f * e)), force)) g.DrawImage(large, place);
            using (var halo = Flouter(net, Math.Max(1, (int)Math.Round(1.2f * e)), force * 0.8f)) g.DrawImage(halo, place);
            var etat = g.Save();
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.TranslateTransform(x, y);
            g.ScaleTransform(taille / 24, taille / 24);
            using (var voile = new SolidBrush(Color.FromArgb(teinte.A * 34 / 255, teinte))) g.FillPath(voile, Tracer(type, 2));
            g.Restore(etat);
            g.DrawImage(net, place);
        }
    }

    // Le même dessin, flou et plus ou moins fort. Trois moyennes de suite valent un vrai flou.
    static Bitmap Flouter(Bitmap net, int rayon, float force)
    {
        int l = net.Width, h = net.Height, large = 2 * rayon + 1;
        var zone = new Rectangle(0, 0, l, h);
        var pixels = new int[l * h];
        var lu = net.LockBits(zone, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(lu.Scan0, pixels, 0, pixels.Length);
        net.UnlockBits(lu);
        var a = new float[l * h];
        int teinte = 0;
        for (int i = 0; i < a.Length; i++) { a[i] = (pixels[i] >> 24) & 255; if (a[i] == 255) teinte = pixels[i] & 0xFFFFFF; else if (teinte == 0 && a[i] > 100) teinte = pixels[i] & 0xFFFFFF; }
        for (int passe = 0; passe < 6; passe++)
        {
            bool enLigne = passe % 2 == 0;
            int lignes = enLigne ? h : l, points = enLigne ? l : h, pas = enLigne ? 1 : l, saut = enLigne ? l : 1;
            var b = new float[a.Length];
            for (int j = 0; j < lignes; j++)
            {
                float somme = 0;
                for (int i = -rayon; i < points; i++)
                {
                    if (i + rayon < points) somme += a[j * saut + (i + rayon) * pas];
                    if (i - rayon - 1 >= 0) somme -= a[j * saut + (i - rayon - 1) * pas];
                    if (i >= 0) b[j * saut + i * pas] = somme / large;
                }
            }
            a = b;
        }
        for (int i = 0; i < a.Length; i++) pixels[i] = (int)Math.Max(0, Math.Min(255, a[i] * force)) << 24 | teinte;
        var flou = new Bitmap(l, h, PixelFormat.Format32bppArgb);
        var ecrit = flou.LockBits(zone, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(pixels, 0, ecrit.Scan0, pixels.Length);
        flou.UnlockBits(ecrit);
        return flou;
    }

    static Color Bleu(bool clair) { return clair ? Color.FromArgb(0, 103, 192) : Color.FromArgb(0, 180, 255); }
    // Le dessin de l'appareil : bleu au-dessus de 50 %, et toujours bleu en charge.
    public static Color TeinteDessin(Batterie b, bool clair) { return b.EnCharge || b.Pourcent > 50 ? Bleu(clair) : Teinte(b, clair); }
    // La jauge : bleue au-dessus de 50 %, sinon comme le pourcentage.
    public static Color TeinteJauge(Batterie b, bool clair) { return !b.EnCharge && b.Pourcent > 50 ? Bleu(clair) : Teinte(b, clair); }
    // Le pourcentage : vert en charge, rouge sous 15 %, orange sous 30 %, jaune jusqu'à 50 %, sinon la couleur du texte de la barre. Les mêmes seuils que l'onglet Batteries.
    public static Color Teinte(Batterie b, bool clair)
    {
        if (b.EnCharge) return clair ? Color.FromArgb(16, 124, 16) : Color.FromArgb(108, 203, 95);
        if (b.Pourcent < 15) return clair ? Color.FromArgb(196, 43, 28) : Color.FromArgb(255, 98, 87);
        if (b.Pourcent < 30) return clair ? Color.FromArgb(157, 93, 0) : Color.FromArgb(255, 176, 58);
        if (b.Pourcent <= 50) return clair ? Color.FromArgb(128, 106, 0) : Color.FromArgb(255, 226, 60);
        return clair ? Color.FromArgb(26, 26, 26) : Color.White;
    }

    // Largeur d'un logo. Plus serré quand les logos passent sur le dernier bouton : ils en cachent moins.
    static int Cellule(Gabarit g, Allure a, float e, bool dessus) { return (int)Math.Round((g.Large + (dessus ? Math.Min(8, a.Vide) : a.Vide)) * e); }
    static int Fondu(float e, bool dessus) { return dessus ? (int)Math.Round(14 * e) : 0; }

    // $fond : la couleur de la barre quand les logos passent sur un bouton, vide sinon. Il commence en fondu, pour que le bouton
    // s'efface au lieu d'être coupé net, et laisse voir le trait fin que Windows dessine en haut de la barre.
    public static Bitmap Dessiner(List<Batterie> batteries, int hauteur, float e, bool clair, Color fond, Allure allure)
    {
        var gabarit = new Gabarit(allure.Icone, hauteur / e);
        int l = Cellule(gabarit, allure, e, !fond.IsEmpty), fondu = Fondu(e, !fond.IsEmpty), trait = (int)Math.Ceiling(e);
        var image = new Bitmap(fondu + l * batteries.Count, hauteur, PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(image))
        {
            g.SetClip(new Rectangle(0, trait, image.Width, hauteur - trait));   // même le halo ne passe pas sur le trait du haut
            if (!fond.IsEmpty)
            {
                using (var uni = new SolidBrush(fond)) g.FillRectangle(uni, fondu, trait, image.Width - fondu, hauteur - trait);
                for (int x = 0; x < fondu; x++) using (var voile = new SolidBrush(Color.FromArgb(255 * (x + 1) / (fondu + 1), fond))) g.FillRectangle(voile, x, trait, 1, hauteur - trait);
            }
            for (int i = 0; i < batteries.Count; i++) Dessiner(g, batteries[i], fondu + i * l, l, hauteur, e, clair, trait, gabarit);
        }
        return image;
    }

    static void Dessiner(Graphics g, Batterie b, int x, int l, int h, float e, bool clair, int trait, Gabarit t)
    {
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        var texte = clair ? Color.FromArgb(26, 26, 26) : Color.White;
        int force = b.Veille ? 120 : 255;   // pâle : appareil en veille, dernière mesure
        using (var fond = new SolidBrush(Color.FromArgb(1, texte))) g.FillRectangle(fond, x, trait, l, h - trait);   // presque invisible, mais cliquable
        g.SmoothingMode = SmoothingMode.AntiAlias;
        float cote = t.Icone * e, haut = (h - t.Haut * e) / 2, milieu = x + l / 2f;
        using (var centre = new StringFormat(StringFormat.GenericTypographic) { Alignment = StringAlignment.Center, FormatFlags = StringFormatFlags.NoWrap | StringFormatFlags.NoClip })
        using (var teinte = new SolidBrush(Color.FromArgb(force, Teinte(b, clair))))
        using (var niveau = new SolidBrush(Color.FromArgb(force, TeinteJauge(b, clair))))
        using (var reste = new SolidBrush(Color.FromArgb(b.Veille ? 35 : 70, texte)))
        using (var chiffres = new Font("Segoe UI", t.Chiffres * e, GraphicsUnit.Pixel))
        using (var petites = new Font("Segoe MDL2 Assets", Math.Max(8 * e, cote * 0.45f), GraphicsUnit.Pixel))
        {
            if (t.Logo)
            {
                Lueur(g, b.Type, Color.FromArgb(force, TeinteDessin(b, clair)), (int)Math.Round(milieu - cote * (b.EnCharge ? 0.75f : 0.5f)), (int)Math.Round(Math.Max(trait, haut - cote * 0.075f)), cote, clair ? 0.7f : 1.5f);
                if (b.EnCharge) g.DrawString(b.Pourcent >= 100 ? "\uE73E" : "\uE945", petites, teinte, milieu + cote * 0.55f, haut + cote * 0.2f, centre);   // pleine, ou en charge
                haut += cote * 0.9f;
            }
            g.DrawString(b.Pourcent + "%", chiffres, teinte, milieu, haut, centre);
            float jauge = t.Chiffres * 2.5f * e, y = haut + t.Chiffres * 1.375f * e, epais = Math.Max(t.Epais, (float)Math.Round(t.Epais * e));
            Barreau(g, reste, milieu - jauge / 2, y, jauge, epais);
            Barreau(g, niveau, milieu - jauge / 2, y, Math.Max(epais, jauge * Math.Min(100, b.Pourcent) / 100f), epais);
        }
    }

    static void Barreau(Graphics g, Brush brosse, float x, float y, float l, float h)
    {
        using (var p = new GraphicsPath()) { p.AddArc(x, y, h, h, 90, 180); p.AddArc(x + l - h, y, h, h, 270, 180); p.CloseFigure(); g.FillPath(brosse, p); }
    }

    void Afficher(Bitmap image)
    {
        IntPtr ecran = Win.GetDC(IntPtr.Zero), dc = Win.CreateCompatibleDC(ecran), bmp = image.GetHbitmap(Color.FromArgb(0)), ancien = Win.SelectObject(dc, bmp);
        var taille = new Win.Pt { X = image.Width, Y = image.Height };
        var depart = new Win.Pt();
        var m = new Win.Melange { Alpha = 255, Format = 1 };
        Win.UpdateLayeredWindow(Handle, ecran, IntPtr.Zero, ref taille, dc, ref depart, 0, ref m, 2);
        Win.SelectObject(dc, ancien); Win.DeleteObject(bmp); Win.DeleteDC(dc); Win.ReleaseDC(IntPtr.Zero, ecran);
    }
}

// Les boutons de Windows dans une barre des tâches (coordonnées écran). Sous Windows 11 ce ne sont pas des fenêtres : on les demande à l'accessibilité.
class Reperes
{
    public int Horloge = int.MaxValue, Debut = int.MaxValue, Fin = int.MinValue, Widgets = int.MinValue;   // Debut et Fin : du bouton Démarrer au dernier programme
    public int DemarrerG = int.MaxValue, DemarrerD = int.MinValue, Meteo = int.MaxValue;                   // Meteo : les widgets, quand Windows les met à côté de l'horloge
    public Win.Rect Barre;                                                                                 // où était la barre
    public bool Vide { get { return Prises.Count == 0; } }
    public readonly List<int[]> Prises = new List<int[]>();                                                // où il y a un bouton : gauche, droite

    public void Ajouter(string classe, string nom, int gauche, int droite, int milieu)
    {
        if (droite <= gauche) return;
        if (classe.StartsWith("SystemTray.") && !classe.EndsWith("Frame") || classe == "ClockButton") Horloge = Math.Min(Horloge, gauche);
        else if (nom == "WidgetsButton") { if (droite < milieu) Widgets = droite; else Meteo = gauche; }
        else if (classe == "ToggleButton" || classe.StartsWith("Taskbar.") && nom != "TaskbarFrame") { Debut = Math.Min(Debut, gauche); Fin = Math.Max(Fin, droite); }
        else return;
        if (nom == "StartButton") { DemarrerG = gauche; DemarrerD = droite; }
        Prises.Add(new[] { gauche, droite });
    }

    // Les mêmes boutons au même endroit.
    public bool Pareil(Reperes r) { return r != null && Horloge == r.Horloge && Widgets == r.Widgets && Meteo == r.Meteo && DemarrerG == r.DemarrerG && Prises.Count == r.Prises.Count && !Prises.Where((p, i) => p[0] != r.Prises[i][0] || p[1] != r.Prises[i][1]).Any(); }

    // Menu Démarrer ouvert, Windows répond que la barre n'a plus aucun bouton. Tant qu'elle n'a pas bougé, ils sont là où on les a vus :
    // sinon les logos partiraient près de l'horloge, puis reviendraient à la fermeture du menu.
    public static Reperes Garder(Reperes lu, Reperes avant)
    {
        bool memeBarre = avant != null && avant.Barre.G == lu.Barre.G && avant.Barre.H == lu.Barre.H && avant.Barre.D == lu.Barre.D && avant.Barre.B == lu.Barre.B;
        return memeBarre && lu.Vide ? avant : lu;
    }

    public static Reperes Lire(IntPtr barre)
    {
        var r = new Reperes();
        Win.Rect b; Win.GetWindowRect(barre, out b);
        r.Barre = b;
        var demande = new CacheRequest { AutomationElementMode = AutomationElementMode.None };
        foreach (var p in new[] { AutomationElement.ClassNameProperty, AutomationElement.AutomationIdProperty, AutomationElement.BoundingRectangleProperty }) demande.Add(p);
        var racine = AutomationElement.FromHandle(barre);
        AutomationElementCollection tous;
        using (demande.Activate()) tous = racine.FindAll(TreeScope.Descendants, Condition.TrueCondition);
        foreach (AutomationElement e in tous)
        {
            var place = e.Cached.BoundingRectangle;
            if (!place.IsEmpty) r.Ajouter(e.Cached.ClassName ?? "", e.Cached.AutomationId ?? "", (int)place.Left, (int)place.Right, (b.G + b.D) / 2);
        }
        return r;
    }
}

// Reçoit de Windows l'ouverture et la fermeture de chaque fenêtre, et le signal d'Opti Monor quand un choix vient d'être gardé : les logos suivent tout de suite,
// sans attendre la seconde suivante. Invisible, jamais dans la barre.
class Ecoute : NativeWindow
{
    public const string Titre = "Opti Monor Batteries Ecoute";
    public const int Replacer = 0x8001;
    readonly int coquille = Win.RegisterWindowMessage("SHELLHOOK");
    readonly Action bouge, replacer;

    public Ecoute(Action bouge, Action replacer)
    {
        this.bouge = bouge; this.replacer = replacer;
        CreateHandle(new CreateParams { Caption = Titre, Style = unchecked((int)0x80000000), ExStyle = 0x00000080 | 0x08000000 });
        Win.RegisterShellHookWindow(Handle);
    }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == coquille) { int quoi = (int)m.WParam.ToInt64() & 0x7FFF; if (quoi == 1 || quoi == 2) bouge(); return; }   // une fenêtre s'ouvre, une autre se ferme
        if (m.Msg == Replacer) { try { replacer(); } catch (Exception) { } return; }
        base.WndProc(ref m);
    }
}

// Le nom de l'appareil, au survol de son logo.
class Etiquette : ToolTip
{
    float echelle = 1;
    bool clair;

    public Etiquette()
    {
        OwnerDraw = true; UseAnimation = false; UseFading = false;
        Popup += (s, a) => { a.ToolTipSize = Mesurer(texte); };
        Draw += (s, a) =>
        {
            using (var fond = new SolidBrush(clair ? Color.FromArgb(249, 249, 249) : Color.FromArgb(44, 44, 44))) a.Graphics.FillRectangle(fond, a.Bounds);
            using (var bord = new Pen(clair ? Color.FromArgb(200, 200, 200) : Color.FromArgb(75, 75, 75))) a.Graphics.DrawRectangle(bord, 0, 0, a.Bounds.Width - 1, a.Bounds.Height - 1);
            using (var police = Police()) TextRenderer.DrawText(a.Graphics, a.ToolTipText, police, a.Bounds, clair ? Color.FromArgb(26, 26, 26) : Color.White, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
        };
    }

    string texte = "";
    Font Police() { return new Font("Segoe UI", 12 * echelle, GraphicsUnit.Pixel); }
    Size Mesurer(string t) { using (var police = Police()) { var s = TextRenderer.MeasureText(t, police); return new Size(s.Width + (int)(14 * echelle), s.Height + (int)(12 * echelle)); } }

    public void Montrer(IWin32Window logos, string nouveau, int milieu, float e, bool themeClair)
    {
        echelle = e; clair = themeClair; texte = nouveau;
        var s = Mesurer(nouveau);
        Show(nouveau, logos, milieu - s.Width / 2, -s.Height - (int)(8 * e));
    }
}

static class Programme
{
    static string reglages, memoire;
    static bool memoireSeule, prevenir, gauche, auDemarrage;
    static int taille = -1;
    static volatile bool depasse;   // des icônes sortent de la zone de l'horloge annoncée par Windows
    static volatile bool affiches, jeux, icones;   // ce qui est activé : les logos, le profil de chaque jeu, les icônes toujours visibles
    static bool raccourcis, essai;                 // l'icône d'Opti Monor ; un essai, lancé par les tests
    static Raccourcis menu;
    static readonly HashSet<string> prevenus = new HashSet<string>();
    static NotifyIcon annonce;
    static DateTime finAnnonce;
    public static Etiquette Bulle;
    static DateTime dateReglages = DateTime.MinValue;
    static int absences;
    static HashSet<string> masques = new HashSet<string>(), sansBarre = new HashSet<string>();   // les écrans sans logos, et ceux sans barre des tâches
    static bool toutesCachees;
    static MenuManette menuManette;
    static Dictionary<string, string> placesDe = new Dictionary<string, string>();   // la place choisie sur un écran, et de combien les logos s'en éloignent
    static Dictionary<string, int> decalages = new Dictionary<string, int>();
    static volatile bool suivi;                                                      // des logos suivent le bouton Démarrer
    static Ecoute ecoute;
    static volatile List<Batterie> batteries = new List<Batterie>();
    static volatile Dictionary<IntPtr, Reperes> places = new Dictionary<IntPtr, Reperes>();
    static readonly AutoResetEvent bouge = new AutoResetEvent(false), relire = new AutoResetEvent(false);
    static int ouvertes;
    static readonly DateTime lancement = DateTime.UtcNow;
    static readonly List<Logos> logos = new List<Logos>();
    static readonly string Dossier = AppDomain.CurrentDomain.BaseDirectory;

    [STAThread]
    static int Main(string[] a)
    {
        Win.SetErrorMode(3);
        if (a.Length > 0 && a[0] == "lire")
        {
            using (var sortie = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)))
            {
                var lues = Sources.Lire(Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\batteries.tsv")), false);
                try { Manettes.Relever(Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees"))); } catch (Exception) { }
                foreach (var b in lues) b.Coupee = b.Type == "manette" && Manettes.EstCoupee(b.Nom);
                foreach (var b in lues) sortie.WriteLine(string.Join("\t", b.Nom.Replace('\t', ' '), b.Type, b.Pourcent, b.EnCharge ? 1 : 0, b.Age, b.Source, b.Heures.ToString("0", CultureInfo.InvariantCulture), b.Veille ? 1 : 0, b.Environ ? 1 : 0));
            }
            Rig.Finir();
            return 0;
        }
        if (a.Length > 0 && a[0] == "rig")
        {
            using (var sortie = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false))) sortie.WriteLine(Rig.Essayer(Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\essai-rig.txt"))));
            return 0;
        }
        // Tout de suite, sans attendre le programme en arrière-plan : « icones montrer » ou « icones rendre ».
        if (a.Length > 1 && a[0] == "icones")
        {
            var note = Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\icones.tsv"));
            try { if (a[1] == "montrer") Icones.Montrer(note, true); else Icones.Rendre(note); return 0; }
            catch (Exception) { return 1; }
        }
        if (a.Length > 0 && (a[0] == "manettes" || a[0] == "manette" && a.Length > 2 || a[0] == "gardien" && a.Length > 1))
        {
            var donnees = Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees"));
            if (a[0] == "gardien") { Cachees.Attendre(donnees, a[1], Barres); return 0; }
            using (var sortie = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)))
            {
                if (a[0] == "manettes") { Manettes.Ecrire(donnees, sortie); return 0; }
                string mot;
                try { mot = Manettes.Demander(donnees, a[1], a[2]); } catch (Exception e) { mot = "rate"; Manettes.Detail = e.Message; }
                sortie.WriteLine(mot + "\t" + Manettes.Detail);
                return Array.IndexOf(Manettes.Mots, mot);
            }
        }
        // Tests : « reglages <fichier> » lit un autre fichier, « memoire » en plus ne montre que les mesures du .tsv voisin.
        reglages = a.Length > 1 && a[0] == "reglages" ? a[1] : Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\batteries.json"));
        memoire = Path.ChangeExtension(reglages, ".tsv");
        memoireSeule = a.Length > 2 && a[2] == "memoire";
        auDemarrage = a.Length > 0 && a[0] == "demarrage";
        essai = a.Length > 1 && a[0] == "reglages";
        bool premier;
        using (Verrou.Prendre("OptiMonor.Batteries", out premier))
        {
            if (!premier) return 0;
            // Avant tout le reste : même s'il n'a plus rien à montrer, il remet les barres qu'un arrêt forcé aurait laissées cachées.
            if (!essai) Cachees.Reprendre(Path.GetDirectoryName(reglages), Barres());
            if (!LireReglages()) return 0;
            Langue.Choisir(Path.GetFullPath(Path.Combine(Dossier, @"..\..")));
            Bulle = new Etiquette();
            menuManette = new MenuManette(Path.GetDirectoryName(reglages), OuvrirApplication, Annoncer);
            // Les dernières mesures connues s'affichent tout de suite, en pâle si elles datent. Les nouvelles arrivent juste après.
            try { batteries = Montrables(Sources.Lire(memoire, true)); } catch (Exception) { }
            // Tout ce qui peut attendre (G HUB, horloge) reste hors du fil des fenêtres : la barre des tâches ne doit jamais attendre.
            ecoute = new Ecoute(() => { if (suivi) bouge.Set(); }, Actualiser);
            new Thread(Surveiller) { IsBackground = true }.Start();
            new Thread(Lire) { IsBackground = true }.Start();
            if (!essai) new Thread(GarderIcones) { IsBackground = true }.Start();
            if (!essai) new Thread(() => Manettes.Surveiller(Path.GetDirectoryName(reglages), nom => menuManette.Menu.BeginInvoke((MethodInvoker)delegate { Annoncer(Langue.Dire("Ta manette est revenue"), Langue.Dire("Un programme s'en sert : %1 n'a pas pu rester déconnectée.", Langue.Lire(nom))); }))) { IsBackground = true }.Start();
            new Thread(() => Jeux.Surveiller(Path.GetDirectoryName(reglages), essai ? "" : ExeApplication, () => jeux)) { IsBackground = true }.Start();
            var minuteur = new System.Windows.Forms.Timer { Interval = 60 };
            minuteur.Tick += delegate
            {
                double depuis = (DateTime.UtcNow - lancement).TotalSeconds;
                if (depuis > 20 && minuteur.Interval != 1000) minuteur.Interval = 1000;
                if (places.Count == 0 && depuis < 2) return;   // l'horloge n'est pas encore trouvée : ils apparaîtraient au mauvais endroit
                if (depuis > 2 && minuteur.Interval < 250) minuteur.Interval = 250;
                try { Actualiser(); } catch (Exception) { }
            };
            minuteur.Start();
            Application.Run();
            Cachees.RendreTout(Path.GetDirectoryName(reglages));
            if (annonce != null) annonce.Dispose();
        }
        Rig.Finir();   // une fois la place libérée : un casque en cours de lecture est d'abord remis comme il était
        return 0;
    }

    // Un nouveau programme arrive près de l'horloge : son icône sort de la flèche.
    static void GarderIcones()
    {
        for (int connues = -1; ; Thread.Sleep(2000))
            try
            {
                int combien = icones ? Icones.Compter() : -1;
                if (combien != connues && combien > 0) Icones.Montrer(Path.Combine(Path.GetDirectoryName(reglages), "icones.tsv"), false);
                connues = combien;
            }
            catch (Exception) { }
    }

    static bool Vrai(IDictionary<string, object> o, string nom, bool defaut) { object v; return o.TryGetValue(nom, out v) && v is bool ? (bool)v : defaut; }

    // Faux : tout a été coupé dans l'application, le programme s'arrête.
    static bool LireReglages()
    {
        try
        {
            if (!File.Exists(reglages)) return dateReglages != DateTime.MinValue && ++absences < 3;   // l'application le remplace : il peut manquer un instant
            absences = 0;
            var date = File.GetLastWriteTimeUtc(reglages);
            if (date == dateReglages) return true;
            var o = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(reglages)) as IDictionary<string, object>;
            object choix;
            var barres = o == null ? new HashSet<string>() : Ecrans(o, "BarresCachees");
            bool autre = o != null && (Vrai(o, "Actif", false) || Vrai(o, "Jeux", false) || Vrai(o, "Icones", false) || barres.Count > 0 || Manettes.AGarder(Path.GetDirectoryName(reglages)));
            if (o == null || !Vrai(o, "Raccourcis", autre) && !autre) return false;
            raccourcis = Vrai(o, "Raccourcis", autre);
            jeux = Vrai(o, "Jeux", false);
            icones = Vrai(o, "Icones", false);
            if (dateReglages != DateTime.MinValue) auDemarrage = false;   // un choix vient d'être fait dans l'application
            bool avant = affiches;
            affiches = Vrai(o, "Actif", false) && (!auDemarrage || Vrai(o, "Demarrage", true));
            if (affiches && !avant) { relire.Set(); bouge.Set(); }
            masques = Ecrans(o, "Masques");
            sansBarre = barres;
            toutesCachees = Vrai(o, "ToutesCachees", false);
            prevenir = Vrai(o, "Prevenir", true);
            gauche = Vrai(o, "Gauche", false);
            placesDe = Table(o, "Places").Where(p => p.Value is string).ToDictionary(p => p.Key, p => (string)p.Value, StringComparer.OrdinalIgnoreCase);
            decalages = Table(o, "Decalages").Where(p => p.Value is int).ToDictionary(p => p.Key, p => Math.Max(0, (int)p.Value), StringComparer.OrdinalIgnoreCase);
            taille = o.TryGetValue("Taille", out choix) && choix is int ? (int)choix : -1;
            dateReglages = date;
        }
        catch (IOException) { }        // en cours d'écriture : on réessaie à la seconde suivante
        catch (ArgumentException) { }
        return true;
    }

    static IDictionary<string, object> Table(IDictionary<string, object> o, string nom) { object v; return (o.TryGetValue(nom, out v) ? v as IDictionary<string, object> : null) ?? new Dictionary<string, object>(); }
    static HashSet<string> Ecrans(IDictionary<string, object> o, string nom) { object v; return new HashSet<string>(o.TryGetValue(nom, out v) && v is IEnumerable && !(v is string) ? ((IEnumerable)v).OfType<string>() : new string[0], StringComparer.OrdinalIgnoreCase); }
    static string PlaceSur(string ecran) { string p; return placesDe.TryGetValue(ecran, out p) ? p : gauche ? "debut" : "horloge"; }
    static int DecalageSur(string ecran) { int d; return decalages.TryGetValue(ecran, out d) ? d : 0; }

    static IEnumerable<IntPtr> Barres()
    {
        foreach (var classe in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" })
            for (IntPtr f = Win.FindWindowEx(IntPtr.Zero, IntPtr.Zero, classe, null); f != IntPtr.Zero; f = Win.FindWindowEx(IntPtr.Zero, f, classe, null)) yield return f;
    }

    static List<Batterie> Montrables(List<Batterie> lues) { return lues.Where(b => b.Age < 3 * 1440).Take(8).ToList(); }   // éteint depuis plus de trois jours : on ne le montre plus

    static void Lire()
    {
        while (true)
        {
            if (affiches) try { batteries = Montrables(Sources.Lire(memoire, memoireSeule)); } catch (Exception) { }
            relire.WaitOne((DateTime.UtcNow - lancement).TotalSeconds < 90 ? 5000 : 30000);   // au démarrage de Windows, G HUB et les appareils arrivent peu à peu
        }
    }

    // Ce que Windows doit montrer dans la barre. Quand ça change, ses boutons se déplacent sans qu'aucune fenêtre ne s'ouvre.
    static string cleWindows = @"Software\Microsoft\Windows\CurrentVersion\";
    static readonly string[] Elements = { "ShowTaskViewButton", "TaskbarDa", "TaskbarAl", "TaskbarSd", "TaskbarGlomLevel", "MMTaskbarEnabled", "ShowSystrayDateTimeValueName", "ShowSecondsInSystemClock", "ShowNotificationIcon", "TaskbarBadges" };
    static string Montre()
    {
        using (var barre = Registry.CurrentUser.OpenSubKey(cleWindows + @"Explorer\Advanced"))
        using (var recherche = Registry.CurrentUser.OpenSubKey(cleWindows + "Search"))
            return string.Join(",", Elements.Select(n => barre == null ? "" : Convert.ToString(barre.GetValue(n)))) + "," + (recherche == null ? "" : Convert.ToString(recherche.GetValue("SearchboxTaskbarMode")));
    }

    static void Surveiller()
    {
        int encore = 0;   // les mesures qui restent à faire après un changement
        string montre = Montre();
        while (true)
        {
            // L'Explorateur refait sa barre : le laisser finir. L'interroger à ce moment-là pourrait le faire planter.
            for (string neuf; (neuf = Montre()) != montre; Thread.Sleep(2000)) montre = neuf;
            var lues = new Dictionary<IntPtr, Reperes>();
            if (affiches) foreach (var barre in Barres().Where(b => Win.IsWindowVisible(b) && !Cachees.Vide(b)))
            {
                Reperes avant;
                places.TryGetValue(barre, out avant);
                try { lues[barre] = Reperes.Garder(Reperes.Lire(barre), avant); }
                catch (Exception) { if (avant != null) lues[barre] = avant; }   // Explorateur occupé : ses boutons n'ont pas bougé pour autant
            }
            var avantLui = places;
            places = lues;
            if (suivi && lues.Any(l => { Reperes r; return !avantLui.TryGetValue(l.Key, out r) || !l.Value.Pareil(r); })) Win.PostMessage(ecoute.Handle, Ecoute.Replacer, IntPtr.Zero, IntPtr.Zero);
            // Une fenêtre s'est ouverte ou la barre a changé : le temps que tout se place. Puis une deuxième mesure, car la barre glisse parfois plus longtemps.
            // Des logos qui suivent le bouton Démarrer sont replacés plus vite, et un bouton peut bouger sans qu'aucune fenêtre s'ouvre (une application épinglée).
            bool vite = suivi;
            int attente = encore > 0 ? (vite ? 350 : 1200) : !affiches ? 30000 : lues.Count == 0 ? 500 : (depasse || vite) && !(vite && Win.PleinEcran()) ? 3000 : 30000;
            if (bouge.WaitOne(attente)) { Thread.Sleep(vite ? 120 : 400); encore = vite ? 3 : 1; }
            else encore = Math.Max(0, encore - 1);
        }
    }

    // Change quand une fenêtre s'ouvre ou se ferme, ou quand une barre apparaît ou bouge. Presque gratuit : les boutons ne sont remesurés qu'à ce moment-là.
    static int Ouvertes(IEnumerable<IntPtr> barres)
    {
        int somme = 0;
        Win.EnumWindows((f, p) => { if (Win.IsWindowVisible(f) && Win.GetWindowTextLength(f) > 0) somme ^= f.GetHashCode(); return true; }, IntPtr.Zero);
        foreach (var b in barres) { Win.Rect r; if (Win.GetWindowRect(b, out r)) somme ^= (((b.GetHashCode() * 397 ^ r.G) * 397 ^ r.D) * 397 ^ r.H) * 397 ^ ZoneHorloge(b); }
        return somme;
    }

    // Le début de la zone de l'horloge d'après Windows. 0 : inconnu, comme sur les autres écrans.
    static int ZoneHorloge(IntPtr barre)
    {
        Win.Rect z;
        IntPtr zone = Win.FindWindowEx(barre, IntPtr.Zero, "TrayNotifyWnd", null);
        return zone != IntPtr.Zero && Win.GetWindowRect(zone, out z) ? z.G : 0;
    }
    static int BordHorloge(IntPtr barre, Reperes reperes)
    {
        Win.Rect r;
        Win.GetWindowRect(barre, out r);
        int zone = ZoneHorloge(barre);
        if (zone > r.G) depasse = reperes.Horloge < zone;   // Windows ne dit pas la vérité ici : on regarde plus souvent
        return Logos.Bord(r, zone, reperes.Horloge, (int)(100 * Win.GetDpiForWindow(barre) / 96f));
    }

    // BatteryHub a déjà ses logos près de l'horloge : les nôtres se mettent à côté, pas dessus.
    static int BordVoisin(IntPtr barre, int horloge)
    {
        Win.Rect r, z;
        IntPtr voisin = Win.FindWindowEx(barre, IntPtr.Zero, "WirelessBatteryWidget", null);
        return voisin != IntPtr.Zero && Win.IsWindowVisible(voisin) && Win.GetWindowRect(barre, out r) && Win.GetWindowRect(voisin, out z) && z.D > z.G && z.G > r.G ? Math.Min(horloge, z.G) : horloge;
    }

    static void Actualiser()
    {
        if (!LireReglages()) { Application.Exit(); return; }
        if (Langue.Suivre(Path.GetFullPath(Path.Combine(Dossier, @"..\.."))) && annonce != null) { annonce.ContextMenuStrip = null; menu = null; }   // refait dans l'autre langue
        bool clair = Convert.ToInt32(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0) ?? 0) != 0;
        var presentes = affiches || sansBarre.Count > 0 || Cachees.Une ? Barres().Select(b => new KeyValuePair<IntPtr, string>(b, Cachees.Ecran(b))).ToList() : new List<KeyValuePair<IntPtr, string>>();
        var ecrans = presentes.ToDictionary(b => b.Key, b => b.Value);
        Cachees.Suivre(presentes, sansBarre, toutesCachees, Path.GetDirectoryName(reglages));
        var barres = ecrans.Where(b => affiches && !masques.Contains(b.Value) && !Cachees.EstCachee(b.Key)).Select(b => b.Key).ToList();
        foreach (var b in batteries) b.Coupee = b.Type == "manette" && Manettes.EstCoupee(b.Nom);
        foreach (var l in logos.Where(l => !barres.Contains(l.Barre) || !Win.IsWindow(l.Handle)).ToList())   // écran débranché ou masqué, Explorateur relancé
        {
            if (Win.IsWindow(l.Handle)) l.DestroyHandle(); else l.ReleaseHandle();
            logos.Remove(l);
        }
        bool suit = barres.Any(b => PlaceSur(ecrans[b]) == "demarrer");
        if (suit != suivi) { suivi = suit; bouge.Set(); }
        var allure = Allure.EnCours(taille);
        int maintenant = Ouvertes(barres) ^ allure.Annonce.GetHashCode() ^ Montre().GetHashCode();   // les icônes changent de taille : la place de l'horloge aussi
        if (maintenant != ouvertes) { ouvertes = maintenant; bouge.Set(); }
        foreach (var barre in barres)
        {
            var l = logos.FirstOrDefault(x => x.Barre == barre);
            if (l == null) logos.Add(l = new Logos(barre));
            Reperes reperes;
            if (!places.TryGetValue(barre, out reperes)) reperes = new Reperes();
            int horloge = BordHorloge(barre, reperes);
            l.Placer(batteries, reperes, Math.Min(BordVoisin(barre, horloge), reperes.Meteo), horloge, PlaceSur(ecrans[barre]), DecalageSur(ecrans[barre]), clair, allure);
        }
        if (raccourcis) MontrerRaccourcis();
        else if (annonce != null && annonce.Visible && DateTime.UtcNow > finAnnonce) { annonce.ContextMenuStrip = null; annonce.Visible = false; }
        if (affiches) foreach (var b in APrevenir(batteries)) Annoncer(Langue.Dire("Batterie faible : %1 %", b.Pourcent), Langue.Dire("Pense à recharger : %1.", Langue.Lire(b.Nom)));
        var jeu = jeux ? Jeux.Annonce(Path.GetDirectoryName(reglages)) : null;
        if (jeu != null) Annoncer(jeu[0], jeu[1]);
    }

    // Une seule notification par décharge. Deux manettes identiques ont le même nom : l'une ne doit pas relancer le message de l'autre.
    static List<Batterie> APrevenir(List<Batterie> liste)
    {
        prevenus.RemoveWhere(nom => liste.Any(b => b.Nom == nom) && !liste.Any(b => b.Nom == nom && !b.Charge && b.Pourcent < 20));
        return liste.Where(b => prevenir && !b.Charge && !b.Veille && b.Pourcent < 15 && prevenus.Add(b.Nom)).ToList();
    }

    // L'icône d'Opti Monor. Sans les raccourcis, elle n'apparaît que le temps d'une notification.
    static void Preparer()
    {
        if (annonce != null) return;
        annonce = new NotifyIcon { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath), Text = "Opti Monor" };
        annonce.BalloonTipClicked += delegate { OuvrirApplication(); };
        annonce.MouseClick += (s, e) => { if (e.Button == MouseButtons.Left) OuvrirApplication(); };
        annonce.MouseMove += delegate { if (menu != null && raccourcis) menu.Relire(5); };
    }
    static void MontrerRaccourcis()
    {
        Preparer();
        if (menu == null) menu = new Raccourcis(Path.GetDirectoryName(reglages), OuvrirApplication, Annoncer, Quitter);
        var texte = menu.Survol();
        if (annonce.Text != texte) annonce.Text = texte;
        if (annonce.ContextMenuStrip == null) annonce.ContextMenuStrip = menu.Menu;
        if (!annonce.Visible) annonce.Visible = true;
    }

    // Windows retient les notifications tout seul pendant un jeu en plein écran.
    static void Annoncer(string titre, string texte)
    {
        Preparer();
        annonce.Visible = true;
        finAnnonce = DateTime.UtcNow.AddSeconds(20);
        annonce.ShowBalloonTip(10000, titre, texte, ToolTipIcon.None);
    }

    // « Quitter » dans le menu de l'icône : la fenêtre se ferme, puis l'icône et les logos. Tout revient en rouvrant Opti Monor, ou avec Windows.
    static int depart;   // 1 pendant qu'on attend la fermeture de la fenêtre
    static void Quitter()
    {
        if (Interlocked.Exchange(ref depart, 1) == 1) return;
        ThreadPool.QueueUserWorkItem(delegate
        {
            bool fermee = true;
            try { fermee = new[] { ExeApplication, ExeFenetre }.Distinct().All(exe => FermerApplication(exe, () => Ouvrir(exe), 2500, 30000)); } catch (Exception) { }
            Interlocked.Exchange(ref depart, 0);
            if (fermee) menu.Menu.BeginInvoke((MethodInvoker)Application.Exit);
        });
    }

    // Demande à la fenêtre de se fermer, comme sa croix. Si elle a une question à poser (un réglage pas encore appliqué), elle passe devant,
    // et on attend la réponse. Faux : elle est restée ouverte. Un profil en train de s'appliquer sans fenêtre finit tranquillement.
    static bool FermerApplication(string exe, Action montrer, int attente, int reponse)
    {
        var ouvertes = Process.GetProcessesByName(Path.GetFileNameWithoutExtension(exe)).Where(p => EstLui(p, exe) && p.MainWindowHandle != IntPtr.Zero).ToList();
        foreach (var p in ouvertes) p.CloseMainWindow();
        foreach (var p in ouvertes)
        {
            if (p.WaitForExit(attente)) continue;
            montrer();
            if (!p.WaitForExit(reponse)) return false;
        }
        return true;
    }
    static bool EstLui(Process p, string exe) { try { return string.Equals(p.MainModule.FileName, exe, StringComparison.OrdinalIgnoreCase); } catch (Exception) { return false; } }   // déjà fermé, ou pas à nous

    static string ExeApplication { get { return Path.GetFullPath(Path.Combine(Dossier, @"..\..\Opti Monor.exe")); } }
    static string ExeFenetre { get { return Fenetre(Path.GetDirectoryName(reglages), ExeApplication); } }
    // La version en Rust, posée à côté, laisse son chemin en s'ouvrant : un clic sur les logos la ramène, elle. Partie, ou jamais ouverte : l'application habituelle.
    public static string Fenetre(string donnees, string habituelle)
    {
        try
        {
            var autre = File.ReadAllText(Path.Combine(donnees, "fenetre.txt")).Trim();
            if (string.Equals(Path.GetFileName(autre), "OptiMonorRust.exe", StringComparison.OrdinalIgnoreCase) && File.Exists(autre)) return autre;
        }
        catch (Exception) { }
        return habituelle;
    }
    // Le menu d'une manette, juste au-dessus de son logo.
    public static void OuvrirManette(Logos l, string nom, bool clair)
    {
        Win.Rect r;
        Win.GetWindowRect(l.Barre, out r);
        menuManette.Montrer(nom, new Point(Cursor.Position.X, r.H - 4), clair, () => Win.SetForegroundWindow(menuManette.Menu.Handle));
    }
    // Une demande du menu de l'icône (changer de mode, mises à jour) est lue par l'application habituelle si elle est ouverte : c'est elle qu'on montre.
    public static void OuvrirApplication()
    {
        bool demande = File.Exists(Path.Combine(Path.GetDirectoryName(reglages), "raccourci.json"));
        Ouvrir(demande && Process.GetProcessesByName(Path.GetFileNameWithoutExtension(ExeApplication)).Any(p => EstLui(p, ExeApplication)) ? ExeApplication : ExeFenetre);
    }
    static void Ouvrir(string exe) { if (!essai) ThreadPool.QueueUserWorkItem(delegate { try { Process.Start(new ProcessStartInfo(exe) { UseShellExecute = false }); } catch (Exception) { } }); }
}
