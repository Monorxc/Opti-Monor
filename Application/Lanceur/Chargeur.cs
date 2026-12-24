// Prépare l'ouverture sur les autres cœurs du processeur, dès le départ de Opti Monor.exe : les scripts et les catalogues sont analysés,
// et ce que Windows met du temps à répondre est déjà demandé. Application.ps1 prend chaque morceau quand il en a besoin.
// Rien n'est obligatoire : ce qui manque, ou ce qui contient une erreur, est lu par PowerShell comme avant.
using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using System.Management.Automation;
using System.Management.Automation.Language;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Media.Imaging;

public static class Chargeur
{
    sealed class Analyse { public DateTime Date; public ScriptBlockAst Arbre; }

    static readonly ConcurrentDictionary<string, Task<Analyse>> analyses = new ConcurrentDictionary<string, Task<Analyse>>(StringComparer.OrdinalIgnoreCase);
    static Task<bool?> hyperviseur;
    static Window fenetre;
    static Task<BitmapSource> logo;

    public static void Commencer(string dossier)
    {
        Langue.Reprendre(dossier); Langue.Choisir(dossier);
        var application = Path.Combine(dossier, "Application");
        foreach (var f in Directory.GetFiles(application, "*.ps1"))
            if (!Path.GetFileName(f).StartsWith("Tests", StringComparison.OrdinalIgnoreCase)) Preparer(f);
        Preparer(Path.Combine(dossier, "ModeJeu.ps1"));
        Preparer(Path.Combine(dossier, "Config.psd1"));
        foreach (var nom in new[] { "Reglages", "Outils", "Applis", "Conseils", "Recherche" }) Preparer(Path.Combine(application, nom + ".psd1"));
        hyperviseur = Task.Run((Func<bool?>)LireHyperviseur);
        Task.Run((Action)ReveillerJson);
        logo = Task.Run(() => LireLogo(Path.Combine(application, @"Lanceur\Logo.png")));
    }

    static void Preparer(string fichier) { if (File.Exists(fichier)) analyses[fichier] = Task.Run(() => Analyser(fichier)); }

    static Analyse Analyser(string fichier)
    {
        Token[] mots; ParseError[] erreurs;
        var date = File.GetLastWriteTimeUtc(fichier);
        var arbre = Parser.ParseInput(File.ReadAllText(fichier), fichier, out mots, out erreurs);
        if (Langue.Traduite && erreurs.Length == 0 && !fichier.EndsWith("\\Config.psd1", StringComparison.OrdinalIgnoreCase))   // ses noms sont aussi lus par ModeJeu.ps1, lancé à part
        {
            var traduit = Traduire(arbre);
            if (traduit != null)
            {
                ParseError[] fautes;
                var autre = Parser.ParseInput(traduit, fichier, out mots, out fautes);
                if (fautes.Length == 0) arbre = autre;   // une traduction mal écrite : ce script reste en français
            }
        }
        return new Analyse { Date = date, Arbre = erreurs.Length == 0 ? arbre : null };
    }

    // Un script prêt à être chargé, ou son chemin : PowerShell le lira et dira ce qui ne va pas. Un script préparé ne sert qu'une fois :
    // les PowerShell à part (Fluide.ps1) ont besoin du leur.
    public static object Script(string fichier)
    {
        Task<Analyse> t;
        try
        {
            if (analyses.TryRemove(fichier, out t) && t.Result.Arbre != null) return t.Result.Arbre.GetScriptBlock();
            if (Langue.Traduite) { var a = Analyser(fichier); if (a.Arbre != null) return a.Arbre.GetScriptBlock(); }
        }
        catch { }
        return fichier;
    }

    // ------------------------------------------------ Dans une autre langue ------

    // Le code du script avec ses textes traduits. Rien d'autre ne change.
    static string Traduire(ScriptBlockAst arbre)
    {
        var code = arbre.Extent.Text;
        var traduit = Traduire(arbre, code, arbre.Extent.StartOffset);
        return traduit == code ? null : traduit;
    }

