// Voit quand un jeu s'ouvre et quand il se ferme, et demande à Opti Monor d'appliquer son profil. Fait partie de Batteries.exe.
// Ne regarde que le chemin du programme au premier plan, comme le Gestionnaire des tâches : rien n'est lu ni changé dans le jeu.
// Dans ..\Donnees :
//   automatique.json   écrit par l'application : { Jeux : [{ Nom, Motif, Profil }] }, dans l'ordre où les essayer
//   demande.json       écrit ici : { Sens : "Jeu" ou "Fin", Nom, Profil }. L'application s'en charge si elle est ouverte, sinon elle est lancée sans fenêtre
//   partie.json        écrit par l'application : le profil appliqué tout seul, à défaire quand le jeu se ferme
//   annonce.json       écrit par l'application : la notification à montrer
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using Microsoft.Win32;

class Jeu
{
    public string Nom = "", Profil = "";   // Profil : son Id, vide = celui choisi pour le mode Jeu, "aucun" = ne rien faire
    public Regex Motif;
}

// La décision seule, sans rien demander à Windows : les tests l'appellent directement.
class Veille
{
    const int Repit = 10;   // secondes sans aucun programme du jeu avant de le dire fermé : l'anti-triche ou un lanceur laisse souvent la place au vrai jeu
    public List<Jeu> Jeux = new List<Jeu>();
    public Jeu EnCours;
    public DateTime Vu;

