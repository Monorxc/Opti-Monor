// L'icône d'Opti Monor à côté de l'horloge : un clic ouvre l'application, un clic droit montre des raccourcis. Fait partie de Batteries.exe.
// Changer de mode passe par l'application (..\Donnees\raccourci.json) : elle montre ce qui va se fermer avant de le faire.
// Les Hz et les DPI se changent ici, tout de suite, par G HUB : même méthode que Souris.ps1. Aucun profil n'est modifié.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.NetworkInformation;
using System.Net.WebSockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

class EtatSouris
{
    public string Id = "", Prefixe = "", Souci = "";   // Souci : pourquoi elle n'est pas réglable, vide si elle l'est
    public bool SansFil;
    public int Hz, Dpi;
    public int[] Frequences = new int[0];
    public List<int[]> Zones = new List<int[]>();      // les DPI acceptés : minimum, maximum, pas
    static readonly int[] Habituels = { 400, 800, 1200, 1600, 2400, 3200 };

    public int[] ChoixDpi()
    {
        return Habituels.Where(d => Zones.Count == 0 || Zones.Any(z => d >= z[0] && d <= z[1] && (d - z[0]) % Math.Max(1, z[2]) == 0)).Concat(new[] { Dpi }).Where(d => d > 0).Distinct().OrderBy(d => d).ToArray();
    }
    public string Signature() { return Souci + "|" + Hz + "|" + Dpi + "|" + string.Join(" ", Frequences); }
}

static class SourisGHub
{
    static IDictionary<string, object> Objet(object o, string cle) { return Sources.Objet(o as IDictionary<string, object>, cle); }
    static string Texte(object o, string cle) { return Sources.Texte(o as IDictionary<string, object>, cle); }
    static int Entier(object o, string cle) { return (int)Sources.Nombre(o as IDictionary<string, object>, cle); }
    static IEnumerable<object> Liste(object o, string cle) { object v; var d = o as IDictionary<string, object>; return d != null && d.TryGetValue(cle, out v) && v is IEnumerable && !(v is string) ? ((IEnumerable)v).Cast<object>() : new object[0]; }
    static int[] Nombres(object o, string cle) { return Liste(o, cle).Select(x => Convert.ToInt32(x, CultureInfo.InvariantCulture)).OrderBy(x => x).ToArray(); }

    // Ouvre une connexion le temps de l'action.
    static T Avec<T>(Func<ClientWebSocket, T> action)
    {
        if (!IPGlobalProperties.GetIPGlobalProperties().GetActiveTcpListeners().Any(p => p.Port == 9010)) throw new InvalidOperationException("G HUB est fermé");
        using (var socket = new ClientWebSocket())
        {
            socket.Options.AddSubProtocol("json");
            socket.Options.SetRequestHeader("Origin", "file://");
            if (!socket.ConnectAsync(new Uri("ws://127.0.0.1:9010"), CancellationToken.None).Wait(2000)) throw new InvalidOperationException("G HUB ne répond pas");
            return action(socket);
        }
    }

    // Jamais d'erreur : ce qui empêche de la régler est dans Souci.
    public static EtatSouris Lire()
    {
        try { return Avec(s => Lire(s)); }
        catch (Exception e) { return new EtatSouris { Souci = e.GetBaseException() is InvalidOperationException ? e.GetBaseException().Message : "G HUB ne répond pas" }; }
    }

