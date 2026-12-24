# Onglet Alimentation : quand l'écran s'éteint, quand le PC se met en veille, et la puissance que Windows autorise.
# Rien ne demande de droits administrateur. Les durées et le mode suivent les profils (Vue.ps1) ; le plan vaut pour tout le PC et change tout de suite.
# Chargé par Application.ps1. Lanceur\Energie.exe parle à Windows.
#
# Une durée est en secondes, 0 = jamais. Sur un PC portable elle s'écrit « secteur,batterie ».

$DureesVeille = 0, 60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10800, 14400, 18000
# Les noms des Paramètres de Windows. Le dernier n'existe que sur certains PC : montré, mais pas proposé.
$ModesPuissance = [ordered]@{
    '961cc777-2547-4f9d-8174-7d86181b8a7a' = @{ Nom = 'Meilleure efficacité énergétique'; Court = 'économe' }
    '00000000-0000-0000-0000-000000000000' = @{ Nom = 'Équilibré'; Court = 'équilibré' }
    'ded574b5-45a0-4f42-8737-46345c09c238' = @{ Nom = 'Meilleures performances'; Court = 'performances' }
    '3af9b8d9-7c97-431d-ad78-34a8bfea439f' = @{ Nom = 'Performances supérieures'; Court = 'performances +' }
}
$ModesProposes = @($ModesPuissance.Keys)[0..2]
$NomsAlimentation = [ordered]@{ Ecran = 'Extinction de l''écran'; Veille = 'Mise en veille du PC'; Mode = 'Mode d''alimentation' }   # ce qu'un profil peut retenir
$LignesAlimentation = @{}
$script:Alimentation = $null   # @{ Plans; Mode; Ecran; Veille; Portable; Secteur; VeillePossible; VeilleModerne }

# ---- Les trois seuls points de contact avec Windows : les tests les remplacent ----

function Read-Alimentation {
    $a = @{ Plans = @(); Mode = ''; Ecran = ''; Veille = ''; Portable = $false; Secteur = '1'; VeillePossible = $true; VeilleModerne = $false }
    foreach ($ligne in Invoke-Programme Energie 'lire' 'L''alimentation de Windows') {
        $v = $ligne -split "`t"
        switch ($v[0]) {
            'Plan' { $a.Plans += [pscustomobject]@{ Id = $v[1]; Actif = $v[2] -eq '1'; Nom = $v[3] } }
            'Mode' { $a.Mode = $v[1] }
            { $_ -in 'Ecran', 'Veille' } { $a[$_] = "$($v[1]),$($v[2])" }
            'Batterie' { $a.Portable = $v[1] -eq '1' }
            'Secteur' { $a.Secteur = $v[1] }
            'VeillePossible' { $a.VeillePossible = $v[1] -eq '1' }
            'VeilleModerne' { $a.VeilleModerne = $v[1] -eq '1' }
        }
    }
    if (-not $a.Portable) { foreach ($cle in 'Ecran', 'Veille') { $a[$cle] = ($a[$cle] -split ',')[0] } }
    $a
}
# $Valeurs : Plan, Mode, Ecran, Veille
function Set-Alimentation($Valeurs) { [void](Invoke-Programme Energie "regler $(@(foreach ($cle in $Valeurs.Keys) { "$cle=$($Valeurs[$cle])" }) -join ' ')" 'L''alimentation de Windows') }
# $Action : eteindre (l'écran) ou dormir (le PC). Rend le programme sans l'attendre : il ne se termine qu'au réveil.
function Start-Sommeil([string]$Action) { [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = Join-Path $PSScriptRoot 'Lanceur\Energie.exe'; Arguments = $Action; UseShellExecute = $false; CreateNoWindow = $true }) }

function Update-Alimentation { Stop-Lectures Read-Alimentation; $script:Alimentation = Read-Alimentation }
function Get-Alimentation { if (-not $script:Alimentation) { try { Update-Alimentation } catch { return @{ Plans = @(); Mode = ''; Ecran = ''; Veille = ''; Portable = $false; VeillePossible = $false } } }; $script:Alimentation }

# ----------------------------------------------------------------- Textes ------

function Format-Duree([string]$Secondes) {
    if (-not $Secondes) { return 'inconnu' }
    $s = [long]$Secondes
    if (-not $s) { return 'jamais' }
    if ($s -lt 60) { return "$s s" }
    if ($s -lt 3600) { return "$([math]::Round($s / 60)) min" }
    $reste = [math]::Round(($s % 3600) / 60)
    "$([math]::Floor($s / 3600)) h$(if ($reste) { ' {0:00}' -f $reste })"
}

