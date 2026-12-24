// Batterie du casque sans fil RIG 800 (récepteur USB 3285:0A75). Compilé avec Batteries.cs.
// Son récepteur parle comme ceux de plusieurs casques Razer : le 24/12/2026, un vrai RIG a annoncé « allumé » et « éteint » avec exactement les mêmes octets.
// Messages décrits par github.com/leag/razer-barracuda, github.com/nightdevx/barracuda-x-battery et github.com/Sapd/HeadsetControl :
//   question   02 80 <longueur> <contrôle, 2 octets> puis 50 41 <groupe> <numéro> <contenu>
//   réponse    02 <longueur> puis une ou plusieurs trames 50 49 <groupe> <numéro> <heure, 4 octets> <longueur, 2 octets> <contenu>
//   accusé     une trame du groupe 01 : groupe de la question, 80 + son numéro, 00 si elle est acceptée
// Le niveau lui-même n'a pas encore été vu sur un vrai RIG. Rien n'est donc demandé sans l'accord de la personne (« Rig » dans batteries.json, après un
// essai dans l'onglet Batteries). Le récepteur est d'abord interrogé seul : s'il ne répond pas comme prévu, tout s'arrête là. Aucun réglage n'est changé.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

// Une conversation avec un appareil. Les tests la remplacent par un faux casque.
interface ILigne : IDisposable
{
    bool Envoyer(byte[] message);
    byte[] Recevoir(int attente);   // null : rien n'est arrivé
}

class LigneHid : ILigne
{
    readonly FileStream f;
    readonly int entree, sortie;
    byte[] tampon;
    Task<int> ecoute;   // gardée d'une attente à l'autre : un message en retard n'est pas perdu
    public LigneHid(FileStream f, int entree, int sortie) { this.f = f; this.entree = entree; this.sortie = sortie; }

    public bool Envoyer(byte[] message)
    {
        try
        {
            Array.Resize(ref message, sortie);
            var t = f.WriteAsync(message, 0, message.Length);
            t.ContinueWith(x => x.Exception);
            return t.Wait(1000);
        }
        catch (Exception) { return false; }   // débranché, ou message refusé par Windows
    }

    public byte[] Recevoir(int attente)
    {
        try
        {
            if (ecoute == null) { tampon = new byte[entree]; ecoute = f.ReadAsync(tampon, 0, entree); ecoute.ContinueWith(x => x.Exception); }
            if (!ecoute.Wait(attente)) return null;
            ecoute = null;
            return tampon;
        }
        catch (Exception) { ecoute = null; return null; }
    }

    public void Dispose() { f.Dispose(); }
}

class LectureRig
{
    public string Etat = "muet";   // absent, occupe, muet (le récepteur ne répond pas comme prévu), eteint, sans (pas de niveau), lu
    public int Pourcent, Tension;
    public bool Charge, Environ;   // Environ : estimé d'après la tension
}

class Rig
{
    const byte Recepteur = 0x0E, Casque = 0x08, Mesures = 0x06, Accuse = 0x01;   // les groupes de messages
    const byte Lien = 0xE6, Relie = 0xE3, Relais = 0xE1, Niveau = 0x21, Cable = 0x2A, Volts = 0x31;

    readonly ILigne ligne;
    readonly List<string> journal;
    readonly Stopwatch chrono = Stopwatch.StartNew();
    byte numero;
    bool controle = true, retour;

    public Rig(ILigne ligne, List<string> journal) { this.ligne = ligne; this.journal = journal; }

    // ------------------------------------------------------------- Messages ------

    public static int Controle(byte[] message)   // CRC-16/XMODEM, avec les deux octets de contrôle à zéro
    {
        int c = 0;
        foreach (var o in message) { c ^= o << 8; for (int i = 0; i < 8; i++) c = ((c & 0x8000) != 0 ? c << 1 ^ 0x1021 : c << 1) & 0xFFFF; }
        return c;
    }

    public static byte[] Message(byte[] demande, bool controle)
    {
        var m = new byte[64];
        m[0] = 2; m[1] = 0x80; m[2] = (byte)demande.Length;
        demande.CopyTo(m, 5);
        if (controle) { int c = Controle(m); m[3] = (byte)c; m[4] = (byte)(c >> 8); }
        return m;
    }

    // Un message peut porter plusieurs trames. Après la longueur annoncée, il reste des morceaux des messages d'avant.
    public static IEnumerable<byte[]> Trames(byte[] m)
    {
        if (m == null || m.Length < 2 || m[0] != 2) yield break;
        int fin = Math.Min(2 + m[1], m.Length);
        for (int i = 2; i + 10 <= fin;)
        {
            int suite = i + 10 + m[i + 8] + 256 * m[i + 9];
            if (m[i] != 0x50 || m[i + 1] != 0x49 || suite > fin) yield break;
            yield return m.Skip(i).Take(suite - i).ToArray();
            i = suite;
        }
    }

    void Noter(string sens, byte[] m, int n) { journal.Add(chrono.ElapsedMilliseconds.ToString().PadLeft(6) + " ms " + sens + " " + BitConverter.ToString(m, 0, Math.Min(n, m.Length)).Replace("-", " ")); }

