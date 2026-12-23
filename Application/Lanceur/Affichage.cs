// Les écrans : lire leur fréquence, leur place et leur HDR, les changer, et savoir quand l'un d'eux change (voir Ecrans.ps1).
// Compilé dans Opti Monor.exe.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Interop;

namespace OptiMonor
{
    public sealed class Ecran
    {
        public string Id { get; set; }              // chemin matériel du moniteur, stable
        public string Peripherique { get; set; }    // \\.\DISPLAY1
        public string Nom { get; set; }
        public int Largeur { get; set; }
        public int Hauteur { get; set; }
        public int Frequence { get; set; }
        public int[] Frequences { get; set; }       // acceptées à la résolution actuelle
        public bool Principal { get; set; }
        public int X { get; set; }
        public int Y { get; set; }
        public bool HdrPossible { get; set; }
        public bool Hdr { get; set; }
        public bool Temporaire { get; set; }        // un jeu en plein écran exclusif impose son image : ce n'est pas le réglage du bureau
    }

    public static class Affichage
    {
        const int ModeActuel = -1, ModeGarde = -2, ChampFrequence = 0x400000, Entrelace = 0x2, TamponTropPetit = 122;
        const uint Memoriser = 0x1, Tester = 0x2, CheminsActifs = 0x2;

        public static Ecran[] Lire()
        {
            var ecrans = new List<Ecran>();
            // En mode « dupliquer », plusieurs moniteurs partagent la même sortie : un seul réglage pour tous.
            foreach (var groupe in LireMoniteurs().GroupBy(m => m.Peripherique))
            {
                Mode actuel, mode;
                if (!LireMode(groupe.Key, ModeActuel, out actuel)) continue;
                var frequences = new List<int>();
                for (var i = 0; LireMode(groupe.Key, i, out mode); i++)
                {
                    if (mode.Largeur == actuel.Largeur && mode.Hauteur == actuel.Hauteur
                        && mode.BitsParPixel == actuel.BitsParPixel && (mode.Drapeaux & Entrelace) == 0)
                        frequences.Add(mode.Frequence);
                }
                ecrans.Add(new Ecran
                {
                    Id = groupe.First().Id,
                    Peripherique = groupe.Key,
                    Nom = string.Join(" + ", groupe.Select(m => m.Nom)),
                    Largeur = actuel.Largeur,
                    Hauteur = actuel.Hauteur,
                    Frequence = actuel.Frequence,
                    Frequences = Nettoyer(frequences.ToArray(), actuel.Frequence),
                    Principal = actuel.X == 0 && actuel.Y == 0,
                    X = actuel.X,
                    Y = actuel.Y,
                    HdrPossible = groupe.Any(m => m.HdrPossible),
                    Hdr = groupe.Any(m => m.Hdr),
                    Temporaire = LireMode(groupe.Key, ModeGarde, out mode) && Differe(actuel.Largeur, actuel.Hauteur, actuel.Frequence, mode.Largeur, mode.Hauteur, mode.Frequence)
                });
            }
            return ecrans.ToArray();
        }

        // Windows liste souvent 59 et 60 Hz pour un seul vrai mode (59,94) : on garde le plus haut,
        // sauf si l'autre est celui en cours.
        public static int[] Nettoyer(int[] brutes, int active)
        {
            var toutes = new SortedSet<int>(brutes.Where(f => f > 1));
            toutes.Add(active);
            return toutes.Where(f => f == active || !toutes.Contains(f + 1)).ToArray();
        }

        // Le mode en cours n'est pas celui que Windows garde. Un écran tourné peut donner largeur et hauteur dans l'autre ordre ; 0 : rien de gardé.
        public static bool Differe(int largeur, int hauteur, int frequence, int largeurGardee, int hauteurGardee, int frequenceGardee)
        {
            if (largeurGardee <= 0 || hauteurGardee <= 0) return false;
            return Math.Max(largeur, hauteur) != Math.Max(largeurGardee, hauteurGardee) || Math.Min(largeur, hauteur) != Math.Min(largeurGardee, hauteurGardee)
                || (frequenceGardee > 1 && Math.Abs(frequence - frequenceGardee) > 1);
        }

        // null si tout va bien, sinon la raison. Sans memoriser, un redémarrage suffit à revenir en arrière.
        public static string Appliquer(string peripherique, int frequence, bool memoriser)
        {
            Mode mode, obtenu;
            if (!LireMode(peripherique, ModeActuel, out mode)) return "Windows ne voit plus cet écran.";
            // Garder la fréquence garde aussi la résolution : pas celle qu'un jeu impose pour l'instant.
            if (memoriser && LireMode(peripherique, ModeGarde, out obtenu) && Differe(mode.Largeur, mode.Hauteur, 0, obtenu.Largeur, obtenu.Hauteur, 0))
                return "Un jeu a changé la résolution de cet écran. Ferme-le, puis réessaie.";

            // On repart du mode actuel : résolution, position et rotation restent identiques.
            mode.Frequence = frequence;
            mode.Champs |= ChampFrequence;
            var code = ChangeDisplaySettingsEx(peripherique, ref mode, IntPtr.Zero, Tester, IntPtr.Zero);
            if (code == 0) code = ChangeDisplaySettingsEx(peripherique, ref mode, IntPtr.Zero, memoriser ? Memoriser : 0u, IntPtr.Zero);
            if (code == -2) return "L'écran ou le pilote refuse " + frequence + " Hz.";
            if (code == 1) return "Windows demande un redémarrage pour ce réglage.";
            if (code != 0) return "Windows a refusé le changement (code " + code + ").";

            // Certains pilotes arrondissent (143 pour 144) : un écart de 1 Hz n'est pas un échec.
            if (LireMode(peripherique, ModeActuel, out obtenu) && Math.Abs(obtenu.Frequence - frequence) > 1)
                return "Windows est resté à " + obtenu.Frequence + " Hz.";
            return null;
        }