# $Cle : Ecran, Veille ou Mode.
function Format-Alimentation([string]$Cle, [string]$Valeur) {
    if ($Cle -eq 'Mode') { return $(if ($ModesPuissance.Contains($Valeur)) { $ModesPuissance[$Valeur].Court } else { 'inconnu' }) }
    $v = $Valeur -split ','
    if ($v.Count -lt 2 -or $v[0] -eq $v[1]) { Format-Duree $v[0] } else { "$(Format-Duree $v[0]), $(Format-Duree $v[1]) sur batterie" }
}

# Les choix d'un menu. $Actuelle est ajoutée si elle n'est pas dans la liste, pour ne rien cacher. $Deux : la même durée sur secteur et sur batterie.
function Get-OptionsDuree([string]$Debut, [string]$Actuelle, [bool]$Deux) {
    $valeurs = @($DureesVeille | ForEach-Object { if ($Deux) { "$_,$_" } else { "$_" } })
    if ($Actuelle -and $Actuelle -notin $valeurs) { @{ Texte = "$Debut$(Format-Alimentation Ecran $Actuelle)"; Valeur = $Actuelle } }
    foreach ($v in $valeurs) { @{ Texte = "$Debut$(Format-Alimentation Ecran $v)"; Valeur = $v } }
}
function Get-OptionsMode([string]$Debut, [string]$Actuel) {
    foreach ($id in $ModesPuissance.Keys) { if ($id -in $ModesProposes -or $id -eq $Actuel) { @{ Texte = $(if ($Debut) { "$Debut$($ModesPuissance[$id].Court)" } else { $ModesPuissance[$id].Nom }); Valeur = $id } } }
}

# --------------------------------------------------------------- Changer ------

# $Cible : @{ Cle; Cote } où Cote dit quelle durée changer sur un portable (0 = secteur, 1 = batterie).
function Set-ChoixAlimentation($Cible, [string]$Valeur) {
    if ($script:Occupe -or $script:Essai) { return Update-LignesAlimentation }
    $a = $script:Alimentation
    $cle = $Cible.Cle
    if ($cle -eq 'Plan') {
        try { Set-Alimentation @{ Plan = $Valeur } } catch { $erreur = $_.Exception.GetBaseException().Message; Show-Alimentation; return Set-Statut "Windows n'a pas gardé ce changement : $erreur" }
        Show-Alimentation
        return Set-Statut "Plan « $(($script:Alimentation.Plans | Where-Object { $_.Actif }).Nom) » actif. Chaque plan a ses propres durées."
    }
    $nouvelle = $Valeur
    if ($Valeur -and $cle -in 'Ecran', 'Veille' -and $a.Portable) {
        $depart = Get-ValeurVue Alimentation $cle $a[$cle]
        $v = Split-Duree $(if ($depart) { $depart } else { $a[$cle] })
        $v[$Cible.Cote] = $Valeur
        $nouvelle = $v -join ','
    }
    Set-EnAttente Alimentation $cle $NomsAlimentation[$cle] $(if ($nouvelle) { $nouvelle }) $a[$cle]
    Update-LignesAlimentation
}
# Sur secteur, puis sur batterie. Un profil fait sur un PC fixe n'a qu'une durée : elle vaut pour les deux.
function Split-Duree([string]$Duree) { $v = $Duree -split ','; if ($v.Count -lt 2) { $v[0], $v[0] } else { $v[0], $v[1] } }

# Le programme se termine en erreur si Windows refuse la veille : sans ça, le clic ne ferait rien, sans rien dire.
function Invoke-Sommeil([string]$Action) {
    try { $p = Start-Sommeil $Action } catch { return Set-Statut $_.Exception.GetBaseException().Message }
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300); Tag = $p }
    $minuteur.Add_Tick({ param($source)
            if (-not $source.Tag.HasExited) { return }
            $source.Stop()
            if ($source.Tag.ExitCode) { Set-Statut 'Windows a refusé la mise en veille. Essaie depuis le menu Démarrer : s''il refuse aussi, un pilote l''empêche.' }
        })
    $minuteur.Start()
}

# Pour l'afficher et pour proposer de le garder dans un profil.
function Get-ChangementAlimentation([string]$Cle, [string]$Avant, [string]$Apres) {
    @{ Partie = 'Alimentation'; Id = $Cle; Valeur = $Apres; Nom = $NomsAlimentation[$Cle]; Avant = Format-Alimentation $Cle $Avant; Apres = Format-Alimentation $Cle $Apres }
}

