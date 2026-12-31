// Ce que le registre de Windows ne dit pas. Aucun droit administrateur.
//   Systeme.exe lire      une ligne par valeur, séparées par des tabulations :
//                         Carte <nom> <AMD|NVIDIA|Intel|Autre> <mémoire en Mo> <plus grande partie visible par le processeur, en Mo>
//                         Hags  <possible 0|1> <active 0|1>
//   Systeme.exe souris    applique tout de suite l'accélération de la souris écrite dans le registre
using System;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

static class Systeme
{
    const string Affichage = "{4d36e968-e325-11ce-bfc1-08002be10318}";   // la classe « Cartes graphiques » de Windows

    static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        try
        {
            switch (args.Length > 0 ? args[0] : "")
            {
                case "lire": Cartes(); Hags(); return 0;
                case "souris": Souris(); return 0;
            }
            Console.Error.WriteLine("lire ou souris");
            return 2;
        }
        catch (Exception e) { Console.WriteLine(e.Message); return 1; }
    }

    // ------------------------------------------------- Cartes graphiques ------

    static void Cartes()
    {
        const uint filtre = 0x200 | 0x100;   // de cette classe, et branchées
        uint taille;
        if (CM_Get_Device_ID_List_SizeW(out taille, Affichage, filtre) != 0) return;
        var tampon = new char[taille];
        if (CM_Get_Device_ID_ListW(Affichage, tampon, taille, filtre) != 0) return;
        foreach (var id in new string(tampon).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries))
        {
            uint noeud, etat, probleme;
            if (!id.StartsWith("PCI\\", StringComparison.OrdinalIgnoreCase) || CM_Locate_DevNodeW(out noeud, id, 0) != 0) continue;
            if (CM_Get_DevNode_Status(out etat, out probleme, noeud, 0) == 0 && (etat & 0x400) != 0) continue;   // désactivée ou en panne
            using (var fiche = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Enum\" + id))
            using (var pilote = fiche == null ? null : Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Class\" + fiche.GetValue("Driver")))
            {
                if (pilote == null) continue;
                var marque = id.Contains("VEN_1002") ? "AMD" : id.Contains("VEN_10DE") ? "NVIDIA" : id.Contains("VEN_8086") ? "Intel" : "Autre";
                Console.WriteLine("Carte\t{0}\t{1}\t{2}\t{3}", pilote.GetValue("DriverDesc"), marque, Octets(pilote.GetValue("HardwareInformation.qwMemorySize")) >> 20, PlusGrandePlage(noeud) >> 20);
            }
        }
    }

    static long Octets(object valeur)
    {
        if (valeur is long) return (long)valeur;
        var brut = valeur as byte[];   // certains pilotes l'écrivent en binaire
        return brut != null && brut.Length >= 8 ? BitConverter.ToInt64(brut, 0) : 0;
    }

    // Avec ReBAR, le processeur voit toute la mémoire de la carte d'un seul bloc. Sans, il n'en voit que 256 Mo à la fois.
    static long PlusGrandePlage(uint noeud)
    {
        IntPtr conf;
        if (CM_Get_First_Log_Conf(out conf, noeud, 2) != 0) return 0;   // 2 = ce que Windows lui a attribué
        ulong grande = 0;
        foreach (uint type in new uint[] { 1, 7 })   // mémoire, grande mémoire (au-delà de 4 Go)
        {
            IntPtr courant = conf, suivant;
            uint trouve;
            while (CM_Get_Next_Res_Des(out suivant, courant, type, out trouve, 0) == 0)
            {
                if (courant != conf) CM_Free_Res_Des_Handle(courant);
                courant = suivant;
                uint taille;
                if (CM_Get_Res_Des_Data_Size(out taille, courant, 0) != 0 || taille < 24) continue;
                IntPtr p = Marshal.AllocHGlobal((int)taille);
                if (CM_Get_Res_Des_Data(courant, p, taille, 0) == 0)
                {
                    ulong debut = (ulong)Marshal.ReadInt64(p, 8), fin = (ulong)Marshal.ReadInt64(p, 16);
                    if (fin > debut && fin - debut + 1 > grande) grande = fin - debut + 1;
                }
                Marshal.FreeHGlobal(p);
            }
            if (courant != conf) CM_Free_Res_Des_Handle(courant);
        }
        CM_Free_Log_Conf_Handle(conf);
        return (long)grande;
    }

    // ------------- Planification du processeur graphique à accélération matérielle ------

    static void Hags()
    {
        bool possible = false, active = false;
        try
        {
            var liste = new Liste();
            if (D3DKMTEnumAdapters2(ref liste) != 0 || liste.Nombre == 0) return;
            int pas = Marshal.SizeOf(typeof(Adaptateur));
            liste.Cartes = Marshal.AllocHGlobal(pas * (int)liste.Nombre);
            if (D3DKMTEnumAdapters2(ref liste) != 0) return;
            IntPtr p = Marshal.AllocHGlobal(4);
            for (int i = 0; i < liste.Nombre; i++)
            {
                var c = (Adaptateur)Marshal.PtrToStructure(new IntPtr(liste.Cartes.ToInt64() + i * pas), typeof(Adaptateur));
                Marshal.WriteInt32(p, 0);
                var d = new Demande { Carte = c.Poignee, Type = 70, Donnees = p, Taille = 4 };   // 70 = KMTQAITYPE_WDDM_2_7_CAPS
                if (D3DKMTQueryAdapterInfo(ref d) == 0)
                {
                    int v = Marshal.ReadInt32(p);
                    possible |= (v & 1) != 0;
                    active |= (v & 2) != 0;
                }
                var f = c.Poignee;
                D3DKMTCloseAdapter(ref f);
            }
        }
        catch (EntryPointNotFoundException) { return; }   // Windows trop ancien
        Console.WriteLine("Hags\t{0}\t{1}", possible ? 1 : 0, active ? 1 : 0);
    }

    // ------------------------------------------------------------ Souris ------

    static void Souris()
    {
        using (var cle = Registry.CurrentUser.OpenSubKey(@"Control Panel\Mouse"))
        {
            var valeurs = new int[3];
            var noms = new[] { "MouseThreshold1", "MouseThreshold2", "MouseSpeed" };
            for (int i = 0; i < 3; i++) int.TryParse(Convert.ToString(cle == null ? null : cle.GetValue(noms[i])), out valeurs[i]);
            if (!SystemParametersInfo(4, 0, valeurs, 2)) throw new Exception("Windows a refusé le changement.");
        }
    }

    [StructLayout(LayoutKind.Sequential)] struct Adaptateur { public uint Poignee; public uint Bas; public int Haut; public uint Sources; public int Precis; }
    [StructLayout(LayoutKind.Sequential)] struct Liste { public uint Nombre; public IntPtr Cartes; }
    [StructLayout(LayoutKind.Sequential)] struct Demande { public uint Carte; public int Type; public IntPtr Donnees; public uint Taille; }

    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List_SizeW(out uint taille, string filtre, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_ListW(string filtre, [Out] char[] tampon, uint taille, uint options);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNodeW(out uint noeud, string id, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_DevNode_Status(out uint etat, out uint probleme, uint noeud, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_First_Log_Conf(out IntPtr conf, uint noeud, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Free_Log_Conf_Handle(IntPtr conf);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_Next_Res_Des(out IntPtr suivant, IntPtr courant, uint type, out uint trouve, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Free_Res_Des_Handle(IntPtr h);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_Res_Des_Data_Size(out uint taille, IntPtr h, uint options);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_Res_Des_Data(IntPtr h, IntPtr tampon, uint taille, uint options);
    [DllImport("gdi32.dll")] static extern int D3DKMTEnumAdapters2(ref Liste liste);
    [DllImport("gdi32.dll")] static extern int D3DKMTQueryAdapterInfo(ref Demande demande);
    [DllImport("gdi32.dll")] static extern int D3DKMTCloseAdapter(ref uint carte);
    [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint action, uint parametre, int[] valeurs, uint options);
}
