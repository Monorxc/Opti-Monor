// La langue de l'application. Les textes sont écrits en français dans le code : en français, rien n'est lu ni changé.
// Dans une autre langue, Langues\<code>.tsv donne la traduction de chaque texte, une par ligne, et les scripts sont traduits en mémoire au chargement (Chargeur.cs) :
//   français <tabulation> traduction <tabulation> places
// %1, %2... : ce qui change dans le texte (un nom, un nombre), dans l'ordre du français ; la traduction peut les déplacer. ⏎ : retour à la ligne.
// Places : pour un mot seul, qui sert peut-être aussi de repère dans le code, où le traduire : « Valider= » (valeur d'une table), « New-Bouton »
// (argument d'une commande), « fn Format-Duree » (écrit dans cette fonction), « xaml » (la fenêtre). Vide : partout.
// Les scripts lancés à part, et ce qu'ils enregistrent, restent en français : Lire les traduit quand l'application les affiche.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

public static class Langue
{
    // Une table entière, remplacée d'un coup : un autre fil peut lire pendant un changement de langue.
    sealed class Table
    {
        public readonly Dictionary<string, string> Textes = new Dictionary<string, string>(StringComparer.Ordinal);   // français -> traduction
        public readonly Dictionary<string, string> Places = new Dictionary<string, string>(StringComparer.Ordinal);   // place, tabulation, français -> traduction
        public readonly HashSet<string> Seuls = new HashSet<string>(StringComparer.Ordinal);                          // les textes qui dépendent de leur place
        public readonly Lazy<List<Motif>> Motifs;                                                                     // les textes à trous, pour Lire
        public Table() { Motifs = new Lazy<List<Motif>>(() => Preparer(Textes)); }
    }
    static volatile Table table;                 // rien : l'application est en français

    public static string Code = "fr";
    public static bool WindowsFrancais = CultureInfo.InstalledUICulture.TwoLetterISOLanguageName == "fr" || CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "fr";
    public static bool Traduite { get { return table != null; } }

    static string Fichier(string dossier) { return Path.Combine(dossier, @"Application\Donnees\langue.txt"); }

    // Ce que la personne a choisi : « fr », « en », ou rien pour suivre Windows.
    public static string Voulue(string dossier)
    {
        try { var lu = File.ReadAllText(Fichier(dossier)).Trim().ToLowerInvariant(); return lu == "fr" || lu == "en" ? lu : ""; }
        catch (Exception) { return ""; }
    }
    public static void Garder(string dossier, string code)
    {
        var fichier = Fichier(dossier);
        Directory.CreateDirectory(Path.GetDirectoryName(fichier));
        File.WriteAllText(fichier, string.IsNullOrEmpty(code) ? "windows" : code);   // écrit aussi, pour que Reprendre ne choisisse pas à la place de la personne
    }

    // Un dossier d'avant la 1.11, mis à jour à la main : l'application y était en français, elle le reste. On le voit à ses profils, qui ne disent pas leur langue.
    public static void Reprendre(string dossier)
    {
        try
        {
            if (WindowsFrancais || File.Exists(Fichier(dossier))) return;
            var profils = File.ReadAllText(Path.Combine(dossier, @"Application\Donnees\profils.json"));
            if (profils.Contains("\"Liste\"") && !profils.Contains("\"Langue\"")) Garder(dossier, "fr");
        }
        catch (Exception) { }   // pas de profils : l'application n'a jamais servi ici
    }

    // La langue à la prochaine ouverture. Un Windows qui n'est pas en français : anglais.
    public static string Prevue(string dossier)
    {
        var code = Voulue(dossier);
        return code != "" ? code : WindowsFrancais ? "fr" : "en";
    }

    // Au départ d'un programme. Les nombres et les mois s'écrivent dans la même langue que le reste.
    public static void Choisir(string dossier)
    {
        Charger(dossier, Prevue(dossier));
        if (CultureInfo.CurrentCulture.TwoLetterISOLanguageName == Code) return;
        CultureInfo.DefaultThreadCurrentCulture = Thread.CurrentThread.CurrentCulture = CultureInfo.GetCultureInfo(Code == "en" ? "en-GB" : "fr-FR");
    }

    // Un programme déjà ouvert : vrai si le choix vient de changer.
    static DateTime vu = DateTime.MaxValue;
    public static bool Suivre(string dossier)
    {
        var date = File.GetLastWriteTimeUtc(Fichier(dossier)); bool change = vu != DateTime.MaxValue && date != vu;
        vu = date;
        if (change) Choisir(dossier);
        return change;
    }

