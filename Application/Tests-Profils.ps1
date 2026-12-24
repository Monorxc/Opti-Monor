# Vérifie les onglets Souris, Profils, Batteries, Matériel et Nettoyage avec une fausse souris, de faux écrans,
# une fausse carte graphique et de faux réglages : rien n'est changé sur le PC, rien n'est demandé à Internet.
#   powershell -STA -File Tests-Profils.ps1
#   powershell -STA -File Tests-Profils.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorProfils-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
function Wait-Fenetre([scriptblock]$Condition = { $false }, [double]$Secondes = 5) {
    $limite = [datetime]::Now.AddSeconds($Secondes)
    while ([datetime]::Now -lt $limite) {
        $Fenetre.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 20
    }
}
function Wait-Libre { Wait-Fenetre { -not $script:Occupe -and -not $script:Passage } }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
function Select-Souris([int]$Hz) { $b = $UI.FrequencesSouris.Children | Where-Object { $_.Tag -eq $Hz }; $b.IsChecked = -not $b.IsChecked }
# Choisir, puis « Appliquer les paramètres ».
function Set-SourisTest([int]$Hz) { Select-Souris $Hz; Invoke-Clic $UI.BoutonAppliquer }
function Select-Bouton([string]$Mode, [string]$Nom) { Invoke-Clic ($Colonnes[$Mode].Choix.Children | Where-Object { $_.Content -eq $Nom }) }
function Set-Pc([int]$Souris, [int]$Ecran, [string]$Dvr, [string]$Bluetooth) {
    $script:FausseSouris.Frequence = $Souris; $script:Faux[0].Frequence = $Ecran
    $script:FauxEtats.XboxEnregistrement = $Dvr; $script:FauxEtats.Bluetooth = $Bluetooth
    Update-Etats
}
function Get-Pc { "$($script:FausseSouris.Frequence) $($script:Faux[0].Frequence) $($script:FauxEtats.XboxEnregistrement) $($script:FauxEtats.Bluetooth)" }
function Get-Texte($Menu) { $Menu.SelectedItem.Content }
function Select-Menu($Menu, [string]$Texte) { $Menu.SelectedItem = $Menu.Items | Where-Object { $_.Content -eq $Texte }; Wait-Libre }
# La petite fenêtre avant/après, en texte : « [titre] », « Nom (détail) : avant → après », « Nom = choix » ou « Nom ! souci ». Avec -Onglet, l'ouvre d'abord.
function Get-Fiche([string]$Onglet) {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    if ($Onglet) { ($UI.OngletsFiche.Children | Where-Object { $_.Tag.Nom -eq $Onglet }).IsChecked = $true }
    @($UI.LignesFiche.Children | ForEach-Object {
            if ($_.Tag -eq 'Groupe') { return "[$($_.Text)]" }
            if ($_.Tag -eq 'Vide') { return $_.Text }
            $t = $_.FindName('Nom').Text
            if ($_.FindName('Detail').Text) { $t += " ($($_.FindName('Detail').Text))" }
            if ($_.FindName('Apres').Text) { $t += " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" }
            if ($_.FindName('Droite').Children.Count) { $t += " = $($_.FindName('Droite').Children[0].Text)" }
            if ($_.FindName('Souci').Text) { $t += " ! $($_.FindName('Souci').Text)" }
            $t
        }) -join ' | '
}
function Get-OngletsFiche { ($UI.OngletsFiche.Children | ForEach-Object { "$(if ($_.IsChecked) { '*' })$($_.Tag.Nom)$(if ($_.Tag.Compte.Text) { " $($_.Tag.Compte.Text)" })" }) -join ', ' }
function Set-ChoixFiche([string]$Nom, [bool]$Actif) { ($UI.LignesFiche.Children | Where-Object { $_.Tag -ne 'Groupe' -and $_.FindName('Nom').Text -eq $Nom }).FindName('Droite').Children[1].IsChecked = $Actif }
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.5
    $racine = $Fenetre.Content
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
    $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
    $image.Render($fond); $image.Render($racine)
    $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
    $flux = [IO.File]::Create((Join-Path $Captures "$Nom.png")); $png.Save($flux); $flux.Close()
}

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    $FichierEcrans = Join-Path $Temp 'ecrans.json'
    $FichierProfils = Join-Path $Temp 'profils.json'
    $FichierNettoyage = Join-Path $Temp 'nettoyage.txt'
    $FichierResultat = Join-Path $Temp 'resultat.json'
    $FichierMaj = Join-Path $Temp 'mises-a-jour.json'
    $FichierOptions = Join-Path $Temp 'options.json'
    $FichierBarre = Join-Path $Temp 'batteries.json'
    $FichierBilan = Join-Path $Temp 'bilan.json'
    $FichierDernier = Join-Path $Temp 'dernier-passage.json'
    $script:Profils = Read-Profils

    # ---- Faux PC ----
    $script:GHub = $true; $script:RefusSouris = 0; $script:RefusUac = $false; $script:Lancements = @()
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](125, 250, 500, 1000, 2000, 4000, 8000) }
    function Test-GHub { $script:GHub }
    $script:PanneSouris = $false
    function Read-Souris { if ($script:PanneSouris) { throw 'G HUB ne répond pas.' }; if ($script:FausseSouris) { $script:FausseSouris.PSObject.Copy() } }
    # Alimentation : illisible au début, pour ne pas se mêler aux autres tests.
    $Equilibre = '00000000-0000-0000-0000-000000000000'; $Performances = 'ded574b5-45a0-4f42-8737-46345c09c238'
    $script:FausseAlim = @{ Plans = @(@{ Id = 'p1'; Actif = $true; Nom = 'Utilisation normale' }, @{ Id = 'p2'; Actif = $false; Nom = 'Haute performance' }); Mode = ''; Ecran = ''; Veille = ''; Portable = $false; Secteur = '1'; VeillePossible = $true }
    $script:EnvoisAlim = @(); $script:AlimIgnoree = ''; $script:SommeilRefuse = ''
    function Read-Alimentation { if ($script:PanneAlim) { throw 'L''alimentation de Windows ne répond pas.' }; $script:FausseAlim.Clone() }
    function Set-Alimentation($Valeurs) {
        if ($script:RefusAlim) { throw 'refus' }
        $script:EnvoisAlim += (@($Valeurs.Keys | Sort-Object | ForEach-Object { "$_=$($Valeurs[$_])" }) -join ' ')
        foreach ($cle in $Valeurs.Keys) { if ($cle -eq $script:AlimIgnoree) { } elseif ($cle -eq 'Plan') { foreach ($p in $script:FausseAlim.Plans) { $p.Actif = $p.Id -eq $Valeurs.Plan } } else { $script:FausseAlim[$cle] = $Valeurs[$cle] } }
    }
    function Start-Sommeil([string]$Action) { $script:Sommeil = $Action; [pscustomobject]@{ HasExited = $true; ExitCode = [int]($Action -eq $script:SommeilRefuse) } }
    function Set-FrequenceSouris($Souris, [int]$Frequence) { if ($Frequence -eq $script:RefusSouris) { throw 'refus souris' }; $script:FausseSouris.Frequence = $Frequence }

    # Batteries : ni lecture des vrais appareils, ni démarrage avec Windows, ni logiciel fermé.
    $script:FaussesBatteries = @(); $script:PanneBatteries = ''; $script:FauxAutres = @(); $script:ChangesAutres = @()
    $script:Demarrages = @(); $script:CommandeLogos = ''; $script:Partout = $true
    function New-FauxAppareil([string]$Nom, [string]$Type, [int]$Pourcent, [bool]$Charge, [int]$Age, [string]$Source, [int]$Heures, [bool]$Veille, [bool]$Environ) {
        [pscustomobject]@{ Nom = $Nom; Type = $Type; Pourcent = $Pourcent; Charge = $Charge; Age = $Age; Source = $Source; Heures = $Heures; Veille = $Veille; Environ = $Environ }
    }
    function Read-Batteries { Complete-Batteries $script:FaussesBatteries $script:PanneBatteries }
    function Read-AutresLogiciels { $script:FauxAutres }
    $script:AvecRig = $false; $script:FauxEssaiRig = ''; $script:DetailsRig = 0
    function Test-RigConnu { $script:AvecRig }
    function Read-EssaiRig { $script:FauxEssaiRig }
    function Open-DetailRig { $script:DetailsRig++ }
    function Set-AutreOuvert($Autre, [bool]$Ouvrir) { $script:ChangesAutres += "$($Autre.Cle) ouvert $Ouvrir"; $Autre.Ouvert = $Ouvrir }
    function Set-AutreDemarrage($Autre, [bool]$Actif) { $script:ChangesAutres += "$($Autre.Cle) démarrage $Actif"; $Autre.Demarre = $Actif }
    function Set-Demarrage([bool]$Actif) { $script:Demarrages += $Actif; $script:CommandeLogos = if ($Actif) { $ExeBatteries } else { '' } }
    function Get-CommandeDemarrage { $script:CommandeLogos }
    $script:Relances = 0
    function Start-Logos { $script:Relances++ }
    function Stop-AnciensLogos { }
    function Test-BarrePartout { $script:Partout }
    function Test-BarreCentree { $script:Centree }
    $script:AvecTrayCompact = $true; function Test-TrayCompact { $script:AvecTrayCompact }

    $script:Faux = @(
        [pscustomobject]@{ Id = 'P'; Peripherique = '\\.\P'; Nom = 'Ecran jeu'; Largeur = 2560; Hauteur = 1440; Frequence = 60; Frequences = [int[]](60, 144, 240, 500); Principal = $true; X = 0; Y = 0; HdrPossible = $true; Hdr = $false }
        [pscustomobject]@{ Id = 'S'; Peripherique = '\\.\S'; Nom = 'Ecran bureau'; Largeur = 1920; Hauteur = 1080; Frequence = 60; Frequences = [int[]](60, 75); Principal = $false; X = -1920; Y = 0; HdrPossible = $false; Hdr = $false }
    )
    function Read-Ecrans { $script:Faux }
    function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives) {
        ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Frequence = $Frequence
        [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null }
    }
    function Set-FrequenceDirecte { }
    function Start-Hdr([string]$Peripherique, [bool]$Actif) {
        ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Hdr = $Actif
        [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null }
    }
    # Services des lanceurs : Steam et GOG tournent, Riot est arrêté.
    $script:FauxServices = [ordered]@{ GOG = $true; Riot = $false; Steam = $true }; $script:AlerteLanceur = @()
    function Read-EtatsLanceurs { $t = @{}; foreach ($s in $script:FauxServices.Keys) { $t["Service $s"] = $script:FauxServices[$s] }; $t }
    function Read-PlanLanceur([string]$Id) {
        @{ Nom = Get-NomLanceur $Id; Alertes = $script:AlerteLanceur
            Arreter = @($script:FauxServices.Keys | Where-Object { $_ -ne $Id -and $script:FauxServices[$_] }); Demarrer = @($script:FauxServices.Keys | Where-Object { $_ -eq $Id -and -not $script:FauxServices[$_] }) }
    }
    function Set-FauxLanceur([string]$Id) { foreach ($s in @($script:FauxServices.Keys)) { $script:FauxServices[$s] = $s -eq $Id } }

    $script:FauxEtats = @{}
    foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Active' }
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Get-ServicesWindows { }
    function Get-EffetsReglage { }   # le détail dans Windows : Tests-Effets.ps1
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Invoke-Changements($Actions) { foreach ($a in $Actions) { $script:FauxEtats[$a.Id] = $a.Voulu; [pscustomobject]@{ Id = $a.Id; Nom = $a.Id; Voulu = $a.Voulu; Ok = $true; Message = '' } } }

    # Applis et services : ceux que le test déclare ouverts, et un faux compte rendu de ModeJeu.ps1.
    $script:FauxJeu = $false; $script:FauxApplis = @(); $script:ARouvrir = @(); $script:JeuSteam = $false; $script:FauxBilan = $null
    $script:FaussesTaches = @(); $script:AutresServices = $false   # avec eux, il y a toujours quelque chose à choisir : la fenêtre s'ouvre
    function New-FausseTache([string]$Cle, [int]$Mo, [string]$Parent, $Plus = @{}) {
        $t = [pscustomobject]@{ Cle = $Cle; Nom = ($Cle -replace '\.exe.*'); Exe = ($Cle -replace ' \(.*'); Mo = $Mo; Nombre = 1; Parent = $Parent; Lanceur = ''; Fenetre = $false; Garde = $false }
        foreach ($c in $Plus.Keys) { $t.$c = $Plus[$c] }
        $t
    }
    function Get-Taches { $script:FaussesTaches }
    function Test-VpnActif { $false }
    function New-Fausse([string]$Nom, [int]$Mo, $Config, [string]$Lanceur) { [pscustomobject]@{ Nom = $Nom; Mo = $Mo; Config = $Config; Lanceur = $Lanceur } }
    function Get-ApplisOuvertes { $script:FauxApplis }
    function Test-JeuSteam { $script:JeuSteam }
    function Get-ServicesConcernes { foreach ($s in @('Recherche', 'Windows'), @('Installation', 'Mise à jour'), @('Armoury', 'Non Microsoft'), @('VPN', 'Non Microsoft', 'VPN connecté')) { if ($s[1] -eq 'Non Microsoft' -and -not $script:AutresServices) { continue }; [pscustomobject]@{ Nom = $s[0]; Modele = $s[0]; Affichage = "Service $($s[0])"; Type = $s[1]; Raison = $s[2]; Programme = $(if ($s[1] -eq 'Non Microsoft') { "$($s[0]).exe" }); Mo = 100 } } }
    function Read-Etat { if ($script:FauxJeu) { [pscustomobject]@{ MemeDemarrage = $true; Services = @([pscustomobject]@{ Affichage = 'Service A'; Type = 'Windows' }, [pscustomobject]@{ Affichage = 'Service B' }, [pscustomobject]@{ Affichage = 'NordVPN'; Type = 'Non Microsoft'; Programme = 'nord.exe' }); Applis = @($script:ARouvrir | ForEach-Object { [pscustomobject]@{ Nom = $_; Cle = $_; Tache = $_ -like '*.exe' } }) } } }
    function Set-FauxBilan($Applis, $Services, $Avant, $Apres, $Erreur, $Taches) {
        $lire = { param($liste) @(foreach ($x in $liste) { @{ Nom = $x[0]; Affichage = $x[0]; Resultat = $x[1]; Detail = $x[2]; Mo = $x[3]; Type = $x[4]; Programme = $x[5] } }) }
        $script:FauxBilan = @{ Applis = & $lire $Applis; Taches = & $lire $Taches; Services = & $lire $Services; Avant = $Avant; Apres = $Apres; Erreur = $Erreur }
    }
    Set-FauxBilan @() @() 9 6.3
    # Remplace les programmes lancés en administrateur.
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
        $script:Lancements += $Arguments
        if ($Admin -and $script:RefusUac) { Set-Statut 'refus'; return $false }
        if ($Arguments -match '-Rapport' -and $script:FauxBilan) { $script:FauxBilan | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $FichierBilan -Encoding UTF8 }
        if ($Arguments -match '-Lanceur "(\w+)"') { Set-FauxLanceur $matches[1] }
        if ($Arguments -match '-Action Jeu') { $script:FauxJeu = -not $script:Muet }
        elseif ($Arguments -match '-Action Restaurer') { $script:FauxJeu = $false }
        elseif ($Arguments -match 'Moteur') {
            $r = @(foreach ($p in @{ Activer = 'Active'; Desactiver = 'Desactive' }.GetEnumerator()) { if ($Arguments -match "-$($p.Key) `"([^`"]+)`"") { foreach ($id in $matches[1] -split ',') { Invoke-Changements @(@{ Id = $id; Voulu = $p.Value }) } } })
            ConvertTo-Json -InputObject $r | Set-Content -LiteralPath $FichierResultat -Encoding UTF8
        }
        & $Ensuite $null
        Update-Mode; Update-Pied
        $true
    }
    # Le nettoyage travaille à part : le faux a déjà fini.
    function Start-Autorise($Options) {
        $script:Lancements += $Options.ArgumentList
        if ($Options.ArgumentList -notmatch 'Nettoyage') { throw 'interdit pendant les tests' }
        'PID 4', '== Fichiers temporaires', '[OK] C:\Temp : 120 Mo libérés', "[!] rien d'autre", 'ESPACE 100,1 101,4', 'FIN' | Set-Content -LiteralPath $FichierNettoyage -Encoding UTF8
        [pscustomobject]@{ HasExited = $true; Handle = 1 }
    }
    $script:Reponse = $true
    function Confirm-Choix([string]$Texte) { $script:Question = $Texte; $script:Reponse }

    Set-Pc 1000 60 Active Active
    Update-Mode
    Update-Profils
    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    Wait-Fenetre -Secondes 0.3
    Save-Image '1-accueil'

    Write-Host "`nPage d'accueil"
    $script:FaussesBatteries = @((New-FauxAppareil 'PRO X TEST' 'souris' 92 $false 0 'G HUB' 82), (New-FauxAppareil 'Casque' 'casque' 14 $false 0 'Opti Monor' 0), (New-FauxAppareil 'Manette' 'manette' 40 $true 0 'Opti Monor' 0))
    $piles = { ($UI.PilesAccueil.Children | ForEach-Object { "$($_.FindName('Nom').Text) $($_.FindName('Niveau').Text)" }) -join ', ' }
    Test-Egal 'page de départ, sans barre du bas' "$($UI.OngletAccueil.IsChecked) $($UI[$Pages.OngletAccueil.Page].Visibility) $($UI.Pied.Visibility)" 'True Visible Collapsed'
    Test-Egal 'avant la lecture' "$($UI.ValeurSouris.Text) $($UI.ValeurEcrans.Text) $($UI.DetailTuileBatteries.Text)" '... ... Lecture en cours...'
    Test-Egal 'la fenêtre s''affiche avant de lire quoi que ce soit' (([datetime]::Now - $script:LuAccueil).TotalSeconds -gt 5) 'False'
    Show-Accueil; Wait-Fenetre { $script:Batteries }
    Test-Egal 'puis tout est lu' ([math]::Abs(([datetime]::Now - $script:LuAccueil).TotalSeconds) -lt 5) 'True'
    Test-Egal 'mode en cours' "$($UI.TitreAccueil.Text) / $($UI.BadgeBureau.Visibility) $($UI.BadgeJeu.Visibility) / $($UI.ModeBureau.Content) / $($UI.ModeJeu.Content)" 'Tu es en Bureautique / Visible Collapsed / Réappliquer ce profil / Passer en mode Jeu'
    Test-Egal 'souris et écrans' "$($UI.ValeurSouris.Text) ($($UI.DetailTuileSouris.Text)), $($UI.ValeurEcrans.Text) ($($UI.DetailTuileEcrans.Text))" '1000 Hz (PRO X TEST), 60 / 60 Hz (2 écrans, de gauche à droite)'
    $hdr = { param($p, $s) $script:Faux[0].Hdr = $p; $script:Faux[1].Hdr = $s; Show-Ecrans; Update-TuileEcrans; $UI.DetailTuileEcrans.Text }
    Test-Egal 'HDR' "$(& $hdr $true $false) / $(& $hdr $true $true) / $(& $hdr $false $false)" 'De gauche à droite, HDR sur First screen / De gauche à droite, HDR sur les 2 / 2 écrans, de gauche à droite'
    $script:Faux[0].Frequence = 240; Update-Ecrans; $change = $UI.ValeurEcrans.Text; $script:Faux[0].Frequence = 60; Update-Ecrans
    Test-Egal 'écran changé ailleurs : la tuile suit' "$change, $($UI.ValeurEcrans.Text)" '60 / 240 Hz, 60 / 60 Hz'
    Test-Egal 'batteries' (& $piles) 'PRO X TEST 92 %, Casque 14 %, Manette 40 %'
    Test-Egal 'couleurs' (($script:Batteries | ForEach-Object { Get-TeinteBatterie $_ }) -join ' ') 'Texte Critique Charge'
    Test-Egal 'dessin et jauge : bleus au-dessus de 50 %, en charge le dessin est bleu et la jauge verte' ((@(100, $false, $false), @(51, $false, $false), @(50, $false, $false), @(29, $false, $false), @(14, $false, $false), @(20, $true, $false), @(100, $true, $false), @(20, $true, $true) | ForEach-Object { $b = New-FauxAppareil 'x' 'autre' $_[0] $_[1] 0 'x' 0 $_[2]; "$(Get-TeinteDessin $b)-$(Get-TeinteJauge $b)" }) -join ' ') 'Haute-Haute Haute-Haute Moyenne-Moyenne Basse-Basse Critique-Critique Haute-Charge Haute-Charge Basse-Basse'
    Test-Egal 'seuils : 15 et 30 non compris, une mesure ancienne n''est jamais verte' ((@(14, $false, $false), @(15, $false, $false), @(29, $false, $false), @(30, $false, $false), @(5, $true, $false), @(5, $true, $true) | ForEach-Object { Get-TeinteBatterie (New-FauxAppareil 'x' 'autre' $_[0] $_[1] 0 'x' 0 $_[2]) }) -join ' ') 'Critique Basse Basse Moyenne Charge Critique'
    Save-Image '1a-accueil'
    Test-Egal 'menus des profils' "$($MenusProfil.Bureau.Items.Count) $(Get-Texte $MenusProfil.Bureau) / $($MenusProfil.Jeu.Items.Count) $(Get-Texte $MenusProfil.Jeu)" '1 Bureautique / 4 Jeu'
    Select-Menu $MenusProfil.Jeu 'Fortnite'
    Test-Egal 'profil choisi depuis l''accueil : rien n''est appliqué' "$((Get-ProfilChoisi Jeu).Nom) $(Get-Pc)" 'Fortnite 1000 60 Active Active'
    $UI.OngletProfils.IsChecked = $true; Select-Bouton Jeu 'Jeu'
    Test-Egal 'le menu suit l''onglet Profils' (Get-Texte $MenusProfil.Jeu) 'Jeu'
    Invoke-Clic $UI.FermerFiche
    Invoke-Clic $UI.TuileSouris
    Test-Egal 'une tuile ouvre son onglet' $UI.OngletSouris.IsChecked 'True'
    $UI.OngletAccueil.IsChecked = $true
    $script:FaussesBatteries = @(); $script:Batteries = $null; Read-Batteries
    Test-Egal 'aucun appareil' "$($UI.PilesAccueil.Children.Count) $($UI.DetailTuileBatteries.Text)" '0 Aucun appareil sans fil trouvé.'
    $sauvee = $script:FausseSouris; $script:FausseSouris = $null; Update-Souris; Update-TuileSouris
    Test-Egal 'souris endormie' "$($UI.ValeurSouris.Text) / $($UI.DetailTuileSouris.Text)" 'En veille / Bouge la souris pour la réveiller.'
    $script:FausseSouris = $sauvee; $script:PanneSouris = $true; Update-Souris; Update-TuileSouris
    Test-Egal 'G HUB muet : pas redemandé sans arrêt' "$($script:EtatSouris) / $($UI.ValeurSouris.Text) / $($UI.DetailTuileSouris.Text) / $($UI.TexteSansSouris.Text)" 'Muette / Illisible / G HUB ne répond pas. / Souris illisible : G HUB ne répond pas.'
    $script:PanneSouris = $false; $script:GHub = $false; Update-Souris; Update-TuileSouris
    Test-Egal 'G HUB fermé ou absent' ($UI.ValeurSouris.Text -in 'G HUB fermé', 'Pas de G HUB') 'True'
    $script:GHub = $true; Update-Souris; Update-TuileSouris

    Write-Host "`nTaille de la fenêtre"
    $grande = "$($Fenetre.Width) $($Fenetre.Height)"
    $forme = { Wait-Fenetre -Secondes 0.2; "menu $($UI.Menu.Width), tuiles $($UI.Tuiles.Columns), profils $($UI.ListeProfils.Columns), bas $($UI.BasMenu.Visibility)" }
    Test-Egal 'grande' (& $forme) 'menu 224, tuiles 4, profils 2, bas Visible'
    $Fenetre.Width = 1000; $Fenetre.Height = 700
    Test-Egal 'moyenne : menu réduit à ses icônes, nom au survol' "$(& $forme), $([Windows.Controls.ToolTipService]::GetIsEnabled($UI.OngletSouris)) $($UI.OngletSouris.ToolTip)" 'menu 64, tuiles 4, profils 2, bas Visible, True Souris'
    $Fenetre.Width = 760; $Fenetre.Height = 600
    Test-Egal 'petite : tout s''empile' (& $forme) 'menu 64, tuiles 2, profils 1, bas Collapsed'
    $dernier = $UI.OngletNettoyage.TranslatePoint([Windows.Point]::new(0, $UI.OngletNettoyage.ActualHeight), $Fenetre.Content).Y
    Test-Egal 'petite : tous les onglets visibles' ($dernier -le $Fenetre.Content.ActualHeight) 'True'
    $Fenetre.Width, $Fenetre.Height = $grande -split ' ' | ForEach-Object { [double]$_ }
    Test-Egal 'de nouveau grande' (& $forme) 'menu 224, tuiles 4, profils 2, bas Visible'

    Write-Host "`nPremier passage en Mode Jeu, sans avoir rien enregistré"
    Show-Icone; Test-Egal 'logo et icône chargés' "$([bool]$Fenetre.Icon) $([bool]$UI.Logo.Source)" 'True True'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'souris au maximum, le reste intact' (Get-Pc) '8000 60 Active Active'
    Test-Egal 'la tuile de l''accueil suit' $UI.ValeurSouris.Text '8000 Hz'
    Test-Egal 'bilan' $UI.Statut.Text 'Mode Jeu activé. Mémoire utilisée : 9,0 Go → 6,3 Go. Profil « Jeu » : 1 modification.'
    Test-Egal 'petite fenêtre avant/après' "$($UI.TitreFiche.Text) / $(Get-Fiche)" 'Profil « Jeu » appliqué / Souris : 1000 Hz → 8000 Hz'
    Save-Image '1b-avant-apres'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'elle se ferme' (Get-Fiche) 'fermée'
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'retour à 1000 Hz' "$(Get-Pc) / $($UI.Statut.Text)" '1000 60 Active Active / Mode Bureautique : tout est en place. Profil « Bureautique » : 1 modification.'

    Write-Host "`nChoisir ce qui se ferme"
    $script:FauxApplis = @(
        New-Fausse 'Brave' 3400 @{ Note = 'Tes onglets reviennent.' }
        New-Fausse 'Discord' 900 @{ Garder = $true }
        New-Fausse 'Epic Games Launcher' 115 @{ Relancer = $false; Garder = $true } 'Epic'
        New-Fausse 'Steam' 300 @{ Relancer = $false; Garder = $true } 'Steam'
        New-Fausse 'Mise à jour de Edge' 5 @{ Relancer = $false }
    )
    $script:AutresServices = $true
    $script:FaussesTaches = @(
        New-FausseTache 'node.exe (Brave)' 40 'Brave'
        New-FausseTache 'aide.exe (Discord)' 10 'Discord' @{ Nombre = 2 }
        New-FausseTache 'jeu.exe (Steam)' 800 'Steam' @{ Lanceur = 'Steam'; Fenetre = $true }
        New-FausseTache 'capture.exe' 200 ''
        New-FausseTache 'pilote.exe' 70 '' @{ Garde = $true }
    )
    $nombre = $script:Lancements.Count
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'demande avant de lancer' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($UI.FermerFiche.Content) / $($script:Lancements.Count - $nombre)" 'Passer en mode Jeu / Passer en mode Jeu / Annuler / 0'
    Test-Egal 'ouverte sur les applis' (Get-OngletsFiche) 'Réglages, *Applis 4, Tâches 8, Services'
    Test-Egal 'applis, lanceurs' (Get-Fiche) '[Applis] | Brave (3,3 Go. Tes onglets reviennent.) = Se ferme | Discord (900 Mo.) = Reste ouvert | [Lanceurs de jeux] | Fermer tous les lanceurs (Ou choisis-les un par un, juste en dessous.) =  | Epic Games Launcher (115 Mo. Un téléchargement en cours s''arrêtera.) = Reste ouvert | Steam (300 Mo. Un téléchargement en cours s''arrêtera.) = Reste ouvert'
    Test-Egal 'mémoire annoncée' ($UI.TexteFiche.Text -like '*dans le profil « Jeu ». Mémoire à libérer : environ 3,5 Go.') 'True'
    Test-Egal 'tâches : services des autres logiciels, programmes, et ce qui reste' (Get-Fiche 'Tâches') '[Logiciels en arrière-plan] | Service Armoury (Armoury.exe, 100 Mo.) = Se ferme | [Ouverts par tes applis] | node (node.exe, 40 Mo. Ouvert par Brave.) = Se ferme | aide (aide.exe x 2, 10 Mo. Ouvert par Discord.) = Reste ouvert | jeu (jeu.exe, 800 Mo. Ouvert par Steam. Il a une fenêtre ouverte : enregistre ton travail avant.) = Reste ouvert | [Mises à jour et petits programmes] | Mise à jour de Edge (5 Mo.) = Se ferme | [Tes autres programmes] | capture (capture.exe, 200 Mo.) = Reste ouvert | [Laissés ouverts, utiles en jeu] | Service VPN (VPN.exe, VPN connecté) | pilote (pilote.exe)'
    Save-Image '5a-choix-taches'
    [void](Get-Fiche Applis); Set-ChoixFiche 'Discord' $true
    Test-Egal 'un interrupteur change le choix et la mémoire' "$((Get-Fiche) -like '*Discord (900 Mo.) = Se ferme*') $($UI.TexteFiche.Text -like '*environ 4,4 Go.')" 'True True'
    Test-Egal 'ce que Discord a ouvert suit' ((Get-Fiche 'Tâches') -like '*Ouvert par Discord.) = Se ferme*') 'True'
    [void](Get-Fiche Applis); Set-ChoixFiche 'Steam' $true
    Test-Egal 'un jeu ne se ferme jamais avec son lanceur' ((Get-Fiche 'Tâches') -like '*Ouvert par Steam.*= Reste ouvert*') 'True'
    [void](Get-Fiche Applis); Set-ChoixFiche 'Steam' $false
    Save-Image '5a-choix-jeu'
    Test-Egal 'services annoncés, avec ceux qui restent' (Get-Fiche Services) '[Services Windows] | Service Recherche = Mis en pause | [Mises à jour] | Service Installation = Mis en pause'
    Test-Egal 'réglages annoncés, onglets comptés' "$(Get-Fiche 'Réglages') / $(Get-OngletsFiche)" 'Souris : 1000 Hz → 8000 Hz / *Réglages 1, Applis 4, Tâches 8, Services 2'
    Test-Egal 'le choix est gardé en revenant sur l''onglet' ((Get-Fiche Applis) -like '*Discord (900 Mo.) = Se ferme*') 'True'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler : rien n''est lancé ni retenu' "$($script:Lancements.Count - $nombre) $((Get-ProfilChoisi Jeu).Applis.Count) $(Get-Pc)" '0 0 1000 60 Active Active'
    Invoke-Clic $UI.ModeJeu; Set-ChoixFiche 'Discord' $true
    [void](Get-Fiche 'Tâches'); Set-ChoixFiche 'capture' $true; Set-ChoixFiche 'node' $false; Set-ChoixFiche 'Service Armoury' $false
    [void](Get-Fiche Services); Set-ChoixFiche 'Service Recherche' $false
    $script:ARouvrir = @('Brave', 'Discord', 'capture.exe')
    Set-FauxBilan @(@('Brave', 'fermee', '', 3400), @('Discord', 'forcee', '', 900), @('Epic Games Launcher', 'gardee', '', 115), @('Steam', 'refus', 'Refuse de se fermer.', 300)) @(@('Recherche', 'pause', '', 0, 'Windows'), @('Installation', 'revenu', '', 0, 'Mise à jour'), @('Compteur', 'refus', 'Accès refusé', 0, 'Windows'), @('GOG', 'pause', ''), @('NordVPN', 'pause', '', 285, 'Non Microsoft', 'nord.exe')) 9 4.6 '' @(@('Mise à jour de Edge', 'revenue', '', 5), @('capture.exe', 'fermee', '', 200), @('node', 'gardee', '', 40))
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'seulement ce qui est coché' ($script:Lancements[-1] -match '-SansPause -Fermer "Brave\|Discord\|Mise à jour de Edge" -Taches "aide\.exe \(Discord\)\|capture\.exe" -Laisser "Armoury\|Recherche" -Action Jeu$') 'True'
    $relu = (Read-Profils).Liste | Where-Object { $_.Nom -eq 'Jeu' }
    Test-Egal 'tâches et services retenus aussi' "$($relu.Taches['capture.exe']) $($relu.Taches['node.exe (Brave)']) $($relu.Services.Armoury) / $(Format-ApplisProfil $relu)" 'Fermer Garder Service Armoury / Ferme : Discord, capture.exe. Garde ouvert : node.exe (Brave). Laisse en marche : Service Armoury, Service Recherche.'
    Test-Egal 'le choix est retenu dans le profil' "$(((Read-Profils).Liste | Where-Object { $_.Nom -eq 'Jeu' }).Applis.Discord) $((Get-ProfilChoisi Jeu).Applis.Count)" 'Fermer 1'
    Test-Egal 'après : tout est compté' "$($UI.TitreFiche.Text) / $($UI.TexteFiche.Text) / $(Get-OngletsFiche)" 'Profil « Jeu » appliqué / Mode Jeu activé. Mémoire utilisée : 9,0 Go → 4,6 Go. / *Réglages 1, Applis 4, Tâches 4, Services 4'
    Test-Egal 'après : tâches' (Get-Fiche 'Tâches') '[Logiciels en arrière-plan] | NordVPN (nord.exe, 285 Mo) : ouvert → fermé | [À vérifier] | Mise à jour de Edge ! Fermé, puis relancé tout seul. | [Fermées, et rouvertes en Bureautique] | capture.exe (200 Mo) : ouvert → fermé | [Laissées ouvertes] | node (40 Mo)'
    Save-Image '5b-apres-taches'
    Test-Egal 'après : applis' (Get-Fiche Applis) '[À vérifier] | Steam ! Refuse de se fermer. | [Fermées, et rouvertes en Bureautique] | Brave (3,3 Go) : ouvert → fermé | Discord (900 Mo, arrêté de force) : ouvert → fermé | [Laissées ouvertes] | Epic Games Launcher (115 Mo)'
    Save-Image '5b-apres-applis'
    Test-Egal 'après : services' (Get-Fiche Services) '[À vérifier] | Compteur ! Accès refusé | [Lanceurs de jeux] | GOG : en marche → en pause | [Services Windows en pause] | Recherche : en marche → en pause | [Restés en marche] | Installation (Arrêté, puis relancé par Windows.)'
    Save-Image '5c-apres-services'

    $script:FauxApplis = @($script:FauxApplis | Where-Object { $_.Lanceur })
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'retour : ce qui se rouvre et se ferme' "$($UI.TitreFiche.Text) / $(Get-Fiche)" 'Revenir en Bureautique / [À rouvrir] | Brave = Se rouvre | Discord = Se rouvre | [Lanceurs de jeux] | Fermer tous les lanceurs (Ou choisis-les un par un, juste en dessous.) =  | Epic Games Launcher (115 Mo. Un téléchargement en cours s''arrêtera.) = Se ferme | Steam (300 Mo. Un téléchargement en cours s''arrêtera.) = Se ferme'
    Test-Egal 'services à relancer' (Get-Fiche Services) 'Service A : en pause → en marche | Service B : en pause → en marche'
    Test-Egal 'tâches à rouvrir et logiciels à relancer' (Get-Fiche 'Tâches') '[À rouvrir] | capture.exe = Se rouvre | [Logiciels à relancer] | NordVPN (nord.exe) : en pause → en marche'
    Set-ChoixFiche 'capture.exe' $false
    [void](Get-Fiche Applis); Set-ChoixFiche 'Discord' $false; Set-ChoixFiche 'Steam' $false
    Save-Image '5d-choix-bureau'
    Set-FauxBilan @(@('Brave', 'rouverte'), @('Discord', 'laissee'), @('Epic Games Launcher', 'fermee', '', 115)) @(@('Service A', 'relance'), @('Service B', 'plustard'))
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'passé au script' ($script:Lancements[-1] -match '-Fermer "Epic Games Launcher" -Action Restaurer -Rouvrir "Brave"$') 'True'
    Test-Egal 'après, en Bureautique' "$(Get-Fiche Applis) / $(Get-Fiche Services)" '[Rouvertes] | Brave : fermé → ouvert | [Fermées] | Epic Games Launcher (115 Mo) : ouvert → fermé | [Laissées fermées] | Discord / [Relancés] | Service A : en pause → en marche | [Windows les relancera au besoin] | Service B'
    Invoke-Clic $UI.FermerFiche
    Invoke-Clic $UI.LienDernier
    Test-Egal 'revoir le dernier changement' "$($UI.TexteFiche.Text -like 'Le ../../.... à ..:... Mode Bureautique : tout est en place.' -or $UI.TexteFiche.Text -match '^Le \d\d/\d\d/\d{4} à \d\d:\d\d\. Mode Bureautique : tout est en place\.$') $(Get-OngletsFiche) $((Get-Fiche Applis) -like '*Brave : fermé → ouvert*')" 'True *Réglages 1, Applis 3, Tâches, Services 2 True'
    $avantLangue = Get-Content -LiteralPath $FichierDernier -Raw -Encoding UTF8; $rendus = foreach ($l in 'en', 'fr') { $autre = $avantLangue | ConvertFrom-Json; $autre.Langue = $l; ConvertTo-Json -InputObject $autre -Depth 6 | Set-Content -LiteralPath $FichierDernier -Encoding UTF8; Show-Dernier; $UI.TexteFiche.Text -like '*Ce compte rendu est resté dans la langue choisie ce jour-là.' }
    Test-Egal 'écrit en anglais, relu en français : c''est dit' "$($rendus -join ' ') $(($avantLangue | ConvertFrom-Json).Langue)" "True False $([Langue]::Code)"; Invoke-Clic $UI.FermerFiche

    $script:FauxApplis = @((New-Fausse 'Discord' 900 @{ Garder = $true }), (New-Fausse 'Epic Games Launcher' 115 @{ Garder = $true } 'Epic'), (New-Fausse 'Steam' 300 @{ Garder = $true } 'Steam')); $script:ARouvrir = @()
    Set-FauxBilan @(, @('Epic Games Launcher', 'fermee', '', 115)) @()
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'déjà en Bureautique : seulement les lanceurs, le choix d''avant est gardé' "$($UI.TitreFiche.Text) / $(Get-OngletsFiche) / $(Get-Fiche)" 'Réappliquer le profil / Réglages, *Applis 2 / [Lanceurs de jeux] | Fermer tous les lanceurs (Ou choisis-les un par un, juste en dessous.) =  | Epic Games Launcher (115 Mo. Un téléchargement en cours s''arrêtera.) = Se ferme | Steam (300 Mo. Un téléchargement en cours s''arrêtera.) = Reste ouvert'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'ferme les lanceurs, sans autorisation' ($script:Lancements[-1] -match '-Fermer "Epic Games Launcher" -Action Fermer$') 'True'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'le choix d''avant est proposé' ((Get-Fiche) -like '*Discord (900 Mo.) = Se ferme*Epic*Reste ouvert*Steam*Reste ouvert') 'True'
    Invoke-Clic $UI.FermerFiche
    Select-Menu $MenusProfil.Jeu 'Fortnite'; Invoke-Clic $UI.FermerFiche; $script:JeuSteam = $true
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'profil Fortnite : Epic reste, un jeu Steam en cours aussi' (Get-Fiche) '[Applis] | Discord (900 Mo.) = Reste ouvert | [Lanceurs de jeux] | Fermer tous les lanceurs (Ou choisis-les un par un, juste en dessous.) =  | Epic Games Launcher (115 Mo. Un téléchargement en cours s''arrêtera.) = Reste ouvert | Steam (300 Mo. Un jeu ou un outil Steam est ouvert.) = Reste ouvert'
    Set-ChoixFiche 'Steam' $true
    Test-Egal 'mais on peut le fermer quand même' ((Get-Fiche) -like '*Steam (300 Mo. Un jeu ou un outil Steam est ouvert.) = Se ferme') 'True'
    Invoke-Clic $UI.FermerFiche; $script:JeuSteam = $false; Invoke-Clic $UI.ModeJeu
    Test-Egal 'sinon les autres lanceurs se ferment' ((Get-Fiche) -like '*Steam*= Se ferme') 'True'
    Invoke-Clic $UI.FermerFiche; Select-Menu $MenusProfil.Jeu 'Jeu'; Invoke-Clic $UI.FermerFiche

    Write-Host "`nLe service d'une appli suit son interrupteur"
    $p = Get-ProfilChoisi Jeu; $avantLien = @{}; foreach ($partie in 'Applis', 'Taches', 'Services') { $avantLien[$partie] = $p.$partie; $p.$partie = @{} }
    $vraisServices = ${function:Get-ServicesConcernes}
    function Get-ServicesConcernes { foreach ($s in @('Cowork', 'Claude (service en arrière-plan)', 'Claude'), @('Nord', 'nordvpn-service', 'NordVPN'), @('Seul', 'Service seul', '')) { [pscustomobject]@{ Nom = $s[0]; Modele = $s[0]; Affichage = $s[1]; Appli = $s[2]; Type = 'Non Microsoft'; Raison = $null; Programme = "$($s[0]).exe"; Mo = 20 } } }
    $script:FauxApplis = @(New-Fausse 'Claude' 900 @{}); $script:FaussesTaches = @(New-FausseTache 'bash.exe (Claude)' 10 'Claude')
    Set-FauxBilan @() @() 9 6.3 ''; $script:Muet = $true
    $lu = { $t = Get-Fiche 'Tâches'; $a = (Get-Fiche Applis) -match 'Claude \(.*\) = (\S+ \S+)'; "appli $($matches[1]), $((@('Claude \(service en arrière-plan\)', 'nordvpn-service', 'Service seul', 'bash') | ForEach-Object { if ($t -match "$_ \([^=]*\) = (\S+ \S+)") { $matches[1] } }) -join ', ')" }
    $mettre = { param($onglet, $nom, $actif) [void](Get-Fiche $onglet); Set-ChoixFiche $nom $actif }
    $valider = { Invoke-Clic $UI.ValiderFiche; $fait = "$($script:Lancements[-1] -replace '^.*-Fermer|-Action.*')".Trim(); Close-Fiche; $script:FauxJeu = $false; Update-Mode; $fait }
    $retenu = { $p = Get-ProfilChoisi Jeu; "$($p.Applis.Claude) / $(@($p.Services.Keys) -join ',') / $(@($p.Taches.Keys) -join ',')" }
    $claude = 'Claude (service en arrière-plan)'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'au départ, tout se ferme' (& $lu) 'appli Se ferme, Se ferme, Se ferme, Se ferme, Se ferme'
    Test-Egal 'la ligne dit ce que c''est' ((Get-Fiche 'Tâches') -like '*| Claude (service en arrière-plan) (Cowork.exe, 20 Mo. Va avec Claude.) = Se ferme |*') 'True'
    & $mettre Applis Claude $false
    Test-Egal 'Claude décoché : son service et ses programmes aussi, pas les autres' (& $lu) 'appli Reste ouvert, Reste ouvert, Se ferme, Se ferme, Reste ouvert'
    [void](Get-Fiche 'Tâches'); Save-Image '5e-service-suit'
    & $mettre Applis Claude $true
    Test-Egal 'recoché : ils reviennent' (& $lu) 'appli Se ferme, Se ferme, Se ferme, Se ferme, Se ferme'
    & $mettre 'Tâches' $claude $false
    Test-Egal 'le service seul : ni l''appli ni ses programmes ne bougent' (& $lu) 'appli Se ferme, Reste ouvert, Se ferme, Se ferme, Se ferme'
    & $mettre Applis Claude $false; & $mettre Applis Claude $true
    Test-Egal 'réglé à la main : il ne suit plus' (& $lu) 'appli Se ferme, Reste ouvert, Se ferme, Se ferme, Se ferme'
    & $mettre Applis Claude $false
    Test-Egal 'Claude gardé : son service est laissé en marche' (& $valider) '"|" -Taches "|" -Laisser "Cowork"'
    Test-Egal 'retenu une seule fois, avec l''appli' (& $retenu) 'Garder /  / '
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'la fois suivante, les deux restent' (& $lu) 'appli Reste ouvert, Reste ouvert, Se ferme, Se ferme, Reste ouvert'
    & $mettre 'Tâches' $claude $true
    Test-Egal 'fermer seulement le service reste possible' "$(& $valider) $(& $retenu)" '"|" -Taches "|" Garder /  / Claude (service en arrière-plan)'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'et ce choix est retenu' (& $lu) 'appli Reste ouvert, Se ferme, Se ferme, Se ferme, Reste ouvert'
    & $mettre Applis Claude $true
    Test-Egal 'les deux d''accord : plus rien à retenir pour le service' "$(& $valider) $(& $retenu)" '"Claude" -Taches "bash.exe (Claude)" Fermer /  / '
    $p = Get-ProfilChoisi Jeu; $p.Applis['Claude'] = 'Garder'; $p.Services['Cowork'] = 'Claude'   # les deux décochés avec la 1.6
    Invoke-Clic $UI.ModeJeu; $ancien = & $lu; & $mettre Applis Claude $true
    Test-Egal 'décochés tous les deux avec une ancienne version : il suit quand même' "$ancien / $(& $lu) / $(& $valider) $(& $retenu)" 'appli Reste ouvert, Reste ouvert, Se ferme, Se ferme, Reste ouvert / appli Se ferme, Se ferme, Se ferme, Se ferme, Se ferme / "Claude" -Taches "bash.exe (Claude)" Fermer /  / '
    $p = Get-ProfilChoisi Jeu; $p.Applis = @{ NordVPN = 'Garder' }; $p.Services = @{ Absent = 'Service absent' }
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'appli gardée mais pas ouverte : son service reste aussi' "$(& $lu) / $(& $valider)" 'appli Se ferme, Se ferme, Reste ouvert, Se ferme, Se ferme / "Claude" -Taches "bash.exe (Claude)" -Laisser "Absent|Nord"'
    $p = Get-ProfilChoisi Jeu; foreach ($partie in 'Applis', 'Taches', 'Services') { $p.$partie = $avantLien[$partie] }; Save-Profils; Update-Profils
    ${function:Get-ServicesConcernes} = $vraisServices

    Set-FauxBilan @() @() 9 6.3 'liste illisible'; $script:FauxApplis = @(); $script:FaussesTaches = @(); $script:AutresServices = $false; $script:Muet = $true
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'échec : la raison est donnée' "$($UI.Statut.Text) $(Get-Fiche)" 'Le Mode Jeu ne s''est pas activé. liste illisible fermée'
    $script:Muet = $false; Set-FauxBilan @() @() 9 6.3
    $bonne = $FichierConfig; $FichierConfig = Join-Path $Temp 'mauvaise.psd1'; Set-Content -LiteralPath $FichierConfig -Value '@{ Applis = @( @{ Nom = '
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'liste mal écrite : rien n''est lancé' ($UI.Statut.Text -like 'La liste des applis (Config.psd1) contient une erreur*') 'True'
    $FichierConfig = $bonne; [void](Update-Config)

    Write-Host "`nOnglet Souris"
    $UI.OngletSouris.IsChecked = $true
    Test-Egal 'page affichée seule' (@($Pages.Values | Where-Object { $UI[$_.Page].Visibility -ne 'Collapsed' } | ForEach-Object { $_.Page }) -join ' ') 'PageSouris'
    Test-Egal 'changer d''onglet ferme la petite fenêtre' (Get-Fiche) 'fermée'
    Test-Egal 'fréquences proposées' (($UI.FrequencesSouris.Children | ForEach-Object { $_.Tag }) -join ' ') '125 250 500 1000 2000 4000 8000'
    Select-Souris 4000
    Test-Egal 'un clic prépare seulement' "$($script:FausseSouris.Frequence) $($UI.NombreSouris.Text) $($UI.DetailSouris.Text) $($UI.TexteAttente.Text)" '1000 4000 Encore à 1000 Hz pour l''instant. Souris : 1000 Hz → 4000 Hz.'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'changement' "$($script:FausseSouris.Frequence) $($UI.NombreSouris.Text) $(($UI.FrequencesSouris.Children | Where-Object { $_.IsChecked }).Content) $($UI.Statut.Text)" '4000 4000 4000 Hz Souris : 1000 Hz → 4000 Hz. Gardé dans « Bureautique ».'
    Save-Image '2-souris'
    $script:RefusSouris = 500; Set-SourisTest 500
    Test-Egal 'refus' "$($UI.NombreSouris.Text) $(($UI.FrequencesSouris.Children | Where-Object { $_.IsChecked }).Content) $($UI.Statut.Text) $((Get-ProfilActif).Souris.Frequence)" '4000 4000 Hz Souris : refus souris 4000'
    $script:FausseSouris.Integree = $true; Update-Souris; Select-Souris 1000
    Test-Egal 'mode mémoire intégrée : pas touché' "$($script:FausseSouris.Frequence) $($UI.ChoixReglages.Visibility)" '4000 Collapsed'
    $script:FausseSouris.Integree = $false
    $script:GHub = $false; Update-Souris
    Test-Egal 'G HUB fermé ou absent' "$($UI.CarteSouris.Visibility) $($UI.SansSouris.Visibility) $($script:EtatSouris -in 'Ferme', 'SansGHub')" 'Collapsed Visible True'
    Save-Image '3-sans-ghub'
    $script:GHub = $true; $sauve = $script:FausseSouris; $script:FausseSouris = $null; Update-Souris
    Test-Egal 'pas de souris' "$($script:EtatSouris) $($UI.BoutonGHub.Visibility)" 'Absente Collapsed'
    $script:FausseSouris = $sauve; Update-Souris

    Write-Host "`nDPI de la souris"
    Test-Egal 'souris qui ne donne pas ses DPI : rien n''est montré' "$($UI.PartieDpi.Visibility) $($UI.NombreDpi.Visibility)" 'Collapsed Collapsed'
    $script:RefusDpi = 0
    function Set-DpiSouris($Souris, [int]$Dpi) { if ($Dpi -eq $script:RefusDpi) { throw 'refus DPI' }; $script:FausseSouris.Dpi = $Dpi }
    function Get-Dpi { "$($script:FausseSouris.Dpi) [$(($UI.DpiSouris.Children | ForEach-Object { "$($_.Tag)$(if ($_.IsChecked) { '*' })" }) -join ' ')] $($UI.NombreDpi.Text)" }
    function Select-Dpi([int]$Dpi) { $b = $UI.DpiSouris.Children | Where-Object { $_.Tag -eq $Dpi }; $b.IsChecked = -not $b.IsChecked }
    $script:FausseSouris | Add-Member Dpi 1200
    $script:FausseSouris | Add-Member ZonesDpi @(@{ Min = 100; Max = 1000; Pas = 5 }, @{ Min = 1000; Max = 2000; Pas = 10 }, @{ Min = 2000; Max = 32000; Pas = 50 })
    Update-Souris
    Test-Egal 'ceux de la souris' "$($UI.PartieDpi.Visibility) $(Get-Dpi)" 'Visible 1200 [400 800 1200* 1600 2400 3200] 1200 DPI'
    Test-Egal 'arrondis à ce que la souris accepte' "$(50, 402, 1234, 2020, 99999 | ForEach-Object { Get-DpiProche $script:Souris $_ })" '100 400 1230 2000 32000'
    Select-Dpi 1600
    Test-Egal 'un clic prépare seulement' "$(Get-Dpi) $($UI.DetailDpi.Text) $($UI.TexteAttente.Text)" '1200 [400 800 1200 1600* 2400 3200] 1600 DPI Encore à 1200 DPI pour l''instant. DPI de la souris : 1200 DPI → 1600 DPI.'
    Save-Image '2-souris-dpi'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'appliqué et gardé, la fréquence ne bouge pas' "$(Get-Dpi) $($script:FausseSouris.Frequence) $((Get-ProfilActif).Souris.Dpi) $($UI.Statut.Text)" '1600 [400 800 1200 1600* 2400 3200] 1600 DPI 4000 1600 DPI de la souris : 1200 DPI → 1600 DPI. Gardé dans « Bureautique ».'
    $UI.SaisieDpi.Text = '1234'; Invoke-Clic $UI.BoutonDpi
    Test-Egal 'une valeur à soi' "$(Get-Dpi) $($UI.ChoixReglages.Visibility) $($UI.Statut.Text)" '1600 [400 800 1200 1230* 1600 2400 3200] 1230 DPI Visible 1234 DPI n''existe pas sur cette souris : 1230 est le plus proche.'
    Invoke-Clic $UI.BoutonAnnuler
    $UI.SaisieDpi.Text = 'abc'; Invoke-Clic $UI.BoutonDpi
    Test-Egal 'annulée, puis pas un nombre' "$(Get-Dpi) $($UI.ChoixReglages.Visibility) $($UI.Statut.Text)" '1600 [400 800 1200 1600* 2400 3200] 1600 DPI Collapsed Écris un nombre de DPI, par exemple 1600.'
    $UI.SaisieDpi.Text = ''
    $script:RefusDpi = 800; Select-Dpi 800; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'refus' "$($script:FausseSouris.Dpi) $((Get-ProfilActif).Souris.Dpi) $($UI.Statut.Text)" '1600 1600 DPI de la souris : refus DPI'
    $script:RefusDpi = 0
    $script:Profils = Read-Profils
    Test-Egal 'relu depuis le fichier' "$((Get-ProfilActif).Souris.Dpi) $((Format-ResumeProfil (Get-ProfilActif)) -like '*4000 Hz*1600 DPI*')" '1600 True'

    # Le profil Jeu a les siens : posés en jeu, puis ceux d'avant reviennent.
    $jeu = Get-ProfilChoisi Jeu; $avantJeu = $jeu.Souris.Frequence; $jeu.Souris.Frequence = $NePasChanger; $jeu.Souris.Dpi = 3200
    Test-Egal 'aperçu du profil' "$(Get-Apercu $jeu | Where-Object { $_.Nom -like 'DPI*' } | ForEach-Object { "$($_.Avant) → $($_.Apres)" })" '1600 DPI → 3200 DPI'
    $script:FauxJeu = $true; Start-Profil $jeu; Wait-Libre
    $valeursJeu = "$($script:FausseSouris.Dpi) $($script:Profils.Avant.Dpi)"
    $script:FauxJeu = $false; Start-Profil (Get-ProfilChoisi Bureau); Wait-Libre
    Test-Egal 'en jeu, puis au retour' "$valeursJeu / $($script:FausseSouris.Dpi) [$($script:Profils.Avant.Dpi)]" '3200 1600 / 1600 []'
    $jeu.Souris.Frequence = $avantJeu; $jeu.Souris.Dpi = $null; (Get-ProfilChoisi Bureau).Souris.Dpi = $null; Save-Profils

    # Ce qui est écrit dans G HUB : le niveau en cours, et lui seul.
    $table = [pscustomobject]@{ advancedDpiTable = [pscustomobject]@{ defaultIndex = 2; entries = [pscustomobject]@{ '1' = [pscustomobject]@{ disabled = $false; dpi = 800; dpiX = 800; dpiY = 800 }; '2' = [pscustomobject]@{ disabled = $false; dpi = 1200; dpiX = 1200; dpiY = 1200 }; '3' = [pscustomobject]@{ disabled = $true; dpi = 1200 } } } }
    $fait = Set-DpiPrereglage $table 1200 2 1600
    Test-Egal 'G HUB récent' "$fait $(($table.advancedDpiTable.entries.PSObject.Properties | ForEach-Object { "$($_.Value.dpi)/$($_.Value.dpiY)" }) -join ' ')" 'True 800/800 1600/1600 1200/'
    $table = [pscustomobject]@{ dpiTable = [pscustomobject]@{ levels = @(400, 800, 1600); defaultDpi = 800; shiftDpi = 400; activeDpi = 800 } }
    $fait = Set-DpiPrereglage $table 800 1 1000
    Test-Egal 'souris plus ancienne' "$fait $($table.dpiTable.levels) $($table.dpiTable.defaultDpi) $($table.dpiTable.shiftDpi) $($table.dpiTable.activeDpi) $(Set-DpiPrereglage $table 555 1 1000)" 'True 400 1000 1600 1000 400 1000 False'
    $table = [pscustomobject]@{ dpiTable = [pscustomobject]@{ levels = @(400, 800, 1600); defaultDpi = 800; shiftDpi = 400; activeDpi = 800 } }
    $fait = Set-DpiPrereglage $table 800 1 1600
    Test-Egal 'un niveau déjà dans la liste : aucun autre ne disparaît' "$fait $($table.dpiTable.levels) $($table.dpiTable.defaultDpi) $($table.dpiTable.shiftDpi) $($table.dpiTable.activeDpi)" 'True 400 800 1600 1600 400 1600'
    # Une souris qui ne suit pas : G HUB doit retrouver exactement ce qu'il avait.
    $refus = & {
        . (Join-Path $PSScriptRoot 'Souris.ps1')
        $script:CarteGHub = $avantCarte = '{"id":"p","readOnly":false,"mouseSettings":{"dpiTable":{"levels":[400,800,1600],"defaultDpi":800,"shiftDpi":1600,"activeDpi":800}}}'; $script:EcrituresGHub = 0
        function Use-GHub([scriptblock]$Action) { & $Action }
        function Get-PrereglageGHub { $script:CarteGHub | ConvertFrom-Json }
        function Invoke-GHub([string]$Verbe, [string]$Chemin, $Contenu) {
            if ($Verbe -eq 'SET') { $script:EcrituresGHub++; $script:CarteGHub = $Contenu | ConvertTo-Json -Depth 20 -Compress } elseif ($Chemin -eq '/card') { $script:CarteGHub | ConvertFrom-Json } else { [pscustomobject]@{ dpi = 800; dpiIndex = 1 } }
        }
        $dit = try { Set-DpiSouris ([pscustomobject]@{ Id = 'd'; Prefixe = 'x' }) 1600; 'rien' } catch { $_.Exception.Message }
        "$dit $script:EcrituresGHub $($script:CarteGHub -eq $avantCarte)"
    }
    Test-Egal 'la souris ne suit pas : tout est remis' $refus 'La souris est restée à 800 DPI. 2 True'
    $script:FausseSouris.Dpi = 0; Update-Souris; Update-Vue

    Write-Host "`nEnregistrer un profil par mode"
    $UI.OngletProfils.IsChecked = $true
    Set-Pc 1000 60 Active Active
    Invoke-Clic $Colonnes.Bureau.Enregistrer
    Set-Pc 8000 240 Desactive Desactive; $script:Faux[0].Hdr = $true
    Invoke-Clic $Colonnes.Jeu.Enregistrer
    Test-Egal 'avant/après de l''enregistrement' ((Get-Fiche) -like 'First screen : rien → 240 Hz | First screen, HDR : rien → HDR activé | Second screen : rien → 60 Hz | *') 'True'
    Save-Image '4a-enregistre'
    Invoke-Clic $Colonnes.Jeu.Enregistrer
    Test-Egal 'enregistrer deux fois : rien de nouveau' "$(Get-Fiche)$($UI.TexteFiche.Text -like '*Rien de nouveau*')" 'True'
    Invoke-Clic $UI.FermerFiche
    $l = $Colonnes.Jeu.Lignes
    Test-Egal 'lignes du profil Jeu' (($l.Values | ForEach-Object { $_.Titre.Text }) -join ', ') 'Souris, First screen, Second screen, Alimentation, Lanceur de jeux, Applis et tâches, Réglages Windows'
    Test-Egal 'pas de lanceur en Bureautique' (($Colonnes.Bureau.Lignes.Values | ForEach-Object { $_.Titre.Text }) -join ', ') 'Souris, First screen, Second screen, Alimentation, Applis et tâches, Réglages Windows'
    Test-Egal 'choix d''applis montrés' "$($l.Applis.Detail.Text) / $($Colonnes.Bureau.Lignes.Applis.Detail.Text)" 'Ferme : Discord, capture.exe. Garde ouvert : node.exe (Brave). Laisse en marche : Service Armoury, Service Recherche. / Garde ouvert : Steam. Laisse fermé : Discord, capture.exe.'
    Test-Egal 'valeurs des menus' "$(Get-Texte $l.Souris.Menu), $(Get-Texte $l['Ecran P'].Menu), $(Get-Texte $l['Ecran P'].Hdr), $(Get-Texte $l['Ecran S'].Menu), $(Get-Texte $l.Lanceur.Menu)" '8000 Hz, 240 Hz, HDR activé, 60 Hz, Tous les lanceurs'
    Test-Egal 'toutes les fréquences de la souris' (($l.Souris.Menu.Items | ForEach-Object { $_.Content }) -join ', ') 'Ne pas changer, 125 Hz, 250 Hz, 500 Hz, 1000 Hz, 2000 Hz, 4000 Hz, 8000 Hz'
    Test-Egal 'fréquences de chaque écran' (($l['Ecran S'].Menu.Items | ForEach-Object { $_.Content }) -join ', ') 'Ne pas changer, 60 Hz, 75 Hz'
    Test-Egal 'pas de menu HDR sur un écran sans HDR' ([bool]$l['Ecran S'].Hdr) 'False'
    Test-Egal 'écarts annoncés' $Colonnes.Bureau.Lignes.Reglages.Detail.Text "Changera : $($Rangees.XboxEnregistrement.Reglage.Nom) activé, $($Rangees.Bluetooth.Reglage.Nom) activé."
    Set-Pc 1000 60 Active Active; $script:Faux[0].Hdr = $false; Update-Profils
    Save-Image '4-profils'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'passage en Jeu : tout suit' "$(Get-Pc) $($script:Faux[0].Hdr)" '8000 240 Desactive Desactive True'
    Test-Egal 'avant/après complet' (((Get-Fiche) -split ' \| ')[0..2] -join ' | ') 'Souris : 1000 Hz → 8000 Hz | First screen, HDR : HDR désactivé → HDR activé | First screen : 60 Hz → 240 Hz'
    Save-Image '5-en-jeu'
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'retour en Bureautique : tout revient' "$(Get-Pc) $($script:Faux[0].Hdr) $(Test-Avant)" '1000 60 Active Active False False'

    Write-Host "`nUn profil par jeu"
    Set-Pc 4000 500 Desactive Active
    Invoke-Clic ($Colonnes.Jeu.Choix.Children | Where-Object { $_.Content -eq '+ Nouveau' })
    Test-Egal 'saisie ouverte' $Colonnes.Jeu.Saisie.Visibility 'Visible'
    Save-Image '6-nouveau'
    Invoke-Clic $Colonnes.Jeu.ValiderNom
    Test-Egal 'nom vide refusé' $UI.Statut.Text 'Donne un nom au profil.'
    $Colonnes.Jeu.Nom.Text = ' jeu '; Invoke-Clic $Colonnes.Jeu.ValiderNom
    Test-Egal 'nom déjà pris' $UI.Statut.Text 'Un profil « jeu » existe déjà.'
    $Colonnes.Jeu.Nom.Text = 'Épée & Bouclier'; Invoke-Clic $Colonnes.Jeu.ValiderNom
    Test-Egal 'créé et choisi' "$((Get-ProfilChoisi Jeu).Nom) $($UI.ProfilJeu.Text)" 'Épée & Bouclier Règle : souris 4000 Hz, First screen 500 Hz sans HDR, Second screen 60 Hz, 14 réglages Windows.'
    Set-Pc 1000 60 Active Active
    Select-Bouton Jeu 'Jeu'
    Test-Egal 'choisir ne change rien tout de suite' (Get-Pc) '1000 60 Active Active'
    Test-Egal 'mais montre ce qu''il changera' "$($UI.TitreFiche.Text) $((Get-Fiche) -like 'Souris : 1000 Hz → 8000 Hz | *') $($UI.ValiderFiche.Visibility)" 'Profil « Jeu » choisi True Collapsed'
    Invoke-Clic $UI.ModeJeu
    Select-Bouton Jeu 'Épée & Bouclier'
    Test-Egal 'en jeu : proposé avant d''appliquer' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($UI.FermerFiche.Content) / $($script:FausseSouris.Frequence)" 'Passer au profil « Épée & Bouclier » / Appliquer maintenant / Plus tard / 8000'
    Save-Image '6b-apercu'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'changer de jeu sans quitter le mode' (Get-Pc) '4000 500 Desactive Active'
    Test-Egal 'l''état d''avant le jeu n''est pas écrasé' "$($script:Profils.Avant.Souris) $($script:Profils.Avant.Ecrans.P) $($script:Profils.Avant.Reglages.Bluetooth)" '1000 60 Active'
    Invoke-Clic $UI.ModeBureau

    Write-Host "`nCe que le profil ne retient pas"
    foreach ($partie in 'Ecran P', 'Ecran S', 'Reglages') { Select-Menu $Colonnes.Bureau.Lignes[$partie].Menu 'Ne pas changer' }
    Select-Menu $Colonnes.Bureau.Lignes['Ecran P'].Hdr 'HDR : ne pas changer'
    Set-Pc 1000 144 Active Desactive
    Invoke-Clic $UI.ModeJeu; Invoke-Clic $UI.ModeBureau
    Test-Egal 'revient à la valeur d''avant le jeu' (Get-Pc) '1000 144 Active Desactive'
    Select-Menu $Colonnes.Jeu.Lignes['Ecran P'].Menu 'Ne pas changer'
    Invoke-Clic $UI.ModeJeu
    Test-Egal '« Ne pas changer » : écran pas touché' (Get-Pc) '4000 144 Desactive Active'
    Invoke-Clic $UI.ModeBureau
    Select-Menu $Colonnes.Jeu.Lignes['Ecran P'].Menu '500 Hz'
    Test-Egal 'choisir dans un menu : enregistré, pas appliqué' "$((Get-ProfilChoisi Jeu).Ecrans.Liste[0].Frequence) $($script:Faux[0].Frequence) $($UI.Statut.Text)" '500 144 Enregistré dans « Épée & Bouclier » : s''appliquera en passant en mode Jeu.'

    Write-Host "`nLanceurs de jeux"
    Test-Egal 'profils fournis' ((Get-ProfilsMode Jeu | ForEach-Object { "$($_.Nom)=$($_.Lanceur)" }) -join ', ') 'Jeu=, Fortnite=Epic, Steam=Steam, Riot Games=Riot, Épée & Bouclier='
    Select-Bouton Jeu 'Steam'
    Test-Egal 'annoncé en choisissant le profil' ((Get-Fiche) -like '*Services des lanceurs de jeux : Tous les lanceurs → Steam*') 'True'
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'le lanceur part avec le Mode Jeu' ($script:Lancements[-1] -match '-Action Jeu -Lanceur "Steam"$') 'True'
    Test-Egal 'pas de deuxième demande pour les services' "$($script:FauxServices.Steam) $($script:FauxServices.GOG) $(Get-Fiche)" 'True False Souris : 1000 Hz → 8000 Hz'
    $script:AlerteLanceur = @('Vanguard demandera un redémarrage.')
    Select-Bouton Jeu 'Riot Games'; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'changer de lanceur en jeu' "$($script:Lancements[-1] -match '-Action Lanceur -Lanceur "Riot" -SansPause') $(Get-OngletsFiche) $(Get-Fiche)" 'True Réglages, *Services 3 [À vérifier] | Riot Games (Valorant) ! Vanguard demandera un redémarrage. | [Lanceurs de jeux] | Service Riot : arrêté → en marche | Service Steam : en marche → arrêté'
    $script:AlerteLanceur = @(); $nombre = $script:Lancements.Count
    Invoke-Clic $Colonnes.Jeu.Appliquer
    Test-Egal 'rien à faire : pas de demande administrateur' "$($script:Lancements.Count - $nombre) $($UI.TexteFiche.Text)" '0 Rien à changer : tout est déjà en place.'
    Set-FauxLanceur Steam; $script:RefusUac = $true; Invoke-Clic $Colonnes.Jeu.Appliquer
    Test-Egal 'administrateur refusé : c''est dit' (Get-Fiche) '[À vérifier] | Services pour Riot Games (Valorant) ! Autorisation administrateur refusée.'
    $script:RefusUac = $false
    Invoke-Clic $UI.ModeBureau

    Write-Host "`nQuand ça se passe mal"
    Select-Bouton Jeu 'Jeu'
    Set-Pc 1000 60 Active Active
    $script:RefusUac = $true; Invoke-Clic $Colonnes.Jeu.Appliquer
    Test-Egal 'administrateur refusé : le reste s''applique' (Get-Pc) '8000 240 Desactive Active'
    Test-Egal 'et c''est dit' "$((Get-Fiche) -like '*administrateur refusée*') $($script:Occupe)" 'True False'
    Test-Egal 'hors Mode Jeu, la sortie est proposée' "$($UI.TexteBureau.Text) $($UI.ModeBureau.Content)" 'Des réglages du profil Jeu sont encore en place. Remettre mes réglages de bureau'
    $script:RefusUac = $false
    $script:GHub = $false; Invoke-Clic $UI.ModeBureau
    Test-Egal 'souris injoignable : le reste revient' (Get-Pc) '8000 60 Active Active'
    Test-Egal 'sa valeur d''avant est gardée, et seulement elle' "$($script:Profils.Avant.Souris) [$(@($script:Profils.Avant.Ecrans.Keys) + @($script:Profils.Avant.Reglages.Keys))] $((Get-Fiche) -like 'Souris ! *')" '1000 [] True'
    Test-Egal 'rien à proposer tant que la souris n''est pas là' "$(Test-Avant) $($UI.ModeBureau.Content)" 'False Réappliquer ce profil'
    Save-Image '7-souci'
    $script:GHub = $true; Update-Souris; Update-CartesModes
    Test-Egal 'elle revient : la remise est proposée' "$(Test-Avant) $($UI.ModeBureau.Content)" 'True Remettre mes réglages de bureau'
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'deuxième essai' "$(Get-Pc) $(Test-Avant)" '1000 60 Active Active False'
    # L'écran éteint pendant le retour reprend sa fréquence quand il revient.
    $deux = $script:Faux
    Invoke-Clic $Colonnes.Jeu.Appliquer; $script:Faux = @($deux[1]); $script:Faux[0].Principal = $true; Show-Ecrans; Invoke-Clic $UI.ModeBureau
    Test-Egal 'écran débranché au retour : sa fréquence n''est pas oubliée' "$($deux[0].Frequence) $($script:Profils.Avant.Ecrans.P) $(Test-Avant)" '240 60 False'
    $deux[1].Principal = $false; $script:Faux = $deux; Show-Ecrans; Invoke-Clic $UI.ModeBureau
    Test-Egal 'rebranché : elle est remise' "$($deux[0].Frequence) $(Test-Avant)" '60 False'
    # 59 et 60 Hz, 143 et 144 Hz : le même vrai mode.
    $script:Faux[0].Frequence = 144; Show-Ecrans; $script:Profils.Avant.Ecrans.P = 59; Save-Profils; Invoke-Clic $UI.ModeBureau
    Test-Egal '59 Hz noté, 60 Hz proposé : remis' "$($script:Faux[0].Frequence) $((Get-Fiche) -like '*First screen : 144 Hz → 60 Hz*') $(Test-Avant)" '60 True False'
    $script:Faux[0].Frequence = 144; Show-Ecrans; $script:Profils.Avant.Ecrans.P = 143; Save-Profils; Invoke-Clic $UI.ModeBureau
    Test-Egal '143 Hz noté, 144 Hz en place : rien à faire' "$($script:Faux[0].Frequence) $((Get-Fiche) -like '*First screen*') $(Test-Avant)" '144 False False'
    # Certains écrans baissent leur fréquence en HDR.
    $jeu = Get-ProfilChoisi Jeu; $ecrans = $jeu.Ecrans.Liste; $jeu.Ecrans.Liste = @([pscustomobject]@{ Id = 'P'; Titre = 'First screen'; Frequence = 0; Hdr = $true })
    $vraiHdr = ${function:Start-Hdr}; function Start-Hdr([string]$Peripherique, [bool]$Actif) { $e = $script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }; $e.Hdr = $Actif; if ($Actif) { $e.Frequence = 60 }; [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null } }
    Invoke-Clic $Colonnes.Jeu.Appliquer; $pendant = "$($script:Faux[0].Hdr) $($script:Faux[0].Frequence)"; Invoke-Clic $UI.ModeBureau
    Test-Egal 'profil avec seulement le HDR : la fréquence d''avant revient aussi' "$pendant / $($script:Faux[0].Hdr) $($script:Faux[0].Frequence)" 'True 60 / False 144'
    ${function:Start-Hdr} = $vraiHdr; $jeu.Ecrans.Liste = $ecrans; $script:Faux[0].Frequence = 60; Show-Ecrans; Save-Profils
    $script:Faux[0].Frequences = [int[]](60, 144); Invoke-Clic $Colonnes.Jeu.Appliquer
    Test-Egal 'fréquence d''écran disparue : signalée, pas tentée' "$($script:Faux[0].Frequence) $((Get-Fiche) -like '*First screen ! 240 Hz n''est pas proposé*')" '60 True'
    Test-Egal 'une fréquence indisponible reste visible dans le menu' (Get-Texte $Colonnes.Jeu.Lignes['Ecran P'].Menu) '240 (indisponible)'
    Invoke-Clic $UI.ModeBureau

    Write-Host "`nRenommer, supprimer, relire"
    Select-Bouton Jeu 'Épée & Bouclier'
    Invoke-Clic $Colonnes.Jeu.Renommer; $Colonnes.Jeu.Nom.Text = 'Valorant'; Invoke-Clic $Colonnes.Jeu.ValiderNom
    $relu = Read-Profils
    Test-Egal 'relu depuis le disque' "$(($relu.Liste | ForEach-Object { $_.Nom }) -join ', ') / $(($relu.Liste | Where-Object { $_.Nom -eq 'Valorant' }).Ecrans.Liste[0].Frequence) $(($relu.Liste | Where-Object { $_.Nom -eq 'Valorant' }).Reglages.Etats.XboxEnregistrement)" 'Bureautique, Jeu, Fortnite, Steam, Riot Games, Valorant / 500 Desactive'
    $script:Reponse = $false; Invoke-Clic $Colonnes.Jeu.Supprimer
    Test-Egal 'suppression annulée' (Get-ProfilsMode Jeu).Count 5
    $script:Reponse = $true; Invoke-Clic $Colonnes.Jeu.Supprimer
    foreach ($nom in 'Fortnite', 'Steam', 'Riot Games') { Select-Bouton Jeu $nom; Invoke-Clic $Colonnes.Jeu.Supprimer }
    Test-Egal 'supprimé, le dernier ne peut pas l''être' "$((Get-ProfilsMode Jeu).Nom) $($Colonnes.Jeu.Supprimer.Visibility)" 'Jeu Collapsed'
    Test-Egal 'réglages à redémarrage exclus' @((Get-ProfilChoisi Jeu).Reglages.Etats.Keys | Where-Object { $Rangees[$_].Reglage.Redemarrage }).Count 0
    Test-Egal 'les profils fournis ne reviennent pas une fois supprimés' ((Read-Profils).Liste.Nom -join ', ') 'Bureautique, Jeu'
    Save-Profils
    Test-Egal 'la version d''avant est gardée, sans fichier oublié' "$(Test-Path "$FichierProfils.bak") $(Test-Path "$FichierProfils.tmp")" 'True False'
    $script:Abimes = @(); [IO.File]::WriteAllBytes($FichierProfils, [byte[]]::new(3000))   # ce que laisse un écran bleu en pleine écriture
    Test-Egal 'fichier abîmé : la version d''avant prend sa place' "$((Read-Profils).Liste.Nom -join ', ') $(Test-Path "$FichierProfils.abime") $((Read-Json $FichierProfils).Liste.Count)" 'Bureautique, Jeu True 2'
    Show-Abimes
    Test-Egal 'et c''est dit, une fois' "$($UI.Statut.Text) $(@($script:Abimes).Count)" 'Le PC s''est sans doute arrêté au mauvais moment : la dernière copie a été reprise pour tes profils. 0'
    Set-Statut ''; Remove-Item -LiteralPath $FichierProfils; Test-Egal 'fichier disparu pendant l''échange : pareil' ((Read-Profils).Liste.Nom -join ', ') 'Bureautique, Jeu'
    foreach ($f in $FichierProfils, "$FichierProfils.bak") { Set-Content -LiteralPath $f -Value 'abîmé {' }
    Test-Egal 'les deux abîmés : on repart des profils de base' "$((Read-Profils).Liste.Count) $(@(Get-TexteAbimes) -join ' ')" '5 Le PC s''est sans doute arrêté au mauvais moment, et une partie de tes données n''a pas pu être relue : tes profils.'
    $script:Abimes = @(); Save-Profils; Save-Profils
    $verrou = Start-Job { param($f) $flux = [IO.File]::Open($f, 'Open', 'Read', 'None'); 'pris'; Start-Sleep -Milliseconds 900; $flux.Dispose() } -ArgumentList $FichierProfils
    Wait-Fenetre { try { [IO.File]::Open($FichierProfils, 'Open', 'Read', 'ReadWrite').Dispose(); $false } catch { $true } } 20
    Test-Egal 'fichier seulement occupé : on attend, rien n''est mis de côté' "$((Read-Profils).Liste.Nom -join ', ') $(@($script:Abimes).Count)" 'Bureautique, Jeu 0'
    [void](Wait-Job $verrou); Remove-Job $verrou
    # Un changement fait sans fenêtre pendant que celle-ci s'ouvrait : ses valeurs d'avant ne sont pas perdues.
    $ailleurs = Read-Json $FichierProfils; $ailleurs.Avant.Souris = 500; Write-Json $FichierProfils $ailleurs; Update-Avant
    Test-Egal 'valeurs d''avant notées par un autre passage : reprises' "$($script:Profils.Avant.Souris) $($script:Profils.Liste.Count)" '500 2'
    $script:Profils.Avant = New-Avant; Save-Profils; Remove-Item -LiteralPath "$FichierProfils.bak"
    # Profils de la version précédente : interrupteurs « Inclus », ni HDR ni lanceur.
    '{"Liste":[{"Id":"a","Nom":"Vieux","Mode":"Bureau","Date":"2026-12-22T15:35:45","Souris":{"Inclus":false,"Frequence":1000},"Ecrans":{"Inclus":true,"Liste":[{"Id":"P","Titre":"First screen","Frequence":240}]},"Reglages":{"Inclus":false,"Etats":{"Bluetooth":"Desactive"}}},{"Id":"b","Nom":"Steam","Mode":"Jeu","Date":null,"Souris":{"Inclus":true,"Frequence":4000},"Ecrans":{"Inclus":true,"Liste":[]},"Reglages":{"Inclus":true,"Etats":{}}}],"Choix":{"Bureau":"a","Jeu":"b"},"Avant":{"Souris":null,"Ecrans":{},"Reglages":{}}}' | Set-Content -LiteralPath $FichierProfils -Encoding UTF8
    $vieux = Read-Profils
    Test-Egal 'ancien format repris' (($vieux.Liste | ForEach-Object { "$($_.Nom):$($_.Souris.Frequence):$($_.Ecrans.Liste.Frequence):$($_.Reglages.Inclus):$($_.Reglages.Etats.Bluetooth)" }) -join ' ') 'Vieux:0:240:False:Desactive Steam:4000::True: Fortnite:::True: Riot Games:::True:'
    Test-Egal 'choix gardés' "$($vieux.Choix.Bureau) $($vieux.Choix.Jeu)" 'a b'

    Write-Host "`nAppliquer des réglages : avant/après et profil"
    Set-Pc 1000 60 Active Active
    $UI.OngletReglages.IsChecked = $true
    Set-Voulu $Rangees.Bluetooth 'Desactive'; Update-Pied
    Test-Egal 'un interrupteur prépare seulement' "$($script:FauxEtats.Bluetooth) $($UI.BoutonAppliquer.Content) / $($UI.TexteAttente.Text)" "Active Appliquer les paramètres / $($Rangees.Bluetooth.Reglage.Nom) : activé → désactivé."
    Invoke-Clic $UI.BoutonAppliquer; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'appliqué, gardé dans le profil du moment, dit en bas' "$($script:FauxEtats.Bluetooth) $((Get-ProfilActif).Reglages.Etats.Bluetooth) $(Get-Fiche) / $($UI.Statut.Text)" "Desactive Desactive fermée / $($Rangees.Bluetooth.Reglage.Nom) : activé → désactivé. Gardé dans « Bureautique »."
    Test-Egal 'proposé pour un autre' "$($UI.SauverPied.Visibility) $($UI.SauverPied.Content)" 'Visible Sauvegarder dans un profil…'
    Save-Image '7b-applique'
    Invoke-Clic $UI.SauverPied
    Test-Egal 'le profil actuel en premier, et choisi' "$($UI.SauverFiche.Visibility) $(($UI.ListeSauver.Items | ForEach-Object { $_.Content }) -join ', ') / $($UI.ListeSauver.SelectedItem.Content)" "Visible Bureautique (actuel), Jeu / Bureautique (actuel)"
    Test-Egal 'il a déjà ce changement : c''est dit' "$($UI.BoutonSauver.IsEnabled) $($UI.TexteSauver.Text)" 'False Déjà gardé dans « Bureautique », ton profil actuel. Choisis-en un autre pour l''y ajouter aussi.'
    Select-Menu $UI.ListeSauver 'Jeu'
    Test-Egal 'un autre profil peut le recevoir' "$($UI.BoutonSauver.IsEnabled) [$($UI.TexteSauver.Text)]" 'True []'
    Invoke-Clic $UI.BoutonSauver
    Test-Egal 'sauvegardé dans l''autre, la fenêtre reste' "$((Get-ProfilChoisi Jeu).Reglages.Etats.Bluetooth) $($UI.TexteSauver.Text) $($UI.Fiche.Visibility)" 'Desactive Sauvegardé dans « Jeu ». Visible'
    Invoke-Clic $UI.PlusSauver
    Test-Egal 'le + demande un nom et un mode' "$($UI.SaisieSauver.Visibility) $($UI.ChoixSauver.Visibility) $($UI.ModeSauver.SelectedItem.Content)" 'Visible Collapsed Mode Bureautique'
    Save-Image '7c-nouveau-profil'
    Invoke-Clic $UI.CreerSauver
    Test-Egal 'nom vide' $UI.TexteSauver.Text 'Donne un nom au profil.'
    $UI.NomSauver.Text = 'Jeu'; Select-Menu $UI.ModeSauver 'Mode Jeu'; Invoke-Clic $UI.CreerSauver
    Test-Egal 'nom déjà pris' $UI.TexteSauver.Text 'Un profil « Jeu » existe déjà.'
    $UI.NomSauver.Text = ' Valorant '; Invoke-Clic $UI.CreerSauver
    $cree = Get-ProfilsMode Jeu | Where-Object { $_.Nom -eq 'Valorant' }
    Test-Egal 'créé avec les réglages actuels, sans changer le profil choisi' "$($cree.Reglages.Etats.Bluetooth) $($cree.Souris.Frequence) $((Get-ProfilChoisi Jeu).Nom) $((Read-Profils).Liste.Nom -join ',')" 'Desactive 1000 Jeu Bureautique,Jeu,Valorant'
    Test-Egal 'puis choisi dans la liste' "$($UI.ListeSauver.SelectedItem.Content) $($UI.TexteSauver.Text)" 'Valorant (Jeu) Profil « Valorant » créé avec tes réglages actuels. Pour l''utiliser, choisis-le à l''accueil.'
    $cree.Reglages.Inclus = $false; $cree.Reglages.Etats = @{ XboxEnregistrement = 'Active' }; Invoke-Clic $UI.BoutonSauver
    Test-Egal 'un profil sans réglages Windows ne reprend que celui-là' "$($cree.Reglages.Inclus) $($cree.Reglages.Etats.Keys)" 'True Bluetooth'
    Invoke-Clic $UI.FermerFiche
    $UI.OngletSouris.IsChecked = $true; Set-SourisTest 2000
    Test-Egal 'la souris aussi, depuis le bas de la fenêtre' "$($UI.SauverPied.Visibility) $($UI.Statut.Text)" 'Visible Souris : 1000 Hz → 2000 Hz. Gardé dans « Bureautique ».'
    Save-Image '7d-souris-a-garder'
    Invoke-Clic $UI.SauverPied
    Test-Egal 'le changement est rappelé' (Get-Fiche) 'Souris : 1000 Hz → 2000 Hz'
    Select-Menu $UI.ListeSauver 'Valorant (Jeu)'; Invoke-Clic $UI.BoutonSauver; Invoke-Clic $UI.FermerFiche
    Test-Egal 'gardé' $cree.Souris.Frequence 2000
    $UI.OngletReglages.IsChecked = $true
    Test-Egal 'plus proposé en changeant d''onglet' $UI.SauverPied.Visibility 'Collapsed'
    $UI.OngletProfils.IsChecked = $true; Select-Bouton Jeu 'Valorant'; Invoke-Clic $UI.FermerFiche; Invoke-Clic $Colonnes.Jeu.Supprimer; $UI.OngletReglages.IsChecked = $true; Set-Pc 1000 60 Active Active; $script:FauxEtats.Bluetooth = 'Desactive'; Update-Etats

    Write-Host "`nAlimentation"
    $script:FausseAlim.Ecran = '300'; $script:FausseAlim.Veille = '900'; $script:FausseAlim.Mode = $Equilibre
    $lAlim = { "$(($LignesAlimentation[$args[0]].Menus | ForEach-Object { $_.SelectedItem.Content }) -join ', ')" }
    $UI.OngletAlimentation.IsChecked = $true
    Test-Egal 'état lu' "$(& $lAlim Ecran) / $(& $lAlim Veille) / $(& $lAlim Mode) / $(& $lAlim Plan)" '5 min / 15 min / Équilibré / Utilisation normale'
    Test-Egal 'durées proposées' (($LignesAlimentation.Ecran.Menus[0].Items | ForEach-Object { $_.Content }) -join ', ') 'jamais, 1 min, 2 min, 3 min, 5 min, 10 min, 15 min, 20 min, 30 min, 45 min, 1 h, 2 h, 3 h, 4 h, 5 h'
    Save-Image '12-alimentation'
    $nombre = $script:EnvoisAlim.Count; Select-Menu $LignesAlimentation.Ecran.Menus[0] '10 min'
    Test-Egal 'un menu prépare seulement' "$($script:EnvoisAlim.Count - $nombre) $(& $lAlim Ecran) / $($LignesAlimentation.Ecran.Ligne.Detail.Text) / $($UI.TexteAttente.Text)" '0 10 min / Encore : 5 min. Les programmes continuent. Un mouvement de souris le rallume. / Extinction de l''écran : 5 min → 10 min.'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'appliqué, gardé, et proposé pour un autre profil' "$($script:EnvoisAlim[-1]) $((Get-ProfilActif).Alimentation.Ecran) / $($UI.Statut.Text) / $($UI.SauverPied.Visibility)" 'Ecran=600 600 / Extinction de l''écran : 5 min → 10 min. Gardé dans « Bureautique ». / Visible'
    Select-Menu $LignesAlimentation.Ecran.Menus[0] '30 min'
    Test-Egal 'écran après la veille : c''est dit' $LignesAlimentation.Ecran.Ligne.Detail.Text 'Encore : 10 min. Le PC se met en veille avant, au bout de 15 min.'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'une fois appliqué' $LignesAlimentation.Ecran.Ligne.Detail.Text 'Le PC se met en veille avant, au bout de 15 min.'
    Invoke-Clic $UI.SauverPied
    Test-Egal 'changement rappelé' (Get-Fiche) 'Extinction de l''écran : 10 min → 30 min'
    $profilJeu = Get-ProfilChoisi Jeu; $profilBureau = Get-ProfilChoisi Bureau
    Select-Menu $UI.ListeSauver 'Jeu'; Invoke-Clic $UI.BoutonSauver; Invoke-Clic $UI.FermerFiche
    Test-Egal 'gardé dans le profil Jeu' "$($profilJeu.Alimentation.Ecran) $((Read-Profils).Liste[1].Alimentation.Ecran) $($profilBureau.Alimentation.Ecran)" '1800 1800 1800'
    $script:RefusAlim = $true; Select-Menu $LignesAlimentation.Veille.Menus[0] 'jamais'; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'refus : le menu revient' "$(& $lAlim Veille) / $($UI.Statut.Text) / $($profilBureau.Alimentation.Veille)" '15 min / Alimentation : refus / '
    $script:RefusAlim = $false; Select-Menu $LignesAlimentation.Plan.Menus[0] 'Haute performance'
    Test-Egal 'plan changé tout de suite, pas dans les profils' "$($script:EnvoisAlim[-1]) $($UI.SauverPied.Visibility) $($UI.ChoixReglages.Visibility)" 'Plan=p2 Collapsed Collapsed'
    $script:FausseAlim.Mode = ''; Show-Alimentation
    Test-Egal 'mode selon le plan' "$($LignesAlimentation.Mode.Menus[0].IsEnabled) $(& $lAlim Mode)" 'False Selon le plan'
    $script:FausseAlim.Mode = $Equilibre; $script:FausseAlim.VeillePossible = $false; Show-Alimentation
    Test-Egal 'PC sans mise en veille' "$($LignesAlimentation.Veille.Ligne.Bloc.Visibility) $($LignesAlimentation.dormir.Bloc.Visibility)" 'Collapsed Collapsed'
    $script:FausseAlim.VeillePossible = $true
    Invoke-Clic $LignesAlimentation.eteindre.Droite.Children[0]
    Test-Egal 'éteindre l''écran' $script:Sommeil 'eteindre'
    $detailEcran = { $LignesAlimentation.eteindre.Detail.Text }; $avantModerne = & $detailEcran; $script:FausseAlim.VeilleModerne = $true; Show-Alimentation
    Test-Egal 'veille moderne : prévient que le PC peut s''endormir' "$avantModerne / $(& $detailEcran)" 'Bouge la souris pour le rallumer. / Sur ce PC, Windows peut aussi se mettre en veille. Bouge la souris ou appuie sur une touche pour revenir.'
    $script:FausseAlim.VeilleModerne = $false; Show-Alimentation
    $script:SommeilRefuse = 'dormir'; Set-Statut ''; Invoke-Clic $LignesAlimentation.dormir.Droite.Children[0]
    Wait-Fenetre { $UI.Statut.Text } 3
    Test-Egal 'veille refusée par Windows : c''est dit' $UI.Statut.Text 'Windows a refusé la mise en veille. Essaie depuis le menu Démarrer : s''il refuse aussi, un pilote l''empêche.'
    $script:FausseAlim.Portable = $true; $script:FausseAlim.Ecran = '300,180'; $script:FausseAlim.Veille = '1234,0'; Show-Alimentation
    Test-Egal 'portable : secteur et batterie, durée inhabituelle montrée' "$(& $lAlim Ecran) / $(& $lAlim Veille)" 'Secteur : 5 min, Batterie : 3 min / Secteur : 21 min, Batterie : jamais'
    Select-Menu $LignesAlimentation.Ecran.Menus[1] 'Batterie : 5 min'; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'un seul côté change' $script:EnvoisAlim[-1] 'Ecran=300,300'
    $script:PanneAlim = $true; Show-Alimentation
    Test-Egal 'illisible : message' "$($UI.TexteAlimentation.Text) $($UI.ListesAlimentation.Visibility)" 'L''alimentation de Windows ne répond pas. Collapsed'
    $profilBureau.Alimentation = @{}; $script:PanneAlim = $false; $script:FausseAlim.Portable = $false; $script:FausseAlim.Ecran = '600'; $script:FausseAlim.Veille = '900'; Show-Alimentation
    Test-Egal 'textes' "$(Format-Duree 5400) $(Format-Duree 30) $(Format-Duree '') / $(Format-Alimentation Ecran '300,180')" '1 h 30 30 s inconnu / 5 min, 3 min sur batterie'

    $UI.OngletProfils.IsChecked = $true
    $menus = $Colonnes.Jeu.Lignes.Alimentation.Menus
    Test-Egal 'dans le profil' (($menus | ForEach-Object { $_.SelectedItem.Content }) -join ', ') 'Écran : 30 min, Veille : ne pas changer, Mode : ne pas changer'
    Select-Menu $menus[0] 'Écran : jamais'; Select-Menu $menus[1] 'Veille : jamais'; Select-Menu $menus[2] 'Mode : performances'
    Test-Egal 'choisi dans les menus' "$($profilJeu.Alimentation.Ecran) $($profilJeu.Alimentation.Veille) $($profilJeu.Alimentation.Mode -eq $Performances)" '0 0 True'
    Save-Image '12b-profil-alimentation'
    $profilJeu.Souris.Frequence = 0; $profilJeu.Reglages.Inclus = $false; $profilBureau.Souris.Frequence = 0; $profilBureau.Reglages.Inclus = $false
    $ecransJeu = $profilJeu.Ecrans.Liste; $profilJeu.Ecrans.Liste = @()
    Invoke-Clic $UI.ModeJeu
    Test-Egal 'en Jeu : un seul envoi, avant/après' "$($script:EnvoisAlim[-1] -replace $Performances, 'perf') / $(Get-Fiche 'Réglages')" 'Ecran=0 Mode=perf Veille=0 / Extinction de l''écran : 10 min → jamais | Mise en veille du PC : 15 min → jamais | Mode d''alimentation : équilibré → performances'
    Invoke-Clic $UI.ModeBureau
    Test-Egal 'en Bureautique : les valeurs d''avant reviennent' "$($script:FausseAlim.Ecran) $($script:FausseAlim.Veille) $($script:FausseAlim.Mode -eq $Equilibre) $(Test-Avant)" '600 900 True False'
    Invoke-Clic $UI.FermerFiche

    Invoke-Clic $UI.ModeJeu; Invoke-Clic $UI.FermerFiche
    $script:PanneAlim = $true; Invoke-Clic $UI.ModeBureau
    Test-Egal 'Windows muet au retour : dit, et rien n''est oublié' "$(Get-Fiche 'Réglages') / $(Test-Avant)" 'Alimentation ! Windows n''a pas répondu : rien n''a été changé. / True'
    Invoke-Clic $UI.FermerFiche; $script:PanneAlim = $false; $script:AlimIgnoree = 'Mode'; Invoke-Clic $UI.ModeBureau
    Test-Egal 'mode refusé en silence : relu, donc vu' "$(Get-Fiche) / $(Test-Avant)" 'Extinction de l''écran : jamais → 10 min | Mise en veille du PC : jamais → 15 min | Mode d''alimentation ! Windows n''a pas gardé ce changement. / True'
    Invoke-Clic $UI.FermerFiche; $script:AlimIgnoree = ''; Invoke-Clic $UI.ModeBureau
    Test-Egal 'au prochain essai, tout revient' "$($script:FausseAlim.Ecran) $($script:FausseAlim.Veille) $($script:FausseAlim.Mode -eq $Equilibre) $(Test-Avant)" '600 900 True False'
    Invoke-Clic $UI.FermerFiche
    $econome = '961cc777-2547-4f9d-8174-7d86181b8a7a'
    Invoke-Clic $UI.ModeJeu; Invoke-Clic $UI.FermerFiche; $script:FausseAlim.Secteur = '0'; $script:FausseAlim.Mode = $econome; Invoke-Clic $UI.ModeBureau
    Test-Egal 'portable débranché entre-temps : le mode de la batterie n''est pas touché' "$($script:FausseAlim.Mode -eq $econome) $((Get-Fiche) -like '*Mode d''alimentation ! Rebranche le PC, puis applique encore ce profil : le jeu a été lancé sur secteur*') $(Test-Avant)" 'True True True'
    Invoke-Clic $UI.FermerFiche; $script:FausseAlim.Secteur = '1'; $script:FausseAlim.Mode = $Performances; Invoke-Clic $UI.ModeBureau
    Test-Egal 'rebranché : le mode d''avant revient' "$($script:FausseAlim.Mode -eq $Equilibre) $(Test-Avant)" 'True False'
    Invoke-Clic $UI.FermerFiche
    Select-Menu $Colonnes.Jeu.Lignes.Alimentation.Menus[0] 'Écran : ne pas changer'
    Test-Egal 'ne pas changer : retiré du profil' (($profilJeu.Alimentation.Keys | Sort-Object) -join ' ') 'Mode Veille'
    $profilJeu.Ecrans.Liste = $ecransJeu; $profilJeu.Alimentation = @{}; $script:FausseAlim.Ecran = ''; $script:FausseAlim.Veille = ''; $script:FausseAlim.Mode = ''; $script:Alimentation = $null; Save-Profils

    Write-Host "`nMatériel : mises à jour"
    $script:Versions = @{ revo = '2.7.2.0'; hub = '2.1.3' }; $script:ExeHub = $null; $vraieCarte = ${function:Get-CarteGraphique}
    function Get-CarteGraphique { [pscustomobject]@{ Marque = $script:Marque; Nom = "Carte $($script:Marque)"; Memoire = 1; Version = '26.11.1' } }
    function Get-CarteMere { [pscustomobject]@{ Marque = 'ASRock'; Modele = 'B650M-HDV/M.2'; Bios = '3.50'; Date = [datetime]'2025-09-18'; Intel = $false } }
    function Get-ExeRevo { 'revo' }
    function Get-ExeBatteryHub { $script:ExeHub }
    function Get-VersionExe([string]$Fichier) { if ($Fichier) { $script:Versions[$Fichier] } }
    function Get-LogicielCarte { @{ Nom = 'AMD Software'; Cible = 'x' } }
    $script:Marque = 'AMD'; $script:Carte = Get-CarteGraphique
    $script:Pilote = [ordered]@{ AntiLag = 0; Chill = 0; Verticale = 1; LimiteFps = 0; Boost = 0 }
    function Read-OptionsCarte([string]$Marque) { if ($script:PanneCarte) { throw 'pilote absent' }; foreach ($c in $script:Pilote.Keys) { [pscustomobject]@{ Cle = $c; Possible = $c -ne 'Boost'; Valeur = $script:Pilote[$c]; Min = 15; Max = 300 } } }
    function Set-OptionCarte([string]$Marque, [string]$Cle, [int]$Valeur) { if ($Cle -eq 'LimiteFps' -and $Valeur -eq 60) { throw 'refus pilote' }; $script:Pilote[$Cle] = $Valeur; if ($Cle -eq 'Chill' -and $Valeur) { $script:Pilote.AntiLag = 0 } }
    '{"Date":"2026-12-22T10:00:00","Revo":{"Version":"2.7.5","Page":"https://r"},"Pilote":{"Version":"26.12.1","Page":"https://a"}}' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    Read-Maj
    $script:OutilsPresents = $null; $script:DateInventaire = [datetime]::MaxValue   # les outils du vrai PC n'ont rien à faire ici
    $UI.OngletMaj.IsChecked = $true
    Test-Egal 'compteur sur l''onglet' $UI.OngletMaj.Content 'Mises à jour (2)'
    Test-Egal 'pilote' $LignesMaj.Pilote.Detail.Text 'Carte AMD. Version 26.11.1. La version 26.12.1 est disponible.'
    Test-Egal 'boutons du pilote' (($LignesMaj.Pilote.Droite.Children | ForEach-Object { $_.Content -replace [char]0xE72C, '(o)' -replace [char]0xED1A, '(x)' }) -join ', ') '(x), (o), Page officielle, Mettre à jour avec AMD Software'
    Test-Egal 'Revo : deux chemins' "$($LignesMaj.Revo.Detail.Text) $(($LignesMaj.Revo.Droite.Children | ForEach-Object { $_.Content -replace [char]0xE72C, '(o)' -replace [char]0xED1A, '(x)' }) -join ', ')" 'Version 2.7.2.0. La version 2.7.5 est disponible. (x), (o), Télécharger sur le site, Mettre à jour'
    # Un programme de Windows joue le rôle du programme d'installation : il est signé, et rien n'est lancé.
    function Get-DossierTelechargements { $Temp }
    function Open-Setup([string]$Fichier) { if ($script:RefusSetup) { throw 'annulé' }; $script:Ouverts += Split-Path $Fichier -Leaf }
    $script:Ouverts = @(); $LienRevo = ([uri](Join-Path $env:SystemRoot 'System32\notepad.exe')).AbsoluteUri; $EditeurRevo = 'Microsoft Corporation'
    $recu = Join-Path $Temp 'revosetup-2.7.5.exe'
    $cliquerRevo = { Invoke-Clic ($LignesMaj.Revo.Droite.Children | Where-Object { $_.Content -eq 'Mettre à jour' }); Wait-Fenetre { -not $script:Reception } 10; "$($script:Ouverts.Count) $(Test-Path $recu) $(Test-Path "$recu.partiel") $($UI.Statut.Text)" }
    Test-Egal 'reçu, vérifié, ouvert' (& $cliquerRevo) '1 True False L''installation de Revo est ouverte. Suis les étapes : tes réglages sont gardés.'
    Test-Egal 'marqué comme venant d''Internet' (Get-Content -LiteralPath $recu -Stream Zone.Identifier)[1] 'ZoneId=3'
    $LienRevo = 'file:///C:/absent/absent.exe'
    Test-Egal 'déjà reçu : ouvert sans le reprendre' (& $cliquerRevo) '2 True False L''installation de Revo est ouverte. Suis les étapes : tes réglages sont gardés.'
    $script:RefusSetup = $true
    Test-Egal 'autorisation refusée : le fichier reste' (& $cliquerRevo) '2 True False L''installation n''a pas été ouverte (autorisation refusée ?). Le fichier est dans tes Téléchargements : revosetup-2.7.5.exe.'
    $script:RefusSetup = $false; Remove-Item -LiteralPath $recu
    Test-Egal 'site muet : l''autre bouton est proposé' ((& $cliquerRevo) -like '2 False False Téléchargement impossible : * Essaie « Télécharger sur le site ».') 'True'
    $LienRevo = ([uri](Join-Path $env:SystemRoot 'System32\notepad.exe')).AbsoluteUri; $EditeurRevo = 'VS REVO GROUP OOD'
    Test-Egal 'signé par un autre : supprimé, jamais ouvert' (& $cliquerRevo) '2 False False Téléchargement impossible : le fichier reçu n''est pas signé par Revo, il a été supprimé. Essaie « Télécharger sur le site ».'
    Set-Content -LiteralPath (Join-Path $Temp 'faux.exe') -Value 'pas signé'
    Test-Egal 'fichier sans signature refusé' (Test-Editeur (Join-Path $Temp 'faux.exe') $EditeurRevo) 'False'
    Test-Egal 'plus de ligne Battery Hub : Opti Monor affiche déjà les batteries' "$($LignesMaj.Keys)" 'OptiMonor Pilote Revo Bios Windows'
    $vraiFond = ${function:Start-Fond}; function Start-Fond([string]$Script, [string]$Arguments, [scriptblock]$Ensuite, [int]$Secondes) { $script:Lance = "$Script $($Arguments -replace ' -Vers.*')"; $script:Suite = $Ensuite }
    $fleche = { param($ligne) $LignesMaj[$ligne].Droite.Children | Where-Object { $_.Content -eq [string][char]0xE72C } }
    Invoke-Clic (& $fleche Pilote)
    Test-Egal 'la flèche du pilote : elle seule tourne, les autres attendent' "$($script:Lance) / $($UI.Statut.Text) / $($LignesMaj.Pilote.Detail.Text) / $($LignesMaj.Revo.Detail.Text) / $((& $fleche Pilote).Tag.Tourne) $((& $fleche Revo).IsEnabled) $([bool](& $fleche Revo).Tag.Tourne) $($UI.BoutonRechercher.IsEnabled)" 'MisesAJour.ps1 -Rechercher -Seulement Pilote / Pilote AMD : recherche d''une mise à jour... / Carte AMD. Installé : 26.11.1. Recherche en cours... / Version 2.7.2.0. La version 2.7.5 est disponible. / True False False False'
    Start-Recherche $false; Start-RechercheUne @{ Cle = 'Revo'; Nom = 'Revo'; Source = 'Revo' }
    Test-Egal 'une recherche à la fois' "$($script:RechercheUne.Cle) [$($script:Recherche)] $($script:Lance)" 'Pilote [] MisesAJour.ps1 -Rechercher -Seulement Pilote'
    & $script:Suite $true
    Test-Egal 'du nouveau' "$($UI.Statut.Text) / $((& $fleche Pilote).IsEnabled) $([bool](& $fleche Pilote).Tag.Tourne) $($UI.BoutonRechercher.IsEnabled)" 'Pilote AMD : version 26.11.1. La version 26.12.1 est disponible. / True False True'
    $garde = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8
    Invoke-Clic (& $fleche Revo); $garde -replace '2\.7\.5', '2.7.2' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; & $script:Suite $true
    Test-Egal 'rien de nouveau' "$($UI.Statut.Text) / $($UI.OngletMaj.Content)" 'Revo Uninstaller : version 2.7.2.0, à jour. / Mises à jour (1)'
    Invoke-Clic (& $fleche Revo); $garde | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; & $script:Suite $false
    Test-Egal 'la recherche n''aboutit pas' $UI.Statut.Text 'Revo Uninstaller : la recherche n''est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.'
    ${function:Start-Fond} = $vraiFond
    $joint = Join-MisesAJour ('{"Date":"d","Revo":{"Version":"1"},"Winget":{"Liste":[{"Id":"a.b"}]}}' | ConvertFrom-Json) ([ordered]@{ Revo = @{ Version = '2' }; Pilote = @{ Version = '3' } })
    Test-Egal 'une seule source relue : le reste ne bouge pas' "$(ConvertTo-Json -InputObject $joint -Depth 5 -Compress) $(ConvertTo-Json -InputObject (Join-MisesAJour $null ([ordered]@{ Revo = @{ Version = '2' } })) -Compress)" '{"Date":"d","Revo":{"Version":"2"},"Winget":{"Liste":[{"Id":"a.b"}]},"Pilote":{"Version":"3"}} {"Revo":{"Version":"2"}}'
    $avantPanne = '{"Date":"d","OptiMonor":{"Version":"9","Fichier":"f"},"Pilote":{"Version":"26.12.1","Carte":"RX 1"},"Winget":{"Liste":[{"Id":"a.b"}],"Index":"i"}}' | ConvertFrom-Json
    $pannes = [ordered]@{ OptiMonor = @{ Erreur = 'p' }; Pilote = @{ Erreur = 'p'; Carte = 'RX 1' }; Revo = @{ Erreur = 'p' }; Winget = @{ Erreur = 'w' } }
    Test-Egal 'une coupure ne fait rien oublier' (ConvertTo-Json -InputObject (Join-MisesAJour $avantPanne $pannes) -Depth 5 -Compress) '{"Date":"d","OptiMonor":{"Version":"9","Fichier":"f","Erreur":"p"},"Pilote":{"Version":"26.12.1","Carte":"RX 1","Erreur":"p"},"Winget":{"Liste":[{"Id":"a.b"}],"Index":"i","Erreur":"w"},"Revo":{"Erreur":"p"}}'
    $pannes.Pilote.Carte = 'RTX 2'
    Test-Egal 'la version d''une autre carte n''est pas gardée' "$((Join-MisesAJour $avantPanne $pannes).Pilote.Version)" ''
    Test-Egal 'aucun site, ou un seul muet' "$(Test-SitesMuets $pannes) $(Test-SitesMuets ([ordered]@{ OptiMonor = @{ Version = '1' }; Revo = @{ Erreur = 'p' } })) $(Test-SitesMuets ([ordered]@{ OptiMonor = @{ Erreur = 'p' }; Revo = @{ Erreur = 'p' } })) $(Test-SitesMuets $null)" 'True False True False'
    $web = { param($etat) Format-ErreurWeb ([AggregateException]::new([Net.WebException]::new('x', [Net.Sockets.SocketException]::new(11001), [Net.WebExceptionStatus]$etat, $null))) }
    Test-Egal 'pannes dites simplement' (('NameResolutionFailure', 'Timeout', 'TrustFailure', 'ReceiveFailure' | ForEach-Object { & $web $_ }) -join ' / ') 'le site est injoignable, vérifie ta connexion à Internet / le site ne répond pas / la connexion sécurisée a échoué, vérifie la date et l''heure du PC / la connexion a été coupée'
    # GitHub limite les demandes : un message qui le dit, et le numéro de version trouvé autrement.
    $refusee = { param($adresse) $r = [Runtime.Serialization.FormatterServices]::GetUninitializedObject([Net.HttpWebResponse]); foreach ($c in @{ m_StatusCode = [Net.HttpStatusCode]403; m_Uri = [uri]$adresse }.GetEnumerator()) { [Net.HttpWebResponse].GetField($c.Key, 'NonPublic, Instance').SetValue($r, $c.Value) }; Format-ErreurWeb ([Net.WebException]::new('x', $null, [Net.WebExceptionStatus]::ProtocolError, $r)) }
    Test-Egal 'GitHub saturé, ou un autre site qui refuse' "$(& $refusee 'https://api.github.com/x') / $(& $refusee 'https://www.amd.com/x')" 'GitHub a reçu trop de demandes depuis ta connexion, réessaie dans une heure / le site a répondu par une erreur (403)'
    & {
        function Get-Page { throw 'saturé' }; $script:Ou = 'https://github.com/Monorxc/Opti-Monor/releases/tag/v1.10.12'; function Get-Redirection([string]$Adresse) { $script:Vers = $Adresse; if (-not $script:Ou) { throw 'coupé' }; $script:Ou }
        $d = Get-DernierOptiMonor
        Test-Egal 'GitHub saturé : au moins la version et sa page' "$($script:Vers) $($d.Version) $($d.Page) [$($d.Fichier)$($d.Empreinte)]" 'https://github.com/Monorxc/Opti-Monor/releases/latest 1.10.12 https://github.com/Monorxc/Opti-Monor/releases/tag/v1.10.12 []'
        $su = '{"OptiMonor":{"Version":"1.10.12","Empreinte":"e","Fichier":"f"}}' | ConvertFrom-Json
        Test-Egal 'la même version : ce qu''on savait d''elle reste' "$((Join-MisesAJour $su ([ordered]@{ OptiMonor = $d })).OptiMonor.Fichier) [$((Join-MisesAJour $su ([ordered]@{ OptiMonor = @{ Version = '1.10.13' } })).OptiMonor.Fichier)]" 'f []'
        $rates = @(foreach ($o in '', 'https://github.com/login', 'https://github.com/a/b/releases') { $script:Ou = $o; try { Get-DernierOptiMonor; 'trouvé' } catch { $_.Exception.Message } })
        Test-Egal 'rien trouvé non plus : la première erreur' ($rates -join ' ') 'saturé saturé saturé'
    }
    Test-Egal 'une autre erreur garde son texte' (Format-ErreurWeb ([Exception]::new('Disque plein.'))) 'Disque plein'
    Test-Egal 'BIOS' ($LignesMaj.Bios.Detail.Text -like 'ASRock B650M-HDV/M.2. BIOS 3.50 du 18/09/2025.*') 'True'
    Test-Egal 'versions comparées' "$(Test-PlusRecent '2.7.5' '2.7.2.0') $(Test-PlusRecent '26.12.1' '26.12.1') $(Test-PlusRecent '26.9.2' '26.12.1') $(Test-PlusRecent '2.10.0' '2.9.9') [$(Test-PlusRecent '' '1.0')]" 'True False False True []'
    Test-Egal 'pages des BIOS' (@(@{ Marque = 'ASUSTeK COMPUTER INC.'; Modele = 'ROG STRIX B650-A' }, @{ Marque = 'Micro-Star International Co., Ltd.'; Modele = 'MAG B650 TOMAHAWK WIFI (MS-7D75)' }, @{ Marque = 'ASRock'; Modele = 'Z790 Pro/D4'; Intel = $true } | ForEach-Object { Get-PageBios ([pscustomobject]$_) }) -join ' ') 'https://www.asus.com/supportonly/ROG%20STRIX%20B650-A/helpdesk_bios/ https://www.msi.com/Motherboard/MAG-B650-TOMAHAWK-WIFI/support#bios https://www.asrock.com/mb/Intel/Z790%20ProD4/index.asp#BIOS'
    # HP, Dell, Lenovo : le BIOS vient de la marque du PC. MS-17K5 : la carte mère d'un portable MSI. Le reste : une recherche avec le nom du PC, s'il en a un vrai.
    $lesPc = @(@{ Marque = 'HP'; Modele = '8A4F'; Pc = 'HP'; Produit = 'Victus by HP Laptop 16' }, @{ Marque = 'Micro-Star International Co., Ltd.'; Modele = 'MS-17K5'; Pc = 'Micro-Star International Co., Ltd.'; Produit = 'Vector GP76 12UH' },
        @{ Marque = 'Razer'; Modele = 'CH580'; Pc = 'Razer'; Produit = 'Blade 15' }, @{ Marque = 'BIOSTAR Group'; Modele = 'B550MH'; Pc = 'To Be Filled By O.E.M.'; Produit = 'To Be Filled By O.E.M.' }) | ForEach-Object { [pscustomobject]$_ }
    Test-Egal 'PC de marque et portables' (($lesPc | ForEach-Object { Get-PageBios $_ }) -join ' ') 'https://support.hp.com/fr-fr/drivers https://www.msi.com/support https://www.google.com/search?q=Razer%20Blade%2015%20BIOS https://www.google.com/search?q=BIOSTAR%20Group%20B550MH%20BIOS'
    Test-Egal 'et le nom à y chercher' (($lesPc | ForEach-Object { Get-NomCarteMere $_ }) -join ', ') 'HP Victus by HP Laptop 16, Micro-Star International Co., Ltd. Vector GP76 12UH, Razer CH580, BIOSTAR Group B550MH'
    function Get-Page([string]$Adresse) { $script:Adresses += @($Adresse); switch -Wildcard ($Adresse) {
            '*7800-xt.html' { throw 'page absente' } '*7900-xtx.html' { '<h4>AMD Software: Adrenalin Edition</h4>Adrenalin 26.12.1 WHQL (Recommended) Adrenalin 26.12.2 Optional' }
            '*TypeID=3' { '<LookupValueSearch><LookupValues><LookupValue ParentID="127"><Name>NVIDIA GeForce RTX 4070</Name><Value>1015</Value></LookupValue><LookupValue ParentID="112"><Name>GeForce GTX 1660</Name><Value>895</Value></LookupValue></LookupValues></LookupValueSearch>' }
            '*DriverManualLookup*' { '{"IDS":[{"downloadInfo":{"Version":"621.47","DetailsURL":"https%3A%2F%2Fwww.nvidia.com%2Fx"}}]}' } } }
    $script:Adresses = @()
    Test-Egal 'AMD : version recommandée, page de secours' "$((Get-DernierAmd ([pscustomobject]@{ Nom = 'AMD Radeon RX 7800 XT' })).Version) $($script:Adresses.Count)" '26.12.1 2'
    Test-Egal 'NVIDIA : avec ou sans « NVIDIA » dans le nom' ((@('NVIDIA GeForce RTX 4070', 'NVIDIA GeForce GTX 1660') | ForEach-Object { $r = Get-DernierNvidia ([pscustomobject]@{ Nom = $_ }); "$($r.Version) $($script:Adresses[-1] -replace '^.*(psid=\d+&pfid=\d+).*$', '$1')" }) -join ', ') '621.47 psid=127&pfid=1015, 621.47 psid=112&pfid=895'
    Test-Egal 'NVIDIA : « 6GB » n''est pas dans sa liste' "$((Get-DernierNvidia ([pscustomobject]@{ Nom = 'NVIDIA GeForce GTX 1660 6GB' })).Version) $($script:Adresses[-1] -match "osID=$(if ([Environment]::OSVersion.Version.Build -ge 22000) { 135 } else { 57 })&")" '621.47 True'
    $vraiePage = ${function:Get-Page}; function Get-Page([string]$Adresse) { throw 'le site ne répond pas' }; function Get-Redirection { throw 'le site ne répond pas' }
    Test-Egal 'site d''AMD muet : dit, sans accuser la carte' $(try { Get-DernierAmd ([pscustomobject]@{ Nom = 'AMD Radeon RX 7800 XT' }) } catch { $_.Exception.Message }) 'le site ne répond pas'
    Set-Item function:Get-Page $vraiePage
    $aPart = @((Get-DernierAmd ([pscustomobject]@{ Nom = 'AMD Radeon(TM) Graphics'; Vega = $true })), (Get-DernierAmd ([pscustomobject]@{ Nom = 'Radeon RX 580 Series' })), (Get-DernierNvidia ([pscustomobject]@{ Nom = 'NVIDIA Quadro inconnue' })))
    Test-Egal 'pilote à part (puce Vega, RX 580) : une page, pas la version d''une autre carte' (($aPart | ForEach-Object { "[$($_.Version)] $(([uri]$_.Page).Host)" }) -join ' ') '[] www.amd.com [] www.amd.com [] www.nvidia.com'
    Test-Egal 'et c''est dit, sans parler de panne' (Format-EtatMaj @{ Installee = '26.8.1'; Derniere = ''; Page = $aPart[0].Page; Erreur = ''; Nouveau = $false }) 'Version 26.8.1. Cette carte a un pilote à part : compare le numéro sur la page officielle.'
    # Une GTX 1080 Ti retirée sans désinstaller son pilote : elle a plus de mémoire que la carte qui l'a remplacée. Et un portable, dont la carte
    # NVIDIA calcule sans être reliée à un écran : elle n'est que dans la liste des périphériques.
    $script:Fiches = @([pscustomobject]@{ PSChildName = '0000'; DriverDesc = 'NVIDIA GeForce GTX 1080 Ti'; MatchingDeviceId = 'PCI\VEN_10DE&DEV_1B06'; 'HardwareInformation.qwMemorySize' = 11GB; DriverVersion = '32.0.15.6094' }, [pscustomobject]@{ PSChildName = '0001'; DriverDesc = 'AMD Radeon RX 9060 XT'; MatchingDeviceId = 'PCI\VEN_1002&DEV_7590'; 'HardwareInformation.qwMemorySize' = 8GB; RadeonSoftwareVersion = '26.12.1' }, [pscustomobject]@{ DriverDesc = 'Écran virtuel'; MatchingDeviceId = 'ROOT\X' })
    $vraiesListes = ${function:Read-CartesAffichees}, ${function:Read-CartesPresentes}; $vraiesFiches = ${function:Read-FichesCartes}; function Read-FichesCartes { $script:Fiches }
    function Read-CartesAffichees { $script:Affichees }
    function Read-CartesPresentes { $script:Lentes++; $script:Branchees }
    $quelleCarte = { param($affichees, $branchees) $script:Affichees = $affichees; $script:Branchees = $branchees; $script:CartesPresentes = $null; $script:Lentes = 0; "$((& $vraieCarte).Nom -replace '^.* (GTX|RX)', '$1') ($($script:Lentes))" }
    Test-Egal 'une carte retirée ne passe pas devant la vraie' (& $quelleCarte @('pci\ven_1002&dev_7590') @('0001')) 'RX 9060 XT (1)'
    Test-Egal 'portable : la carte de jeu, même reliée à aucun écran' (& $quelleCarte @('PCI\VEN_1002&DEV_7590') @('0000', '0001')) 'GTX 1080 Ti (1)'
    Test-Egal 'les deux sont là : pas besoin de la liste lente' (& $quelleCarte @('PCI\VEN_10DE&DEV_1B06', 'PCI\VEN_1002&DEV_7590') @()) 'GTX 1080 Ti (0)'
    Test-Egal 'Windows ne répond pas : la plus grosse' (& $quelleCarte @() @()) 'GTX 1080 Ti (1)'
    $carteDe = { param($cartes) $script:Fiches = @(foreach ($c in $cartes) { [pscustomobject]@{ PSChildName = '0000'; DriverDesc = $c[0]; MatchingDeviceId = "PCI\VEN_$($c[1])&DEV_0000"; 'HardwareInformation.qwMemorySize' = [long]$c[2] } }); $script:Affichees = @($script:Fiches.MatchingDeviceId); (& $vraieCarte).Nom }
    Test-Egal 'Intel Arc à côté d''un Ryzen à puce intégrée : l''Arc' (& $carteDe @(@('AMD Radeon(TM) Graphics', '1002', 512MB), @('Intel(R) Arc(TM) B580 Graphics', '8086', 12GB))) 'Intel(R) Arc(TM) B580 Graphics'
    Test-Egal 'puce « Arc » d''un portable à côté d''une NVIDIA : la NVIDIA' (& $carteDe @(@('Intel(R) Arc(TM) 140V GPU (16GB)', '8086', 16GB), @('NVIDIA GeForce RTX 4050 Laptop GPU', '10DE', 6GB))) 'NVIDIA GeForce RTX 4050 Laptop GPU'
    Set-Item function:Read-FichesCartes $vraiesFiches; Set-Item function:Read-CartesAffichees $vraiesListes[0]; Set-Item function:Read-CartesPresentes $vraiesListes[1]; $script:CartesPresentes = $null
    $deCePc = & $vraieCarte
    Test-Egal 'ce PC : les deux listes la connaissent' "$([bool]$deCePc.Nom) $(@(Read-CartesAffichees | Where-Object { $_ -like 'PCI\*' }).Count -ge 1) $(@(Read-CartesPresentes | Where-Object { $_ -match '^\d{4}$' }).Count -ge 1)" 'True True True'
    Test-Egal 'mémoire de la carte : nombre ou octets bruts' "$(ConvertTo-Memoire 25769803776) $(ConvertTo-Memoire ([BitConverter]::GetBytes([long]12884901888))) $(ConvertTo-Memoire ([byte[]](1, 2))) $(ConvertTo-Memoire $null)" '25769803776 12884901888 0 0'
    Test-Egal 'NVIDIA : numéro de version' (('32.0.15.6094', '32.0.16.142', '32.0.16.2147', '31.0.15.1', '') | ForEach-Object { "[$(Get-VersionPilote NVIDIA @{ DriverVersion = $_ })]" }) '[560.94] [601.42] [621.47] [500.01] []'

    Write-Host "`nCarte graphique : réglages de la carte"
    $UI.OngletMateriel.IsChecked = $true
    Test-Egal 'réglages montrés' (($LignesCarte.Values | ForEach-Object { $_.Titre.Text }) -join ', ') 'Radeon Anti-Lag, Radeon Chill, Synchronisation verticale, Limite de FPS, Radeon Boost'
    Test-Egal 'pas disponible sur la carte' $LignesCarte.Boost.Controle.IsEnabled 'False'
    $LignesCarte.AntiLag.Controle.IsChecked = $true
    Test-Egal 'appliqué tout de suite' "$($script:Pilote.AntiLag) $($UI.Statut.Text)" '1 Radeon Anti-Lag : désactivé → activé.'
    Save-Image '10-materiel'; $UI.PageMateriel.ScrollToEnd(); Save-Image '10b-materiel-bas'; $UI.PageMateriel.ScrollToTop()
    $LignesCarte.Chill.Controle.IsChecked = $true
    Test-Egal 'effet de bord annoncé' "$($LignesCarte.AntiLag.Controle.IsChecked) $($UI.Statut.Text)" 'False Radeon Chill : désactivé → activé. Le pilote a aussi changé : Radeon Anti-Lag : activé → désactivé.'
    Select-Menu $LignesCarte.LimiteFps.Controle '144 FPS'
    Test-Egal 'menu' "$($script:Pilote.LimiteFps) $($UI.Statut.Text)" '144 Limite de FPS : Aucune limite → 144 FPS.'
    Select-Menu $LignesCarte.LimiteFps.Controle '60 FPS'
    Test-Egal 'refus : le menu revient' "$(Get-Texte $LignesCarte.LimiteFps.Controle) $($UI.Statut.Text)" '144 FPS refus pilote'
    $script:Pilote.Verticale = 3; $script:Pilote.LimiteFps = 91; Show-Materiel
    Test-Egal 'changé dans AMD Software : l''onglet suit' "$(Get-Texte $LignesCarte.Verticale.Controle), $(Get-Texte $LignesCarte.LimiteFps.Controle)" 'Toujours activée, 91 FPS'
    $script:PanneCarte = $true; Show-Materiel
    Test-Egal 'pilote injoignable' "$($UI.ListeCarte.Children.Count) $($UI.TexteCarte.Text)" '0 pilote absent'
    $script:PanneCarte = $false; Show-Materiel
    Test-Egal 'puis de retour' $UI.ListeCarte.Children.Count 5
    $UI.ListeCarte.Children.Clear(); $LignesCarte.Clear(); $script:Marque = 'NVIDIA'; $script:Pilote = [ordered]@{ Latence = 1; Alimentation = 1; Verticale = 0x60925292; LimiteFps = 0; Textures = -10 }; Show-Materiel
    Test-Egal 'NVIDIA' "$($UI.TitreCarte.Text) : $(Get-Texte $LignesCarte.Alimentation.Controle), $(Get-Texte $LignesCarte.Verticale.Controle), $(Get-Texte $LignesCarte.Textures.Controle)" 'Réglages NVIDIA : Performances maximales, Selon le jeu, Haute qualité'
    $script:Marque = 'Autre'; Show-Materiel
    Test-Egal 'ni AMD ni NVIDIA' "$($UI.ListeCarte.Children.Count) $($UI.TexteCarte.Text)" '0 Disponible seulement avec une carte AMD ou NVIDIA.'
    $script:Marque = 'AMD'; $o = Read-Options; $o.RechercheAuto = $false; Save-Options $o
    Test-Egal 'recherche à l''ouverture coupée' (Read-Options).RechercheAuto 'False'

    Write-Host "`nBatteries"
    $script:FaussesBatteries = @(
        New-FauxAppareil 'PRO X TEST' 'souris' 92 $false 0 'G HUB' 82
        New-FauxAppareil 'Manette DualSense Edge' 'manette' 100 $true 0 'Opti Monor' 0
        New-FauxAppareil 'Casque' 'casque' 13 $false 300 'Battery Hub' 0 $true
        New-FauxAppareil 'Manette Xbox' 'manette' 25 $false 0 'Windows' 0 $false $true
    )
    $UI.OngletBatteries.IsChecked = $true
    $enCartes = { ($UI.CartesBatteries.Children | ForEach-Object { "$($_.FindName('Titre').Text) $($_.FindName('Niveau').Text)$(if ($_.FindName('EnCharge').Visibility -eq 'Visible') { " $($_.FindName('TexteCharge').Text)" }) $($_.FindName('Contenu').Opacity)" }) -join ' | ' }
    Test-Egal 'en cartes au départ' "$($UI.VueCartes.IsChecked) $($UI.ListeBatteries.Children.Count) / $(& $enCartes)" 'True 0 / PRO X TEST 92 % 1 | Manette DualSense Edge 100 % Chargé 1 | Casque 13 % 0.55 | Manette Xbox 25 % 1'
    $formes = { param($carte) (@($UI.CartesBatteries.Children[$carte].FindName('Anneau').Children[2].Children | ForEach-Object { "$($_.Tag)$(if ($_.Data -in $Fenetre.FindResource("Trait-$($script:FaussesBatteries[$carte].Type)"), $Fenetre.FindResource("Plein-$($script:FaussesBatteries[$carte].Type)")) { '=' })" }) -join ' ') }
    Test-Egal 'le dessin lumineux au milieu de l''anneau' "$(& $formes 1) / $(& $formes 2) / $($UI.CartesBatteries.Children[2].FindName('Anneau').Children[2].Effect.Color -eq $Fenetre.FindResource('Critique').Color)" 'Voile= Trait= Plein= / Trait= Plein= / True'
    Test-Egal 'l''anneau suit le niveau' ((0, 25, 50, 75, 100 | ForEach-Object { $c = (Get-Arc $_).Bounds; "$([int]$c.Width)x$([int]$c.Height)" }) -join ' ') '3x0 52x52 52x104 104x104 104x104'
    Wait-Fenetre -Secondes 0.1
    Test-Egal 'la liste vide ne laisse pas de trait' $UI.ListeBatteries.Parent.ActualHeight '0'
    Save-Image '11a-cartes'
    $UI.VueListe.IsChecked = $true
    Test-Egal 'en liste, et c''est retenu' "$((Read-Options).VueBatteries) $($UI.CartesBatteries.Children.Count) $($UI.ListeBatteries.Children.Count)" 'Liste 0 4'
    Test-Egal 'appareils' (($UI.ListeBatteries.Children | ForEach-Object { "$($_.FindName('Titre').Text) : $($_.FindName('Detail').Text)" }) -join ' | ') 'PRO X TEST : Encore 82 h environ. Lu par G HUB à l''instant. | Manette DualSense Edge : Chargé, sur son câble. Lu par Opti Monor à l''instant. | Casque : Éteint ou en veille. Lu par Battery Hub il y a 5 h. | Manette Xbox : Lu par Windows à l''instant, niveau approximatif.'
    Test-Egal 'en liste aussi, un appareil éteint est plus pâle' (($UI.ListeBatteries.Children | ForEach-Object { "$($_.FindName('Contenu').Opacity)" }) -join ' ') '1 1 0.55 1'
    $barres = { ($UI.ListeBarres.Children | ForEach-Object { "$($_.FindName('Titre').Text)=$($_.FindName('Droite').Children[0].IsChecked)$(if (-not $_.FindName('Droite').Children[0].IsEnabled) { ' bloqué' })" }) -join ', ' }
    Test-Egal 'logos coupés au départ, écrans de gauche à droite' (& $barres) 'Afficher les logos=False, Les afficher au démarrage de Windows=True bloqué, Second screen=True bloqué, First screen=True bloqué, Même taille que les icônes de la barre=True bloqué, Prévenir quand une batterie est faible=True bloqué'
    $UI.ListeBarres.Children[0].FindName('Droite').Children[0].IsChecked = $true
    Test-Egal 'activés' "$((Read-Barre).Actif) $($script:Demarrages) / $(& $barres)" 'True True / Afficher les logos=True, Les afficher au démarrage de Windows=True, Second screen=True, First screen=True, Même taille que les icônes de la barre=True, Prévenir quand une batterie est faible=True'
    $UI.ListeBarres.Children[2].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'un écran masqué' "$((Read-Barre).Masques) $($UI.Statut.Text)" 'S Logos masqués sur Second screen.'
    $UI.ListeBarres.Children[5].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'plus de message, le reste est gardé' "$((Read-Barre).Prevenir) $((Read-Barre).Actif) $((Read-Barre).Masques)" 'False True S'
    Save-Image '11-batteries'
    $script:Demarrages = @(); $script:Relances = 0; Repair-Demarrage
    Test-Egal 'dossier à sa place : logos relancés s''ils s''étaient arrêtés' "$($script:Demarrages.Count) $($script:Relances)" '0 1'
    $script:CommandeLogos = 'C:\ancien\Batteries.exe'; Repair-Demarrage
    Test-Egal 'dossier déplacé : démarrage corrigé' "$($script:Demarrages) $($script:CommandeLogos -eq $ExeBatteries)" 'True True'
    $script:Demarrages = @(); $UI.ListeBarres.Children[1].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'plus au démarrage, mais toujours affichés' "$((Read-Barre).Demarrage) $((Read-Barre).Actif) $($script:Demarrages) / $($UI.Statut.Text)" 'False True False / Les logos ne s''afficheront plus tout seuls au démarrage de Windows.'
    $script:Demarrages = @(); $script:Relances = 0; Repair-Demarrage
    Test-Egal 'à l''ouverture, ce choix est respecté' "$($script:Demarrages.Count) $($script:Relances)" '0 1'
    $UI.ListeBarres.Children[1].FindName('Droite').Children[0].IsChecked = $true
    $tache = [xml](Get-TacheLogos)
    Test-Egal 'la tâche : sans administrateur, dès l''ouverture de session, sans limite de durée' "$($tache.Task.Principals.Principal.RunLevel) $($tache.Task.Triggers.LogonTrigger.UserId -eq [Security.Principal.WindowsIdentity]::GetCurrent().Name) $($tache.Task.Settings.ExecutionTimeLimit) $($tache.Task.Actions.Exec.Command -eq $ExeBatteries)" 'LeastPrivilege True PT0S True'
    $UI.ListeBarres.Children[4].FindName('Droite').Children[0].IsChecked = $false
    $ligne = $UI.ListeBarres.Children[5]; $curseur = $ligne.FindName('Droite').Children[0]
    $script:AvecTrayCompact = $false; $b = Read-Barre; $b.Taille = $null; Save-Barre $b; Update-Barres
    Test-Egal 'sans TrayCompact, rien de choisi : la taille d''avant' "$($null -eq (Read-Barre).Taille) $($UI.ListeBarres.Children[4].FindName('Droite').Children[0].IsChecked) $($UI.ListeBarres.Children[5].FindName('Droite').Children[0].FindName('Valeur').Text)" 'True False 20 px'
    $script:AvecTrayCompact = $true; $UI.ListeBarres.Children[4].FindName('Droite').Children[0].IsChecked = $true; $UI.ListeBarres.Children[4].FindName('Droite').Children[0].IsChecked = $false
    $ligne = $UI.ListeBarres.Children[5]; $curseur = $ligne.FindName('Droite').Children[0]
    Test-Egal 'taille au choix : le curseur apparaît' "$($ligne.FindName('Titre').Text) $((Read-Barre).Taille) $($curseur.FindName('Valeur').Text) $((Read-Barre).Masques)" 'Taille des logos 20 20 px S'
    $curseur.FindName('Ligne').Value = 26.3
    Test-Egal 'le curseur règle la taille' "$((Read-Barre).Taille) $($UI.Statut.Text)" '26 Logos en 26 pixels.'
    $UI.PageBatteries.ScrollToEnd(); Save-Image '11c-taille'; $UI.PageBatteries.ScrollToTop()
    $UI.ListeBarres.Children[4].FindName('Droite').Children[0].IsChecked = $true
    Test-Egal 'de nouveau comme les icônes : plus de curseur' "$((Read-Barre).Taille) $($UI.ListeBarres.Children[5].FindName('Titre').Text)" '0 Prévenir quand une batterie est faible'
    $script:Centree = $true; Update-Barres
    $UI.ListeBarres.Children[2].FindName('Droite').Children[0].IsChecked = $true
    Test-Egal 'barre centrée : les logos peuvent aller à gauche' "$($UI.ListeBarres.Children[2].FindName('Titre').Text) $((Read-Barre).Gauche) $((Read-Barre).Actif) $((Read-Barre).Masques) $($UI.Statut.Text)" 'Les mettre à gauche True True S Logos au début de la barre des tâches.'
    $script:Centree = $false; Update-Barres
    Test-Egal 'aucun autre logiciel : pas de rubrique' $UI.AutresBatteries.Visibility 'Collapsed'
    # Le casque RIG : rien sans son récepteur, un essai au clic, et c'est la personne qui dit si le niveau est le bon.
    $rig = { "$($UI.PartieRig.Visibility) " + (($UI.ListeRig.Children | ForEach-Object { "$($_.FindName('Titre').Text) [$(($_.FindName('Droite').Children | ForEach-Object { if ($_ -is [Windows.Controls.Primitives.ToggleButton]) { $_.IsChecked } else { $_.Content } }) -join ', ')]" }) -join ' | ') }
    $boutonRig = { param([int]$n) Invoke-Clic $UI.ListeRig.Children[0].FindName('Droite').Children[$n] }
    $detailRig = { $UI.ListeRig.Children[0].FindName('Detail').Text }
    Show-Batteries; Test-Egal 'casque RIG jamais branché : pas de rubrique' "$(& $rig)" 'Collapsed '
    $script:AvecRig = $true; Show-Batteries
    Test-Egal 'branché : un essai proposé, rien de lu' "$(& $rig) $((Read-Barre).Rig)" 'Visible Lire la batterie du casque RIG [Essayer] False'
    Save-Image '11d-rig'
    $script:FauxEssaiRig = "eteint`t0`t0`t0"; & $boutonRig 0
    Test-Egal 'casque éteint' "$(& $rig) $(& $detailRig)" 'Visible Lire la batterie du casque RIG [Réessayer] Le récepteur répond, mais le casque est éteint. Allume-le, puis réessaie.'
    $script:FauxEssaiRig = "muet`t0`t0`t0"; & $boutonRig 0; & $boutonRig 1
    Test-Egal 'pas de réponse : le détail peut être ouvert' "$(& $rig) $($script:DetailsRig) $((& $detailRig).StartsWith('Le récepteur n''a pas répondu comme prévu'))" 'Visible Lire la batterie du casque RIG [Réessayer, Voir le détail] 1 True'
    foreach ($rate in '', 'n''importe quoi') { $script:FauxEssaiRig = $rate; & $boutonRig 0; Test-Egal "réponse « $rate » : comme s'il n'avait pas répondu" $script:EssaiRig.Etat 'muet' }
    $script:FauxEssaiRig = "lu`t70`t0`t1"; & $boutonRig 0
    Test-Egal 'niveau estimé' (& $rig) 'Visible Ton casque répond : environ 70 % [Oui, l''afficher, Non]'
    $script:FauxEssaiRig = "lu`t78`t1`t0"; $script:EssaiRig = @{ Etat = '' }; Update-Rig; & $boutonRig 0
    Test-Egal 'il répond : à comparer avec sa voix, rien de gardé tout seul' "$(& $rig) $((Read-Barre).Rig)" 'Visible Ton casque répond : 78 %, en charge [Oui, l''afficher, Non] False'
    Save-Image '11e-rig'
    & $boutonRig 1
    Test-Egal 'non : rien n''est affiché' "$(& $rig) $((Read-Barre).Rig) $($UI.Statut.Text)" 'Visible Lire la batterie du casque RIG [Réessayer, Voir le détail] False Plus rien n''est demandé au casque RIG.'
    & $boutonRig 0; $avantRig = Read-Barre; & $boutonRig 0; $apresRig = Read-Barre
    Test-Egal 'oui : gardé, sans toucher au reste' "$(& $rig) $($apresRig.Rig) $(@($avantRig.Keys | Where-Object { "$($avantRig[$_])" -ne "$($apresRig[$_])" }) -join ',') $($UI.Statut.Text)" 'Visible Lire la batterie du casque RIG [True] True Rig La batterie du casque RIG est affichée.'
    $UI.ListeRig.Children[0].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'coupé : on repart de l''essai' "$(& $rig) $((Read-Barre).Rig)" 'Visible Lire la batterie du casque RIG [Essayer] False'
    $script:AvecRig = $false; Show-Batteries
    $script:FauxAutres = @(@{ Cle = 'BatteryHub'; Nom = 'BatteryHub'; Commande = 'x'; Ouvert = $true; Demarre = $true }, @{ Cle = 'Cloud2BatteryMonitorUI'; Nom = 'HyperX Cloud 2 Battery Monitor'; Commande = ''; Ouvert = $false; Demarre = $false })
    Show-Batteries
    $autres = { ($UI.ListeAutres.Children | ForEach-Object { $c = $_.FindName('Droite').Children[0]; "$($_.FindName('Titre').Text)=$(if ($c -is [Windows.Controls.Primitives.ToggleButton]) { $c.IsChecked } else { $c.Content })" }) -join ' | ' }
    Test-Egal 'autres logiciels de batterie' "$($UI.AutresBatteries.Visibility) $(& $autres)" 'Visible BatteryHub=Fermer | Ouvrir BatteryHub au démarrage de Windows=True | HyperX Cloud 2 Battery Monitor=Ouvrir | Ouvrir HyperX Cloud 2 Battery Monitor au démarrage de Windows=False'
    Invoke-Clic $UI.ListeAutres.Children[0].FindName('Droite').Children[0]
    Test-Egal 'fermé à la demande, il reste au démarrage' "$($script:ChangesAutres) / $($UI.ListeAutres.Children[0].FindName('Droite').Children[0].Content) / $($UI.Statut.Text)" 'BatteryHub ouvert False / Ouvrir / BatteryHub est fermé. Il se rouvrira au prochain démarrage de Windows, sauf si tu coupes la ligne du dessous.'
    $UI.ListeAutres.Children[1].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'plus au démarrage' "$($script:ChangesAutres[-1]) / $(& $autres) / $($UI.Statut.Text)" 'BatteryHub démarrage False / BatteryHub=Ouvrir | Ouvrir BatteryHub au démarrage de Windows=False | HyperX Cloud 2 Battery Monitor=Ouvrir | Ouvrir HyperX Cloud 2 Battery Monitor au démarrage de Windows=False / BatteryHub ne s''ouvrira plus avec Windows.'
    $UI.ListeAutres.Children[1].FindName('Droite').Children[0].IsChecked = $true; Invoke-Clic $UI.ListeAutres.Children[0].FindName('Droite').Children[0]
    Test-Egal 'remis' ($script:ChangesAutres -join ', ') 'BatteryHub ouvert False, BatteryHub démarrage False, BatteryHub démarrage True, BatteryHub ouvert True'
    $script:Demarrages = @($true)
    $script:Partout = $false; Show-Batteries
    Test-Egal 'barre absente du second écran' $UI.ListeBarres.Children[2].FindName('Droite').Children[0].Content 'Ouvrir ce réglage Windows'
    $UI.ListeBarres.Children[0].FindName('Droite').Children[0].IsChecked = $false
    Test-Egal 'coupés' "$((Read-Barre).Actif) $($script:Demarrages -join ' ')" 'False True False'
    $script:FaussesBatteries = @(); Show-Batteries
    Test-Egal 'aucune batterie' "$($UI.AucuneBatterie.Visibility) $($UI.AucuneBatterie.Text -like 'Aucune batterie trouvée*')" 'Visible True'
    $script:PanneBatteries = 'La lecture des batteries n''a pas répondu.'; Show-Batteries
    Test-Egal 'lecture en panne : c''est dit' $UI.AucuneBatterie.Text 'La lecture des batteries n''a pas répondu.'
    $script:PanneBatteries = ''; $script:FaussesBatteries = @(New-FauxAppareil 'Casque' 'casque' 64 $false 0 'Opti Monor'); Show-Batteries
    $script:PanneBatteries = 'La lecture des batteries n''a pas répondu.'; Show-Batteries; Update-TuileBatteries
    Test-Egal 'lecture ratée : les derniers niveaux restent' "$($UI.ListeBatteries.Children.Count) $($UI.PilesAccueil.Children.Count) $($UI.AucuneBatterie.Visibility) $($UI.AucuneBatterie.Text) / $($UI.DetailTuileBatteries.Text)" '1 1 Visible La lecture des batteries n''a pas répondu. Voici les derniers niveaux connus. / La lecture des batteries n''a pas répondu.'
    Save-Image '11b-batteries-panne'
    $script:PanneBatteries = ''
    Test-Egal 'lignes du lecteur' ((ConvertFrom-Batteries "Casque`tcasque`t64`t0`t3`tOpti Monor`t0`t0`t0`r`nManette Xbox`tmanette`t60`t0`t0`tWindows`t0`t0`t1`r`n" | ForEach-Object { "$($_.Nom) $($_.Pourcent) $($_.Age) $($_.Source) $($_.Environ)" }) -join ' | ') 'Casque 64 3 Opti Monor False | Manette Xbox 60 0 Windows True'

    Write-Host "`nNettoyage"
    $UI.OngletNettoyage.IsChecked = $true
    Test-Egal 'Revo Uninstaller' (($UI.ListeRevo.Children[0].FindName('Droite').Children | ForEach-Object { $_.Content -replace [char]0xE72C, '(o)' }) -join ', ') '(o), Télécharger sur le site, Mettre à jour, Ouvrir Revo'
    Save-Image '8-nettoyage'
    $UI.NettoyerPeripheriques.IsChecked = $false
    Invoke-Clic $UI.BoutonNettoyer; Wait-Fenetre { -not $script:NettoyageEnCours } 3
    Test-Egal 'étapes choisies' ($script:Lancements[-1] -match '-Etapes "Temp,Disque" -DossierTemp "[^"~]+\\Temp"') 'True'
    Test-Egal 'bilan' $UI.Statut.Text "Nettoyage terminé. Espace libre sur $env:SystemDrive : 100,1 Go → 101,4 Go."
    Save-Image '9-nettoyage-fini'
    $UI.NettoyerTemp.IsChecked = $false; $UI.NettoyerDisque.IsChecked = $false
    Test-Egal 'rien de coché' $UI.BoutonNettoyer.IsEnabled $false

    $bac = Join-Path $Temp 'Temp'; $dehors = Join-Path $Temp 'dehors'
    New-Item -ItemType Directory "$bac\a\b", $dehors | Out-Null
    Set-Content "$dehors\important.txt" 'à garder'; Set-Content "$bac\a\b\x.txt" 'x'; Set-Content "$bac\lecture.txt" 'y'; Set-Content -LiteralPath "$bac\[1] é.txt" 'z'
    (Get-Item "$bac\lecture.txt").IsReadOnly = $true; (Get-Item "$bac\a" -Force).Attributes = 'Hidden'
    New-Item -ItemType Junction -Path "$bac\lien" -Target $dehors | Out-Null
    New-Item -ItemType Directory "$bac\pris" | Out-Null
    $ouvert = [IO.File]::Open("$bac\pris\ouvert.txt", 'Create', 'Write', 'None')
    $b = Clear-Dossier $bac
    Test-Egal 'tout part sauf le fichier ouvert' "$((Get-ChildItem $bac -Recurse -Force | ForEach-Object { $_.Name }) -join ' ') $($b.Gardes)" 'pris ouvert.txt 1'
    Test-Egal 'un lien n''est jamais suivi' (Get-Content "$dehors\important.txt" -Encoding Default) 'à garder'
    $ouvert.Close(); [void](Clear-Dossier $bac)
    Test-Egal 'le dossier lui-même reste, vide' "$(Test-Path $bac) $(@(Get-ChildItem $bac -Force).Count)" 'True 0'

    # Un dossier temporaire comme en vrai : du vieux, du récent, et des dates qui se contredisent.
    $dater = { param($chemin, $creation, $ecriture) $e = Get-Item -LiteralPath $chemin -Force; $e.CreationTimeUtc = [datetime]::UtcNow.AddHours(-$creation); $e.LastWriteTimeUtc = [datetime]::UtcNow.AddHours(-$ecriture) }
    New-Item -ItemType Directory "$bac\melange", "$bac\ancien\sous", "$bac\vide-neuf", "$bac\vide-vieux" | Out-Null
    foreach ($f in @('vieux.txt', 90, 90), @('13h.txt', 13, 13), @('11h.txt', 11, 11), @('sorti-zip.txt', 1, 60000), @('repris.txt', 90, 1), @('melange\vieux.txt', 90, 90), @('melange\neuf.txt', 0, 0), @('ancien\sous\v.txt', 90, 90)) { Set-Content -LiteralPath "$bac\$($f[0])" 'x'; & $dater "$bac\$($f[0])" $f[1] $f[2] }
    foreach ($d in 'melange', 'ancien\sous', 'ancien', 'vide-vieux') { & $dater "$bac\$d" 90 90 }
    New-Item -ItemType Junction -Path "$bac\lien-neuf" -Target $dehors | Out-Null
    $ouvert = [IO.File]::Open("$bac\vieux-ouvert.txt", 'Create', 'Write', 'None'); $ouvert.Flush(); [IO.File]::SetAttributes("$bac\vieux-ouvert.txt", 'Normal')
    $prefetch = Join-Path $Temp 'Prefetch'; New-Item -ItemType Directory $prefetch | Out-Null; Set-Content "$prefetch\NEUF.pf" 'x'
    function Get-DossiersTemp([string]$Utilisateur) { $bac; $prefetch }   # jamais les vrais
    $bilanTemp = @(Invoke-Nettoyage 'Temp' $bac)
    Test-Egal 'moins de 12 heures : gardé, le reste part' (@(Get-ChildItem $bac -Recurse -Force | ForEach-Object { $_.FullName.Substring($bac.Length + 1) } | Where-Object { $_ -notlike 'lien-neuf\*' } | Sort-Object) -join ' ') '11h.txt lien-neuf melange melange\neuf.txt repris.txt sorti-zip.txt vide-neuf vieux-ouvert.txt'
    Test-Egal 'le compte rendu le dit' "$($bilanTemp[0]) / $($bilanTemp[1])" "== Fichiers temporaires / [OK] $bac : 0 Mo libérés. Gardés : 7 de moins de 12 heures"
    Test-Egal 'Prefetch est vidé comme avant' "$(@(Get-ChildItem $prefetch -Force).Count) $($bilanTemp[2])" "0 [OK] $prefetch : 0 Mo libérés"
    $ouvert.Close(); & $dater "$bac\vieux-ouvert.txt" 90 90; $ouvert = [IO.File]::Open("$bac\vieux-ouvert.txt", 'Open', 'Read', 'None')
    Test-Egal 'vieux mais ouvert : gardé aussi, et compté à part' "$(@(Invoke-Nettoyage 'Temp' $bac)[1])" "[OK] $bac : 0 Mo libérés. Gardés : 6 de moins de 12 heures, 1 en cours d'utilisation"
    $ouvert.Close(); foreach ($f in @('vieux-ouvert.txt', 3), @('sorti-zip.txt', 5)) { $avant = Get-Item "$bac\$($f[0])"; $dates = $avant.CreationTimeUtc, $avant.LastWriteTimeUtc; [IO.File]::WriteAllBytes($avant.FullName, [byte[]]::new($f[1] * 1MB)); $avant.CreationTimeUtc = $dates[0]; $avant.LastWriteTimeUtc = $dates[1] }
    $m = Measure-Temp $bac
    Test-Egal 'dit d''avance ce qui partirait, sans rien effacer ni suivre les liens' "$($m.Libere / 1MB) $([int]($m.Garde / 1MB)) $($m.Complet) $(Test-Path "$bac\vieux-ouvert.txt")" '3 5 True True'
    Test-Egal 'le nettoyage libère bien ce qui était annoncé' "$(@(Invoke-Nettoyage 'Temp' $bac)[1])" "[OK] $bac : 3 Mo libérés. Gardés : 6 de moins de 12 heures"
    Test-Egal 'dossier énorme : le compte s''arrête et le dit' (Measure-Temp $bac 0).Complet 'False'
    Test-Egal 'le lien récent n''a pas été suivi' (Test-Path "$dehors\important.txt") 'True'
    . (Join-Path $PSScriptRoot 'Nettoyage.ps1')
    Test-Egal 'dossier inattendu refusé' ((Get-DossiersTemp $dehors) -contains $dehors) $false
    Test-Egal 'dossier Temp accepté' ((Get-DossiersTemp $bac) -contains $bac) $true

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