    // Le code de $morceau. Un texte à trous contient du code, qui contient peut-être d'autres textes.
    static string Traduire(Ast morceau, string code, int debut)
    {
        var trouves = new Textes(morceau); morceau.Visit(trouves);
        var bas = morceau.Extent.StartOffset - debut; var haut = morceau.Extent.EndOffset - debut;
        if (trouves.Trouves.Count == 0) return code.Substring(bas, haut - bas);
        var s = new StringBuilder();
        foreach (var n in trouves.Trouves)
        {
            int a = n.Extent.StartOffset - debut, b = n.Extent.EndOffset - debut;
            if (a < bas) continue;
            var t = Ecrire(n, code, debut);
            if (t == null) continue;
            s.Append(code, bas, a - bas).Append(t); bas = b;
        }
        return s.Append(code, bas, haut - bas).ToString();
    }

    // Tous les textes d'un morceau de code, sans descendre dans ceux qui sont à trous.
    sealed class Textes : AstVisitor
    {
        public readonly List<ExpressionAst> Trouves = new List<ExpressionAst>();
        readonly Ast depart;
        public Textes(Ast morceau) { depart = morceau; }
        public override AstVisitAction VisitStringConstantExpression(StringConstantExpressionAst n) { if (n.StringConstantType != StringConstantType.BareWord) Trouves.Add(n); return AstVisitAction.Continue; }
        public override AstVisitAction VisitExpandableStringExpression(ExpandableStringExpressionAst n)
        {
            if (ReferenceEquals(n, depart)) return AstVisitAction.Continue;
            Trouves.Add(n); return AstVisitAction.SkipChildren;
        }
    }

    // Un texte tel qu'il est dans la table : « Fermé par %1. ». Rien d'écrit entre les trous : vide.
    public static string Modele(ExpressionAst n)
    {
        var fixe = n as StringConstantExpressionAst; if (fixe != null) return fixe.Value.Replace("\r\n", "\n");
        var t = (ExpandableStringExpressionAst)n; var brut = t.Extent.Text; int debut = t.Extent.StartOffset, i = 0;
        bool bloc = t.StringConstantType == StringConstantType.DoubleQuotedHereString;
        int bas = bloc ? brut.IndexOf('\n') + 1 : 1, haut = brut.Length - (bloc ? 2 : 1); if (bloc) { haut--; if (brut[haut - 1] == '\r') haut--; }
        var s = new StringBuilder();
        foreach (var trou in t.NestedExpressions)
        {
            s.Append(Clair(brut.Substring(bas, trou.Extent.StartOffset - debut - bas), bloc)).Append('%').Append(++i);
            bas = trou.Extent.EndOffset - debut;
        }
        return s.Append(Clair(brut.Substring(bas, haut - bas), bloc)).ToString();
    }
    static string Clair(string ecrit, bool bloc)
    {
        var s = new StringBuilder();
        for (int i = 0; i < ecrit.Length; i++)
        {
            char c = ecrit[i];
            if (c == '\r' && i + 1 < ecrit.Length && ecrit[i + 1] == '\n') continue;
            if (c == '`' && i + 1 < ecrit.Length) { c = ecrit[++i]; s.Append(c == 'n' ? '\n' : c == 'r' ? '\r' : c == 't' ? '\t' : c); continue; }
            if (c == '"' && !bloc) i++;   // doublé
            s.Append(c);
        }
        return s.ToString();
    }

