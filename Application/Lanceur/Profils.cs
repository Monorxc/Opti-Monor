// Met un profil lu sur le disque au format actuel, et crée un profil vide. Voir Profils.ps1, qui les enregistre et les applique.
// Compilé dans Opti Monor.exe.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Management.Automation;

public static class Profils
{
    const int NePasChanger = 0;   // une fréquence choisie « Ne pas changer » ; rien : pas encore choisie

    static Hashtable Table() { return new Hashtable(StringComparer.CurrentCultureIgnoreCase); }

    static PSObject Objet(params object[] paires)
    {
        var o = new PSObject();
        for (var i = 0; i < paires.Length; i += 2) o.Properties.Add(new PSNoteProperty((string)paires[i], paires[i + 1]));
        return o;
    }

    static object Lire(object o, params string[] chemin)
    {
        foreach (var nom in chemin)
        {
            if (o == null) return null;
            var p = PSObject.AsPSObject(o).Properties[nom];
            o = p == null ? null : p.Value;
        }
        return o;
    }
    static bool EstFaux(object o) { var p = o as PSObject; o = p == null ? o : p.BaseObject; return o is bool && !(bool)o; }

    // Un objet lu dans un fichier JSON devient une table : nom -> valeur.
    public static Hashtable EnTable(object o)
    {
        var table = Table();
        if (o != null) foreach (var p in PSObject.AsPSObject(o).Properties) table[p.Name] = p.Value;
        return table;
    }

    public static PSObject Nouveau(string nom, string mode, string lanceur)
    {
        return Objet(
            "Id", Guid.NewGuid().ToString("N").Substring(0, 8),
            "Nom", nom ?? "",
            "Mode", mode ?? "",
            "Date", null,
            "Souris", Objet("Frequence", null, "Dpi", null),               // Dpi : vide ou 0 = ne pas changer
            "Ecrans", Objet("Liste", new object[0]),                       // @{ Id; Titre; Resolution = « 1920x1080 » ou $null; Frequence; Hdr = $true, $false ou $null }
            "Alimentation", Table(),                                       // Ecran, Veille ou Mode -> valeur (voir Alimentation.ps1) ; absent = ne pas changer
            "Reglages", Objet("Inclus", true, "Etats", Table()),           // Id -> Active | Desactive
            "Lanceur", lanceur ?? "",                                      // Id dans Config.psd1, vide = tous
            "Applis", Table(),                                             // choix faits en changeant de mode : nom -> Fermer, Garder, Rouvrir ou Laisser
            "Taches", Table(),                                             // pareil pour les autres programmes : clé de Get-Taches (ModeJeu.ps1) -> les mêmes mots
            "Services", Table());                                          // services à ne pas mettre en pause : nom -> nom affiché
    }

    // Une ligne coupée dans l'ancien format devient « Ne pas changer ».
    public static PSObject Convertir(object lu)
    {
        var p = Nouveau(LanguagePrimitives.ConvertTo<string>(Lire(lu, "Nom")), LanguagePrimitives.ConvertTo<string>(Lire(lu, "Mode")), LanguagePrimitives.ConvertTo<string>(Lire(lu, "Lanceur")));
        p.Properties["Id"].Value = Lire(lu, "Id");
        p.Properties["Date"].Value = Lire(lu, "Date");
        p.Properties["Souris"].Value = Objet("Frequence", EstFaux(Lire(lu, "Souris", "Inclus")) ? NePasChanger : Lire(lu, "Souris", "Frequence"), "Dpi", Lire(lu, "Souris", "Dpi"));

        var ecrans = new List<object>();
        var coupes = EstFaux(Lire(lu, "Ecrans", "Inclus"));
        var liste = Lire(lu, "Ecrans", "Liste");
        var nue = liste is PSObject ? ((PSObject)liste).BaseObject : liste;
        foreach (var e in nue is IEnumerable && !(nue is string) ? (IEnumerable)nue : new[] { liste })
            if (e != null) ecrans.Add(Objet("Id", Lire(e, "Id"), "Titre", Lire(e, "Titre"), "Resolution", Lire(e, "Resolution"), "Frequence", coupes ? NePasChanger : Lire(e, "Frequence"), "Hdr", Lire(e, "Hdr")));
        p.Properties["Ecrans"].Value = Objet("Liste", ecrans.ToArray());

        p.Properties["Reglages"].Value = Objet("Inclus", !EstFaux(Lire(lu, "Reglages", "Inclus")), "Etats", EnTable(Lire(lu, "Reglages", "Etats")));
        foreach (var partie in new[] { "Alimentation", "Applis", "Taches", "Services" }) p.Properties[partie].Value = EnTable(Lire(lu, partie));
        return p;
    }
}
