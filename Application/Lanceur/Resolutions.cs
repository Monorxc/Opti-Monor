// Les résolutions sur mesure des cartes AMD, pour l'onglet Écrans : les lire, en créer une, en enlever une. Compilé dans Carte.exe (voir Carte.cs).
// L'écran est reconnu par son EDID, la carte d'identité que chaque moniteur donne à Windows et au pilote.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace OptiMonor
{
    // Les minutages d'une image envoyée à l'écran, comme le pilote les attend. Même ordre que ADLX_CustomResolution.
    [StructLayout(LayoutKind.Sequential)]
    public struct SurMesure
    {
        public int Largeur, Hauteur, Frequence, Entrelace, Norme;
        public int Horloge;   // en kHz
        public int Options, TotalH, TotalV, VisibleH, VisibleV, AvantH, AvantV, SynchroH, SynchroV, PolariteH, PolariteV;
    }

    public static class Resolutions
    {
        const int NormeReduite = 1;   // CVT-RB : la norme des écrans plats

        [UnmanagedFunctionPointer(CallingConvention.StdCall, CharSet = CharSet.Ansi)] delegate int LireTexte(IntPtr o, out IntPtr texte);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int LireValeur(IntPtr o, out SurMesure valeur);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int EcrireValeur(IntPtr o, SurMesure valeur);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int Envoyer(IntPtr o, IntPtr resolution);

        // La norme CVT-RB de VESA : l'horloge et les marges pour cette taille et cette fréquence.
        public static SurMesure Calculer(int largeur, int hauteur, int frequence)
        {
            int synchro = 10;   // la norme reconnaît les formats courants à cette valeur
            if (Format(largeur, hauteur, 4, 3)) synchro = 4;
            else if (Format(largeur, hauteur, 16, 9)) synchro = 5;
            else if (Format(largeur, hauteur, 16, 10)) synchro = 6;
            else if (Format(largeur, hauteur, 5, 4) || Format(largeur, hauteur, 15, 9)) synchro = 7;
            double ligne = (1000000.0 / frequence - 460) / hauteur;   // durée d'une ligne, en microsecondes
            int vide = Math.Max((int)(460 / ligne) + 1, 3 + synchro + 6);
            int totalH = largeur + 160, totalV = hauteur + vide;
            int horloge = (int)((long)frequence * totalV * totalH / 250000) * 250;
            return new SurMesure { Largeur = largeur, Hauteur = hauteur, Frequence = frequence, Norme = NormeReduite, Horloge = horloge, TotalH = totalH, TotalV = totalV, VisibleH = largeur, VisibleV = hauteur, AvantH = 48, AvantV = 3, SynchroH = 32, SynchroV = synchro, PolariteV = 1 };
        }
        static bool Format(int largeur, int hauteur, int l, int h) { return hauteur * l % h == 0 && Math.Abs(hauteur * l / h - largeur) < 8; }

        // Ouvre ce que le pilote propose pour cet écran, le temps de l'action. Deux moniteurs identiques ont le même EDID : tous les deux sont servis.
        static void Avec(string edid, Action<IntPtr> action)
        {
            bool vu = false, possible = false;
            Adlx.AvecEcrans(delegate(IntPtr services, IntPtr ecran)
            {
                IntPtr texte;
                if (!Adlx.Ok(Adlx.F<LireTexte>(ecran, 7)(ecran, out texte)) || !Meme(Marshal.PtrToStringAnsi(texte), edid)) return;
                vu = true;
                IntPtr sur;
                if (!Adlx.Ok(Adlx.F<Adlx.ObjetDe>(services, 18)(services, ecran, out sur)) || sur == IntPtr.Zero) return;
                try { byte b; if (Adlx.Ok(Adlx.F<Adlx.LireOctet>(sur, 3)(sur, out b)) && b != 0) { possible = true; action(sur); } }
                finally { Adlx.Liberer(sur); }
            });
            if (!vu) throw new Exception("Le pilote AMD ne reconnaît pas cet écran.");
            if (!possible) throw new Exception("Le pilote AMD ne permet pas de résolution sur mesure sur cet écran.");
        }
        // Le pilote peut écrire l'EDID avec des espaces, et n'en donner que le premier bloc (128 octets).
        static bool Meme(string un, string deux)
        {
            un = Nettoyer(un); deux = Nettoyer(deux);
            return un.Length >= 256 && deux.Length >= 256 && string.CompareOrdinal(un, 0, deux, 0, 256) == 0;
        }
        static string Nettoyer(string t) { return (t ?? "").Replace(" ", "").Replace("-", "").Replace("0x", "").Replace(",", "").ToUpperInvariant(); }

        static void Chacune(IntPtr sur, Action<IntPtr, SurMesure> action)
        {
            IntPtr liste;
            if (!Adlx.Ok(Adlx.F<Adlx.Objet>(sur, 4)(sur, out liste)) || liste == IntPtr.Zero) return;
            try
            {
                uint n = Adlx.F<Adlx.Nombre>(liste, 3)(liste);
                for (uint i = 0; i < n; i++)
                {
                    IntPtr r; SurMesure v;
                    if (!Adlx.Ok(Adlx.F<Adlx.ObjetNumero>(liste, 11)(liste, i, out r))) continue;
                    try { if (Adlx.Ok(Adlx.F<LireValeur>(r, 3)(r, out v))) action(r, v); } finally { Adlx.Liberer(r); }
                }
            }
            finally { Adlx.Liberer(liste); }
        }

        public static List<SurMesure> Lire(string edid)
        {
            var toutes = new List<SurMesure>();
            Avec(edid, delegate(IntPtr sur) { Chacune(sur, delegate(IntPtr r, SurMesure v) { if (!toutes.Contains(v)) toutes.Add(v); }); });
            return toutes;
        }

        // Ce que le pilote envoie en ce moment : sert à vérifier que la lecture tombe juste.
        public static SurMesure Actuelle(string edid)
        {
            var lue = new SurMesure();
            Avec(edid, delegate(IntPtr sur)
            {
                IntPtr r; Adlx.Verifier(Adlx.F<Adlx.Objet>(sur, 5)(sur, out r), "résolution en cours");
                try { Adlx.Verifier(Adlx.F<LireValeur>(r, 3)(r, out lue), "résolution en cours"); } finally { Adlx.Liberer(r); }
            });
            return lue;
        }

        // Le pilote ajoute la résolution à la liste de Windows. L'image, elle, ne change pas encore.
        public static void Creer(string edid, int largeur, int hauteur, int frequence)
        {
            Avec(edid, delegate(IntPtr sur)
            {
                IntPtr r; Adlx.Verifier(Adlx.F<Adlx.Objet>(sur, 5)(sur, out r), "résolution en cours");
                try
                {
                    Adlx.Verifier(Adlx.F<EcrireValeur>(r, 4)(r, Calculer(largeur, hauteur, frequence)), "ces dimensions");
                    Adlx.Verifier(Adlx.F<Envoyer>(sur, 6)(sur, r), largeur + " × " + hauteur + " à " + frequence + " Hz");
                }
                finally { Adlx.Liberer(r); }
            });
        }

        public static void Enlever(string edid, int largeur, int hauteur, int frequence)
        {
            bool trouvee = false;
            Avec(edid, delegate(IntPtr sur)
            {
                Chacune(sur, delegate(IntPtr r, SurMesure v)
                {
                    if (v.Largeur != largeur || v.Hauteur != hauteur || v.Frequence != frequence) return;
                    trouvee = true;
                    Adlx.Verifier(Adlx.F<Envoyer>(sur, 7)(sur, r), "enlever cette résolution");
                });
            });
            if (!trouvee) throw new Exception("Cette résolution n'est plus dans le pilote.");
        }
    }
}