# Ce qui diffère entre une cible (clé -> valeur) et l'état actuel. Les durées sont d'abord mises à la façon de ce PC : une sur un PC fixe, deux sur un portable.
function Get-EcartsAlimentation($Cible) {
    $a = Get-Alimentation
    foreach ($cle in $NomsAlimentation.Keys) {
        $voulue = $Cible[$cle]
        if ($voulue -and $cle -in 'Ecran', 'Veille') { $v = Split-Duree $voulue; $voulue = if ($a.Portable) { $v -join ',' } else { $v[0] } }
        if ($voulue -and $a[$cle] -and $voulue -ne $a[$cle]) { Get-ChangementAlimentation $cle $a[$cle] $voulue }
    }
}

# ---------------------------------------------------------------- Onglet ------

function New-LignesAlimentation {
    $a = $script:Alimentation
    foreach ($panneau in 'ListeVeille', 'ListePuissance', 'ListeMaintenant') { $UI[$panneau].Children.Clear() }
    $agir = { param($cible, $valeur) Set-ChoixAlimentation $cible $valeur }
    $cotes = @(if ($a.Portable) { 'sur secteur', 'sur batterie' } else { '' })
    foreach ($d in @{ Cle = 'Ecran'; Titre = 'Éteindre l''écran après'; Detail = 'Les programmes continuent. Un mouvement de souris le rallume.' }, @{ Cle = 'Veille'; Titre = 'Mettre le PC en veille après'; Detail = 'Tout se met en pause, tes applis restent ouvertes.' }) {
        $menus = @(for ($i = 0; $i -lt $cotes.Count; $i++) { New-Choix "$($d.Titre) $($cotes[$i])".Trim() (Get-OptionsDuree '') '0' @{ Cle = $d.Cle; Cote = $i } $agir 210 })
        $LignesAlimentation[$d.Cle] = @{ Ligne = New-Ligne $d.Titre $d.Detail $menus; Menus = $menus }
        [void]$UI.ListeVeille.Children.Add($LignesAlimentation[$d.Cle].Ligne.Bloc)
    }
    $menu = New-Choix 'Mode d''alimentation' (Get-OptionsMode) @($ModesPuissance.Keys)[1] @{ Cle = 'Mode' } $agir 290
    $LignesAlimentation.Mode = @{ Ligne = New-Ligne 'Mode d''alimentation' '' $menu; Menus = @($menu) }
    $menu = New-Choix 'Plan d''alimentation' @(@{ Texte = '...'; Valeur = '' }) '' @{ Cle = 'Plan' } $agir 290
    $LignesAlimentation.Plan = @{ Ligne = New-Ligne 'Plan d''alimentation' '' $menu; Menus = @($menu) }
    foreach ($cle in 'Mode', 'Plan') { [void]$UI.ListePuissance.Children.Add($LignesAlimentation[$cle].Ligne.Bloc) }
    foreach ($d in @{ Action = 'eteindre'; Titre = 'Éteindre l''écran'; Detail = 'Bouge la souris pour le rallumer.'; Bouton = 'Éteindre' }, @{ Action = 'dormir'; Titre = 'Mettre le PC en veille'; Detail = 'Tes applis restent ouvertes. Un clic ou une touche le réveille.'; Bouton = 'Mettre en veille' }) {
        $bouton = New-Bouton $d.Bouton $d.Action { param($quoi) Invoke-Sommeil $quoi }
        $LignesAlimentation[$d.Action] = New-Ligne $d.Titre $d.Detail $bouton
        [void]$UI.ListeMaintenant.Children.Add($LignesAlimentation[$d.Action].Bloc)
    }
    $script:AlimentationPortable = $a.Portable
}

function Show-Alimentation {
    try { Update-Alimentation } catch { return Show-ErreurAlimentation $_.Exception.GetBaseException().Message }
    Show-LuAlimentation
}
# Pareil, sans attendre.
function Open-Alimentation {
    Read-Apart Read-Alimentation { param($lecture)
        if ($lecture.Erreur) { return Show-ErreurAlimentation $lecture.Erreur }
        $script:Alimentation = $lecture.Lu[0]
        Show-LuAlimentation
    }
}
function Show-ErreurAlimentation([string]$Message) { Set-Texte $UI.TexteAlimentation $Message; $UI.ListesAlimentation.Visibility = 'Collapsed' }
function Show-LuAlimentation {
    Set-Texte $UI.TexteAlimentation ''
    $UI.ListesAlimentation.Visibility = 'Visible'
    if (-not $LignesAlimentation.Count -or $script:AlimentationPortable -ne $script:Alimentation.Portable) { New-LignesAlimentation }
    Update-LignesAlimentation
}

