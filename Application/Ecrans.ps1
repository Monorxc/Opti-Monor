# Onglet Écrans : choisir la fréquence et le HDR de chaque écran branché, quel que soit le PC.
# Chargé par Application.ps1. Indépendant du Mode Jeu, et sans droits administrateur.
# Une nouvelle fréquence s'essaie 15 secondes : sans confirmation, l'ancienne revient toute seule.

$FichierEcrans = Join-Path $Donnees 'ecrans.json'   # fréquence habituelle de chaque écran
$DureeEssai = 15
$Cartes = [ordered]@{}        # Id de l'écran -> écran lu, titre, contrôles
$script:Habituelles = $null
$script:Essai = $null         # fréquence en attente de confirmation
$script:Changement = $null    # demande en cours auprès de Windows
$script:OrdreEcrans = @()     # Id des écrans, de gauche à droite comme sur le bureau
$script:Secondes = 0

# ------------------------------------------------------------ API Windows ------

$CodeAffichage = @'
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
'@

# Les quatre seuls points de contact avec Windows : les tests les remplacent par de faux écrans.
function Read-Ecrans { [OptiMonor.Affichage]::Lire() }
function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives) {
    [OptiMonor.Affichage]::AppliquerAsync($Peripherique, $Frequence, $Memoriser, $Tentatives)
}
function Start-Hdr([string]$Peripherique, [bool]$Actif) { [OptiMonor.Affichage]::ReglerHdrAsync($Peripherique, $Actif) }
function Set-FrequenceDirecte([string]$Peripherique, [int]$Frequence) { [void][OptiMonor.Affichage]::Appliquer($Peripherique, $Frequence, $false) }

# -------------------------------------------------- Fréquences habituelles ------

function Read-Habituelles {
    # Fichier absent ou abîmé : on repart des fréquences actuelles.
    try { ConvertTo-Table (Get-Content -LiteralPath $FichierEcrans -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json) } catch { @{} }
}

function Set-Habituelle([string]$Id, [int]$Frequence) {
    $script:Habituelles[$Id] = $Frequence
    Write-Json $FichierEcrans $script:Habituelles
}

# ----------------------------------------------------------------- Cartes ------

$ModeleCarte = @'
<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
      Margin="0,14,20,0" VerticalAlignment="Top" HorizontalAlignment="Center">
  <Grid.RowDefinitions>
    <RowDefinition Height="Auto"/><RowDefinition Height="Auto" SharedSizeGroup="Frequences"/>
    <RowDefinition Height="Auto" SharedSizeGroup="Dessin"/><RowDefinition Height="Auto"/>
  </Grid.RowDefinitions>
  <TextBlock x:Name="Titre" FontFamily="Bahnschrift, Segoe UI" FontSize="20" Margin="0,0,0,10"/>
  <WrapPanel x:Name="Frequences" Grid.Row="1" Margin="0,0,-8,8"/>
  <!-- Le dessin garde les proportions du vrai écran : large, ultra-large ou vertical. -->
  <StackPanel Grid.Row="2" VerticalAlignment="Bottom" HorizontalAlignment="Center">
    <Border x:Name="Cadre" Background="{DynamicResource Trait}" CornerRadius="7" Padding="6" HorizontalAlignment="Center">
      <Border x:Name="Dalle" Background="{DynamicResource Dalle}" CornerRadius="2">
        <Viewbox x:Name="Image" StretchDirection="DownOnly" Margin="8">
          <StackPanel Orientation="Horizontal">
            <TextBlock x:Name="Nombre" FontFamily="Bahnschrift, Segoe UI" FontSize="56"/>
            <TextBlock Text="Hz" FontSize="20" VerticalAlignment="Bottom" Margin="8,0,0,10" Foreground="{DynamicResource Discret}"/>
          </StackPanel>
        </Viewbox>
      </Border>
    </Border>
    <Rectangle Width="34" Height="12" Fill="{DynamicResource Trait}" HorizontalAlignment="Center"/>
    <Rectangle Width="104" Height="5" RadiusX="2.5" RadiusY="2.5" Fill="{DynamicResource Trait}" HorizontalAlignment="Center"/>
  </StackPanel>
  <StackPanel Grid.Row="3" Margin="0,12,0,0">
    <TextBlock x:Name="Nom" FontWeight="SemiBold" TextAlignment="Center" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Resolution" FontSize="13" TextAlignment="Center" Margin="0,2,0,0" Foreground="{DynamicResource Discret}"/>
    <StackPanel Orientation="Horizontal" HorizontalAlignment="Center" Height="28">
      <TextBlock x:Name="Habituelle" FontSize="13" VerticalAlignment="Center" Foreground="{DynamicResource Discret}"/>
      <Button x:Name="LienHabituelle" Style="{DynamicResource Lien}" Content="En faire l'habituelle" Margin="12,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
    <StackPanel Orientation="Horizontal" HorizontalAlignment="Center" Margin="0,8,0,0" Height="28">
      <TextBlock x:Name="TexteHdr" VerticalAlignment="Center"/>
      <ToggleButton x:Name="Hdr" Style="{DynamicResource Bascule}" Foreground="{DynamicResource Discret}" Margin="12,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </StackPanel>
