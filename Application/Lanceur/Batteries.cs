// Batterie des appareils sans fil. Fabriqué par Fabriquer.ps1, utilisé par l'onglet Batteries.
//   Batteries.exe             affiche les logos dans la barre des tâches de chaque écran, jusqu'à ce que l'application les coupe
//   Batteries.exe lire        une ligne par appareil : nom, type, pourcentage, charge, minutes depuis la mesure, source, heures restantes, en veille, approximatif
// Lit les appareils connus d'Appareils.cs, G HUB, puis les fichiers de Battery Hub et de BatteryHub s'ils sont installés.
// Réglages dans ..\Donnees\batteries.json : { Actif, Prevenir, Gauche, Masques : [écrans sans logos] }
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
[assembly: AssemblyFileVersion("1.0.0.0")]
[assembly: TargetFramework(".NETFramework,Version=v4.8")]

class Batterie
{
    public string Nom = "", Type = "autre", Source = "";
    public int Pourcent;
    public bool Charge, Logitech, Environ;   // Environ : l'appareil ne donne que quelques niveaux
    public double Heures;
    public DateTime Mesure = DateTime.UtcNow;
    public int Age { get { return Math.Max(0, (int)(DateTime.UtcNow - Mesure).TotalMinutes); } }
    public bool EnCharge { get { return Charge && !Veille; } }
    public bool Veille { get { return Age > (Source == "BatteryHub" ? 75 : 5); } }   // en veille ou éteint. BatteryHub écrit une mesure par demi-heure environ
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
        var sources = new List<Func<IEnumerable<Batterie>>> { () => Rappeler(memoire) };
        if (!seule)
        {
            sources.InsertRange(0, new Func<IEnumerable<Batterie>>[] { Appareils.Casques, Appareils.PlayStation, GHub, Appareils.Bluetooth, Appareils.Xbox });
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

    const string SansNom = "Appareil Logitech";
    static readonly string[] Marques = { "hyperx", "dualsense", "dualshock", "xbox" };
    static bool MemeNom(Batterie a, Batterie b) { return a.Type == b.Type && string.Equals(a.Nom, b.Nom, StringComparison.OrdinalIgnoreCase); }
    static bool Meme(Batterie a, Batterie b)
    {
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

    static string Texte(IDictionary<string, object> o, string cle) { object v; return o != null && o.TryGetValue(cle, out v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : ""; }
    static double Nombre(IDictionary<string, object> o, string cle) { double d; return double.TryParse(Texte(o, cle), NumberStyles.Float, CultureInfo.InvariantCulture, out d) ? d : 0; }
    static bool Vrai(IDictionary<string, object> o, string cle) { return Texte(o, cle) == "True"; }
    static IDictionary<string, object> Objet(IDictionary<string, object> o, string cle) { object v; return o != null && o.TryGetValue(cle, out v) ? v as IDictionary<string, object> : null; }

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
    static IEnumerable<Batterie> GHub()
    {
        if (!IPGlobalProperties.GetIPGlobalProperties().GetActiveTcpListeners().Any(p => p.Port == 9010)) yield break;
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

    static int numero;
    static IDictionary<string, object> Demander(ClientWebSocket socket, string chemin)
    {
        var id = "batteries-" + (++numero);
        var envoi = Encoding.UTF8.GetBytes(Json.Serialize(new { msgId = id, verb = "GET", path = chemin }));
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
            if (Texte(reponse, "msgId") == id) return Objet(reponse, "payload") ?? new Dictionary<string, object>();   // le reste : des notifications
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
        foreach (var a in appareils.Values.OfType<IDictionary<string, object>>())
        {
            var mesure = Objet(a, "lastReading");
            if (mesure == null || !mesure.ContainsKey("capacity") || Vrai(a, "hidden")) continue;
            var nom = Texte(a, "customName");
            yield return new Batterie
            {
                Nom = nom.Length > 0 ? nom : Texte(a, "product"), Type = GenreDe(Texte(a, "customIcon") + " " + Texte(a, "deviceType")), Source = "Battery Hub",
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

    // Identifiant stable de l'écran qui porte cette fenêtre : le même que dans l'onglet Écrans.
    public static string EcranDe(IntPtr fenetre)
    {
        var info = new Moniteur { Taille = Marshal.SizeOf(typeof(Moniteur)) };
        if (!GetMonitorInfo(MonitorFromWindow(fenetre, 2), ref info)) return "";
        var a = new Affichage { Taille = Marshal.SizeOf(typeof(Affichage)) };
        return EnumDisplayDevices(info.Nom, 0, ref a, 1) && a.Id.Length > 0 ? a.Id : info.Nom;
    }
}

// Les logos posés sur une barre des tâches.
class Logos : NativeWindow
{
    public readonly IntPtr Barre;
    string etat = "";
    List<Batterie> montrees = new List<Batterie>();
    int cellule = 44, survol = -1;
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
        if (m.Msg == 0x200) Survoler((short)(m.LParam.ToInt64() & 0xFFFF) / cellule);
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
        Programme.Bulle.Montrer(this, Decrire(montrees[i]), i * cellule + cellule / 2, echelle, themeClair);
    }

    public static string Decrire(Batterie b)
    {
        var suite = b.EnCharge ? (b.Pourcent >= 100 ? "chargé" : "en charge") : b.Heures >= 1 ? "encore " + b.Heures.ToString("0") + " h environ" : "";
        if (b.Veille) suite = "mesuré il y a " + (b.Age < 90 ? b.Age + " min" : Math.Round(b.Age / 60.0) + " h");
        return b.Nom + "\n" + (b.Environ ? "environ " : "") + b.Pourcent + " %" + (suite.Length > 0 ? ", " + suite : "");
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

    // Bord gauche des logos : contre l'horloge ($droite), ou au début de la barre si c'est demandé et que la place est libre.
    public static int Position(Win.Rect barre, Reperes reperes, int droite, int largeur, int marge, bool gauche)
    {
        int debut = Math.Max(barre.G, reperes.Widgets) + 2 * marge;
        return gauche && reperes.Debut != int.MaxValue && debut + largeur + marge <= reperes.Debut ? debut : droite - largeur - marge;
    }

    // $droite : là où les logos doivent s'arrêter, $horloge : bord gauche de la zone de l'horloge (coordonnées écran).
    // Redessine seulement si quelque chose a changé.
    public void Placer(List<Batterie> batteries, Reperes reperes, int droite, int horloge, bool gauche, bool clair)
    {
        Win.Rect r;
        if (!Win.GetWindowRect(Barre, out r)) return;
        int hauteur = r.B - r.H;
        float e = Win.GetDpiForWindow(Barre) / 96f;
        montrees = batteries; echelle = e; cellule = (int)Math.Round(44 * e);
        int largeur = cellule * batteries.Count, x = Position(r, reperes, droite, largeur, (int)(4 * e), gauche);
        bool dessus = x < reperes.Fin && x + largeur > reperes.Debut;
        LireFond(horloge + (int)(2 * e), r.H + (int)(3 * e), clair);
        themeClair = clair;
        var nouvel = string.Join("|", batteries.Select(b => b.Type + b.Pourcent + b.Charge + b.Veille).ToArray()) + " " + x + " " + (dessus ? fond.ToArgb() : 0) + " " + r.G + " " + r.H + " " + r.D + " " + hauteur + " " + e + clair;
        if (nouvel == etat) return;
        etat = nouvel;
        if (batteries.Count == 0 || r.D - r.G < hauteur) { Win.SetWindowPos(Handle, IntPtr.Zero, 0, 0, 0, 0, 0x0080 | 0x0010 | 0x0003); return; }   // rien à montrer, ou barre verticale

        using (var image = Dessiner(batteries, hauteur, e, clair, dessus ? fond : Color.Empty)) Afficher(image);
        Win.SetWindowPos(Handle, IntPtr.Zero, x - r.G, 0, largeur, hauteur, 0x0040 | 0x0010);
    }

    // Le dessin de chaque type d'appareil, sur une grille de 24. Les mêmes que les « Forme-... » d'Interface.xaml.
    static readonly Dictionary<string, string> Formes = new Dictionary<string, string>
    {
        { "souris", "M12,2.2 C8,2.2 5.4,4.9 5.4,8.8 L5.4,15.2 C5.4,19.1 8,21.8 12,21.8 C16,21.8 18.6,19.1 18.6,15.2 L18.6,8.8 C18.6,4.9 16,2.2 12,2.2 Z M12,5.4 L12,5.4 C12.55,5.4 13,5.85 13,6.4 L13,9.2 C13,9.75 12.55,10.2 12,10.2 L12,10.2 C11.45,10.2 11,9.75 11,9.2 L11,6.4 C11,5.85 11.45,5.4 12,5.4 Z" },
        { "clavier", "M3.8,5.4 L20.2,5.4 C21.64,5.4 22.8,6.56 22.8,8 L22.8,16 C22.8,17.44 21.64,18.6 20.2,18.6 L3.8,18.6 C2.36,18.6 1.2,17.44 1.2,16 L1.2,8 C1.2,6.56 2.36,5.4 3.8,5.4 Z M4.4,8.3 L5.7,8.3 C5.92,8.3 6.1,8.48 6.1,8.7 L6.1,10 C6.1,10.22 5.92,10.4 5.7,10.4 L4.4,10.4 C4.18,10.4 4,10.22 4,10 L4,8.7 C4,8.48 4.18,8.3 4.4,8.3 Z M7.8,8.3 L9.1,8.3 C9.32,8.3 9.5,8.48 9.5,8.7 L9.5,10 C9.5,10.22 9.32,10.4 9.1,10.4 L7.8,10.4 C7.58,10.4 7.4,10.22 7.4,10 L7.4,8.7 C7.4,8.48 7.58,8.3 7.8,8.3 Z M11.3,8.3 L12.6,8.3 C12.82,8.3 13,8.48 13,8.7 L13,10 C13,10.22 12.82,10.4 12.6,10.4 L11.3,10.4 C11.08,10.4 10.9,10.22 10.9,10 L10.9,8.7 C10.9,8.48 11.08,8.3 11.3,8.3 Z M14.8,8.3 L16.1,8.3 C16.32,8.3 16.5,8.48 16.5,8.7 L16.5,10 C16.5,10.22 16.32,10.4 16.1,10.4 L14.8,10.4 C14.58,10.4 14.4,10.22 14.4,10 L14.4,8.7 C14.4,8.48 14.58,8.3 14.8,8.3 Z M18.3,8.3 L19.6,8.3 C19.82,8.3 20,8.48 20,8.7 L20,10 C20,10.22 19.82,10.4 19.6,10.4 L18.3,10.4 C18.08,10.4 17.9,10.22 17.9,10 L17.9,8.7 C17.9,8.48 18.08,8.3 18.3,8.3 Z M7.2,13.4 L16.8,13.4 C17.13,13.4 17.4,13.67 17.4,14 L17.4,14.9 C17.4,15.23 17.13,15.5 16.8,15.5 L7.2,15.5 C6.87,15.5 6.6,15.23 6.6,14.9 L6.6,14 C6.6,13.67 6.87,13.4 7.2,13.4 Z" },
        { "casque", "M2.7,11.9 C3,6.9 7,3 12,3 C17,3 21,6.9 21.3,11.9 L19,11.9 C18.7,8.2 15.8,5.3 12,5.3 C8.2,5.3 5.3,8.2 5,11.9 Z M4.5,12.8 L6.2,12.8 C7.3,12.8 8.1,13.6 8.1,14.7 L8.1,18.1 C8.1,19.2 7.3,20 6.2,20 L6,20 C4.2,20 2.7,18.5 2.7,16.7 L2.7,14.6 C2.7,13.6 3.5,12.8 4.5,12.8 Z M19.5,12.8 L17.8,12.8 C16.7,12.8 15.9,13.6 15.9,14.7 L15.9,18.1 C15.9,19.2 16.7,20 17.8,20 L18,20 C19.8,20 21.3,18.5 21.3,16.7 L21.3,14.6 C21.3,13.6 20.5,12.8 19.5,12.8 Z M18.6,20.8 L19.9,20.8 C19.4,22 18.3,22.7 17,22.7 L13.2,22.7 C12.6,22.7 12.2,22.3 12.2,21.7 C12.2,21.1 12.6,20.7 13.2,20.7 L14.8,20.7 C15.2,20.7 15.5,20.9 15.7,21.2 L17,21.2 C17.6,21.2 18.2,21.1 18.6,20.8 Z" },
        { "manette", "M7.1,5 C8.2,5 8.7,5.5 9.6,5.5 L14.4,5.5 C15.3,5.5 15.8,5 16.9,5 C19.3,5 20.7,6.3 21.2,8.6 C21.8,11.3 22.7,13.9 22.7,16.2 C22.7,18.1 21.6,19.2 20.1,19.2 C18.7,19.2 17.9,18.3 17.1,17.2 C16.4,16.2 15.7,15.6 14.5,15.6 L9.5,15.6 C8.3,15.6 7.6,16.2 6.9,17.2 C6.1,18.3 5.3,19.2 3.9,19.2 C2.4,19.2 1.3,18.1 1.3,16.2 C1.3,13.9 2.2,11.3 2.8,8.6 C3.3,6.3 4.7,5 7.1,5 Z M6.4,8 L7.7,8 L7.7,9.3 L9,9.3 L9,10.6 L7.7,10.6 L7.7,11.9 L6.4,11.9 L6.4,10.6 L5.1,10.6 L5.1,9.3 L6.4,9.3 Z M14.75,10.9 C14.75,10.32 15.22,9.85 15.8,9.85 C16.38,9.85 16.85,10.32 16.85,10.9 C16.85,11.48 16.38,11.95 15.8,11.95 C15.22,11.95 14.75,11.48 14.75,10.9 Z M16.95,8.9 C16.95,8.32 17.42,7.85 18,7.85 C18.58,7.85 19.05,8.32 19.05,8.9 C19.05,9.48 18.58,9.95 18,9.95 C17.42,9.95 16.95,9.48 16.95,8.9 Z" },
        { "autre", "M3.8,6.6 L17.4,6.6 C18.73,6.6 19.8,7.67 19.8,9 L19.8,15 C19.8,16.33 18.73,17.4 17.4,17.4 L3.8,17.4 C2.47,17.4 1.4,16.33 1.4,15 L1.4,9 C1.4,7.67 2.47,6.6 3.8,6.6 Z M4.4,8.8 L16.8,8.8 C17.24,8.8 17.6,9.16 17.6,9.6 L17.6,14.4 C17.6,14.84 17.24,15.2 16.8,15.2 L4.4,15.2 C3.96,15.2 3.6,14.84 3.6,14.4 L3.6,9.6 C3.6,9.16 3.96,8.8 4.4,8.8 Z M5.4,10.2 L12,10.2 C12.22,10.2 12.4,10.38 12.4,10.6 L12.4,13.4 C12.4,13.62 12.22,13.8 12,13.8 L5.4,13.8 C5.18,13.8 5,13.62 5,13.4 L5,10.6 C5,10.38 5.18,10.2 5.4,10.2 Z M21.6,9.8 L21.9,9.8 C22.34,9.8 22.7,10.16 22.7,10.6 L22.7,13.4 C22.7,13.84 22.34,14.2 21.9,14.2 L21.6,14.2 C21.16,14.2 20.8,13.84 20.8,13.4 L20.8,10.6 C20.8,10.16 21.16,9.8 21.6,9.8 Z" }
    };
    static readonly Dictionary<string, GraphicsPath> traces = new Dictionary<string, GraphicsPath>();

    // Lit un dessin écrit comme dans WPF, avec seulement M, L, C et Z.
    static GraphicsPath Tracer(string type)
    {
        GraphicsPath p;
        if (traces.TryGetValue(type, out p)) return p;
        p = new GraphicsPath(FillMode.Alternate);
        var place = PointF.Empty;
        foreach (Match m in Regex.Matches(Formes[type], "([MLCZ])([^MLCZ]*)"))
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
        return traces[type] = p;
    }

    static Color Bleu(bool clair) { return clair ? Color.FromArgb(0, 103, 192) : Color.FromArgb(16, 162, 254); }
    // Le dessin de l'appareil : bleu au-dessus de 50 %, et toujours bleu en charge.
    public static Color TeinteDessin(Batterie b, bool clair) { return b.EnCharge || b.Pourcent > 50 ? Bleu(clair) : Teinte(b, clair); }
    // La jauge : bleue au-dessus de 50 %, sinon comme le pourcentage.
    public static Color TeinteJauge(Batterie b, bool clair) { return !b.EnCharge && b.Pourcent > 50 ? Bleu(clair) : Teinte(b, clair); }
    // Le pourcentage : vert en charge, rouge sous 15 %, orange sous 30 %, sinon la couleur du texte de la barre. Les mêmes seuils que l'onglet Batteries.
    public static Color Teinte(Batterie b, bool clair)
    {
        if (b.EnCharge) return clair ? Color.FromArgb(16, 124, 16) : Color.FromArgb(108, 203, 95);
        if (b.Pourcent < 15) return clair ? Color.FromArgb(196, 43, 28) : Color.FromArgb(255, 98, 87);
        if (b.Pourcent < 30) return clair ? Color.FromArgb(157, 93, 0) : Color.FromArgb(255, 176, 58);
        return clair ? Color.FromArgb(26, 26, 26) : Color.White;
    }

    public static Bitmap Dessiner(List<Batterie> batteries, int hauteur, float e, bool clair, Color fond)
    {
        int l = (int)Math.Round(44 * e);
        var image = new Bitmap(l * batteries.Count, hauteur, PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(image))
        {
            if (!fond.IsEmpty) using (var uni = new SolidBrush(fond)) g.FillRectangle(uni, 0, 0, image.Width, hauteur);
            for (int i = 0; i < batteries.Count; i++) Dessiner(g, batteries[i], i * l, l, hauteur, e, clair);
        }
        return image;
    }

    static void Dessiner(Graphics g, Batterie b, int x, int l, int h, float e, bool clair)
    {
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var texte = clair ? Color.FromArgb(26, 26, 26) : Color.White;
        int force = b.Veille ? 120 : 255;   // pâle : appareil en veille, dernière mesure
        using (var fond = new SolidBrush(Color.FromArgb(1, texte))) g.FillRectangle(fond, x, 0, l, h);   // presque invisible, mais cliquable
        bool logo = h >= 38 * e;   // petite barre de Windows 10 : le pourcentage seul
        float haut = (h - (logo ? 37 : 18) * e) / 2, milieu = x + l / 2f;
        using (var centre = new StringFormat(StringFormat.GenericTypographic) { Alignment = StringAlignment.Center, FormatFlags = StringFormatFlags.NoWrap | StringFormatFlags.NoClip })
        using (var teinte = new SolidBrush(Color.FromArgb(force, Teinte(b, clair))))
        using (var dessin = new SolidBrush(Color.FromArgb(force, TeinteDessin(b, clair))))
        using (var niveau = new SolidBrush(Color.FromArgb(force, TeinteJauge(b, clair))))
        using (var reste = new SolidBrush(Color.FromArgb(b.Veille ? 35 : 70, texte)))
        using (var chiffres = new Font("Segoe UI", 12 * e, GraphicsUnit.Pixel))
        using (var petites = new Font("Segoe MDL2 Assets", 9 * e, GraphicsUnit.Pixel))
        {
            if (logo)
            {
                var etat = g.Save();
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.TranslateTransform((float)Math.Round(milieu - (b.EnCharge ? 15 : 10) * e), (float)Math.Round(haut - 1.5f * e));
                g.ScaleTransform(20 * e / 24, 20 * e / 24);
                g.FillPath(dessin, Tracer(b.Type));
                g.Restore(etat);
                if (b.EnCharge) g.DrawString(b.Pourcent >= 100 ? "\uE73E" : "\uE945", petites, teinte, milieu + 11 * e, haut + 4 * e, centre);   // pleine, ou en charge
                haut += 18 * e;
            }
            g.DrawString(b.Pourcent + "%", chiffres, teinte, milieu, haut, centre);
            float jauge = 30 * e, y = haut + 16.5f * e, epais = Math.Max(3, (float)Math.Round(3 * e));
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

    public void Ajouter(string classe, string nom, int gauche, int droite, int milieu)
    {
        if (droite <= gauche) return;
        if (classe.StartsWith("SystemTray.") || classe == "ClockButton") Horloge = Math.Min(Horloge, gauche);
        else if (nom == "WidgetsButton") { if (droite < milieu) Widgets = droite; }
        else if (classe == "ToggleButton" || classe.StartsWith("Taskbar.") && nom != "TaskbarFrame") { Debut = Math.Min(Debut, gauche); Fin = Math.Max(Fin, droite); }
    }

    public static Reperes Lire(IntPtr barre)
    {
        var r = new Reperes();
        Win.Rect b; Win.GetWindowRect(barre, out b);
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
    static bool memoireSeule, prevenir, gauche;
    static readonly HashSet<string> prevenus = new HashSet<string>();
    static NotifyIcon annonce;
    static DateTime finAnnonce;
    public static Etiquette Bulle;
    static DateTime dateReglages = DateTime.MinValue;
    static int absences;
    static HashSet<string> masques = new HashSet<string>();
    static volatile List<Batterie> batteries = new List<Batterie>();
    static volatile Dictionary<IntPtr, Reperes> places = new Dictionary<IntPtr, Reperes>();
    static readonly AutoResetEvent bouge = new AutoResetEvent(false);
    static int ouvertes;
    static readonly List<Logos> logos = new List<Logos>();
    static readonly string Dossier = AppDomain.CurrentDomain.BaseDirectory;

    [STAThread]
    static int Main(string[] a)
    {
        Win.SetErrorMode(3);
        if (a.Length > 0 && a[0] == "lire")
        {
            using (var sortie = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)))
                foreach (var b in Sources.Lire(Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\batteries.tsv")), false))
                    sortie.WriteLine(string.Join("\t", b.Nom.Replace('\t', ' '), b.Type, b.Pourcent, b.EnCharge ? 1 : 0, b.Age, b.Source, b.Heures.ToString("0", CultureInfo.InvariantCulture), b.Veille ? 1 : 0, b.Environ ? 1 : 0));
            return 0;
        }
        // Tests : « reglages <fichier> » lit un autre fichier, « memoire » en plus ne montre que les mesures du .tsv voisin.
        reglages = a.Length > 1 && a[0] == "reglages" ? a[1] : Path.GetFullPath(Path.Combine(Dossier, @"..\Donnees\batteries.json"));
        memoire = Path.ChangeExtension(reglages, ".tsv");
        memoireSeule = a.Length > 2 && a[2] == "memoire";
        bool premier;
        using (new Mutex(true, "OptiMonor.Batteries", out premier))
        {
            if (!premier || !LireReglages()) return 0;
            Bulle = new Etiquette();
            // Tout ce qui peut attendre (G HUB, horloge) reste hors du fil des fenêtres : la barre des tâches ne doit jamais attendre.
            new Thread(Surveiller) { IsBackground = true }.Start();
            var minuteur = new System.Windows.Forms.Timer { Interval = 1000 };
            minuteur.Tick += delegate { try { Actualiser(); } catch (Exception) { } };
            minuteur.Start();
            Application.Run();
            if (annonce != null) annonce.Dispose();
        }
        return 0;
    }

    // Faux : les logos ont été coupés dans l'application, le programme s'arrête.
    static bool LireReglages()
    {
        try
        {
            if (!File.Exists(reglages)) return dateReglages != DateTime.MinValue && ++absences < 3;   // l'application le remplace : il peut manquer un instant
            absences = 0;
            var date = File.GetLastWriteTimeUtc(reglages);
            if (date == dateReglages) return true;
            var o = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(reglages)) as IDictionary<string, object>;
            object actif, liste, alerte, cote;
            if (o == null || !o.TryGetValue("Actif", out actif) || !(actif is bool) || !(bool)actif) return false;
            masques = new HashSet<string>(o.TryGetValue("Masques", out liste) && liste is IEnumerable && !(liste is string) ? ((IEnumerable)liste).OfType<string>() : new string[0], StringComparer.OrdinalIgnoreCase);
            prevenir = !o.TryGetValue("Prevenir", out alerte) || !(alerte is bool) || (bool)alerte;
            gauche = o.TryGetValue("Gauche", out cote) && cote is bool && (bool)cote;
            dateReglages = date;
        }
        catch (IOException) { }        // en cours d'écriture : on réessaie à la seconde suivante
        catch (ArgumentException) { }
        return true;
    }

    static IEnumerable<IntPtr> Barres()
    {
        foreach (var classe in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" })
            for (IntPtr f = Win.FindWindowEx(IntPtr.Zero, IntPtr.Zero, classe, null); f != IntPtr.Zero; f = Win.FindWindowEx(IntPtr.Zero, f, classe, null)) yield return f;
    }

    static void Surveiller()
    {
        while (true)
        {
            try { batteries = Sources.Lire(memoire, memoireSeule).Where(b => b.Age < 720).Take(8).ToList(); } catch (Exception) { }   // éteint depuis une demi-journée : on ne le montre plus
            var fin = DateTime.UtcNow.AddSeconds(30);
            int reste;
            do
            {
                var lues = new Dictionary<IntPtr, Reperes>();
                foreach (var barre in Barres())
                {
                    try { lues[barre] = Reperes.Lire(barre); }
                    catch (Exception) { Reperes avant; if (places.TryGetValue(barre, out avant)) lues[barre] = avant; }   // Explorateur occupé : ses boutons n'ont pas bougé pour autant
                }
                places = lues;
                reste = (int)(fin - DateTime.UtcNow).TotalMilliseconds;
                if (reste > 0 && bouge.WaitOne(reste)) Thread.Sleep(400);   // une fenêtre s'est ouverte ou fermée : le temps que son bouton se place
            } while (DateTime.UtcNow < fin);
        }
    }

    // Change quand une fenêtre s'ouvre ou se ferme, ou quand une barre apparaît ou bouge. Presque gratuit : les boutons ne sont remesurés qu'à ce moment-là.
    static int Ouvertes(IEnumerable<IntPtr> barres)
    {
        int somme = 0;
        Win.EnumWindows((f, p) => { if (Win.IsWindowVisible(f) && Win.GetWindowTextLength(f) > 0) somme ^= f.GetHashCode(); return true; }, IntPtr.Zero);
        foreach (var b in barres) { Win.Rect r; if (Win.GetWindowRect(b, out r)) somme ^= ((b.GetHashCode() * 397 ^ r.G) * 397 ^ r.D) * 397 ^ r.H; }
        return somme;
    }

    static int BordHorloge(IntPtr barre, Reperes reperes)
    {
        Win.Rect r, z;
        Win.GetWindowRect(barre, out r);
        IntPtr zone = Win.FindWindowEx(barre, IntPtr.Zero, "TrayNotifyWnd", null);
        if (zone != IntPtr.Zero && Win.GetWindowRect(zone, out z) && z.G > r.G) return z.G;
        return reperes.Horloge > r.G && reperes.Horloge < r.D ? reperes.Horloge : r.D - (int)(100 * Win.GetDpiForWindow(barre) / 96f);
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
        bool clair = Convert.ToInt32(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0) ?? 0) != 0;
        var barres = Barres().Where(b => !masques.Contains(Win.EcranDe(b))).ToList();
        foreach (var l in logos.Where(l => !barres.Contains(l.Barre) || !Win.IsWindow(l.Handle)).ToList())   // écran débranché ou masqué, Explorateur relancé
        {
            if (Win.IsWindow(l.Handle)) l.DestroyHandle(); else l.ReleaseHandle();
            logos.Remove(l);
        }
        int maintenant = Ouvertes(barres);
        if (maintenant != ouvertes) { ouvertes = maintenant; bouge.Set(); }
        foreach (var barre in barres)
        {
            var l = logos.FirstOrDefault(x => x.Barre == barre);
            if (l == null) logos.Add(l = new Logos(barre));
            Reperes reperes;
            if (!places.TryGetValue(barre, out reperes)) reperes = new Reperes();
            int horloge = BordHorloge(barre, reperes);
            l.Placer(batteries, reperes, BordVoisin(barre, horloge), horloge, gauche, clair);
        }
        Prevenir(batteries);
    }

    // Une seule notification par décharge. Deux manettes identiques ont le même nom : l'une ne doit pas relancer le message de l'autre.
    static List<Batterie> APrevenir(List<Batterie> liste)
    {
        prevenus.RemoveWhere(nom => liste.Any(b => b.Nom == nom) && !liste.Any(b => b.Nom == nom && !b.Charge && b.Pourcent < 20));
        return liste.Where(b => prevenir && !b.Charge && !b.Veille && b.Pourcent < 15 && prevenus.Add(b.Nom)).ToList();
    }

    // Windows retient les notifications tout seul pendant un jeu en plein écran.
    static void Prevenir(List<Batterie> liste)
    {
        if (annonce != null && annonce.Visible && DateTime.UtcNow > finAnnonce) annonce.Visible = false;
        foreach (var b in APrevenir(liste))
        {
            if (annonce == null) { annonce = new NotifyIcon { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath), Text = "Opti Monor" }; annonce.BalloonTipClicked += delegate { OuvrirApplication(); }; }
            annonce.Visible = true;
            finAnnonce = DateTime.UtcNow.AddSeconds(20);
            annonce.ShowBalloonTip(10000, "Batterie faible : " + b.Pourcent + " %", "Pense à recharger : " + b.Nom + ".", ToolTipIcon.None);
        }
    }

    public static void OuvrirApplication()
    {
        var exe = Path.GetFullPath(Path.Combine(Dossier, @"..\..\Opti Monor.exe"));
        ThreadPool.QueueUserWorkItem(delegate { try { Process.Start(exe); } catch (Exception) { } });
    }
}