# Montre l'état de Windows, ou ce que retient le profil affiché s'il n'est pas actif.
function Update-LignesAlimentation {
    $reel = $script:Alimentation
    $actif = Test-VueActive
    $a = $reel.Clone()
    foreach ($cle in $NomsAlimentation.Keys) { $a[$cle] = "$(Get-ValeurVue Alimentation $cle $reel[$cle])" }
    $rien = @(if (-not $actif) { @{ Texte = 'Pas dans ce profil'; Valeur = '' } })
    $encore = { param($cle) if ($actif -and $a[$cle] -ne $reel[$cle]) { "Encore : $(Format-Alimentation $cle $reel[$cle]). " } }

    foreach ($cle in 'Ecran', 'Veille') {
        $valeurs = if ($a[$cle]) { Split-Duree $a[$cle] } else { '', '' }
        for ($i = 0; $i -lt $LignesAlimentation[$cle].Menus.Count; $i++) {
            $debut = if ($a.Portable) { @('Secteur : ', 'Batterie : ')[$i] } else { '' }
            Set-Choix $LignesAlimentation[$cle].Menus[$i] (@($rien) + @(Get-OptionsDuree $debut $valeurs[$i])) $valeurs[$i]
        }
    }
    Set-Detail $LignesAlimentation.Veille.Ligne "$(& $encore Veille)Tout se met en pause, tes applis restent ouvertes."
    foreach ($bloc in $LignesAlimentation.Veille.Ligne.Bloc, $LignesAlimentation.dormir.Bloc) { $bloc.Visibility = if ($a.VeillePossible) { 'Visible' } else { 'Collapsed' } }
    # Veille moderne, sur beaucoup de portables récents : l'écran éteint, Windows s'endort aussi.
    Set-Detail $LignesAlimentation.eteindre $(if ($a.VeilleModerne) { 'Sur ce PC, Windows peut aussi se mettre en veille. Bouge la souris ou appuie sur une touche pour revenir.' } else { 'Bouge la souris pour le rallumer.' })
    # L'écran doit s'éteindre avant la mise en veille, sinon son réglage ne sert à rien.
    $durees = @(@($a.Ecran, $a.Veille) | ForEach-Object { [long]"0$(($_ -split ',')[0])" })
    Set-Detail $LignesAlimentation.Ecran.Ligne $("$(& $encore Ecran)" + $(if ($durees[1] -and $a.VeillePossible -and (-not $durees[0] -or $durees[0] -gt $durees[1])) { "Le PC se met en veille avant, au bout de $(Format-Duree $durees[1])." } else { 'Les programmes continuent. Un mouvement de souris le rallume.' }))

    $LignesAlimentation.Mode.Menus[0].IsEnabled = [bool]$reel.Mode
    Set-Choix $LignesAlimentation.Mode.Menus[0] $(if ($reel.Mode) { @($rien) + @(Get-OptionsMode '' $a.Mode) } else { @(@{ Texte = 'Selon le plan'; Valeur = '' }) }) $(if ($reel.Mode) { $a.Mode })
    Set-Detail $LignesAlimentation.Mode.Ligne $(if ($reel.Mode) { "$(& $encore Mode)« Équilibré » suffit sur un PC fixe : en jeu, le processeur monte déjà au maximum." } else { 'Se choisit avec le plan « Utilisation normale ».' })
    $LignesAlimentation.Plan.Menus[0].IsEnabled = $actif
    Set-Choix $LignesAlimentation.Plan.Menus[0] @($a.Plans | ForEach-Object { @{ Texte = $_.Nom; Valeur = $_.Id } }) ($a.Plans | Where-Object { $_.Actif } | Select-Object -First 1).Id
    Set-Detail $LignesAlimentation.Plan.Ligne "$(if (-not $actif) { 'Vaut pour tout le PC : ne se change qu''avec le profil actif. ' })« Utilisation normale » est conseillé, même pour jouer. « Haute performance » et « Ultimate » chauffent plus, sans gain visible en FPS."
}

function Update-PiedAlimentation { $UI.ListesAlimentation.IsEnabled = -not $script:Occupe -and -not $script:Essai }
