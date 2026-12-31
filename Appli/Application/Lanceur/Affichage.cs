// Les écrans : lire leur résolution, leur fréquence, leur place et leur HDR, les changer, et savoir quand l'un d'eux change (voir Ecrans.ps1).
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
    // Une résolution proposée par Windows, avec les fréquences acceptées.
    public sealed class Definition
    {
        public int Largeur { get; set; }
        public int Hauteur { get; set; }
        public int[] Frequences { get; set; }
        public string Cle { get { return Largeur + "x" + Hauteur; } }   // « 2560x1440 »
    }

    public sealed class Ecran
    {
        public string Id { get; set; }              // chemin matériel du moniteur, stable
        public string Peripherique { get; set; }    // \\.\DISPLAY1
        public string Nom { get; set; }
        public int Largeur { get; set; }
        public int Hauteur { get; set; }
        public int Frequence { get; set; }
        public int[] Frequences { get; set; }       // acceptées à la résolution actuelle
        public Definition[] Resolutions { get; set; }   // de la plus grande à la plus petite
        public string Native { get; set; }          // celle de la dalle, « 2560x1440 » ; vide si l'écran ne la donne pas
        public string Marque { get; set; }          // de la carte graphique où il est branché : AMD, NVIDIA, Intel ou vide
        public bool Principal { get; set; }
        public int X { get; set; }
        public int Y { get; set; }
        public bool HdrPossible { get; set; }
        public bool Hdr { get; set; }
        public bool Temporaire { get; set; }        // un jeu en plein écran exclusif impose son image : ce n'est pas le réglage du bureau
    }

    public static class Affichage
    {
        const int ModeActuel = -1, ModeGarde = -2, ChampLargeur = 0x80000, ChampHauteur = 0x100000, ChampFrequence = 0x400000, Entrelace = 0x2, TamponTropPetit = 122;
        const int PlusPetite = 1024 * 720;   // en dessous, l'interface de Windows ne tient plus à l'écran
        const uint Memoriser = 0x1, Tester = 0x2, CheminsActifs = 0x2;

        public static Ecran[] Lire()
        {
            var ecrans = new List<Ecran>();
            var marques = LireMarques();
            // En mode « dupliquer », plusieurs moniteurs partagent la même sortie : un seul réglage pour tous.
            foreach (var groupe in LireMoniteurs().GroupBy(m => m.Peripherique))
            {
                Mode actuel, mode;
                if (!LireMode(groupe.Key, ModeActuel, out actuel)) continue;
                var frequences = new Dictionary<long, List<int>>();
                frequences[Cle(actuel)] = new List<int>();
                for (var i = 0; LireMode(groupe.Key, i, out mode); i++)
                {
                    if (mode.BitsParPixel != actuel.BitsParPixel || (mode.Drapeaux & Entrelace) != 0) continue;
                    var cle = Cle(mode);
                    if (!frequences.ContainsKey(cle))
                    {
                        if ((long)mode.Largeur * mode.Hauteur < PlusPetite) continue;
                        frequences[cle] = new List<int>();
                    }
                    frequences[cle].Add(mode.Frequence);
                }
                var ici = Nettoyer(frequences[Cle(actuel)].ToArray(), actuel.Frequence);
                var native = groupe.First().Native;
                if (native != null && (actuel.Orientation & 1) != 0) native = new[] { native[1], native[0] };   // écran tourné
                string marque;
                marques.TryGetValue(groupe.Key, out marque);
                ecrans.Add(new Ecran
                {
                    Id = groupe.First().Id,
                    Peripherique = groupe.Key,
                    Nom = string.Join(" + ", groupe.Select(m => m.Nom)),
                    Largeur = actuel.Largeur,
                    Hauteur = actuel.Hauteur,
                    Frequence = actuel.Frequence,
                    Frequences = ici,
                    Resolutions = frequences.Select(f => new Definition { Largeur = (int)(f.Key >> 32), Hauteur = (int)(f.Key & 0xFFFFFFFF), Frequences = f.Key == Cle(actuel) ? ici : Nettoyer(f.Value.ToArray(), f.Value.Max()) })
                        .OrderByDescending(d => (long)d.Largeur * d.Hauteur).ThenByDescending(d => d.Largeur).ToArray(),
                    Native = native == null ? "" : native[0] + "x" + native[1],
                    Marque = marque ?? "",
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

        static long Cle(Mode mode) { return ((long)mode.Largeur << 32) | (uint)mode.Hauteur; }

        // Le fabricant de la carte graphique de chaque sortie, d'après son numéro PCI.
        static Dictionary<string, string> LireMarques()
        {
            var marques = new Dictionary<string, string>();
            var sortie = new Sortie { Taille = Marshal.SizeOf(typeof(Sortie)) };
            for (uint i = 0; EnumDisplayDevices(null, i, ref sortie, 0); i++)
            {
                var id = (sortie.Id ?? "").ToUpperInvariant();
                marques[sortie.Nom] = id.Contains("VEN_1002") ? "AMD" : id.Contains("VEN_10DE") ? "NVIDIA" : id.Contains("VEN_8086") ? "Intel" : "";
                sortie = new Sortie { Taille = Marshal.SizeOf(typeof(Sortie)) };
            }
            return marques;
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

        // null si tout va bien, sinon la raison. Largeur et hauteur à 0 : la résolution ne change pas. Sans memoriser, un redémarrage suffit à revenir en arrière.
        public static string Appliquer(string peripherique, int largeur, int hauteur, int frequence, bool memoriser)
        {
            Mode mode, obtenu;
            if (!LireMode(peripherique, ModeActuel, out mode)) return Langue.Dire("Windows ne voit plus cet écran.");
            var taille = largeur > 0 && hauteur > 0;
            // Retour à ce que Windows garde : il remet tout, y compris la place des autres écrans, que la résolution d'essai a pu décaler.
            if (taille && !memoriser && LireMode(peripherique, ModeGarde, out obtenu) && EstEn(obtenu, largeur, hauteur, frequence)
                && RemettreTout(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero) == 0 && LireMode(peripherique, ModeActuel, out obtenu) && EstEn(obtenu, largeur, hauteur, frequence))
                return null;
            // Garder la fréquence garde aussi la résolution : pas celle qu'un jeu impose pour l'instant.
            if (!taille && memoriser && LireMode(peripherique, ModeGarde, out obtenu) && Differe(mode.Largeur, mode.Hauteur, 0, obtenu.Largeur, obtenu.Hauteur, 0))
                return Langue.Dire("Un jeu a changé la résolution de cet écran. Ferme-le, puis réessaie.");

            // On repart du mode actuel : position et rotation restent identiques, et la résolution aussi si elle n'est pas demandée.
            Demander(ref mode, largeur, hauteur, frequence);
            var code = ChangeDisplaySettingsEx(peripherique, ref mode, IntPtr.Zero, Tester, IntPtr.Zero);
            if (code == 0) code = ChangeDisplaySettingsEx(peripherique, ref mode, IntPtr.Zero, memoriser ? Memoriser : 0u, IntPtr.Zero);
            if (code == -2) return taille ? Langue.Dire("L'écran ou le pilote refuse %1 × %2 à %3 Hz.", largeur, hauteur, frequence) : Langue.Dire("L'écran ou le pilote refuse %1 Hz.", frequence);
            if (code == 1) return Langue.Dire("Windows demande un redémarrage pour ce réglage.");
            if (code != 0) return Langue.Dire("Windows a refusé le changement (code %1).", code);

            // Certains pilotes arrondissent (143 pour 144) : un écart de 1 Hz n'est pas un échec.
            if (!LireMode(peripherique, ModeActuel, out obtenu)) return null;
            if (taille && (obtenu.Largeur != largeur || obtenu.Hauteur != hauteur)) return Langue.Dire("Windows est resté en %1 × %2.", obtenu.Largeur, obtenu.Hauteur);
            if (Math.Abs(obtenu.Frequence - frequence) > 1) return Langue.Dire("Windows est resté à %1 Hz.", obtenu.Frequence);
            return null;
        }

        // La question seule : rien ne change à l'écran.
        public static bool Accepte(string peripherique, int largeur, int hauteur, int frequence)
        {
            Mode mode;
            if (!LireMode(peripherique, ModeActuel, out mode)) return false;
            Demander(ref mode, largeur, hauteur, frequence);
            return ChangeDisplaySettingsEx(peripherique, ref mode, IntPtr.Zero, Tester, IntPtr.Zero) == 0;
        }

        static void Demander(ref Mode mode, int largeur, int hauteur, int frequence)
        {
            mode.Frequence = frequence;
            mode.Champs |= ChampFrequence;
            if (largeur <= 0 || hauteur <= 0) return;
            mode.Largeur = largeur; mode.Hauteur = hauteur;
            mode.Champs |= ChampLargeur | ChampHauteur;
        }
        static bool EstEn(Mode mode, int largeur, int hauteur, int frequence) { return mode.Largeur == largeur && mode.Hauteur == hauteur && Math.Abs(mode.Frequence - frequence) <= 1; }

        // Hors du fil de la fenêtre : Windows peut mettre une à deux secondes à répondre.
        // Un écran qui n'a pas supporté sa fréquence peut disparaître un instant : d'où plusieurs tentatives.
        public static Task<string> AppliquerAsync(string peripherique, int largeur, int hauteur, int frequence, bool memoriser, int tentatives)
        {
            return Task.Run(() =>
            {
                for (var i = 1; ; i++)
                {
                    var erreur = Appliquer(peripherique, largeur, hauteur, frequence, memoriser);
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
            if (cibles.Length == 0) return Langue.Dire("Cet écran ne propose pas le HDR.");
            foreach (var c in cibles)
            {
                var demande = new EtatCouleur { Type = 16, Taille = 24, CarteBas = c.CarteBas, CarteHaut = c.CarteHaut, Id = c.Cible, Valeur = actif ? 1u : 0u };
                var code = EcrireCouleur(ref demande);
                if (code != 0) { demande.Type = 10; code = EcrireCouleur(ref demande); }
                if (code != 0) return Langue.Dire("Windows a refusé de changer le HDR (code %1).", code);
            }
            // L'écran met parfois une ou deux secondes à basculer.
            for (var i = 0; i < 30; i++)
            {
                if (LireMoniteurs().Where(m => m.Peripherique == peripherique && m.HdrPossible).All(m => m.Hdr == actif)) return null;
                Thread.Sleep(100);
            }
            return Langue.Dire("Le HDR n'a pas changé.");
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

        sealed class Moniteur { public string Peripherique, Id, Nom; public uint CarteBas, CarteHaut, Cible; public bool HdrPossible, Hdr; public int[] Native; }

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
                if (nom.Length == 0) nom = Langue.Dire(integre ? "Écran intégré" : "Écran");
                bool hdrPossible, hdr;
                LireHdr(chemin.CibleCarteBas, chemin.CibleCarteHaut, chemin.CibleId, out hdrPossible, out hdr);
                var prefere = new ModePrefere { Type = 3, Taille = Marshal.SizeOf(typeof(ModePrefere)), CarteBas = chemin.CibleCarteBas, CarteHaut = chemin.CibleCarteHaut, Id = chemin.CibleId };
                moniteurs.Add(new Moniteur
                {
                    Peripherique = source.Peripherique,
                    Id = connu && cible.CheminMateriel.Length > 0 ? cible.CheminMateriel : source.Peripherique,
                    Nom = nom,
                    CarteBas = chemin.CibleCarteBas,
                    CarteHaut = chemin.CibleCarteHaut,
                    Cible = chemin.CibleId,
                    HdrPossible = hdrPossible,
                    Hdr = hdr,
                    Native = LireModePrefere(ref prefere) == 0 && prefere.Largeur > 0 && prefere.Hauteur > 0 ? new[] { (int)prefere.Largeur, (int)prefere.Hauteur } : null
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

        [StructLayout(LayoutKind.Sequential, Size = 80)]
        struct ModePrefere { public uint Type; public int Taille; public uint CarteBas, CarteHaut, Id, Largeur, Hauteur; }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct Sortie
        {
            public int Taille;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Carte;
            public uint Etat;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Registre;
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
        [DllImport("user32.dll", EntryPoint = "ChangeDisplaySettingsExW", CharSet = CharSet.Unicode)]
        static extern int RemettreTout(string peripherique, IntPtr mode, IntPtr fenetre, uint options, IntPtr param);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern bool EnumDisplayDevices(string carte, uint numero, ref Sortie sortie, uint options);
        [DllImport("user32.dll", EntryPoint = "DisplayConfigGetDeviceInfo")]
        static extern int LireModePrefere(ref ModePrefere info);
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