    // Le même texte traduit, prêt à remplacer l'autre dans le code. Rien : il ne change pas.
    static string Ecrire(ExpressionAst n, string code, int debut)
    {
        var modele = Modele(n); var fixe = n as StringConstantExpressionAst; var troue = n as ExpandableStringExpressionAst;
        var genre = fixe != null ? fixe.StringConstantType : troue.StringConstantType;
        if (genre == StringConstantType.SingleQuotedHereString || genre == StringConstantType.DoubleQuotedHereString)
        {
            var bloc = Langue.Xaml(n.Extent.Text);   // un morceau de fenêtre
            return bloc == n.Extent.Text ? null : bloc;
        }
        var t = Langue.Texte(modele, () => Place(n));
        if (fixe != null) return t == null ? null : genre == StringConstantType.SingleQuoted ? "'" + SimplesQuotes.Replace(t, "$0$0") + "'" : "\"" + Protege(t, Imbrique(n)) + "\"";
        if (t == null)
        {
            // Pas de texte à lui, mais peut-être dans ses trous.
            var s = new StringBuilder(); int bas = n.Extent.StartOffset - debut;
            foreach (var trou in troue.NestedExpressions) { int a = trou.Extent.StartOffset - debut; s.Append(code, bas, a - bas).Append(Traduire(trou, code, debut)); bas = trou.Extent.EndOffset - debut; }
            var autre = s.Append(code, bas, n.Extent.EndOffset - debut - bas).ToString();
            return autre == n.Extent.Text ? null : autre;
        }
        var ecrit = new StringBuilder("\""); int fin = 0; var imbrique = Imbrique(n);
        foreach (Match m in Langue.Trous.Matches(t))
        {
            int i = int.Parse(m.Groups[1].Value) - 1;
            if (i >= troue.NestedExpressions.Count) return null;
            var dedans = Traduire(troue.NestedExpressions[i], code, debut);
            // « ${nom} » : la lettre qui suit dans la traduction ne fait pas partie du nom.
            if (dedans[0] == '$' && dedans.Length > 1 && dedans[1] != '(' && dedans[1] != '{') dedans = "${" + dedans.Substring(1) + "}";
            ecrit.Append(Protege(t.Substring(fin, m.Index - fin), imbrique)).Append(dedans); fin = m.Index + m.Length;
        }
        return ecrit.Append(Protege(t.Substring(fin), imbrique)).Append('"').ToString();
    }
    static readonly Regex SimplesQuotes = new Regex("['‘’‚‛]");   // PowerShell les prend toutes pour des guillemets
    static string Protege(string t, bool imbrique)
    {
        t = Regex.Replace(t, imbrique ? "[`$]" : "[`$\"“”„]", "`$0").Replace("\n", "`n").Replace("\r", "`r").Replace("\t", "`t");
        return imbrique ? Regex.Replace(t, "[\"“”„]", x => "$([char]" + (int)x.Value[0] + ")") : t;
    }
    // Dans le trou d'un autre texte, PowerShell ne comprend pas un guillemet protégé.
    static bool Imbrique(Ast n) { for (n = n.Parent; n != null; n = n.Parent) if (n is ExpandableStringExpressionAst) return true; return false; }

    // Où se trouve un mot seul : « Fermer= » dans une table, ou le nom de la commande qui le reçoit.
    public static string Place(Ast texte)
    {
        Ast dedans = texte;
        for (var p = texte.Parent; p != null; dedans = p, p = p.Parent)
        {
            var table = p as HashtableAst;
            if (table != null)
            {
                foreach (var x in table.KeyValuePairs) { if (ReferenceEquals(x.Item1, dedans)) return "CLE"; if (ReferenceEquals(x.Item2, dedans)) return x.Item1.Extent.Text.Trim('\'', '"') + "="; }
                return "";
            }
            var commande = p as CommandAst; if (commande != null) return commande.GetCommandName() ?? "";
            var calcul = p as BinaryExpressionAst; if (calcul != null && calcul.Operator != TokenKind.Plus && calcul.Operator != TokenKind.Format) return "op";
            var appel = p as InvokeMemberExpressionAst; if (appel != null) return "." + appel.Member.Extent.Text;
            var range = p as AssignmentStatementAst; if (range != null) return range.Left.Extent.Text + " =";
            var fonction = p as FunctionDefinitionAst; if (fonction != null) return "fn " + fonction.Name;
        }
        return "";
    }

