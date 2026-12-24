// Lit et change l'alimentation de Windows : mode, extinction de l'écran, mise en veille. Aucun droit administrateur.
//   Energie.exe lire                          une ligne par valeur, séparées par des tabulations
//   Energie.exe regler Plan=<guid> Mode=<guid> Ecran=<secteur>,<batterie> Veille=<secteur>,<batterie>
//   Energie.exe eteindre | dormir
// Les durées sont en secondes, 0 = jamais. Une durée vide n'est pas changée (« Ecran=600, »).
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

static class Energie
{
    static readonly Guid Video = new Guid("7516b95f-f776-4464-8c53-06167f40cc99"), EcranEteint = new Guid("3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e");
    static readonly Guid Sommeil = new Guid("238c9fa8-0aad-41ed-83f4-97be242c8f20"), VeilleApres = new Guid("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
    static readonly Guid SansGroupe = new Guid("fea3413e-7e05-4911-9a71-700331f1c294"), TypePlan = new Guid("245d8541-3943-4422-b025-13a784f679b7");

    static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        try
        {
            switch (args.Length > 0 ? args[0] : "")
            {
                case "lire": Lire(); return 0;
                case "regler": Regler(args); return 0;
                // Le clic qui a lancé la commande ne doit pas rallumer l'écran aussitôt.
                case "eteindre": Thread.Sleep(700); SendNotifyMessage(new IntPtr(0xFFFF), 0x112, new IntPtr(0xF170), new IntPtr(2)); Thread.Sleep(200); return 0;
                case "dormir": Thread.Sleep(700); if (!SetSuspendState(false, false, false)) throw new Exception("Windows a refusé la mise en veille."); return 0;
            }
            Console.Error.WriteLine("lire, regler, eteindre ou dormir");
            return 2;
        }
        catch (Exception e) { Console.WriteLine(e.Message); return 1; }
    }

    static void Lire()
    {
        var actif = PlanActif();
        foreach (var plan in Plans()) Console.WriteLine("Plan\t{0}\t{1}\t{2}", plan, plan == actif ? 1 : 0, NomPlan(plan));
        // Le « mode d'alimentation » des Paramètres de Windows ne joue qu'avec un plan de type équilibré (2).
        Guid mode;
        try { if (Valeur(actif, SansGroupe, TypePlan, true) == "2" && PowerGetActualOverlayScheme(out mode) == 0) Console.WriteLine("Mode\t{0}", mode); } catch (EntryPointNotFoundException) { }
        Console.WriteLine("Ecran\t{0}\t{1}", Valeur(actif, Video, EcranEteint, true), Valeur(actif, Video, EcranEteint, false));
        Console.WriteLine("Veille\t{0}\t{1}", Valeur(actif, Sommeil, VeilleApres, true), Valeur(actif, Sommeil, VeilleApres, false));
        var c = new byte[128];   // SYSTEM_POWER_CAPABILITIES : 3 = SystemS1, 4 = S2, 5 = S3, 20 = AoAc (veille moderne), 30 = SystemBatteriesPresent, 31 = BatteriesAreShortTerm (onduleur)
        if (GetPwrCapabilities(c))
        {
            Console.WriteLine("VeillePossible\t{0}", c[3] != 0 || c[4] != 0 || c[5] != 0 || c[20] != 0 ? 1 : 0);
            Console.WriteLine("VeilleModerne\t{0}", c[20] != 0 ? 1 : 0);
            Console.WriteLine("Batterie\t{0}", c[30] != 0 && c[31] == 0 ? 1 : 0);
        }
        var s = new byte[12];   // SYSTEM_POWER_STATUS : 0 = ACLineStatus
        Console.WriteLine("Secteur\t{0}", GetSystemPowerStatus(s) && s[0] == 0 ? 0 : 1);
    }

    static void Regler(string[] args)
    {
        var demandes = new Dictionary<string, string>();
        for (var i = 1; i < args.Length; i++) { var p = args[i].Split(new[] { '=' }, 2); demandes[p[0]] = p.Length > 1 ? p[1] : ""; }
        string v;
        // Le plan d'abord : les durées appartiennent au plan actif.
        if (demandes.TryGetValue("Plan", out v)) { var g = new Guid(v); Verifier(PowerSetActiveScheme(IntPtr.Zero, ref g)); }
        if (demandes.TryGetValue("Mode", out v)) Verifier(PowerSetActiveOverlayScheme(new Guid(v)));
        var actif = PlanActif();
        if (demandes.TryGetValue("Ecran", out v)) Ecrire(actif, Video, EcranEteint, v);
        if (demandes.TryGetValue("Veille", out v)) Ecrire(actif, Sommeil, VeilleApres, v);
        Verifier(PowerSetActiveScheme(IntPtr.Zero, ref actif));   // les durées ne prennent effet qu'ainsi
    }