</Grid>
'@

function Get-TitreEcran([int]$Index) {
    $rangs = 'First', 'Second', 'Third', 'Fourth', 'Fifth', 'Sixth'
    if ($Index -lt $rangs.Count) { "$($rangs[$Index]) screen" } else { "Screen $($Index + 1)" }
}

function New-Carte($Ecran, [string]$Titre) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleCarte)
    $c = @{ Ecran = $null; Titre = $Titre; Bloc = $bloc; Attente = $false }
    foreach ($nom in 'Frequences', 'Cadre', 'Dalle', 'Image', 'Nombre', 'Nom', 'Resolution', 'Habituelle', 'LienHabituelle', 'TexteHdr', 'Hdr') { $c[$nom] = $bloc.FindName($nom) }
    $bloc.FindName('Titre').Text = $Titre
    $c.LienHabituelle.Tag = $Ecran.Id
    $c.LienHabituelle.Add_Click({ param($source)
            $carte = $Cartes[[string]$source.Tag]
            if (-not (Test-VueActive)) {   # « Retirer de ce profil »
                foreach ($partie in 'Frequence', 'Hdr') { Set-EnAttente $partie $carte.Ecran.Id (Get-NomPartie $carte $partie) $null $null $carte.Titre }
                return Update-Carte $carte
            }
            Set-Habituelle $carte.Ecran.Id $carte.Ecran.Frequence
            Update-Carte $carte
            Update-Pied
            Set-Statut "$($carte.Titre) : $($carte.Ecran.Frequence) Hz est maintenant la fréquence habituelle."
        })
    $c.Hdr.Tag = $Ecran.Id
    [Windows.Automation.AutomationProperties]::SetName($c.Hdr, "HDR, $Titre")
    $c.Hdr.Add_Checked({ param($source) if (-not $script:Affichage) { Select-Hdr $source.Tag $true } })
    $c.Hdr.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-Hdr $source.Tag $false } })
    $c
}