    // « dossier\* » : tout ce qu'il contient. Une étoile au milieu : un seul dossier, quel que soit son nom.
    public static Regex Traduire(string motif)
    {
        bool tout = motif.EndsWith(@"\*");
        var m = Regex.Escape(tout ? motif.Substring(0, motif.Length - 1) : motif).Replace(@"\*", @"[^\\]+");
        return new Regex("^" + m + (tout ? "" : "$"), RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    }

    // Un jeu dont on ne connaît que le nom, après un redémarrage de ce programme : son motif, cherché aussi dans les bibliothèques entières.
    public Jeu Retrouver(string nom)
    {
        var j = Jeux.FirstOrDefault(x => x.Nom == nom && nom != "*");
        if (j != null) return j;
        var motifs = Jeux.Where(x => x.Nom == "*").Select(x => x.Motif + Regex.Escape(nom + @"\")).ToArray();
        return new Jeu { Nom = nom, Motif = motifs.Length == 0 ? null : new Regex(string.Join("|", motifs), RegexOptions.IgnoreCase | RegexOptions.CultureInvariant) };
    }

    // Nom « * » : une bibliothèque entière, où le jeu porte le nom de son dossier. Un jeu installé depuis la dernière ouverture de l'application est donc reconnu.
    public Jeu Reconnaitre(string chemin)
    {
        if (string.IsNullOrEmpty(chemin)) return null;
        var j = Jeux.FirstOrDefault(x => x.Motif.IsMatch(chemin));
        if (j == null || j.Nom != "*") return j;
        var debut = chemin.Substring(0, j.Motif.Match(chemin).Length);
        var suite = chemin.Substring(debut.Length).Split('\\')[0];
        return new Jeu { Nom = suite, Profil = j.Profil, Motif = Traduire(debut + suite + @"\*") };
    }

    // "Jeu" ou "Fin" quand il faut agir, sinon null. ouvert : un programme de ce jeu tourne-t-il encore ?
    public string Etape(string devant, Func<Jeu, bool> ouvert, DateTime maintenant, out Jeu jeu)
    {
        jeu = Reconnaitre(devant);
        if (jeu != null && jeu.Profil != "aucun")
        {
            Vu = maintenant;
            bool meme = EnCours != null && EnCours.Nom == jeu.Nom;
            EnCours = jeu;
            return meme ? null : "Jeu";
        }
        jeu = EnCours;
        if (jeu == null) return null;
        if (jeu.Motif != null && ouvert(jeu)) { Vu = maintenant; return null; }
        if ((maintenant - Vu).TotalSeconds < Repit) return null;
        EnCours = null;
        return "Fin";
    }
}

static class Jeux
{
    static readonly JavaScriptSerializer Json = new JavaScriptSerializer();
    static readonly Veille veille = new Veille();
    static readonly Dictionary<string, DateTime> inconnus = new Dictionary<string, DateTime>(StringComparer.OrdinalIgnoreCase);
    static string donnees, exe;
    static DateTime dateListe, depot;   // depot : quand la dernière demande a été laissée, si personne ne l'a encore prise
    static DateTime reprise;            // quand regarder à nouveau si un profil appliqué tout seul est resté en place
    static int retours;                 // retours demandés depuis le dernier jeu : de plus en plus espacés
    static uint dernier;                // le programme du jeu vu en dernier

    static string Fichier(string nom) { return Path.Combine(donnees, nom); }

    // actif : faux tant que l'option est coupée dans l'application.
    public static void Surveiller(string dossier, string application, Func<bool> actif)
    {
        donnees = dossier; exe = application;
        while (true)
        {
            try
            {
                if (actif())
                {
                    LireListe();
                    // Le PC a redémarré, ou tout n'a pas pu être remis (G HUB pas encore prêt) : partie.json est toujours là.
                    if (veille.EnCours == null && DateTime.UtcNow > reprise) { reprise = DateTime.UtcNow.AddMinutes(1); Reprendre(); }
                    Tour();
                }
                else veille.EnCours = null;   // remise en marche avec le jeu encore ouvert : son profil doit revenir
            }
            catch (Exception) { }
            Thread.Sleep(2000);
        }
    }

    static void Tour()
    {
        uint p;
        var devant = Devant(out p);
        if (devant != null && veille.Reconnaitre(devant) == null && ReconnuParWindows(devant))
            veille.Jeux.Add(new Jeu { Nom = NomDe(devant), Motif = Veille.Traduire(devant) });
        var j = devant == null ? null : veille.Reconnaitre(devant);
        if (j != null) dernier = p;
        Jeu jeu;
        var sens = veille.Etape(devant, EstOuvert, DateTime.UtcNow, out jeu);
        if (sens == "Jeu") retours = 0;
        if (sens == "Fin") reprise = DateTime.UtcNow.AddMinutes(Attente(retours++));
        if (sens != null) Demander(sens, jeu);
        else if (depot != DateTime.MinValue && (DateTime.UtcNow - depot).TotalSeconds > 15)
        {
            // Personne ne l'a prise. Fenêtre ouverte : elle est occupée et la prendra après. À deux, elles se contrediraient. Fermée entre-temps : à nous de la lancer.
            bool attend = File.Exists(Fichier("demande.json")), ouverte = FenetreOuverte();
            depot = attend && ouverte ? DateTime.UtcNow : DateTime.MinValue;
            if (attend && !ouverte) Lancer();
        }
    }

    // Minutes avant de redemander un retour qui n'a pas abouti : 1, 2, 4... et une heure au plus.
    public static int Attente(int retours) { return Math.Min(60, 1 << Math.Min(retours, 6)); }

    static void LireListe()
    {
        var fichier = Fichier("automatique.json");
        var date = File.Exists(fichier) ? File.GetLastWriteTimeUtc(fichier) : DateTime.MinValue;
        if (date == dateListe) return;
        veille.Jeux = date == DateTime.MinValue ? new List<Jeu>() : Lire(File.ReadAllText(fichier));
        inconnus.Clear();
        dateListe = date;
    }

    public static List<Jeu> Lire(string texte)
    {
        var liste = new List<Jeu>();
        var o = Json.DeserializeObject(texte) as IDictionary<string, object>;
        object jeux;
        if (o == null || !o.TryGetValue("Jeux", out jeux) || !(jeux is IEnumerable)) return liste;
        foreach (var x in ((IEnumerable)jeux).OfType<IDictionary<string, object>>())
        {
            object nom, motif, profil;
            if (x.TryGetValue("Nom", out nom) && x.TryGetValue("Motif", out motif) && nom is string && motif is string && ((string)motif).Length > 4)
                liste.Add(new Jeu { Nom = (string)nom, Motif = Veille.Traduire((string)motif), Profil = x.TryGetValue("Profil", out profil) ? profil as string ?? "" : "" });
        }
        return liste;
    }

    // Un profil appliqué tout seul est encore en place, et son jeu n'est plus suivi : il l'est à nouveau, et sa fermeture sera donc vue.
    static void Reprendre()
    {
        var fichier = Fichier("partie.json");
        if (!File.Exists(fichier)) return;
        object nom = null;
        try { var o = Json.DeserializeObject(File.ReadAllText(fichier)) as IDictionary<string, object>; if (o != null) o.TryGetValue("Nom", out nom); }
        catch (IOException) { return; }          // occupé : au prochain tour
        catch (Exception) { }
        if (string.IsNullOrEmpty(nom as string)) nom = "Le jeu";   // abîmé par un arrêt brusque du PC : il reste à remettre la Bureautique
        veille.EnCours = veille.Retrouver((string)nom);
        veille.Vu = DateTime.UtcNow;
    }

    static void Demander(string sens, Jeu jeu)
    {
        var fichier = Fichier("demande.json");
        File.WriteAllText(fichier + ".tmp", Json.Serialize(new Dictionary<string, object> { { "Sens", sens }, { "Nom", jeu.Nom }, { "Profil", jeu.Profil } }), new UTF8Encoding(false));
        File.Delete(fichier);
        File.Move(fichier + ".tmp", fichier);
        depot = DateTime.UtcNow;
        if (!FenetreOuverte()) Lancer();
    }
    static bool FenetreOuverte()
    {
        Mutex fenetre;
        try { if (!Mutex.TryOpenExisting("OptiMonor.Application", out fenetre)) return false; } catch (UnauthorizedAccessException) { return true; }   // ouverte en administrateur
        fenetre.Dispose(); return true;
    }
    static void Lancer() { if (File.Exists(exe)) Process.Start(new ProcessStartInfo(exe, "automatique") { UseShellExecute = false }); }

    // Titre et texte de la notification laissée par l'application, ou null.
    public static string[] Annonce(string dossier)
    {
        var fichier = Path.Combine(dossier, "annonce.json");
        if (!File.Exists(fichier)) return null;
        var o = Json.DeserializeObject(File.ReadAllText(fichier)) as IDictionary<string, object>;
        File.Delete(fichier);
        object titre, texte;
        return o != null && o.TryGetValue("Titre", out titre) && o.TryGetValue("Texte", out texte) && titre is string && texte is string ? new[] { (string)titre, (string)texte } : null;
    }

    // ---- Windows ----

    static string Devant(out uint p)
    {
        p = 0;
        var f = GetForegroundWindow();
        if (f == IntPtr.Zero) return null;
        GetWindowThreadProcessId(f, out p);
        return Chemin(p);
    }

    static string Chemin(uint p)
    {
        if (p == 0) return null;
        var h = OpenProcess(0x1000, false, p);   // le droit le plus faible : lire le nom du programme
        if (h == IntPtr.Zero) return null;
        try { var texte = new StringBuilder(1024); int taille = texte.Capacity; return QueryFullProcessImageName(h, 0, texte, ref taille) ? texte.ToString() : null; }
        finally { CloseHandle(h); }
    }

    static bool EstOuvert(Jeu jeu)
    {
        var c = Chemin(dernier);
        if (c != null && jeu.Motif.IsMatch(c)) return true;
        var tous = new uint[8192]; uint octets;
        if (!EnumProcesses(tous, (uint)tous.Length * 4, out octets)) return true;   // dans le doute, il est encore là
        for (int i = 0; i < octets / 4; i++) { c = Chemin(tous[i]); if (c != null && jeu.Motif.IsMatch(c)) { dernier = tous[i]; return true; } }
        return false;
    }

    // Un jeu qu'aucune liste ne connaît encore : Windows l'ajoute à la sienne dans la minute qui suit son ouverture.
    static bool ReconnuParWindows(string chemin)
    {
        DateTime vu;
        if (!inconnus.TryGetValue(chemin, out vu)) { inconnus[chemin] = vu = DateTime.UtcNow; }
        if ((DateTime.UtcNow - vu).TotalSeconds > 90) return false;
        using (var liste = Registry.CurrentUser.OpenSubKey(@"System\GameConfigStore\Children"))
        {
            if (liste == null) return false;
            foreach (var nom in liste.GetSubKeyNames())
                using (var cle = liste.OpenSubKey(nom))
                    if (cle != null && string.Equals(cle.GetValue("MatchedExeFullPath") as string, chemin, StringComparison.OrdinalIgnoreCase)) return true;
        }
        return false;
    }

    static string NomDe(string chemin)
    {
        var v = FileVersionInfo.GetVersionInfo(chemin);
        return string.IsNullOrWhiteSpace(v.ProductName) ? Path.GetFileNameWithoutExtension(chemin) : v.ProductName.Trim();
    }

    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr f, out uint p);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint droits, bool heritage, uint p);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int options, StringBuilder texte, ref int taille);
    [DllImport("psapi.dll")] static extern bool EnumProcesses([Out] uint[] tous, uint taille, out uint octets);
}