        // Hors du fil de la fenêtre : Windows peut mettre une à deux secondes à répondre.
        // Un écran qui n'a pas supporté sa fréquence peut disparaître un instant : d'où plusieurs tentatives.
        public static Task<string> AppliquerAsync(string peripherique, int frequence, bool memoriser, int tentatives)
        {
            return Task.Run(() =>
            {
                for (var i = 1; ; i++)
                {
                    var erreur = Appliquer(peripherique, frequence, memoriser);
                    if (erreur == null || i >= tentatives) return erreur;
                    Thread.Sleep(1000);
                }
            });
        }

        // ---- HDR ----

        // Windows 11 24H2 distingue le HDR des autres modes de couleur (demandes 15 et 16) ; avant, une seule demande (9 et 10).
        static void LireHdr(uint carteBas, uint carteHaut, uint id, out bool possible, out bool actif)
        {
            var recent = new InfoCouleur { Type = 15, Taille = 36, CarteBas = carteBas, CarteHaut = carteHaut, Id = id };
            if (LireCouleur(ref recent) == 0)
            {
                possible = (recent.Valeur & 0x10) != 0;
                actif = (recent.Valeur & 0x20) != 0;
                return;
            }
            var ancien = new InfoCouleur { Type = 9, Taille = 32, CarteBas = carteBas, CarteHaut = carteHaut, Id = id };
            var lu = LireCouleur(ref ancien) == 0;
            possible = lu && (ancien.Valeur & 0x1) != 0 && (ancien.Valeur & 0x8) == 0;
            actif = lu && (ancien.Valeur & 0x2) != 0;
        }

        // null si tout va bien, sinon la raison.
        public static string ReglerHdr(string peripherique, bool actif)
        {
            var cibles = LireMoniteurs().Where(m => m.Peripherique == peripherique && m.HdrPossible).ToArray();
            if (cibles.Length == 0) return "Cet écran ne propose pas le HDR.";
            foreach (var c in cibles)
            {
                var demande = new EtatCouleur { Type = 16, Taille = 24, CarteBas = c.CarteBas, CarteHaut = c.CarteHaut, Id = c.Cible, Valeur = actif ? 1u : 0u };
                var code = EcrireCouleur(ref demande);
                if (code != 0) { demande.Type = 10; code = EcrireCouleur(ref demande); }
                if (code != 0) return "Windows a refusé de changer le HDR (code " + code + ").";
            }
            // L'écran met parfois une ou deux secondes à basculer.
            for (var i = 0; i < 30; i++)
            {
                if (LireMoniteurs().Where(m => m.Peripherique == peripherique && m.HdrPossible).All(m => m.Hdr == actif)) return null;
                Thread.Sleep(100);
            }
            return "Le HDR n'a pas changé.";
        }

        public static Task<string> ReglerHdrAsync(string peripherique, bool actif) { return Task.Run(() => ReglerHdr(peripherique, actif)); }

        // Prévient quand un écran est branché, débranché ou réglé ailleurs. Filtré ici : une fenêtre reçoit
        // des milliers de messages, PowerShell serait trop lent pour les examiner.
        public static void Surveiller(IntPtr fenetre, Action change)
        {
            HwndSource.FromHwnd(fenetre).AddHook((IntPtr h, int message, IntPtr w, IntPtr l, ref bool traite) =>
            {
                if (message == 0x7E) change();
                return IntPtr.Zero;
            });
        }

        // ---- Noms des moniteurs ----

        sealed class Moniteur { public string Peripherique, Id, Nom; public uint CarteBas, CarteHaut, Cible; public bool HdrPossible, Hdr; }