# Montre l'état de l'écran, ou ce que retient le profil affiché s'il n'est pas actif (Vue.ps1).
function Update-Carte($c) {
    $e = $c.Ecran
    $actif = Test-VueActive
    $frequence = Get-ValeurVue Frequence $e.Id $e.Frequence
    $hdr = Get-ValeurVue Hdr $e.Id ([bool]$e.Hdr)
    if ("$($c.Frequences.Children | ForEach-Object { $_.Tag.Frequence })" -ne "$($e.Frequences)") {
        $c.Frequences.Children.Clear()
        foreach ($f in $e.Frequences) {
            $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = "$f Hz"; Tag = @{ Id = $e.Id; Frequence = $f }; Style = $Fenetre.FindResource('Frequence') }
            # Checked/Unchecked plutôt que Click : marche aussi avec un lecteur d'écran, comme les interrupteurs.
            $bouton.Add_Checked({ param($source) if (-not $script:Affichage) { Select-Frequence $source.Tag.Id $source.Tag.Frequence } })
            $bouton.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-Frequence $source.Tag.Id $source.Tag.Frequence } })
            [void]$c.Frequences.Children.Add($bouton)
        }
    }
    $script:Affichage = $true   # changement fait par le programme, pas par un clic
    foreach ($bouton in $c.Frequences.Children) { $bouton.IsChecked = $bouton.Tag.Frequence -eq $frequence }
    $c.Hdr.IsChecked = $hdr
    $script:Affichage = $false
    $c.Hdr.Visibility = if ($e.HdrPossible) { 'Visible' } else { 'Collapsed' }
    $c.TexteHdr.Text = if (-not $e.HdrPossible) { 'Pas de HDR sur cet écran' } elseif ($null -eq $hdr) { 'HDR : pas dans ce profil' } else { 'HDR' }
    $c.TexteHdr.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($e.HdrPossible) { 'Texte' } else { 'Discret' }))

    $nombre = if ($frequence) { "$frequence" } else { '–' }
    if ($c.Nombre.Text -and $c.Nombre.Text -ne $nombre -and [Windows.SystemParameters]::ClientAreaAnimation) {
        $c.Image.BeginAnimation([Windows.UIElement]::OpacityProperty, [Windows.Media.Animation.DoubleAnimation]::new(0, 1, [Windows.Duration]::new([timespan]::FromMilliseconds(350))))
    }
    $c.Nombre.Text = $nombre
    $c.Image.Visibility = if ($c.Attente) { 'Hidden' } else { 'Visible' }
    $enEssai = $script:Essai -and $script:Essai.Id -eq $e.Id
    $c.Cadre.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, $(if ($enEssai) { 'Accent' } else { 'Trait' }))

    $c.Nom.Text = $e.Nom
    $c.Resolution.Text = "$($e.Largeur) × $($e.Hauteur)$(if ($e.Principal) { ', écran principal' })"
    $habituelle = $script:Habituelles[$e.Id]
    $c.Habituelle.Text = if (-not $actif) { if ($frequence) { '' } else { 'Pas dans ce profil' } } elseif ($frequence -ne $e.Frequence) { "Encore à $($e.Frequence) Hz pour l'instant" } elseif ($e.Frequence -eq $habituelle) { 'Fréquence habituelle' } else { "Habituelle : $habituelle Hz" }
    $c.LienHabituelle.Content = if ($actif) { 'En faire l''habituelle' } else { 'Retirer de ce profil' }
    $c.LienHabituelle.Margin = if ($c.Habituelle.Text) { '12,0,0,0' } else { '0' }
    $lien = if ($actif) { $frequence -eq $e.Frequence -and $e.Frequence -ne $habituelle -and -not $script:Essai } else { $frequence -or $null -ne $hdr }
    $c.LienHabituelle.Visibility = if ($lien) { 'Visible' } else { 'Collapsed' }
}

# Range les écrans comme sur le bureau : l'écran principal au milieu, les autres à sa gauche ou à sa droite.
# Renvoie leurs Id de gauche à droite, et combien de places laisser vides pour que le principal soit au centre.
function Get-Placement($Ecrans) {
    $principal = $Ecrans | Where-Object { $_.Principal } | Select-Object -First 1
    if (-not $principal) { $principal = $Ecrans | Select-Object -First 1 }
    $centre = { param($e) $e.X + $e.Largeur / 2 }
    $gauche = @($Ecrans | Where-Object { $_.Id -ne $principal.Id -and (& $centre $_) -lt (& $centre $principal) } | Sort-Object X, Y)
    $droite = @($Ecrans | Where-Object { $_.Id -ne $principal.Id -and (& $centre $_) -ge (& $centre $principal) } | Sort-Object X, Y)
    $cote = [math]::Max($gauche.Count, $droite.Count)
    @{ Ordre = @(@($gauche) + @($principal) + @($droite) | Where-Object { $_ } | ForEach-Object { $_.Id }); Vides = $cote - $gauche.Count; Colonnes = 2 * $cote + 1 }
}