    // Traduit ce que contient un objet lu dans un fichier écrit en français.
    public static object Objet(object o)
    {
        if (!Langue.Traduite || o == null) return o;
        var p = o as PSObject;
        if (p != null && !(p.BaseObject is PSCustomObject)) { o = p.BaseObject; p = null; }
        var s = o as string; if (s != null) return Langue.Lire(s);
        if (p != null)
        {
            foreach (var x in p.Properties) if (x.IsSettable && x.Value != null) { var v = Objet(x.Value); if (!ReferenceEquals(v, x.Value)) x.Value = v; }
            return p;
        }
        var table = o as IDictionary;
        if (table != null) { foreach (var cle in new ArrayList(table.Keys)) { var v = Objet(table[cle]); if (!ReferenceEquals(v, table[cle])) table[cle] = v; } return table; }
        var liste = o as IList;
        if (liste != null && !liste.IsReadOnly) for (int i = 0; i < liste.Count; i++) { var v = Objet(liste[i]); if (!ReferenceEquals(v, liste[i])) liste[i] = v; }
        return o;
    }

    // Le contenu d'un catalogue (.psd1). Des valeurs seulement : aucun code n'y est exécuté, comme avec Import-PowerShellDataFile.
    // Chaque appel donne une nouvelle copie. Un catalogue changé entre-temps (Config.psd1) est relu.
    public static Hashtable Donnees(string fichier)
    {
        fichier = Path.GetFullPath(fichier);
        Task<Analyse> t; Analyse a = null;
        try { if (analyses.TryGetValue(fichier, out t) && t.Result.Date == File.GetLastWriteTimeUtc(fichier)) a = t.Result; }
        catch { }
        if (a == null)
        {
            a = Analyser(fichier);
            analyses[fichier] = Task.FromResult(a);
        }
        var table = a.Arbre == null ? null : a.Arbre.Find(n => n is HashtableAst, false);
        if (table == null) throw new InvalidDataException(Langue.Dire("Le fichier %1 contient une erreur.", Path.GetFileName(fichier)));
        return (Hashtable)table.SafeGetValue();
    }

    // La fenêtre se lit ici pendant que PowerShell se prépare. En cas d'erreur, Application.ps1 la relit et explique.
    public static void LireFenetre(string dossier)
    {
        try { fenetre = (Window)XamlReader.Parse(Langue.Xaml(File.ReadAllText(Path.Combine(dossier, @"Application\Interface.xaml")))); }
        catch { }
    }
    public static Window Fenetre() { return fenetre; }

    // Le logo du menu étroit.
    public static BitmapSource Logo(string fichier)
    {
        try { if (logo != null) return logo.Result; }
        catch { }
        return LireLogo(fichier);
    }
    static BitmapSource LireLogo(string fichier)
    {
        var image = new BitmapImage();
        image.BeginInit(); image.CacheOption = BitmapCacheOption.OnLoad; image.UriSource = new Uri(fichier); image.EndInit();
        image.Freeze();   // lisible depuis la fenêtre, qui a son propre fil
        return image;
    }

    // Vrai si Windows tourne au-dessus d'un hyperviseur. Ne change pas sans redémarrer le PC. Rien : pas demandé, ou pas de réponse.
    public static bool? Hyperviseur()
    {
        try { return hyperviseur != null && hyperviseur.Wait(6000) ? hyperviseur.Result : null; }
        catch { return null; }
    }
    static bool? LireHyperviseur()
    {
        var options = new System.Management.EnumerationOptions { Timeout = TimeSpan.FromSeconds(5) };
        using (var question = new System.Management.ManagementObjectSearcher(new System.Management.ManagementScope(@"root\cimv2"), new System.Management.ObjectQuery("SELECT HypervisorPresent FROM Win32_ComputerSystem"), options))
        using (var reponses = question.Get())
            foreach (System.Management.ManagementObject r in reponses) return r["HypervisorPresent"] as bool?;
        return null;
    }

    // Le premier ConvertFrom-Json de PowerShell est lent : il est fait ici, pour rien, pendant que personne ne l'attend.
    static void ReveillerJson()
    {
        try
        {
            var utilitaires = Assembly.Load("Microsoft.PowerShell.Commands.Utility, Version=3.0.0.0, Culture=neutral, PublicKeyToken=31bf3856ad364e35");
            utilitaires.GetType("Microsoft.PowerShell.Commands.JsonObject").GetMethod("ConvertFromJson", new[] { typeof(string), typeof(ErrorRecord).MakeByRefType() }).Invoke(null, new object[] { "{\"a\":[1,{\"b\":true}]}", null });
        }
        catch { }
    }
}
