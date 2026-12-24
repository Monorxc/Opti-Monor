// Ce que l'application lit dans le registre de Windows : la valeur d'un réglage, le démarrage d'un service, l'état d'un réglage
// du catalogue, les cartes graphiques. Il lit seulement, il n'écrit jamais. Les changements restent dans Moteur.ps1.
// Compilé dans Opti Monor.exe ; Moteur.ps1 le compile lui-même quand il est relancé en administrateur.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Management.Automation;
using System.Reflection;
using System.Text.RegularExpressions;
using Microsoft.Win32;

public static class Lecteur
{
    // Le compte de la personne qui demande, quand l'autorisation passe par un autre : HKCU doit rester le sien.
    public static string Compte = "";

    static RegistryKey Ouvrir(string chemin)
    {
        try
        {
            if (chemin.StartsWith(@"HKLM:\", StringComparison.OrdinalIgnoreCase)) return Registry.LocalMachine.OpenSubKey(chemin.Substring(6));
            if (!chemin.StartsWith(@"HKCU:\", StringComparison.OrdinalIgnoreCase)) return null;
            return Compte.Length > 0 ? Registry.Users.OpenSubKey(Compte + @"\" + chemin.Substring(6)) : Registry.CurrentUser.OpenSubKey(chemin.Substring(6));
        }
        catch { return null; }   // clé protégée : comme absente
    }

    struct Lu { public bool Existe; public object Valeur; public string Type; }

    static Lu Lire(string chemin, string nom)
    {
        var lu = new Lu();
        using (var cle = Ouvrir(chemin))
        {
            if (cle == null) return lu;
            foreach (var n in cle.GetValueNames())
            {
                if (!string.Equals(n, nom, StringComparison.OrdinalIgnoreCase)) continue;
                lu.Existe = true; lu.Valeur = cle.GetValue(n); lu.Type = cle.GetValueKind(n).ToString();
                break;
            }
        }
        return lu;
    }

    static PSObject Objet(params object[] paires)
    {
        var o = new PSObject();
        for (var i = 0; i < paires.Length; i += 2) o.Properties.Add(new PSNoteProperty((string)paires[i], paires[i + 1]));
        return o;
    }

    public static PSObject Valeur(string chemin, string nom)
    {
        var lu = Lire(chemin, nom ?? "");
        return Objet("Existe", lu.Existe, "Valeur", lu.Valeur, "Type", lu.Type);
    }

    // Rien si le service n'existe pas sur ce PC.
    public static PSObject Service(string racine, string nom)
    {
        var start = Lire(racine + @"\" + nom, "Start");
        if (!start.Existe) return null;
        return Objet("Start", Convert.ToInt32(start.Valeur), "Differe", Convert.ToInt32(Lire(racine + @"\" + nom, "DelayedAutostart").Valeur ?? 0));
    }

    // ------------------------------------------------------ Tâches planifiées ------

    [ThreadStatic] static object planificateur;
    public static IDictionary FaussesTaches;   // les tests : chemin de la tâche -> activée ou non

    static object Appeler(object cible, string nom, BindingFlags genre, params object[] valeurs) { return cible.GetType().InvokeMember(nom, genre, null, cible, valeurs, CultureInfo.InvariantCulture); }

    // Vrai si la tâche est activée, faux si elle est désactivée, rien si elle n'existe pas sur ce PC.
    public static object Tache(string chemin)
    {
        if (FaussesTaches != null) return FaussesTaches[chemin];
        try
        {
            if (planificateur == null)
            {
                var service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
                Appeler(service, "Connect", BindingFlags.InvokeMethod, Type.Missing, Type.Missing, Type.Missing, Type.Missing);
                planificateur = service;
            }
            var coupe = chemin.LastIndexOf('\\');
            var dossier = Appeler(planificateur, "GetFolder", BindingFlags.InvokeMethod, coupe > 0 ? chemin.Substring(0, coupe) : @"\");
            var tache = Appeler(dossier, "GetTask", BindingFlags.InvokeMethod, chemin.Substring(coupe + 1));
            return Convert.ToBoolean(Appeler(tache, "Enabled", BindingFlags.GetProperty));
        }
        catch (Exception e)
        {
            var vraie = e.GetBaseException();
            if (!(vraie is FileNotFoundException) && !(vraie is DirectoryNotFoundException) && !(vraie is UnauthorizedAccessException)) planificateur = null;   // le planificateur a pu redémarrer
            return null;
        }
    }

    // ------------------------------------------------------ État d'un réglage ------

    // Comme -eq dans PowerShell : 1 vaut « 1 », et les majuscules ne comptent pas.
    static bool Egal(object a, object b) { return LanguagePrimitives.Equals(a, b, true, CultureInfo.InvariantCulture); }
    static string Texte(object o) { return o == null ? "" : LanguagePrimitives.ConvertTo<string>(o); }
    static bool Vrai(object o) { return LanguagePrimitives.IsTrue(o); }
    static object Nu(object o) { var p = o as PSObject; return p == null ? o : p.BaseObject; }

    // Une ligne seule ou une liste, comme @(...) dans PowerShell.
    static IEnumerable<IDictionary> Lignes(object o)
    {
        o = Nu(o);
        var une = o as IDictionary;
        if (une != null) { yield return une; yield break; }
        var plusieurs = o as IEnumerable;
        if (plusieurs == null || o is string) yield break;
        foreach (var e in plusieurs) { var d = Nu(e) as IDictionary; if (d != null) yield return d; }
    }

    static IEnumerable<string> Textes(object o)
    {
        o = Nu(o);
        var un = o as string;
        if (un != null) { yield return un; yield break; }
        var plusieurs = o as IEnumerable;
        if (plusieurs != null) foreach (var e in plusieurs) yield return Texte(e);
    }

    // Un réglage peut n'avoir de sens qu'avec un programme : Presence donne ses dossiers ou ses fichiers, un seul suffit.
    static bool Present(IDictionary reglage)
    {
        var demande = false;
        foreach (var p in Textes(reglage["Presence"]))
        {
            demande = true;
            var chemin = Environment.ExpandEnvironmentVariables(p);
            if (File.Exists(chemin) || Directory.Exists(chemin)) return true;
        }
        return !demande;
    }

    // Un autre réglage de Windows peut couper celui-ci, quelle que soit sa propre valeur.
    public static bool CoupeAilleurs(IDictionary reglage)
    {
        var c = Nu(reglage["CoupeSi"]) as IDictionary;
        if (c == null) return false;
        var v = Lire(Texte(c["Chemin"]), Texte(c["Nom"]));
        return v.Existe && Egal(v.Valeur, c["Valeur"]);
    }

    // Active, Desactive, Partiel, Inconnu, Absent (rien de tout ça sur ce PC), Verrouille, ou Hyperviseur : à demander à Windows.
    // demarrage : la dernière lecture de bcdedit, réservée aux administrateurs.
    public static string Etat(IDictionary reglage, IDictionary demarrage, string racineServices)
    {
        var garde = Nu(reglage["Garde"]) as IDictionary;
        if (garde != null)
        {
            var v = Lire(Texte(garde["Chemin"]), Texte(garde["Nom"]));
            if (v.Existe && !Regex.IsMatch(Texte(v.Valeur), Texte(garde["Accepte"]), RegexOptions.IgnoreCase)) return "Verrouille";
        }
        if (!Present(reglage)) return "Absent";
        if (CoupeAilleurs(reglage)) return "Desactive";
        if (Egal(reglage["Detection"], "Hyperviseur")) return "Hyperviseur";

        // Ce que « désactiver » écrirait, puis ce qui doit seulement ne pas gêner.
        int actifs = 0, coupes = 0, genes = 0;
        foreach (var c in Lignes(reglage["Registre"]))
        {
            var v = Lire(Texte(c["Chemin"]), Texte(c["Nom"]));
            if (Vrai(c["NettoyageSeul"])) { if (c.Contains("Gene") && v.Existe && Egal(v.Valeur, c["Gene"])) genes++; }
            else if (v.Existe ? Egal(v.Valeur, c["Desactive"]) : Vrai(c["AbsentCoupe"])) coupes++;
            else actifs++;
        }
        foreach (var s in Lignes(reglage["Services"]))
        {
            var start = Lire(racineServices + @"\" + Texte(s["Nom"]), "Start");
            if (!start.Existe) continue;
            var coupe = Convert.ToInt32(start.Valeur) == 4;
            if (Vrai(s["GarderActif"])) { if (coupe) genes++; }
            else if (coupe) coupes++;
            else actifs++;
        }
        foreach (var t in Textes(reglage["Taches"]))
        {
            var active = Tache(t);
            if (active == null) continue;
            if ((bool)active) actifs++; else coupes++;
        }
        foreach (var b in Lignes(reglage["Demarrage"]))
        {
            if (demarrage == null || demarrage.Count == 0) return "Inconnu";
            if (string.Equals(Texte(demarrage[b["Nom"]]), Texte(b["Desactive"]), StringComparison.OrdinalIgnoreCase)) coupes++; else actifs++;
        }

        if (actifs + coupes == 0) return "Absent";
        if (actifs > 0 && (coupes > 0 || genes > 0)) return "Partiel";
        return actifs > 0 ? "Active" : "Desactive";
    }

    // Le numéro que Windows se donne en s'installant, brouillé : le vrai n'est écrit nulle part.
    public static string IdentiteWindows()
    {
        var numero = Texte(Lire(@"HKLM:\SOFTWARE\Microsoft\Cryptography", "MachineGuid").Valeur);
        if (numero.Length == 0) throw new InvalidOperationException("Windows n'a pas donné son numéro.");
        return Brouille(numero);
    }

    // Pareil pour le compte ouvert.
    public static string IdentiteCompte()
    {
        using (var moi = System.Security.Principal.WindowsIdentity.GetCurrent()) return Brouille(moi.User.Value);
    }

    static string Brouille(string numero)
    {
        using (var sha = System.Security.Cryptography.SHA256.Create())
            return BitConverter.ToString(sha.ComputeHash(System.Text.Encoding.UTF8.GetBytes("Opti Monor " + numero)), 0, 8).Replace("-", "");
    }

    // ------------------------------------------------------ Cartes graphiques ------

    const string ClasseAffichage = @"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

    // La fiche que Windows garde pour chaque carte, retirée ou non : les noms sont ceux du registre.
    public static PSObject[] FichesCartes()
    {
        var fiches = new List<PSObject>();
        using (var classe = Registry.LocalMachine.OpenSubKey(ClasseAffichage))
        {
            if (classe == null) return fiches.ToArray();
            foreach (var nom in classe.GetSubKeyNames())
            {
                if (nom[0] != '0') continue;
                try
                {
                    using (var cle = classe.OpenSubKey(nom))
                    {
                        var fiche = new PSObject();
                        foreach (var v in cle.GetValueNames()) if (v.Length > 0) fiche.Properties.Add(new PSNoteProperty(v, cle.GetValue(v)));
                        fiche.Properties.Add(new PSNoteProperty("PSChildName", nom));
                        fiches.Add(fiche);
                    }
                }
                catch { }   // fiche protégée
            }
        }
        return fiches.ToArray();
    }

    // Les cartes qui affichent en ce moment : une liste que Windows refait à chaque démarrage.
    public static string[] CartesAffichees()
    {
        const string debut = @"\Registry\Machine\";
        var cartes = new List<string>();
        using (var liste = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DEVICEMAP\VIDEO"))
        {
            if (liste == null) return cartes.ToArray();
            foreach (var n in liste.GetValueNames())
            {
                var ou = Convert.ToString(liste.GetValue(n));
                if (!ou.EndsWith(@"\0000") || !ou.StartsWith(debut, StringComparison.OrdinalIgnoreCase)) continue;
                try
                {
                    using (var cle = Registry.LocalMachine.OpenSubKey(ou.Substring(debut.Length)))
                    {
                        var id = cle == null ? null : cle.GetValue("MatchingDeviceId") as string;
                        if (id != null) cartes.Add(id);
                    }
                }
                catch { }
            }
        }
        return cartes.ToArray();
    }
}
