// Fermer une application proprement, et savoir lesquelles ont une fenêtre (voir ModeJeu.ps1).
// Compilé dans Opti Monor.exe ; ModeJeu.ps1 le compile lui-même quand il est lancé tout seul.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class FinDeSession
{
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr res);

    // Même demande que lors d'un arrêt de Windows : les applis sauvegardent leur session.
    // Renvoie false si une appli refuse (travail non enregistré).
    public static bool Demander(int[] pids)
    {
        var voulus = new HashSet<uint>();
        foreach (var p in pids) voulus.Add((uint)p);
        var fenetres = new List<IntPtr>();
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (voulus.Contains(pid)) fenetres.Add(h);
            return true;
        }, IntPtr.Zero);

        IntPtr res, fermeture = new IntPtr(1); // ENDSESSION_CLOSEAPP
        foreach (var h in fenetres)
            if (SendMessageTimeout(h, 0x0011, IntPtr.Zero, fermeture, 2, 3000, out res) != IntPtr.Zero && res == IntPtr.Zero)
                return false;
        foreach (var h in fenetres)
            SendMessageTimeout(h, 0x0016, new IntPtr(1), fermeture, 2, 3000, out res);
        return true;
    }
}
public static class ProgrammesOuverts
{
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr h);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attribut, out int valeur, int taille);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint acces, bool herite, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, uint options, System.Text.StringBuilder nom, ref uint taille);

    // Marche aussi pour un programme lancé en administrateur, que PowerShell ne sait pas lire.
    public static string Chemin(uint pid)
    {
        IntPtr h = OpenProcess(0x1000, false, pid);
        if (h == IntPtr.Zero) return "";
        try { var nom = new System.Text.StringBuilder(2048); uint taille = 2048; return QueryFullProcessImageName(h, 0, nom, ref taille) ? nom.ToString() : ""; }
        finally { CloseHandle(h); }
    }

    // Les programmes qui ont une fenêtre à l'écran ou réduite dans la barre des tâches.
    public static int[] AvecFenetre()
    {
        var pids = new HashSet<int>();
        EnumWindows((h, l) => {
            int cachee;
            if (!IsWindowVisible(h) || GetWindowTextLength(h) == 0 || (DwmGetWindowAttribute(h, 14, out cachee, 4) == 0 && cachee != 0)) return true;
            uint pid; GetWindowThreadProcessId(h, out pid); pids.Add((int)pid);
            return true;
        }, IntPtr.Zero);
        var liste = new int[pids.Count]; pids.CopyTo(liste); return liste;
    }
}