    // La trame qui répond, ou null. Une question restée sans réponse est reposée : après un silence, le récepteur peut manquer la première.
    // Au bout de 3,5 secondes, plus rien n'est reposé, sauf le retour à l'état normal : la fenêtre n'attend pas une lecture plus de 8 secondes.
    byte[] Demander(byte groupe, byte[] contenu, Func<byte[], byte, bool> voulue, int essais, int attente)
    {
        for (int essai = 0; essai < essais; essai++)
        {
            if (essai > 0 && !retour && chrono.ElapsedMilliseconds > 3500) return null;
            byte n = numero = (byte)(numero % 127 + 1);
            var m = Message(new byte[] { 0x50, 0x41, groupe, n }.Concat(contenu).ToArray(), controle);
            Noter(">", m, 5 + m[2]);
            if (!ligne.Envoyer(m)) { journal.Add("          non envoyé"); return null; }
            for (var fin = DateTime.UtcNow.AddMilliseconds(attente); ;)
            {
                int reste = (int)(fin - DateTime.UtcNow).TotalMilliseconds;
                var recu = reste > 0 ? ligne.Recevoir(reste) : null;
                if (recu == null) break;
                Noter("<", recu, 2 + (recu.Length > 1 ? recu[1] : 0));
                var trame = Trames(recu).FirstOrDefault(t => voulue(t, n));
                if (trame != null) return trame;
            }
        }
        return null;
    }

    static bool EstAccuse(byte[] t, byte groupe, byte n) { return t.Length >= 13 && t[2] == Accuse && t[10] == groupe && t[11] == (0x80 | n); }

    // ------------------------------------------------------------- Questions ------

    // Au récepteur seul, qui répond lui-même : -1 il ne connaît pas la question, 0 casque éteint, 1 casque relié.
    int DemanderLien()
    {
        foreach (var avec in new[] { true, false })   // selon les récepteurs, les deux octets de contrôle sont remplis ou laissés à zéro
        {
            controle = avec;
            foreach (var quoi in new[] { Lien, Relie })
            {
                var t = Demander(Recepteur, new byte[] { 1, quoi }, (x, n) => x.Length >= 12 && x[2] == Recepteur && x[10] == quoi, 2, 300);
                if (t != null) return quoi == Lien ? ((t[11] & 8) != 0 ? 1 : 0) : t[11] == 1 ? 1 : 0;
            }
        }
        return -1;
    }

    // Le récepteur transmet les questions au casque, ou revient à son état normal.
    bool Relayer(bool oui)
    {
        var t = Demander(Recepteur, new byte[] { 2, Relais, (byte)(oui ? 1 : 0) }, (x, n) => EstAccuse(x, Recepteur, n), 3, 300);
        return t != null && t[12] == 0;
    }

    int DemanderValeur(byte quoi)
    {
        var t = Demander(Casque, new byte[] { 3, quoi, 0, 0 }, (x, n) => x.Length >= 14 && x[2] == Casque && x[10] == quoi && (x[11] == 1 || x[11] == 2) && x[12] == 1, 3, 600);
        return t == null ? -1 : t[13];
    }

    int DemanderTension()
    {
        var t = Demander(Mesures, new byte[] { 1, 0, Volts }, (x, n) => EstAccuse(x, Mesures, n), 3, 500);
        int mv = t != null && t.Length >= 15 && t[12] == 0 ? t[13] + 256 * t[14] : 0;
        return mv >= 2500 && mv <= 4500 ? mv : 0;
    }

    static readonly int[] Paliers = { 3300, 3680, 3740, 3780, 3810, 3840, 3890, 3945, 4000, 4075, 4150 };   // en millivolts : 0, 10 ... 100 %
    public static int Estimer(int mv)
    {
        if (mv <= Paliers[0]) return 0;
        for (int i = 1; i < Paliers.Length; i++) if (mv < Paliers[i]) return (i - 1) * 10 + (mv - Paliers[i - 1]) * 10 / (Paliers[i] - Paliers[i - 1]);
        return 100;
    }

    public LectureRig Lire()
    {
        var r = new LectureRig();
        while (ligne.Recevoir(0) != null) { }   // ce qui attendait déjà
        int lien = DemanderLien();
        if (lien < 1) { r.Etat = lien < 0 ? "muet" : "eteint"; return r; }
        int niveau = -1, cable = -1;
        try
        {
            if (!Relayer(true)) return r;
            niveau = DemanderValeur(Niveau);
            if (niveau >= 0) cable = DemanderValeur(Cable);
            r.Tension = DemanderTension();
        }
        finally { retour = true; Relayer(false); }   // quoi qu'il arrive, le récepteur est remis comme il était
        return Juger(r, niveau, cable);
    }