    public static void Charger(string dossier, string code)
    {
        Table neuve = null;
        if (code != "fr") try
        {
            var t = new Table();
            foreach (var ligne in File.ReadLines(Path.Combine(dossier, @"Application\Langues\" + code + ".tsv"), Encoding.UTF8))
            {
                var c = ligne.Split('\t');
                if (c.Length < 2 || c[0].Length == 0 || c[1].Length == 0) continue;
                var fr = c[0].Replace('⏎', '\n'); var autre = c[1].Replace('⏎', '\n');
                if (c.Length < 3 || c[2].Trim().Length == 0) { t.Textes[fr] = autre; continue; }
                foreach (var place in c[2].Split(',')) t.Places[place.Trim() + "\t" + fr] = autre;
                t.Seuls.Add(fr);
            }
            neuve = t;
        }
        catch (Exception) { }   // table absente : l'application s'ouvre en français
        table = neuve; Code = neuve == null ? "fr" : code;
    }

    // ------------------------------------------------------ Dans le code ------

    // La traduction d'un texte. $lirePlace n'est demandée que pour un mot qui en dépend. Rien : ce texte ne se traduit pas.
    public static string Texte(string francais, Func<string> lirePlace)
    {
        string t; var ici = table;
        if (ici == null) return null;
        if (ici.Seuls.Contains(francais) && ici.Places.TryGetValue(lirePlace() + "\t" + francais, out t)) return t;
        return ici.Textes.TryGetValue(francais, out t) ? t : null;
    }

    static readonly Regex Attributs = new Regex("(?<=[\\s.](?:Text|Content|ToolTip|Header|Title|Tag|Name|HelpText)=\")[^\"{][^\"]*(?=\")", RegexOptions.Compiled);
    public static string Xaml(string xaml)
    {
        if (table == null) return xaml;
        return Attributs.Replace(xaml, m =>
        {
            var t = Texte(m.Value.Replace("&#10;", "\n").Replace("&quot;", "\"").Replace("&lt;", "<").Replace("&gt;", ">").Replace("&amp;", "&"), () => "xaml");
            return t == null ? m.Value : t.Replace("&", "&amp;").Replace("<", "&lt;").Replace(">", "&gt;").Replace("\"", "&quot;").Replace("\n", "&#10;");
        });
    }

    // ------------------------------------------------- Ce qui est affiché ------

    // Un texte des programmes en C#, avec ses trous : Dire("Windows est resté à %1 Hz.", hz).
    public static string Dire(string francais, params object[] trous)
    {
        var t = Texte(francais, () => "cs") ?? francais;
        return trous.Length == 0 ? t : Trous.Replace(t, m => { int i = int.Parse(m.Groups[1].Value) - 1; return i < trous.Length ? Convert.ToString(trous[i], CultureInfo.CurrentCulture) : m.Value; });
    }
    public static readonly Regex Trous = new Regex("%(\\d+)", RegexOptions.Compiled);

    sealed class Motif { public string Repere, Donne; public Regex Cherche; public List<string> Dedans; }

    // Un message venu d'ailleurs, écrit en français : un programme lancé à part, ou ce qu'il a enregistré. Un mot seul y a la place « lu ».
    public static string Lire(string texte)
    {
        string t; var ici = table;
        if (ici == null || string.IsNullOrEmpty(texte)) return texte;
        if (ici.Textes.TryGetValue(texte, out t) || ici.Places.TryGetValue("lu\t" + texte, out t)) return t;
        var taille = Taille.Match(texte);
        if (taille.Success) return taille.Groups[1].Value.Replace(',', '.') + " " + taille.Groups[2].Value + "B";
        if (!Francais.IsMatch(texte)) return texte;
        t = LireSuite(texte); if (t != null) return t;
        foreach (var m in ici.Motifs.Value)
        {
            if (texte.IndexOf(m.Repere, StringComparison.Ordinal) < 0) continue;
            var lu = m.Cherche.Match(texte);
            if (lu.Success) return TrouOuDate.Replace(m.Donne, x => { int i = m.Dedans.IndexOf(x.Value); return i < 0 ? x.Value : LirePartie(lu.Groups[i + 1].Value); });
        }
        int deux = texte.IndexOf(" : ", StringComparison.Ordinal);   // « Discord : laissé ouvert » : un nom, puis ce qu'on en dit
        if (deux <= 0) return texte;
        string nom = texte.Substring(0, deux), dit = texte.Substring(deux + 3), nomLu = Lire(nom), ditLu = Lire(dit);
        return nomLu == nom && ditLu == dit ? texte : nomLu + ": " + ditLu;   // rien de nous là-dedans : on n'y touche pas
    }
    // Plusieurs messages à la suite, séparés par des virgules : chacun a sa traduction. Lus d'un bloc, le trou de l'un avalerait le début du suivant.
    static string LireSuite(string texte)
    {
        if (!texte.Contains(", ")) return null;
        var parties = texte.Split(new[] { ", " }, StringSplitOptions.None);
        for (int i = 0; i < parties.Length; i++) { var lu = Lire(parties[i]); if (lu == parties[i]) return null; parties[i] = lu; }
        return string.Join(", ", parties);
    }
    // Ce qui remplit un trou : un texte, ou plusieurs séparés par des virgules.
    static string LirePartie(string texte)
    {
        var lu = Lire(texte);
        return lu == texte && texte.Contains(", ") ? string.Join(", ", Array.ConvertAll(texte.Split(new[] { ", " }, StringSplitOptions.None), x => Lire(x))) : lu;
    }
    // Le contraire, pour enregistrer un nom qui doit être reconnu dans les deux langues. Il peut entourer un autre nom : « %1 (background service) ».
    public static string Origine(string texte)
    {
        var ici = table;
        if (ici == null || string.IsNullOrEmpty(texte)) return texte;
        foreach (var x in ici.Textes) if (x.Value == texte) return x.Key;
        string trouve = texte; int mieux = 5;
        foreach (var x in ici.Textes)
        {
            int i = x.Value.IndexOf("%1", StringComparison.Ordinal);
            if (i < 0 || x.Value.IndexOf('%', i + 1) >= 0 || x.Key.IndexOf("%1", StringComparison.Ordinal) < 0 || x.Value.Length - 2 <= mieux || texte.Length <= x.Value.Length - 2) continue;
            var fin = x.Value.Substring(i + 2);
            if (!texte.StartsWith(x.Value.Substring(0, i), StringComparison.Ordinal) || !texte.EndsWith(fin, StringComparison.Ordinal)) continue;
            mieux = x.Value.Length - 2; trouve = x.Key.Replace("%1", texte.Substring(i, texte.Length - fin.Length - i));
        }
        return trouve;
    }
    static readonly Regex Francais = new Regex("[éèêàçùûîôœ«»]|\\b(le|la|les|de|des|du|un|une|pas|est|sur|dans|pour|avec|sans|moins|aucun|aucune|et|en)\\b", RegexOptions.Compiled | RegexOptions.IgnoreCase);
    static readonly Regex Taille = new Regex("^(\\d[\\d\\s.,]*) ([KMGT])o$", RegexOptions.Compiled);
    static readonly Regex TrouOuDate = new Regex("%\\d+|\\{\\d+(?::[^}]*)?\\}", RegexOptions.Compiled);

    static List<Motif> Preparer(Dictionary<string, string> textes)
    {
        var liste = new List<Motif>();
        foreach (var x in textes)
        {
            var dedans = new List<string>(); foreach (Match m in TrouOuDate.Matches(x.Key)) dedans.Add(m.Value);
            if (dedans.Count == 0) continue;
            var repere = ""; int lettres = 0; var cherche = new StringBuilder("^"); var i = 0;
            foreach (var m in TrouOuDate.Split(x.Key))
            {
                // Un trou que la traduction n'a pas est une marque du pluriel ou du féminin. Plus long, c'est un autre texte : rien ne doit se perdre.
                if (i++ > 0) cherche.Append(x.Value.Contains(dedans[i - 2]) ? "(.*?)" : "(\\p{L}{0,5}?)");
                cherche.Append(Regex.Escape(m)); if (m.Length > repere.Length) repere = m; lettres += m.Trim().Length;
            }
            if (lettres >= (Francais.IsMatch(TrouOuDate.Replace(x.Key, " ")) ? 6 : 8)) liste.Add(new Motif { Repere = repere, Dedans = dedans, Donne = x.Value, Cherche = new Regex(cherche.Append('$').ToString(), RegexOptions.Singleline) });
        }
        liste.Sort((a, b) => b.Repere.Length - a.Repere.Length);   // le plus précis d'abord
        return liste;
    }
}
