# Réglages de la carte graphique, lus et changés dans le pilote lui-même : ce sont les mêmes que dans AMD Software
# ou dans le Panneau de configuration NVIDIA. Chargé par Application.ps1.
#   AMD    : ADLX, l'interface officielle du pilote (amdadlx64.dll, installée avec lui)
#   NVIDIA : NVAPI, l'interface officielle du pilote (nvapi64.dll, installée avec lui)
# Ce sont les réglages généraux. Un profil créé pour un jeu dans le logiciel de la carte garde la priorité.

# Ce que chaque réglage montre. Sans Choix : un interrupteur.
$ReglagesCarte = @{
    AMD    = [ordered]@{
        AntiLag          = @{ Nom = 'Radeon Anti-Lag'; Detail = 'Réduit le délai entre ton clic et l''image. Utile dans les jeux rapides.' }
        FluidMotion      = @{ Nom = 'AMD Fluid Motion Frames'; Detail = 'Ajoute des images calculées : plus fluide, mais un peu plus de délai. À éviter en compétitif.' }
        SuperResolution  = @{ Nom = 'Radeon Super Resolution'; Detail = 'Calcule le jeu dans une résolution plus basse puis l''agrandit, pour gagner des FPS.' }
        Nettete          = @{ Nom = 'Netteté de l''image'; Detail = 'Rend l''image plus nette (Radeon Image Sharpening), presque sans perte de FPS.' }
        Boost            = @{ Nom = 'Radeon Boost'; Detail = 'Baisse la résolution pendant les mouvements rapides, pour gagner des FPS.' }
        Chill            = @{ Nom = 'Radeon Chill'; Detail = 'Baisse les FPS quand tu ne bouges pas : moins de chaleur et de bruit.' }
        SynchroAmelioree = @{ Nom = 'Synchronisation améliorée'; Detail = 'Réduit les déchirures d''image sans bloquer les FPS.' }
        Verticale        = @{ Nom = 'Synchronisation verticale'; Detail = 'Supprime les déchirures d''image, mais ajoute du délai.'; Choix = [ordered]@{ 'Toujours désactivée' = 0; 'Désactivée, sauf demande du jeu' = 1; 'Activée, sauf refus du jeu' = 2; 'Toujours activée' = 3 } }
        LimiteFps        = @{ Nom = 'Limite de FPS'; Detail = 'Plafonne les images par seconde dans tous les jeux.'; Fps = $true }
    }
    NVIDIA = [ordered]@{
        Latence      = @{ Nom = 'Mode faible latence'; Detail = 'Réduit le délai entre ton clic et l''image. Utile dans les jeux rapides.' }
        Alimentation = @{ Nom = 'Gestion de l''alimentation'; Detail = 'En performances maximales, la carte reste à fond : plus stable, mais plus de chaleur.'; Choix = [ordered]@{ 'Normale' = 5; 'Adaptative' = 0; 'Performances maximales' = 1 } }
        Verticale    = @{ Nom = 'Synchronisation verticale'; Detail = 'Supprime les déchirures d''image, mais ajoute du délai.'; Choix = [ordered]@{ 'Selon le jeu' = 0x60925292; 'Désactivée' = 0x08416747; 'Activée' = 0x47814940; 'Rapide' = 0x18888888 } }
        LimiteFps    = @{ Nom = 'Limite de FPS'; Detail = 'Plafonne les images par seconde dans tous les jeux.'; Fps = $true }
        Textures     = @{ Nom = 'Qualité des textures'; Detail = 'Vers les performances : un peu plus de FPS, textures un peu moins fines.'; Choix = [ordered]@{ 'Haute qualité' = -10; 'Qualité' = 0; 'Performances' = 10; 'Hautes performances' = 20 } }
    }
}
$PaliersFps = 30, 60, 75, 90, 117, 120, 141, 144, 162, 165, 177, 180, 200, 237, 240, 300, 357, 360, 477, 480, 497, 500

function Invoke-Carte([string]$Arguments) { Invoke-Programme Carte $Arguments 'Le pilote de la carte graphique' }

# ------- Les deux seuls points de contact avec le pilote : les tests les remplacent ------

function Read-OptionsCarte([string]$Marque) {
    foreach ($ligne in Invoke-Carte "lire $Marque") {
        $v = $ligne -split "\t"
        [pscustomobject]@{ Cle = $v[0]; Possible = $v[1] -eq '1'; Valeur = [int]$v[2]; Min = [int]$v[3]; Max = [int]$v[4] }
    }
}
function Set-OptionCarte([string]$Marque, [string]$Cle, [int]$Valeur) { [void](Invoke-Carte "regler $Marque $Cle $Valeur") }

# Choix d'un menu : liste de @{ Texte; Valeur }
function Get-ChoixCarte($Reglage, $Option) {
    if ($Reglage.Fps) {
        @{ Texte = 'Aucune limite'; Valeur = 0 }
        foreach ($f in $PaliersFps) { if ($f -ge $Option.Min -and (-not $Option.Max -or $f -le $Option.Max)) { @{ Texte = "$f FPS"; Valeur = $f } } }
        if ($Option.Valeur -and $Option.Valeur -notin $PaliersFps) { @{ Texte = "$($Option.Valeur) FPS"; Valeur = $Option.Valeur } }
        return
    }
    foreach ($texte in $Reglage.Choix.Keys) { @{ Texte = $texte; Valeur = $Reglage.Choix[$texte] } }
}

function Format-OptionCarte($Reglage, $Option) {
    if (-not $Reglage.Choix -and -not $Reglage.Fps) { return $(if ($Option.Valeur) { 'activé' } else { 'désactivé' }) }
    $choix = Get-ChoixCarte $Reglage $Option | Where-Object { $_.Valeur -eq $Option.Valeur } | Select-Object -First 1
    if ($choix) { $choix.Texte } else { "$($Option.Valeur)" }
}

# Ce que l'onglet « Carte graphique » montre : @{ Carte; Options; Erreur }.
function Read-CarteReglee {
    $lu = @{ Carte = Get-CarteGraphique; Options = @(); Erreur = '' }   # la carte ou le pilote a pu changer
    if ($lu.Carte.Marque -in 'AMD', 'NVIDIA') { try { $lu.Options = @(Read-OptionsCarte $lu.Carte.Marque) } catch { $lu.Erreur = $_.Exception.GetBaseException().Message } }
    $lu
}
