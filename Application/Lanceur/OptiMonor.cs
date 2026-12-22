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
using System.Windows;

[assembly: AssemblyTitle("Opti Monor")]
[assembly: AssemblyProduct("Opti Monor")]
[assembly: AssemblyDescription("Opti Monor")]
[assembly: AssemblyVersion("2.0.0.0")]
[assembly: AssemblyFileVersion("2.0.0.0")]   // affichée en bas du menu
[assembly: TargetFramework(".NETFramework,Version=v4.8")]

static class OptiMonorLanceur
{
    [STAThread]
    static int Main()
    {
        bool premier;
        using (var verrou = new Mutex(true, "OptiMonor.Application", out premier))
        {
            if (!premier) { MontrerFenetre(); return 0; }   // déjà ouverte : on la ramène devant

            var dossier = AppDomain.CurrentDomain.BaseDirectory;
            var script = Path.Combine(dossier, @"Application\Application.ps1");
            if (!File.Exists(script)) return Erreur("Il manque le dossier « Application » à côté de Opti Monor.exe.\n\nSi tu viens de télécharger l'application : clic droit sur le fichier ZIP, « Extraire tout », puis ouvre Opti Monor.exe dans le dossier extrait.");
            try
            {
                Directory.SetCurrentDirectory(dossier);
                var etat = InitialSessionState.CreateDefault();
                etat.ExecutionPolicy = Microsoft.PowerShell.ExecutionPolicy.Bypass;   // pour ce processus seulement
                using (var espace = RunspaceFactory.CreateRunspace(etat))
                {
                    espace.ApartmentState = ApartmentState.STA;
                    espace.ThreadOptions = PSThreadOptions.UseCurrentThread;
                    espace.Open();
                    Runspace.DefaultRunspace = espace;
                    using (var ps = PowerShell.Create())
                    {
                        ps.Runspace = espace;
                        ps.AddCommand(script, false).Invoke();
                    }
                }
                return 0;
            }
            catch (Exception e) { return Erreur("L'application s'est arrêtée.\n\n" + e.GetBaseException().Message); }
        }
    }

    static int Erreur(string texte)
    {
        MessageBox.Show(texte, "Opti Monor", MessageBoxButton.OK, MessageBoxImage.Error);
        return 1;
    }

    static void MontrerFenetre()
    {
        var moi = Process.GetCurrentProcess();
        foreach (var p in Process.GetProcessesByName(moi.ProcessName))
        {
            if (p.Id == moi.Id || p.MainWindowHandle == IntPtr.Zero) continue;
            if (IsIconic(p.MainWindowHandle)) ShowWindow(p.MainWindowHandle, 9);
            SetForegroundWindow(p.MainWindowHandle);
        }
    }

    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr fenetre);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr fenetre, int etat);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr fenetre);
}