    static EtatSouris Lire(ClientWebSocket socket)
    {
        var a = Liste(Sources.Demander(socket, "/devices/list"), "deviceInfos").FirstOrDefault(x => Texte(x, "deviceType") == "MOUSE" && Texte(x, "state") == "ACTIVE");
        if (a == null) return new EtatSouris { Souci = "aucune, ou en veille" };
        if (Texte(a, "onboardMode") == "True") return new EtatSouris { Souci = "réglée par sa mémoire intégrée" };
        var e = new EtatSouris { Id = Texte(a, "id"), Prefixe = Texte(a, "slotPrefix") };
        var possibles = Sources.Demander(socket, "/report_rate/" + e.Id + "/report_rate_list");
        var actuelle = Sources.Demander(socket, "/report_rate/" + e.Id + "/report_rate");
        var sansFil = Nombres(possibles, "wirelessRates");
        e.SansFil = Texte(a, "hasWirelessInterface") == "True" && sansFil.Length > 0;   // c'est la fréquence sans fil qui se règle, même quand le câble de charge est branché
        e.Frequences = e.SansFil ? sansFil : Nombres(possibles, "rates");
        e.Hz = Entier(actuelle, e.SansFil ? "wirelessRate" : "value");
        e.Dpi = Entier(Sources.Demander(socket, "/mouse/" + e.Id + "/dpi"), "dpi");
        var infos = Objet(Sources.Demander(socket, "/mouse/" + e.Id + "/info"), "dpiInfo");
        var zones = Objet(Objet(infos, "ranges"), "rangesX");
        e.Zones = zones != null ? zones.Values.Select(Zone).ToList()
            : Objet(infos, "range") != null ? new List<int[]> { Zone(Objet(infos, "range")) }
            : Nombres(Objet(infos, "values"), "valuesX").Concat(Nombres(Objet(infos, "levels"), "levels")).Select(d => new[] { d, d, 1 }).ToList();
        return e;
    }
    static int[] Zone(object z) { return new[] { Entier(z, "min"), Entier(z, "max"), Entier(z, "steps") }; }

    static IDictionary<string, object> Carte(ClientWebSocket socket, string id)
    {
        return Sources.Demander(socket, "/card", "GET", new Dictionary<string, object> { { "@type", "type.googleapis.com/logi.protocol.cards.Card.Id" }, { "id", id } });
    }

    // Le préréglage de sensibilité du profil G HUB actif, celui que montre G HUB.
    static IDictionary<string, object> Prereglage(ClientWebSocket socket, string prefixe)
    {
        var actif = Texte(Sources.Demander(socket, "/profile/active"), "id");
        var profil = Liste(Sources.Demander(socket, "/profiles"), "profiles").FirstOrDefault(p => Texte(p, "id") == actif);
        var place = Liste(profil, "assignments").FirstOrDefault(x => Texte(x, "slotId") == prefixe + "_mouse_sensitivity");
        var carte = Texte(place, "cardId");
        var id = carte.Length == 0 ? "" : Texte(Objet(Carte(socket, carte), "mouseSensitivity"), "presetId");
        return id.Length == 0 ? null : Carte(socket, id);
    }

    // Change le niveau de DPI en cours dans un préréglage, et lui seul. Faux si aucune case ne correspond. Un niveau déjà dans la liste est seulement choisi : les autres restent.
    public static bool ChangerDpi(IDictionary<string, object> reglages, int avant, int niveau, int dpi)
    {
        var table = Objet(reglages, "advancedDpiTable");
        var cases = Objet(table, "entries");
        if (cases != null)
        {
            var libres = cases.Where(c => Texte(c.Value, "disabled") != "True").ToList();
            var la = libres.Where(c => c.Key == niveau.ToString(CultureInfo.InvariantCulture) && Entier(c.Value, "dpi") == avant).Concat(libres.Where(c => c.Key == Texte(table, "defaultIndex"))).Select(c => c.Value as IDictionary<string, object>).FirstOrDefault();
            if (la == null) return false;
            foreach (var champ in new[] { "dpi", "dpiX", "dpiY" }) if (la.ContainsKey(champ) && la[champ] != null) la[champ] = dpi;
            return true;
        }
        table = Objet(reglages, "dpiTable");   // souris plus anciennes : une simple liste
        var niveaux = Nombres(table, "levels");
        if (!niveaux.Contains(avant)) return false;
        if (!niveaux.Contains(dpi)) table["levels"] = niveaux.Select(d => d == avant ? dpi : d).Distinct().OrderBy(d => d).ToArray();
        foreach (var champ in new[] { "defaultDpi", "shiftDpi", "activeDpi" }) if (table.ContainsKey(champ) && Entier(table, champ) == avant) table[champ] = dpi;
        return true;
    }