# Relit les écrans branchés, ou montre ceux qui viennent d'être lus. Le principal porte le numéro 1, les autres suivent de gauche à droite.
function Update-Ecrans($Lus) {
    if ($null -eq $Lus) { Stop-Lectures Read-EcransApart; $Lus = @(Read-Ecrans) }
    $ecrans = @($Lus | Sort-Object @{ Expression = { -not $_.Principal } }, X, Y)
    foreach ($e in $ecrans) {
        # Dossier en lecture seule (clé USB protégée...) : le choix vaut quand même jusqu'à la fermeture.
        if (-not $script:Habituelles.ContainsKey($e.Id)) { try { Set-Habituelle $e.Id $e.Frequence } catch { } }
    }

    $placement = Get-Placement $ecrans
    if (($ecrans.Id -join '|') -ne ($Cartes.Keys -join '|') -or ($placement.Ordre -join '|') -ne ($script:OrdreEcrans -join '|')) {
        $Cartes.Clear()
        $UI.ListeEcrans.Children.Clear()
        for ($i = 0; $i -lt $ecrans.Count; $i++) {
            $c = New-Carte $ecrans[$i] (Get-TitreEcran $i)
            $Cartes[$ecrans[$i].Id] = $c
        }
        foreach ($id in $placement.Ordre) { [void]$UI.ListeEcrans.Children.Add($Cartes[$id].Bloc) }
    }
    $script:OrdreEcrans = $placement.Ordre
    $script:Placement = $placement
    foreach ($e in $ecrans) { $Cartes[$e.Id].Ecran = $e; Update-Carte $Cartes[$e.Id] }
    $UI.AucunEcran.Visibility = if ($ecrans) { 'Collapsed' } else { 'Visible' }
    Update-TailleCartes
    if ($UI.OngletAccueil.IsChecked) { Update-TuileEcrans }   # écran branché, ou fréquence changée ailleurs
    Update-Pied
}

# Autant de cartes côte à côte que la fenêtre le permet, et des dessins à la bonne taille.
function Update-TailleCartes {
    $largeur = $UI.ListeEcrans.ActualWidth
    if (-not $Cartes.Count -or $largeur -le 0) { return }
    # Le principal au centre si la place le permet, sinon côte à côte dans le même ordre.
    $centre = $largeur / $script:Placement.Colonnes -ge 270
    $colonnes = if ($centre) { $script:Placement.Colonnes } else { [math]::Max(1, [math]::Min($Cartes.Count, [math]::Floor($largeur / 290))) }
    $UI.ListeEcrans.FirstColumn = 0   # doit toujours rester plus petit que Columns
    $UI.ListeEcrans.Columns = $colonnes
    if ($centre) { $UI.ListeEcrans.FirstColumn = $script:Placement.Vides }
    $carte = [math]::Min(400, $largeur / $colonnes - 20)
    $max = [math]::Min(320, $carte - 20)
    foreach ($c in $Cartes.Values) {
        $c.Bloc.Width = $carte
        $echelle = [math]::Min($max / $c.Ecran.Largeur, $max * 9 / 16 / $c.Ecran.Hauteur)
        $c.Dalle.Width = $c.Ecran.Largeur * $echelle
        $c.Dalle.Height = $c.Ecran.Hauteur * $echelle
    }
}

# ------------------------------------------------------- Changer et essayer ------

# Demande le changement sans figer la fenêtre, puis appelle $Ensuite avec l'erreur éventuelle.
function Start-Changement([string]$Id, [string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [scriptblock]$Ensuite, [int]$Tentatives = 1) {
    Wait-Changement $Id { Start-Frequence $Peripherique $Frequence $Memoriser $Tentatives } $Ensuite
}
function Start-ChangementHdr([string]$Id, [string]$Peripherique, [bool]$Actif, [scriptblock]$Ensuite) { Wait-Changement $Id { Start-Hdr $Peripherique $Actif } $Ensuite }

function Wait-Changement([string]$Id, [scriptblock]$Demande, [scriptblock]$Ensuite) {
    $script:Occupe = $true
    if ($Cartes[$Id]) { $Cartes[$Id].Attente = $true; Update-Carte $Cartes[$Id] }
    Update-Pied
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(100) }
    $script:Changement = @{ Id = $Id; Tache = (& $Demande); Ensuite = $Ensuite; Minuteur = $minuteur }
    $minuteur.Add_Tick({
            $fini = $script:Changement
            if (-not $fini.Tache.IsCompleted) { return }
            $fini.Minuteur.Stop()
            $script:Occupe = $false
            $erreur = if ($fini.Tache.IsFaulted) { $fini.Tache.Exception.InnerException.Message } else { $fini.Tache.Result }
            if ($Cartes[$fini.Id]) { $Cartes[$fini.Id].Attente = $false }
            & $fini.Ensuite $erreur
            Update-Ecrans
        })
    $minuteur.Start()
}

