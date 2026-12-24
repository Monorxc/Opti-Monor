// "Opti Monor.exe" : ouvre Application.ps1 dans son propre processus, sans fenêtre de console.
// Windows voit donc une vraie application (nom, icône, barre des tâches), pas PowerShell.
// Pour refaire le .exe après une modification : Fabriquer.ps1.
using System;
using System.Diagnostics;
using System.IO;
using System.Management.Automation;
using System.Management.Automation.Runspaces;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;

[assembly: AssemblyTitle("Opti Monor")]
[assembly: AssemblyProduct("Opti Monor")]
[assembly: AssemblyDescription("Opti Monor")]
[assembly: AssemblyVersion("1.11.2.0")]
[assembly: AssemblyFileVersion("1.11.2.0")]   // affichée en bas du menu
[assembly: TargetFramework(".NETFramework,Version=v4.8")]

static class OptiMonorLanceur
{
    static bool automatique;   // lancé par Batteries.exe quand un jeu s'ouvre ou se ferme : aucune fenêtre, même en cas d'erreur

    [STAThread]
    static int Main(string[] a)
    {
        automatique = a.Length > 0 && a[0] == "automatique";
        // « rouvrir <processus> » : la fenêtre qui change de langue se ferme, celle-ci prend sa place.
        int ancien;
        if (a.Length > 1 && a[0] == "rouvrir" && int.TryParse(a[1], out ancien)) try { Process.GetProcessById(ancien).WaitForExit(15000); } catch (Exception) { }
        bool premier;
        using (var verrou = Verrou.Prendre(automatique ? "OptiMonor.Automatique" : "OptiMonor.Application", out premier))
        {
            if (!premier) { if (!automatique) DemanderFenetre(); return 0; }   // déjà ouverte : on la ramène devant
            if (!automatique) EcouterDemandes();
            var dossier = AppDomain.CurrentDomain.BaseDirectory;
            var script = Path.Combine(dossier, @"Application\Application.ps1");
            if (!File.Exists(script)) return Erreur(System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName != "fr" ? "The \"Application\" folder is missing next to Opti Monor.exe.\n\nIf you have just downloaded the app: right-click the ZIP file, \"Extract All\", then open Opti Monor.exe in the extracted folder." : "Il manque le dossier « Application » à côté de Opti Monor.exe.\n\nSi tu viens de télécharger l'application : clic droit sur le fichier ZIP, « Extraire tout », puis ouvre Opti Monor.exe dans le dossier extrait.");
            Chargeur.Commencer(dossier);   // les scripts s'analysent sur les autres cœurs pendant ce temps
            if (!automatique && Ouverture.Voulue(dossier)) Ouverture.Commencer();   // le logo, le temps du chargement
            if (!automatique) LaisserFinir();
            try
            {
                Directory.SetCurrentDirectory(dossier);
                var etat = InitialSessionState.CreateDefault();
                etat.ExecutionPolicy = Microsoft.PowerShell.ExecutionPolicy.Bypass;   // pour ce processus seulement
                using (var espace = RunspaceFactory.CreateRunspace(etat))
                {
                    espace.ApartmentState = ApartmentState.STA;
                    espace.ThreadOptions = PSThreadOptions.UseCurrentThread;
                    var ouvert = Task.Run(() => espace.Open());   // PowerShell se prépare pendant que la fenêtre se lit ici
                    Chargeur.LireFenetre(dossier);
                    ouvert.Wait();
                    Runspace.DefaultRunspace = espace;
                    using (var ps = PowerShell.Create())
                    {
                        ps.Runspace = espace;
                        var traduit = Langue.Traduite ? Chargeur.Script(script) as ScriptBlock : null;
                        if (traduit == null) { ps.AddCommand(script, false); if (automatique) ps.AddParameter("Automatique"); }
                        else
                        {
                            espace.SessionStateProxy.SetVariable("DansOptiMonor", true);
                            ps.AddScript("param($ScriptTraduit, $SansFenetre) . $ScriptTraduit -Automatique:$SansFenetre", false).AddArgument(traduit).AddArgument(automatique);
                        }
                        try { ps.Invoke(); }
                        catch (Exception e) { return Arret(e); }   // PowerShell est encore là : la fenêtre à moitié ouverte en a besoin tant que le message est affiché
                    }
                }
                Environment.Exit(0);   // sans attendre une lecture en arrière-plan : la mise à jour attend la fin de ce processus
                return 0;
            }
            catch (Exception e) { return Arret(e); }
        }
    }

    // Un profil est peut-être en train de s'appliquer sans fenêtre : à deux, ils écriraient les mêmes fichiers.
    static void LaisserFinir()
    {
        using (var autre = Verrou.Partager("OptiMonor.Automatique"))
        {
            try { if (autre.WaitOne(6000)) autre.ReleaseMutex(); }
            catch (AbandonedMutexException) { autre.ReleaseMutex(); }
        }
    }

    static int Arret(Exception e) { return Erreur(Langue.Dire("L'application s'est arrêtée.\n\n%1", e.GetBaseException().Message)); }
    static int Erreur(string texte)
    {
        if (automatique) return 1;
        Ouverture.Finir();
        MessageBox.Show(texte, "Opti Monor", MessageBoxButton.OK, MessageBoxImage.Error);
        return 1;
    }

    // Un deuxième clic : la fenêtre déjà ouverte se ramène elle-même devant. Si c'était fait d'ici, Windows attendrait qu'elle réponde, et refuserait
    // quand elle est ouverte en administrateur.
    const string Demande = "OptiMonor.Montrer";
    static EventWaitHandle demandes;

    static void EcouterDemandes()
    {
        try { demandes = Verrou.Signal(Demande); } catch (Exception) { return; }
        ThreadPool.RegisterWaitForSingleObject(demandes, delegate { Montrer(Process.GetCurrentProcess()); }, null, -1, false);
    }

    static void DemanderFenetre()
    {
        var moi = Process.GetCurrentProcess();
        var ouvertes = Array.FindAll(Process.GetProcessesByName(moi.ProcessName), p => p.Id != moi.Id);
        foreach (var p in ouvertes) AllowSetForegroundWindow(p.Id);   // Windows réserve ce droit au programme qu'on vient de cliquer
        try { using (var s = EventWaitHandle.OpenExisting(Demande)) { s.Set(); return; } }
        catch (Exception) { foreach (var p in ouvertes) Montrer(p); }   // une version d'avant : elle n'écoute pas
    }

    static void Montrer(Process p)
    {
        try
        {
            var fenetre = p.MainWindowHandle;
            if (fenetre == IntPtr.Zero) return;   // elle est encore en train de s'ouvrir
            if (IsIconic(fenetre)) ShowWindowAsync(fenetre, 9);
            SetForegroundWindow(fenetre);
        }
        catch (Exception) { }   // fermée entre-temps
    }

    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr fenetre);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr fenetre, int etat);
    [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int processus);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr fenetre);
}
