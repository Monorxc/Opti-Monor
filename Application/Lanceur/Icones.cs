// Garde les icônes à côté de l'horloge toujours visibles, quand c'est demandé dans l'onglet « Barre des tâches ».
// Windows 11 retient un choix par icône (IsPromoted) et suit tout de suite ce qui change. Windows 10 n'en a qu'un pour toutes (EnableAutoTray).
// Ce qui a été changé est noté dans Donnees\icones.tsv, avec la valeur d'avant, vide s'il n'y en avait pas. Tant que ce fichier existe, l'option est active.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;
using Microsoft.Win32;

static class Icones
{
    // Les tests donnent ici un autre endroit du registre.
    public static string Cle = @"Control Panel\NotifyIconSettings", Ancienne = @"Software\Microsoft\Windows\CurrentVersion\Explorer";
    const string Valeur = "IsPromoted", Toutes = "EnableAutoTray";

    // toutes : l'option vient d'être activée, même les icônes cachées à la main se montrent. Sinon, seulement celles que Windows voit pour la première
    // fois : si tu en caches une ensuite, elle reste cachée. Renvoie combien ont changé.
    public static int Montrer(string fichier, bool toutes)
    {
        return Seul(() =>
        {
            if (!toutes && !File.Exists(fichier)) return 0;
            var avant = Lire(fichier);
            var aFaire = new List<string>();
            using (var racine = Registry.CurrentUser.OpenSubKey(Cle))
                if (racine != null)
                    foreach (var nom in racine.GetSubKeyNames())
                        using (var icone = racine.OpenSubKey(nom))
                        {
                            if (icone == null) continue;
                            var v = icone.GetValue(Valeur) as int?;
                            if (v == 1 || v != null && !toutes) continue;
                            if (!avant.ContainsKey(nom)) avant[nom] = v.ToString();
                            aFaire.Add(nom);
                        }
                else if (toutes)
                    using (var c = Registry.CurrentUser.OpenSubKey(Ancienne))
                    {
                        var v = c == null ? null : c.GetValue(Toutes) as int?;
                        if (v != 0) { if (!avant.ContainsKey(Toutes)) avant[Toutes] = v.ToString(); aFaire.Add(Toutes); }
                    }
            if (toutes || aFaire.Count > 0) Ecrire(fichier, avant);   // d'abord la note, puis le changement : il pourra toujours être annulé
            foreach (var nom in aFaire) Poser(nom, nom == Toutes ? 0 : 1);
            return aFaire.Count;
        });
    }

    // Tout redevient comme avant, sauf ce que tu as changé toi-même entre-temps.
    public static int Rendre(string fichier)
    {
        return Seul(() =>
        {
            int faits = 0;
            foreach (var e in Lire(fichier))
            {
                bool toutes = e.Key == Toutes;
                using (var c = Registry.CurrentUser.OpenSubKey(toutes ? Ancienne : Cle + "\\" + e.Key))
                    if (c == null || (c.GetValue(toutes ? Toutes : Valeur) as int?) != (toutes ? 0 : 1)) continue;
                int v;
                Poser(e.Key, int.TryParse(e.Value, out v) ? v : (int?)null);
                faits++;
            }
            File.Delete(fichier);
            return faits;
        });
    }

    // Combien il y a d'icônes connues : quand ce nombre n'a pas bougé, il n'y a rien à regarder.
    public static int Compter() { using (var c = Registry.CurrentUser.OpenSubKey(Cle)) return c == null ? 0 : c.SubKeyCount; }

    static void Poser(string nom, int? v)
    {
        bool toutes = nom == Toutes;
        using (var c = Registry.CurrentUser.OpenSubKey(toutes ? Ancienne : Cle + "\\" + nom, true))
        {
            if (c == null) return;   // Windows vient de l'oublier
            if (v == null) c.DeleteValue(toutes ? Toutes : Valeur, false);
            else c.SetValue(toutes ? Toutes : Valeur, v.Value, RegistryValueKind.DWord);
        }
    }

    static Dictionary<string, string> Lire(string fichier)
    {
        return File.Exists(fichier) ? File.ReadAllLines(fichier).Select(l => l.Split('\t')).Where(l => l.Length == 2 && l[0] != "").GroupBy(l => l[0]).ToDictionary(g => g.Key, g => g.First()[1]) : new Dictionary<string, string>();
    }

    static void Ecrire(string fichier, Dictionary<string, string> avant)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(fichier));
        File.WriteAllLines(fichier + ".tmp", avant.Select(e => e.Key + "\t" + e.Value));
        if (File.Exists(fichier)) File.Replace(fichier + ".tmp", fichier, null); else File.Move(fichier + ".tmp", fichier);
    }

    // L'application et le programme des logos peuvent s'en occuper au même moment.
    static int Seul(Func<int> action)
    {
        using (var m = new Mutex(false, "OptiMonor.Icones"))
        {
            try { if (!m.WaitOne(5000)) return 0; } catch (AbandonedMutexException) { }
            try { return action(); } finally { m.ReleaseMutex(); }
        }
    }
}