    // Un pourcentage que la tension contredit n'est pas cru : sur ce modèle, ce numéro voudrait dire autre chose. En charge, la tension monte et ne prouve rien.
    public static LectureRig Juger(LectureRig r, int niveau, int cable)
    {
        r.Charge = cable == 1 || cable == 2;
        bool croyable = niveau >= 0 && niveau <= 100 && (niveau > 0 || r.Charge) && (r.Tension == 0 || r.Charge || Math.Abs(Estimer(r.Tension) - niveau) <= 35);
        r.Etat = croyable || r.Tension > 0 ? "lu" : "sans";
        r.Environ = !croyable && r.Tension > 0;
        r.Pourcent = croyable ? niveau : r.Environ ? Math.Max(5, (Estimer(r.Tension) + 5) / 10 * 10) : 0;
        return r;
    }

    // ------------------------------------------------------- Le vrai casque ------

    public static bool EstLui(int vendeur, int produit) { return vendeur == 0x3285 && produit == 0x0A75; }

    const string SansNom = "Casque RIG", Marque = "RIG ";
    // Une mesure prise ici. Sans l'accord de la personne, l'ancienne n'est plus montrée non plus.
    public static bool EstSienne(Batterie b) { return b.Type == "casque" && b.Source == "Opti Monor" && (b.Nom == SansNom || b.Nom.StartsWith(Marque, StringComparison.OrdinalIgnoreCase)); }

    // $nom : celui que le récepteur se donne.
    public static LectureRig Interroger(List<string> journal, out string nom)
    {
        nom = SansNom;
        var h = Hid.Chercher(EstLui).FirstOrDefault(x => x.Page == 0xFF00 && x.Usage == 1 && x.Entree == 64 && x.Sortie == 64);
        if (h == null) return new LectureRig { Etat = "absent" };
        if (h.Nom.StartsWith(Marque, StringComparison.OrdinalIgnoreCase)) nom = h.Nom;
        using (var tour = Verrou.Partager("OptiMonor.Rig"))   // l'application et les logos ne lui parlent pas en même temps
        {
            bool aMoi;
            try { aMoi = tour.WaitOne(1500); } catch (AbandonedMutexException) { aMoi = true; }
            if (!aMoi) return new LectureRig { Etat = "occupe" };
            try
            {
                using (var l = h.Converser()) return l == null ? new LectureRig { Etat = "occupe" } : new Rig(l, journal).Lire();
            }
            finally { tour.ReleaseMutex(); }
        }
    }

    static readonly object verrou = new object();
    static Task tache;
    static DateTime prochaine;
    static Batterie derniere;

    public static bool Permis(string reglages)
    {
        try { return Sources.Texte(new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(reglages, Encoding.UTF8)), "Rig") == "True"; }
        catch (Exception) { return false; }
    }

    // La dernière mesure. La lecture se fait à côté, et on l'attend au plus « attente » millisecondes : toutes les 4 minutes, ou chaque minute s'il est éteint.
    public static List<Batterie> Batteries(string reglages, int attente)
    {
        Task t;
        lock (verrou)
        {
            if (!Permis(reglages)) { derniere = null; prochaine = DateTime.MinValue; return new List<Batterie>(); }
            if (tache == null || (tache.IsCompleted && DateTime.UtcNow >= prochaine)) { prochaine = DateTime.MaxValue; tache = Task.Run(() => Tour()); }
            t = tache;
        }
        t.Wait(attente);
        lock (verrou) return derniere == null ? new List<Batterie>() : new List<Batterie> { derniere.Copie() };
    }

    static void Tour()
    {
        Batterie b = null;
        try
        {
            string nom;
            var r = Interroger(new List<string>(), out nom);
            if (r.Etat == "occupe") lock (verrou) { prochaine = DateTime.UtcNow.AddMinutes(1); return; }   // déjà lu par l'autre programme : la dernière mesure reste
            if (r.Etat == "lu") b = new Batterie { Nom = nom, Type = "casque", Source = "Opti Monor", Pourcent = r.Pourcent, Charge = r.Charge, Environ = r.Environ };
        }
        catch (Exception) { }   // débranché pendant la lecture
        lock (verrou) { derniere = b; prochaine = DateTime.UtcNow.AddMinutes(b != null ? 4 : 1); }
    }

    // « Batteries.exe lire » s'arrête juste après : le récepteur ne doit pas être laissé au milieu d'une question.
    public static void Finir() { Task t; lock (verrou) t = tache; if (t != null) t.Wait(3000); }

    // « Batteries.exe rig » : un essai demandé par la personne. Tout ce qui est dit est gardé, pour comprendre s'il ne marche pas.
    public static string Essayer(string fichier)
    {
        var journal = new List<string>();
        string nom = ""; LectureRig r;
        try { r = Interroger(journal, out nom); } catch (Exception e) { r = new LectureRig(); journal.Add(e.Message); }
        var debut = new[] { "Essai de lecture de la batterie, casque RIG 3285:0A75, " + DateTime.Now.ToString("dd/MM/yyyy HH:mm"), "Résultat : " + r.Etat + ", " + r.Pourcent + " %, charge " + r.Charge + ", " + r.Tension + " mV, estimé " + r.Environ, "> question, < réponse", "" };
        try { File.WriteAllLines(fichier, debut.Concat(journal), new UTF8Encoding(true)); } catch (Exception) { }
        return string.Join("\t", r.Etat, r.Pourcent, r.Charge ? 1 : 0, r.Environ ? 1 : 0);
    }
}