    static void Ecrire(Guid plan, Guid groupe, Guid reglage, string valeurs)
    {
        var v = valeurs.Split(',');
        if (v[0].Length > 0) Verifier(PowerWriteACValueIndex(IntPtr.Zero, ref plan, ref groupe, ref reglage, uint.Parse(v[0])));
        if (v.Length > 1 && v[1].Length > 0) Verifier(PowerWriteDCValueIndex(IntPtr.Zero, ref plan, ref groupe, ref reglage, uint.Parse(v[1])));
    }

    static string Valeur(Guid plan, Guid groupe, Guid reglage, bool secteur)
    {
        uint v;
        var code = secteur ? PowerReadACValueIndex(IntPtr.Zero, ref plan, ref groupe, ref reglage, out v) : PowerReadDCValueIndex(IntPtr.Zero, ref plan, ref groupe, ref reglage, out v);
        return code == 0 ? v.ToString() : "";
    }

    static void Verifier(uint code) { if (code != 0) throw new System.ComponentModel.Win32Exception((int)code); }

    static Guid PlanActif()
    {
        IntPtr p;
        Verifier(PowerGetActiveScheme(IntPtr.Zero, out p));
        try { return (Guid)Marshal.PtrToStructure(p, typeof(Guid)); } finally { LocalFree(p); }
    }

    static IEnumerable<Guid> Plans()
    {
        for (uint i = 0; ; i++)
        {
            var octets = new byte[16]; uint taille = 16;
            if (PowerEnumerate(IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, 16, i, octets, ref taille) != 0) yield break;
            yield return new Guid(octets);
        }
    }

    static string NomPlan(Guid plan)
    {
        uint taille = 0;
        PowerReadFriendlyName(IntPtr.Zero, ref plan, IntPtr.Zero, IntPtr.Zero, null, ref taille);
        if (taille == 0) return "";
        var octets = new byte[taille];
        return PowerReadFriendlyName(IntPtr.Zero, ref plan, IntPtr.Zero, IntPtr.Zero, octets, ref taille) == 0 ? Encoding.Unicode.GetString(octets).TrimEnd('\0') : "";
    }

    [DllImport("powrprof.dll")] static extern uint PowerGetActiveScheme(IntPtr racine, out IntPtr plan);
    [DllImport("powrprof.dll")] static extern uint PowerSetActiveScheme(IntPtr racine, ref Guid plan);
    [DllImport("powrprof.dll")] static extern uint PowerEnumerate(IntPtr racine, IntPtr plan, IntPtr groupe, uint quoi, uint rang, byte[] tampon, ref uint taille);
    [DllImport("powrprof.dll")] static extern uint PowerReadFriendlyName(IntPtr racine, ref Guid plan, IntPtr groupe, IntPtr reglage, byte[] tampon, ref uint taille);
    [DllImport("powrprof.dll")] static extern uint PowerReadACValueIndex(IntPtr racine, ref Guid plan, ref Guid groupe, ref Guid reglage, out uint valeur);
    [DllImport("powrprof.dll")] static extern uint PowerReadDCValueIndex(IntPtr racine, ref Guid plan, ref Guid groupe, ref Guid reglage, out uint valeur);
    [DllImport("powrprof.dll")] static extern uint PowerWriteACValueIndex(IntPtr racine, ref Guid plan, ref Guid groupe, ref Guid reglage, uint valeur);
    [DllImport("powrprof.dll")] static extern uint PowerWriteDCValueIndex(IntPtr racine, ref Guid plan, ref Guid groupe, ref Guid reglage, uint valeur);
    [DllImport("powrprof.dll")] static extern uint PowerGetActualOverlayScheme(out Guid mode);
    [DllImport("powrprof.dll")] static extern uint PowerSetActiveOverlayScheme(Guid mode);
    [DllImport("powrprof.dll")] [return: MarshalAs(UnmanagedType.U1)] static extern bool GetPwrCapabilities(byte[] capacites);
    [DllImport("powrprof.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.U1)] static extern bool SetSuspendState(bool prolongee, bool forcer, bool sansReveil);
    [DllImport("user32.dll")] static extern bool SendNotifyMessage(IntPtr fenetre, uint message, IntPtr w, IntPtr l);
    [DllImport("kernel32.dll")] static extern bool GetSystemPowerStatus(byte[] etat);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr p);
}