    static bool Attendre(ClientWebSocket socket, string chemin, string champ, int voulu)
    {
        for (int i = 0; i < 12; i++) { if (Entier(Sources.Demander(socket, chemin), champ) == voulu) return true; Thread.Sleep(80); }
        return false;
    }

    // Lève une erreur dont le message peut être montré tel quel.
    public static void Regler(EtatSouris e, bool dpi, int valeur)
    {
        Avec(socket =>
        {
            var chemin = dpi ? "/mouse/" + e.Id + "/dpi" : "/report_rate/" + e.Id + "/report_rate";
            var champ = dpi ? "dpi" : e.SansFil ? "wirelessRate" : "value";
            var actuel = Sources.Demander(socket, chemin);
            int avant = Entier(actuel, champ), niveau = Entier(actuel, "dpiIndex");
            if (avant == valeur) return true;
            var carte = Prereglage(socket, e.Prefixe);
            var reglages = Objet(carte, "mouseSettings");
            bool modifiable = reglages != null && Texte(carte, "readOnly") != "True";
            if (dpi)
            {
                var intacte = Carte(socket, Texte(carte, "id"));
                if (!modifiable || !ChangerDpi(reglages, avant, niveau, valeur)) throw new InvalidOperationException("Ton préréglage G HUB n'est pas modifiable : change les DPI dans G HUB.");
                Sources.Demander(socket, "/card", "SET", carte);
                if (Attendre(socket, chemin, champ, valeur)) return true;
                Sources.Demander(socket, "/card", "SET", intacte);   // rien ne reste à moitié
            }
            else
            {
                var frequence = Objet(reglages, "reportRate");
                if (modifiable && frequence != null) { frequence[champ] = valeur; Sources.Demander(socket, "/card", "SET", carte); if (Attendre(socket, chemin, champ, valeur)) return true; }
                // G HUB n'a pas suivi le préréglage : on demande directement à la souris.
                actuel["deviceId"] = e.Id; actuel[champ] = valeur;
                Sources.Demander(socket, chemin, "SET", actuel);
                if (Attendre(socket, chemin, champ, valeur)) return true;
            }
            throw new InvalidOperationException("La souris est restée à " + avant + (dpi ? " DPI." : " Hz."));
        });
    }
}