        static List<Moniteur> LireMoniteurs()
        {
            var moniteurs = new List<Moniteur>();
            Chemin[] chemins;
            uint nbChemins, nbModes;
            int code;
            do
            {
                // La liste peut changer entre les deux appels si un écran est branché : on recommence.
                if (GetDisplayConfigBufferSizes(CheminsActifs, out nbChemins, out nbModes) != 0) return moniteurs;
                chemins = new Chemin[nbChemins];
                code = QueryDisplayConfig(CheminsActifs, ref nbChemins, chemins, ref nbModes, new InfoMode[nbModes], IntPtr.Zero);
            } while (code == TamponTropPetit);
            if (code != 0) return moniteurs;

            foreach (var chemin in chemins.Take((int)nbChemins))
            {
                var source = new NomSource { Type = 1, Taille = Marshal.SizeOf(typeof(NomSource)), CarteBas = chemin.SourceCarteBas, CarteHaut = chemin.SourceCarteHaut, Id = chemin.SourceId };
                var cible = new NomCible { Type = 2, Taille = Marshal.SizeOf(typeof(NomCible)), CarteBas = chemin.CibleCarteBas, CarteHaut = chemin.CibleCarteHaut, Id = chemin.CibleId };
                if (LireNomSource(ref source) != 0) continue;
                var connu = LireNomCible(ref cible) == 0;

                var nom = connu ? cible.Nom.Trim() : "";
                var integre = connu && (cible.Technologie == 0x80000000 || cible.Technologie == 6 || cible.Technologie == 11 || cible.Technologie == 13);
                if (nom.Length == 0) nom = integre ? "Écran intégré" : "Écran";
                bool hdrPossible, hdr;
                LireHdr(chemin.CibleCarteBas, chemin.CibleCarteHaut, chemin.CibleId, out hdrPossible, out hdr);
                moniteurs.Add(new Moniteur
                {
                    Peripherique = source.Peripherique,
                    Id = connu && cible.CheminMateriel.Length > 0 ? cible.CheminMateriel : source.Peripherique,
                    Nom = nom,
                    CarteBas = chemin.CibleCarteBas,
                    CarteHaut = chemin.CibleCarteHaut,
                    Cible = chemin.CibleId,
                    HdrPossible = hdrPossible,
                    Hdr = hdr
                });
            }
            return moniteurs;
        }

        static bool LireMode(string peripherique, int numero, out Mode mode)
        {
            mode = new Mode { Taille = (short)Marshal.SizeOf(typeof(Mode)) };
            return EnumDisplaySettingsEx(peripherique, numero, ref mode, 0);
        }

        // ---- Structures de Windows ----

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct Mode
        {
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom;
            public short VersionSpec, VersionPilote, Taille, Extra;
            public int Champs, X, Y, Orientation, SortieFixe;
            public short Couleur, Duplex, ResolutionY, OptionTT, Assemblage;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Formulaire;
            public short PixelsParPouce;
            public int BitsParPixel, Largeur, Hauteur, Drapeaux, Frequence;
            public int IcmMethode, IcmIntention, Support, Trame, Reserve1, Reserve2, PanX, PanY;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct Chemin
        {
            public uint SourceCarteBas, SourceCarteHaut, SourceId, SourceMode, SourceEtat;
            public uint CibleCarteBas, CibleCarteHaut, CibleId, CibleMode, Technologie, Rotation, Echelle, FrequenceNum, FrequenceDen, Balayage;
            public int Disponible;
            public uint CibleEtat, Drapeaux;
        }

        [StructLayout(LayoutKind.Sequential, Size = 64)]
        struct InfoMode { public uint Type; }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct NomSource
        {
            public uint Type; public int Taille; public uint CarteBas, CarteHaut, Id;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Peripherique;
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct NomCible
        {
            public uint Type; public int Taille; public uint CarteBas, CarteHaut, Id;
            public uint Options, Technologie;
            public ushort Fabricant, Produit;
            public uint Connecteur;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Nom;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string CheminMateriel;
        }

        // Commune aux demandes 9 (32 octets) et 15 (36 octets) : le début est identique.
        [StructLayout(LayoutKind.Sequential)]
        struct InfoCouleur { public uint Type; public int Taille; public uint CarteBas, CarteHaut, Id, Valeur, Codage, Bits, Mode; }

        [StructLayout(LayoutKind.Sequential)]
        struct EtatCouleur { public uint Type; public int Taille; public uint CarteBas, CarteHaut, Id, Valeur; }

        [DllImport("user32.dll", EntryPoint = "DisplayConfigGetDeviceInfo")]
        static extern int LireCouleur(ref InfoCouleur info);
        [DllImport("user32.dll", EntryPoint = "DisplayConfigSetDeviceInfo")]
        static extern int EcrireCouleur(ref EtatCouleur etat);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern bool EnumDisplaySettingsEx(string peripherique, int numero, ref Mode mode, uint options);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern int ChangeDisplaySettingsEx(string peripherique, ref Mode mode, IntPtr fenetre, uint options, IntPtr param);
        [DllImport("user32.dll")]
        static extern int GetDisplayConfigBufferSizes(uint options, out uint chemins, out uint modes);
        [DllImport("user32.dll")]
        static extern int QueryDisplayConfig(uint options, ref uint nbChemins, [Out] Chemin[] chemins, ref uint nbModes, [Out] InfoMode[] modes, IntPtr topologie);
        [DllImport("user32.dll", EntryPoint = "DisplayConfigGetDeviceInfo")]
        static extern int LireNomSource(ref NomSource info);
        [DllImport("user32.dll", EntryPoint = "DisplayConfigGetDeviceInfo")]
        static extern int LireNomCible(ref NomCible info);
    }
}
