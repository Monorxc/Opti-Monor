// Prépare l'ouverture sur les autres cœurs du processeur, dès le départ de Opti Monor.exe : les scripts et les catalogues sont analysés,
// et ce que Windows met du temps à répondre est déjà demandé. Application.ps1 prend chaque morceau quand il en a besoin.
// Rien n'est obligatoire : ce qui manque, ou ce qui contient une erreur, est lu par PowerShell comme avant.
using System;
using System.Collections;
using System.Collections.Concurrent;
using System.IO;
using System.Management.Automation;
using System.Management.Automation.Language;
using System.Reflection;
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
        return new Analyse { Date = date, Arbre = erreurs.Length == 0 ? arbre : null };
    }

    // Un script prêt à être chargé, ou son chemin : PowerShell le lira et dira ce qui ne va pas. Un script préparé ne sert qu'une fois :
    // les PowerShell à part (Fluide.ps1) ont besoin du leur.
    public static object Script(string fichier)
    {
        Task<Analyse> t;
        try { if (analyses.TryRemove(fichier, out t) && t.Result.Arbre != null) return t.Result.Arbre.GetScriptBlock(); }
        catch { }
        return fichier;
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
        if (table == null) throw new InvalidDataException("Le fichier " + Path.GetFileName(fichier) + " contient une erreur.");
        return (Hashtable)table.SafeGetValue();
    }

    // La fenêtre se lit ici pendant que PowerShell se prépare. En cas d'erreur, Application.ps1 la relit et explique.
    public static void LireFenetre(string dossier)
    {
        try { fenetre = (Window)XamlReader.Parse(File.ReadAllText(Path.Combine(dossier, @"Application\Interface.xaml"))); }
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