// Un menu aux couleurs de la barre des tâches de Windows, clair ou sombre.
class Rendu : ToolStripProfessionalRenderer
{
    public readonly Color Fond, Survol, Texte, Gris, Trait;
    public Rendu(bool clair)
    {
        RoundedEdges = false;
        Fond = clair ? Color.FromArgb(249, 249, 249) : Color.FromArgb(44, 44, 44);
        Survol = clair ? Color.FromArgb(233, 233, 233) : Color.FromArgb(62, 62, 62);
        Texte = clair ? Color.FromArgb(26, 26, 26) : Color.White;
        Gris = clair ? Color.FromArgb(110, 110, 110) : Color.FromArgb(160, 160, 160);
        Trait = clair ? Color.FromArgb(222, 222, 222) : Color.FromArgb(68, 68, 68);
    }
    protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e) { using (var b = new SolidBrush(Fond)) e.Graphics.FillRectangle(b, e.AffectedBounds); }
    protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e) { using (var p = new Pen(Trait)) e.Graphics.DrawRectangle(p, 0, 0, e.ToolStrip.Width - 1, e.ToolStrip.Height - 1); }
    protected override void OnRenderImageMargin(ToolStripRenderEventArgs e) { }
    protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
    {
        if (!e.Item.Enabled || !e.Item.Selected && !((ToolStripMenuItem)e.Item).DropDown.Visible) return;
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        using (var forme = new GraphicsPath())
        using (var b = new SolidBrush(Survol))
        {
            float g = 4, h = 1, l = e.Item.Width - 9, t = e.Item.Height - 3, r = 8;
            forme.AddArc(g, h, r, r, 180, 90); forme.AddArc(g + l - r, h, r, r, 270, 90); forme.AddArc(g + l - r, h + t - r, r, r, 0, 90); forme.AddArc(g, h + t - r, r, r, 90, 90);
            forme.CloseFigure();
            e.Graphics.FillPath(b, forme);
        }
    }
    protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e) { using (var p = new Pen(Trait)) e.Graphics.DrawLine(p, 0, e.Item.Height / 2, e.Item.Width, e.Item.Height / 2); }
    protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e) { TextRenderer.DrawText(e.Graphics, e.Text, e.TextFont, new Rectangle(e.TextRectangle.X, 0, e.TextRectangle.Width, e.Item.Height - 1), e.Item.Enabled ? Texte : Gris, e.TextFormat | TextFormatFlags.VerticalCenter); }
    protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e) { e.ArrowColor = e.Item.Enabled ? Texte : Gris; base.OnRenderArrow(e); }
    protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
    {
        using (var police = new Font("Segoe MDL2 Assets", 8.5f))
            TextRenderer.DrawText(e.Graphics, "\uE73E", police, new Rectangle(0, 0, e.Item.ContentRectangle.X + e.ImageRectangle.Right + 6, e.Item.Height), Texte, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
    }
}

class Raccourcis
{
    readonly string donnees, etatJeu;
    readonly Action ouvrir;                       // ouvre l'application, ou la ramène devant
    readonly Action<string, string> annoncer;
    public readonly ContextMenuStrip Menu = new ContextMenuStrip { ShowImageMargin = false, ShowCheckMargin = true, Font = new Font("Segoe UI", 9.5f), Padding = new Padding(2, 5, 2, 5) };
    readonly ToolStripMenuItem jeu, bureau, hz, dpi;
    EtatSouris souris;                            // null : pas encore lue
    DateTime lue = DateTime.MinValue;
    int lecture;                                  // 1 pendant qu'une lecture ou un réglage est en cours

    public Raccourcis(string dossierDonnees, Action ouvrirApplication, Action<string, string> annonce, Action quitter)
    {
        donnees = dossierDonnees; ouvrir = ouvrirApplication; annoncer = annonce;
        etatJeu = Path.GetFullPath(Path.Combine(donnees, @"..\..\etat.json"));   // écrit par ModeJeu.ps1 tant que le mode Jeu est actif
        var titre = Ajouter(Langue.Dire("Ouvrir Opti Monor"), delegate { ouvrir(); });
        titre.Font = new Font(Menu.Font, FontStyle.Bold);
        Menu.Items.Add(new ToolStripSeparator());
        bureau = Ajouter(Langue.Dire("Mode Bureautique"), delegate { Demander("Bureau"); });
        jeu = Ajouter(Langue.Dire("Mode Jeu"), delegate { Demander("Jeu"); });
        Menu.Items.Add(new ToolStripSeparator());
        hz = Ajouter(Langue.Dire("Souris"), null);
        dpi = Ajouter("DPI", null);
        Menu.Items.Add(new ToolStripSeparator());
        Ajouter(Langue.Dire("Rechercher les mises à jour"), delegate { Demander("MisesAJour"); });
        Ajouter(Langue.Dire("Régler cette icône"), delegate { Demander("Icone"); });
        Menu.Items.Add(new ToolStripSeparator());
        Ajouter(Langue.Dire("Quitter Opti Monor"), delegate { quitter(); });
        Arrondir(Menu); Arrondir(hz.DropDown); Arrondir(dpi.DropDown);
        Menu.Opening += delegate { Preparer(Clair()); };
        var force = Menu.Handle;   // créée ici, sur le fil des fenêtres : les lectures y renvoient leur résultat
        Peindre(false);
    }