# Un clic prépare le changement : « Appliquer les paramètres » le fera (Vue.ps1).
function Get-NomPartie($Carte, [string]$Partie) { if ($Partie -eq 'Hdr') { "$($Carte.Titre), HDR" } else { $Carte.Titre } }
function Select-Frequence([string]$Id, [int]$Frequence) {
    $c = $Cartes[$Id]
    if (-not $script:Occupe -and -not $script:Essai) { Switch-EnAttente Frequence $Id $c.Titre $Frequence $c.Ecran.Frequence $c.Titre }
    Update-Carte $c
}
function Select-Hdr([string]$Id, [bool]$Actif) {
    $c = $Cartes[$Id]
    if ($null -eq (Get-ValeurVue Hdr $Id ([bool]$c.Ecran.Hdr))) { $Actif = $true }   # pas dans le profil affiché : le premier clic propose de l'activer
    if (-not $script:Occupe -and -not $script:Essai) { Set-EnAttente Hdr $Id (Get-NomPartie $c Hdr) $Actif ([bool]$c.Ecran.Hdr) $c.Titre }
    Update-Carte $c
}

# Essaie une fréquence : sans confirmation, l'ancienne revient toute seule. $Ensuite reçoit ce qui a empêché de la garder, ou rien.
function Start-Essai([string]$Id, [int]$Frequence, [scriptblock]$Ensuite) {
    $c = $Cartes[$Id]
    $script:Demande = @{ Id = $Id; Peripherique = $c.Ecran.Peripherique; Titre = $c.Titre; Ancienne = $c.Ecran.Frequence; Nouvelle = $Frequence; Ensuite = $Ensuite }
    Start-Changement $Id $c.Ecran.Peripherique $Frequence $false {
        param($erreur)
        if ($erreur) { return & $script:Demande.Ensuite $erreur }
        $script:Essai = $script:Demande
        $script:Secondes = $DureeEssai
        Set-Statut "Garder $($script:Essai.Nouvelle) Hz sur $($script:Essai.Titre) ?"
        $MinuteurEssai.Start()
        Update-Pied
        [void]$UI.BoutonRevenir.Focus()
    }
}

$MinuteurEssai = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(1) }
$MinuteurEssai.Add_Tick({
        $script:Secondes--
        if ($script:Secondes -le 0) { Undo-Essai } else { Update-PiedEcrans }
    })

function Undo-Essai {
    if (-not $script:Essai -or $script:Occupe) { return }
    $MinuteurEssai.Stop()
    Start-Changement $script:Essai.Id $script:Essai.Peripherique $script:Essai.Ancienne $false {
        param($erreur)
        $e = $script:Essai
        $script:Essai = $null
        & $e.Ensuite $(if ($erreur) { "retour à $($e.Ancienne) Hz impossible : $erreur" } else { "retour à $($e.Ancienne) Hz." })
    } -Tentatives 4
}

function Save-Essai {
    if (-not $script:Essai -or $script:Occupe) { return }
    $MinuteurEssai.Stop()
    Start-Changement $script:Essai.Id $script:Essai.Peripherique $script:Essai.Nouvelle $true {
        param($erreur)
        $e = $script:Essai
        $script:Essai = $null
        & $e.Ensuite $erreur
    }
}

function Get-EcransChanges { @($Cartes.Values | Where-Object { $_.Ecran.Frequence -ne $script:Habituelles[$_.Ecran.Id] }) }

# Remet chaque écran à sa fréquence habituelle, l'un après l'autre.
function Restore-Habituelles {
    if ($script:Occupe -or $script:Essai) { return }
    foreach ($id in $Cartes.Keys) { $ChoixEnAttente.Remove("Frequence $id") }
    $script:ARemettre = [Collections.Queue]::new(@(Get-EcransChanges | ForEach-Object { $_.Ecran.Id }))
    $script:ErreursRetour = @()
    Start-RetourSuivant
}

function Start-RetourSuivant {
    if (-not $script:ARemettre.Count) {
        return Set-Statut $(if ($script:ErreursRetour) { $script:ErreursRetour -join ' ' } else { 'Tes écrans sont à leur fréquence habituelle.' })
    }
    $script:EnRetour = $Cartes[$script:ARemettre.Dequeue()]
    if (-not $script:EnRetour) { return Start-RetourSuivant }   # débranché entre-temps
    $e = $script:EnRetour.Ecran
    Start-Changement $e.Id $e.Peripherique $script:Habituelles[$e.Id] $true {
        param($erreur)
        if ($erreur) { $script:ErreursRetour += "$($script:EnRetour.Titre) : $erreur" }
        Start-RetourSuivant
    }
}

