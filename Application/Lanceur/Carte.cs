// Lit et change les réglages 3D de la carte graphique, pour l'onglet Carte graphique. Fabriqué par Fabriquer.ps1.
//   Carte.exe lire AMD|NVIDIA                    une ligne par réglage : clé, possible, valeur, min, max
//   Carte.exe regler AMD|NVIDIA <clé> <valeur>   rien si c'est fait, sinon le message d'erreur et le code 1
//   Carte.exe resolutions AMD <EDID>             une ligne par résolution sur mesure : largeur, hauteur, fréquence (voir Resolutions.cs)
//   Carte.exe creer|enlever AMD <EDID> <largeur> <hauteur> <fréquence>
// Programme à part : si le pilote le fait planter, la fenêtre de l'application reste ouverte.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace OptiMonor
{
    static class Programme
    {
        [DllImport("kernel32.dll")] static extern uint SetErrorMode(uint mode);

        static int Main(string[] a)
        {
            SetErrorMode(3);   // un plantage ne doit pas ouvrir de fenêtre Windows
            Console.OutputEncoding = new System.Text.UTF8Encoding(false);
            try
            {
                bool amd = a[1] == "AMD";
                if (a[0] == "regler")
                {
                    int valeur = int.Parse(a[3], System.Globalization.CultureInfo.InvariantCulture);
                    if (amd) Adlx.Regler(a[2], valeur); else Nvapi.Regler(a[2], valeur);
                    return 0;
                }
                if (a[0] == "resolutions") { foreach (SurMesure s in Resolutions.Lire(a[2])) Console.WriteLine(string.Join("\t", s.Largeur, s.Hauteur, s.Frequence)); return 0; }
                if (a[0] == "creer" || a[0] == "enlever")
                {
                    var n = Array.ConvertAll(new[] { a[3], a[4], a[5] }, delegate(string x) { return int.Parse(x, System.Globalization.CultureInfo.InvariantCulture); });
                    if (a[0] == "creer") Resolutions.Creer(a[2], n[0], n[1], n[2]); else Resolutions.Enlever(a[2], n[0], n[1], n[2]);
                    return 0;
                }
                foreach (OptionCarte o in amd ? Adlx.Lire() : Nvapi.Lire())
                    Console.WriteLine(string.Join("\t", o.Cle, o.Possible ? "1" : "0", o.Valeur, o.Min, o.Max));
                return 0;
            }
            catch (DllNotFoundException) { Console.WriteLine("Le pilote de la carte graphique n'est pas installé, ou il est trop ancien."); }
            catch (EntryPointNotFoundException) { Console.WriteLine("Le pilote de la carte graphique est trop ancien."); }
            catch (Exception e) { Console.WriteLine(e.Message); }
            return 1;
        }
    }

    public class OptionCarte
    {
        public string Cle;
        public bool Possible;
        public int Valeur;      // 0 ou 1 pour un interrupteur, sinon la valeur du menu
        public int Min, Max;
    }

    // Les objets ADLX sont des interfaces C++ : on appelle leurs fonctions par leur rang dans la table.
    public static class Adlx
    {
        [DllImport("amdadlx64.dll", CallingConvention = CallingConvention.Cdecl)] static extern int ADLXQueryFullVersion(out ulong version);
        [DllImport("amdadlx64.dll", CallingConvention = CallingConvention.Cdecl)] static extern int ADLXInitialize(ulong version, out IntPtr systeme);
        [DllImport("amdadlx64.dll", CallingConvention = CallingConvention.Cdecl)] static extern int ADLXTerminate();

        internal delegate int Objet(IntPtr soi, out IntPtr objet);
        internal delegate int ObjetDe(IntPtr soi, IntPtr carte, out IntPtr objet);
        internal delegate int ObjetNumero(IntPtr soi, uint numero, out IntPtr objet);
        delegate int Demande(IntPtr soi, [MarshalAs(UnmanagedType.LPWStr)] string nom, out IntPtr objet);
        internal delegate uint Nombre(IntPtr soi);
        internal delegate int LireOctet(IntPtr soi, out byte valeur);
        delegate int LireEntier(IntPtr soi, out int valeur);
        delegate int LirePlage(IntPtr soi, out Plage valeur);
        delegate int EcrireOctet(IntPtr soi, byte valeur);
        delegate int EcrireEntier(IntPtr soi, int valeur);
        [StructLayout(LayoutKind.Sequential)] struct Plage { public int Min, Max, Pas; }

        class Reglage { public string Cle; public int Rang, Ecrire; public bool Carte, Recent; }
        static readonly Reglage[] Tous =
        {
            new Reglage { Cle = "AntiLag", Rang = 3, Ecrire = 5, Carte = true },
            new Reglage { Cle = "FluidMotion", Rang = 17, Ecrire = 5, Recent = true },
            new Reglage { Cle = "SuperResolution", Rang = 14, Ecrire = 5 },
            new Reglage { Cle = "Nettete", Rang = 6, Ecrire = 7, Carte = true },
            new Reglage { Cle = "Boost", Rang = 5, Ecrire = 7, Carte = true },
            new Reglage { Cle = "Chill", Rang = 4, Ecrire = 8, Carte = true },
            new Reglage { Cle = "SynchroAmelioree", Rang = 7, Ecrire = 5, Carte = true },
            new Reglage { Cle = "Verticale", Rang = 8, Ecrire = 6, Carte = true },
            new Reglage { Cle = "LimiteFps", Rang = 9, Ecrire = 7, Carte = true }
        };

        internal static T F<T>(IntPtr objet, int rang) where T : class
        {
            IntPtr f = Marshal.ReadIntPtr(Marshal.ReadIntPtr(objet), rang * IntPtr.Size);
            return (T)(object)Marshal.GetDelegateForFunctionPointer(f, typeof(T));
        }
        internal static bool Ok(int code) { return code >= 0 && code <= 2; }   // réussi, déjà activé, déjà démarré
        internal static void Verifier(int code, string quoi) { if (!Ok(code)) throw new Exception("Le pilote AMD a refusé : " + quoi + " (code " + code + ")."); }
        internal static void Liberer(IntPtr objet) { if (objet != IntPtr.Zero) F<Nombre>(objet, 1)(objet); }

        // Ouvre ADLX sur la carte dédiée qui a le plus de mémoire, le temps de l'action.
        static void Avec(Action<IntPtr, IntPtr, IntPtr> action)
        {
            if (IntPtr.Size != 8) throw new Exception("Lecture possible seulement en 64 bits.");
            ulong version; IntPtr systeme, liste = IntPtr.Zero, services = IntPtr.Zero, recents = IntPtr.Zero, carte = IntPtr.Zero;
            Verifier(ADLXQueryFullVersion(out version), "version");
            Verifier(ADLXInitialize(version, out systeme), "ouverture");
            try
            {
                Verifier(F<Objet>(systeme, 1)(systeme, out liste), "liste des cartes");
                uint n = F<Nombre>(liste, 3)(liste);
                long meilleur = -1;
                for (uint i = 0; i < n; i++)
                {
                    IntPtr c; int type, memoire;
                    if (!Ok(F<ObjetNumero>(liste, 11)(liste, i, out c))) continue;
                    F<LireEntier>(c, 5)(c, out type); F<LireEntier>(c, 11)(c, out memoire);
                    long score = (type == 2 ? 1L << 40 : 0) + (uint)memoire;
                    if (score > meilleur) { Liberer(carte); carte = c; meilleur = score; } else Liberer(c);
                }
                if (carte == IntPtr.Zero) throw new Exception("Le pilote AMD ne voit aucune carte.");
                Verifier(F<Objet>(systeme, 7)(systeme, out services), "réglages 3D");
                if (!Ok(F<Demande>(services, 2)(services, "IADLX3DSettingsServices1", out recents))) recents = IntPtr.Zero;
                action(services, recents, carte);
            }
            finally { Liberer(recents); Liberer(services); Liberer(carte); Liberer(liste); ADLXTerminate(); }
        }

        // Chaque écran branché, avec les services qui savent le régler.
        internal static void AvecEcrans(Action<IntPtr, IntPtr> action)
        {
            if (IntPtr.Size != 8) throw new Exception("Lecture possible seulement en 64 bits.");
            ulong version; IntPtr systeme, services = IntPtr.Zero, ecrans = IntPtr.Zero;
            Verifier(ADLXQueryFullVersion(out version), "version");
            Verifier(ADLXInitialize(version, out systeme), "ouverture");
            try
            {
                Verifier(F<Objet>(systeme, 3)(systeme, out services), "écrans");
                Verifier(F<Objet>(services, 4)(services, out ecrans), "liste des écrans");
                uint n = F<Nombre>(ecrans, 3)(ecrans);
                for (uint i = 0; i < n; i++)
                {
                    IntPtr ecran;
                    if (!Ok(F<ObjetNumero>(ecrans, 11)(ecrans, i, out ecran))) continue;
                    try { action(services, ecran); } finally { Liberer(ecran); }
                }
            }
            finally { Liberer(ecrans); Liberer(services); ADLXTerminate(); }
        }

        static IntPtr Trouver(Reglage r, IntPtr services, IntPtr recents, IntPtr carte)
        {
            IntPtr source = r.Recent ? recents : services, o = IntPtr.Zero;
            if (source == IntPtr.Zero) return o;
            int code = r.Carte ? F<ObjetDe>(source, r.Rang)(source, carte, out o) : F<Objet>(source, r.Rang)(source, out o);
            return Ok(code) ? o : IntPtr.Zero;
        }

        public static List<OptionCarte> Lire()
        {
            var resultat = new List<OptionCarte>();
            Avec(delegate(IntPtr services, IntPtr recents, IntPtr carte)
            {
                foreach (Reglage r in Tous)
                {
                    var option = new OptionCarte { Cle = r.Cle };
                    resultat.Add(option);
                    IntPtr o = Trouver(r, services, recents, carte);
                    if (o == IntPtr.Zero) continue;
                    try
                    {
                        byte b; int v;
                        option.Possible = Ok(F<LireOctet>(o, 3)(o, out b)) && b != 0;
                        if (!option.Possible) continue;
                        if (r.Cle == "Verticale") { option.Possible = Ok(F<LireEntier>(o, 5)(o, out v)); option.Valeur = v; continue; }
                        bool actif = Ok(F<LireOctet>(o, 4)(o, out b)) && b != 0;
                        option.Valeur = actif ? 1 : 0;
                        if (r.Cle != "LimiteFps") continue;
                        Plage p; F<LirePlage>(o, 5)(o, out p);
                        option.Min = p.Min; option.Max = p.Max;
                        if (actif && Ok(F<LireEntier>(o, 6)(o, out v))) option.Valeur = v;
                    }
                    finally { Liberer(o); }
                }
            });
            return resultat;
        }

        public static void Regler(string cle, int valeur)
        {
            Reglage r = Array.Find(Tous, delegate(Reglage x) { return x.Cle == cle; });
            if (r == null) throw new Exception("Réglage inconnu : " + cle);
            Avec(delegate(IntPtr services, IntPtr recents, IntPtr carte)
            {
                IntPtr o = Trouver(r, services, recents, carte);
                if (o == IntPtr.Zero) throw new Exception("Ce réglage n'existe pas sur cette carte.");
                try
                {
                    if (cle == "Verticale") { Verifier(F<EcrireEntier>(o, r.Ecrire)(o, valeur), cle); return; }
                    Verifier(F<EcrireOctet>(o, r.Ecrire)(o, (byte)(valeur != 0 ? 1 : 0)), cle);
                    if (cle == "LimiteFps" && valeur != 0) Verifier(F<EcrireEntier>(o, 8)(o, valeur), cle);
                }
                finally { Liberer(o); }
            });
        }
    }

    public static class Nvapi
    {
        [DllImport("nvapi64.dll", EntryPoint = "nvapi_QueryInterface", CallingConvention = CallingConvention.Cdecl)] static extern IntPtr Trouver(uint id);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Simple();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Creer(out IntPtr session);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Session(IntPtr session);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Profil(IntPtr session, out IntPtr profil);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int LireReglage(IntPtr session, IntPtr profil, uint id, IntPtr reglage);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int EcrireReglage(IntPtr session, IntPtr profil, IntPtr reglage);

        const int Taille = 12320, Version = 0x00013020, PlaceId = 4100, PlaceType = 4104, PlaceValeur = 8220, Absent = -160;

        class Reglage { public string Cle; public uint Id; public int Defaut, Max; }
        static readonly Reglage[] Tous =
        {
            new Reglage { Cle = "Latence", Id = 0x007BA09E, Defaut = 0 },
            new Reglage { Cle = "Alimentation", Id = 0x1057EB71, Defaut = 5 },
            new Reglage { Cle = "Verticale", Id = 0x00A879CF, Defaut = 0x60925292 },
            new Reglage { Cle = "LimiteFps", Id = 0x10835002, Defaut = 0, Max = 1000 },
            new Reglage { Cle = "Textures", Id = 0x00CE2691, Defaut = 0 }
        };

        static T F<T>(uint id) where T : class
        {
            IntPtr f = Trouver(id);
            if (f == IntPtr.Zero) throw new Exception("Ce pilote NVIDIA ne propose pas cette fonction.");
            return (T)(object)Marshal.GetDelegateForFunctionPointer(f, typeof(T));
        }
        static void Verifier(int code)
        {
            if (code == -137) throw new Exception("Le pilote NVIDIA demande les droits administrateur pour ce réglage.");
            if (code != 0) throw new Exception("Le pilote NVIDIA a refusé (code " + code + ").");
        }

        static void Avec(Action<IntPtr, IntPtr> action)
        {
            if (IntPtr.Size != 8) throw new Exception("Lecture possible seulement en 64 bits.");
            Verifier(F<Simple>(0x0150e828)());
            IntPtr session = IntPtr.Zero, profil;
            try
            {
                Verifier(F<Creer>(0x0694d52e)(out session));
                Verifier(F<Session>(0x375dbd6b)(session));
                Verifier(F<Profil>(0x617bff9f)(session, out profil));   // profil général en cours
                action(session, profil);
            }
            finally { if (session != IntPtr.Zero) F<Session>(0xdad9cff8)(session); F<Simple>(0xd22bdd7e)(); }
        }

        static IntPtr Bloc()
        {
            IntPtr b = Marshal.AllocHGlobal(Taille);
            Marshal.Copy(new byte[Taille], 0, b, Taille);
            Marshal.WriteInt32(b, Version);
            return b;
        }

        // Vérifie que le pilote a bien répondu sur le réglage demandé, avec un nombre : sinon rien n'est montré ni changé.
        static bool Lire(IntPtr session, IntPtr profil, Reglage r, out int valeur)
        {
            valeur = r.Defaut;
            IntPtr b = Bloc();
            try
            {
                int code = F<LireReglage>(0x73bf8338)(session, profil, r.Id, b);
                if (code == Absent) return true;
                if (code != 0 || (uint)Marshal.ReadInt32(b, PlaceId) != r.Id || Marshal.ReadInt32(b, PlaceType) != 0) return false;
                valeur = Marshal.ReadInt32(b, PlaceValeur);
                return true;
            }
            finally { Marshal.FreeHGlobal(b); }
        }

        public static List<OptionCarte> Lire()
        {
            var resultat = new List<OptionCarte>();
            Avec(delegate(IntPtr session, IntPtr profil)
            {
                foreach (Reglage r in Tous)
                {
                    int v; bool possible = Lire(session, profil, r, out v);
                    resultat.Add(new OptionCarte { Cle = r.Cle, Possible = possible, Valeur = v, Min = 20, Max = r.Max });
                }
            });
            return resultat;
        }

        public static void Regler(string cle, int valeur)
        {
            Reglage r = Array.Find(Tous, delegate(Reglage x) { return x.Cle == cle; });
            if (r == null) throw new Exception("Réglage inconnu : " + cle);
            Avec(delegate(IntPtr session, IntPtr profil)
            {
                int avant;
                if (!Lire(session, profil, r, out avant)) throw new Exception("Le pilote NVIDIA n'a pas reconnu ce réglage : rien n'a été changé.");
                IntPtr b = Bloc();
                try
                {
                    Marshal.WriteInt32(b, PlaceId, (int)r.Id);
                    Marshal.WriteInt32(b, PlaceValeur, valeur);
                    Verifier(F<EcrireReglage>(0x577dd202)(session, profil, b));
                }
                finally { Marshal.FreeHGlobal(b); }
                int apres;
                if (!Lire(session, profil, r, out apres) || apres != valeur) throw new Exception("Le pilote NVIDIA n'a pas gardé ce réglage.");
                Verifier(F<Session>(0xfcbc7e14)(session));   // enregistre
            });
        }
    }
}