    ToolStripMenuItem Ajouter(string texte, EventHandler clic)
    {
        var m = new ToolStripMenuItem(texte) { Padding = new Padding(0, 4, 0, 4) };
        if (clic != null) m.Click += clic;
        Menu.Items.Add(m);
        return m;
    }

    static bool Clair() { return Convert.ToInt32(Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0) ?? 0) != 0; }

    public void Preparer(bool clair)
    {
        var rendu = new Rendu(clair);
        foreach (var m in new ToolStripDropDown[] { Menu, hz.DropDown, dpi.DropDown }) { m.Renderer = rendu; m.BackColor = rendu.Fond; m.Font = Menu.Font; }
        bool enJeu = EnJeu(etatJeu, Demarrage());
        jeu.Checked = enJeu; bureau.Checked = !enJeu;
        var noms = Profils(Path.Combine(donnees, "profils.json"));
        jeu.Text = Nommer(Langue.Dire("Mode Jeu"), noms[0], "Jeu;Gaming"); bureau.Text = Nommer(Langue.Dire("Mode Bureautique"), noms[1], "Bureautique;Desktop");
        Peindre(false);
        Relire(2);
    }
    // Le profil choisi, s'il porte un autre nom que son mode (dans chaque langue). « & » soulignerait la lettre suivante.
    public static string Nommer(string mode, string profil, string ordinaires) { return string.IsNullOrEmpty(profil) || ordinaires.Split(';').Contains(profil) ? mode : mode + (Langue.Traduite ? ": " : " : ") + profil.Replace("&", "&&"); }

    // Le profil choisi pour chaque mode : Jeu, puis Bureautique.
    public static string[] Profils(string fichier)
    {
        var noms = new[] { "", "" };
        try
        {
            var o = new JavaScriptSerializer { MaxJsonLength = 16 * 1024 * 1024 }.DeserializeObject(File.ReadAllText(fichier)) as IDictionary<string, object>;
            var choix = Sources.Objet(o, "Choix");
            foreach (var p in ((IEnumerable)o["Liste"]).OfType<IDictionary<string, object>>())
                for (int i = 0; i < 2; i++) if (Sources.Texte(p, "Id").Length > 0 && Sources.Texte(p, "Id") == Sources.Texte(choix, i == 0 ? "Jeu" : "Bureau")) noms[i] = Sources.Texte(p, "Nom");
        }
        catch (Exception) { }   // pas encore de profil, ou fichier en cours d'écriture
        return noms;
    }

    static DateTime Demarrage() { return DateTime.UtcNow.AddMilliseconds(-(double)GetTickCount64()); }

    // Comme Read-Etat dans ModeJeu.ps1 : un état d'avant le dernier démarrage du PC ne compte plus.
    public static bool EnJeu(string fichier, DateTime demarrage)
    {
        try
        {
            if (!File.Exists(fichier)) return false;
            var o = new JavaScriptSerializer { MaxJsonLength = 16 * 1024 * 1024 }.DeserializeObject(File.ReadAllText(fichier)) as IDictionary<string, object>;
            var date = DateTime.Parse(Sources.Texte(o, "Demarrage"), CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind).ToUniversalTime();
            return Math.Abs((demarrage - date).TotalMinutes) < 5;
        }
        catch (Exception) { return false; }
    }

    // Le texte montré au survol, et la souris lue d'avance : le menu s'ouvrira avec les bonnes valeurs.
    public string Survol() { return Langue.Dire(EnJeu(etatJeu, Demarrage()) ? "Opti Monor, mode Jeu" : "Opti Monor, mode Bureautique"); }

    // Lit la souris sans bloquer, si la dernière lecture a plus de $secondes.
    public void Relire(int secondes)
    {
        if ((DateTime.UtcNow - lue).TotalSeconds < secondes || Interlocked.Exchange(ref lecture, 1) == 1) return;
        ThreadPool.QueueUserWorkItem(delegate { var s = SourisGHub.Lire(); Finir(s, null); });
    }
    void Finir(EtatSouris s, string[] annonce)
    {
        Interlocked.Exchange(ref lecture, 0);
        try { Menu.BeginInvoke((MethodInvoker)delegate { lue = DateTime.UtcNow; Montrer(s); if (annonce != null) annoncer(annonce[0], annonce[1]); }); }
        catch (InvalidOperationException) { }   // le programme se ferme
    }

    public void Montrer(EtatSouris s) { bool change = souris == null || souris.Signature() != s.Signature(); souris = s; Peindre(change); }

    // Les deux sous-menus de la souris. Rebâtis seulement quand ses valeurs ont changé : l'un d'eux est peut-être ouvert.
    void Peindre(bool change)
    {
        bool prete = souris != null && souris.Souci.Length == 0;
        hz.Text = souris == null ? Langue.Dire("Souris : lecture...") : Langue.Dire("Souris : %1", prete ? souris.Hz + " Hz" : Langue.Lire(souris.Souci));
        dpi.Text = prete ? Langue.Dire("DPI : %1", souris.Dpi) : "DPI";
        hz.Enabled = prete && souris.Frequences.Length > 0;
        dpi.Available = prete && souris.Dpi > 0;
        if (!change) return;
        Remplir(hz, prete ? souris.Frequences : new int[0], prete ? souris.Hz : 0, " Hz", false);
        Remplir(dpi, prete ? souris.ChoixDpi() : new int[0], prete ? souris.Dpi : 0, " DPI", true);
    }
    void Remplir(ToolStripMenuItem parent, int[] valeurs, int actuelle, string unite, bool sensibilite)
    {
        foreach (var ancien in parent.DropDownItems.Cast<ToolStripItem>().ToList()) ancien.Dispose();
        foreach (var v in valeurs)
        {
            int valeur = v;
            var m = new ToolStripMenuItem(v + unite) { Checked = v == actuelle, Padding = new Padding(0, 3, 0, 3) };
            m.Click += delegate { Regler(sensibilite, valeur); };
            parent.DropDownItems.Add(m);
        }
    }

    void Regler(bool sensibilite, int valeur)
    {
        var s = souris;
        int avant = sensibilite ? s.Dpi : s.Hz;
        if (avant == valeur || Interlocked.Exchange(ref lecture, 1) == 1) return;
        string unite = sensibilite ? " DPI" : " Hz";
        ThreadPool.QueueUserWorkItem(delegate
        {
            string[] annonce;
            try { SourisGHub.Regler(s, sensibilite, valeur); annonce = new[] { Langue.Dire("Souris : %1", avant + unite + " → " + valeur + unite), Langue.Dire("Jusqu'au prochain changement de profil. Pour le garder, règle-le dans l'onglet Souris.") }; }
            catch (Exception e) { annonce = new[] { Langue.Dire("La souris n'a pas changé"), Langue.Lire(e.GetBaseException().Message) }; }
            Finir(SourisGHub.Lire(), annonce);
        });
    }

    // L'application lit cette demande en s'ouvrant, ou dans la seconde si elle l'est déjà.
    public void Demander(string action)
    {
        try
        {
            var fichier = Path.Combine(donnees, "raccourci.json");
            File.WriteAllText(fichier + ".tmp", new JavaScriptSerializer().Serialize(new Dictionary<string, object> { { "Action", action } }), new UTF8Encoding(false));
            File.Delete(fichier);
            File.Move(fichier + ".tmp", fichier);
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        ouvrir();
    }

    // Coins arrondis de Windows 11. Sans effet sur Windows 10.
    public static void Arrondir(ToolStripDropDown m)
    {
        EventHandler poser = delegate { int rond = 2; DwmSetWindowAttribute(m.Handle, 33, ref rond, 4); };
        m.HandleCreated += poser;
    }
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr f, int attribut, ref int valeur, int taille);
    [DllImport("kernel32.dll")] static extern ulong GetTickCount64();
}