# ------------------------------------------------------------ Onglet et pied ------

# Appelé par Update-Pied : pendant un essai, le pied ne propose que garder ou revenir.
function Update-PiedEcrans {
    $e = $script:Essai
    $UI.ChoixEssai.Visibility = if ($e) { 'Visible' } else { 'Collapsed' }
    $UI.Decompte.Visibility = $UI.ChoixEssai.Visibility
    if ($e) {
        $UI.Decompte.Text = "Retour à $($e.Ancienne) Hz dans $([math]::Max(0, $script:Secondes)) s"
        $UI.BoutonRevenir.Content = "Revenir à $($e.Ancienne) Hz"
        $UI.BoutonGarder.Content = "Garder $($e.Nouvelle) Hz"
    }
    $libre = -not $script:Occupe
    $UI.BoutonRevenir.IsEnabled = $libre
    $UI.BoutonGarder.IsEnabled = $libre
    $UI.ListeEcrans.IsEnabled = $libre -and -not $e
    $UI.BoutonHabituel.IsEnabled = $libre -and -not $e -and @(Get-EcransChanges).Count
    $UI.BoutonHabituel.Visibility = if (Test-VueActive) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonHabituel.Content = if ($Cartes.Count) { "Remettre l'habituel ($(($script:OrdreEcrans | ForEach-Object { $script:Habituelles[$_] }) -join ' / ') Hz)" } else { "Remettre l'habituel" }
}

function Initialize-Affichage {
    if ('OptiMonor.Affichage' -as [type]) { return }
    $refs = 'System.Core', [Windows.Interop.HwndSource].Assembly.Location, [Windows.Threading.Dispatcher].Assembly.Location
    Add-Type -TypeDefinition $CodeAffichage -ReferencedAssemblies $refs
}
function Read-EcransApart { Initialize-Affichage; Read-Ecrans }

# À la première lecture : la fenêtre sera prévenue quand un écran change.
function Connect-Affichage {
    if ($null -eq $script:Habituelles) {
        Initialize-Affichage
        $poignee = [Windows.Interop.WindowInteropHelper]::new($Fenetre).Handle
        if ($poignee -ne [IntPtr]::Zero) { [OptiMonor.Affichage]::Surveiller($poignee, [Action] { if (-not $script:Occupe) { Update-Ecrans } }) }
        $script:Habituelles = Read-Habituelles
    }
}

# Les écrans ne sont lus qu'à la première ouverture de l'onglet, pour ne pas ralentir le démarrage.
function Show-Ecrans { Connect-Affichage; Update-Ecrans }

# Pareil, sans attendre : les cartes déjà là restent affichées pendant la lecture. $Ensuite : ce qui dépend des écrans.
function Open-Ecrans([scriptblock]$Ensuite) {
    $script:SuiteEcrans = $Ensuite
    Read-Apart Read-EcransApart { param($lecture)
        if ($lecture.Erreur) { throw $lecture.Erreur }
        if ($script:Changement -and $script:Occupe) { return }   # un changement est en cours : il relira tout à la fin
        Connect-Affichage
        Update-Ecrans $lecture.Lu
        if ($script:SuiteEcrans) { & $script:SuiteEcrans }
    }
}

# Fenêtre fermée pendant un essai : on remet l'ancienne fréquence avant de partir.
function Close-Ecrans {
    $MinuteurEssai.Stop()
    if ($script:Essai) { Set-FrequenceDirecte $script:Essai.Peripherique $script:Essai.Ancienne }
}

function Connect-Ecrans {
    $UI.BoutonHabituel.Add_Click({ Restore-Habituelles })
    $UI.BoutonRevenir.Add_Click({ Undo-Essai })
    $UI.BoutonGarder.Add_Click({ Save-Essai })
    $UI.ListeEcrans.Add_SizeChanged({ Update-TailleCartes })
    $Fenetre.Add_PreviewKeyDown({ param($source, $e) if ($e.Key -eq 'Escape' -and $script:Essai) { $e.Handled = $true; Undo-Essai } })
}
