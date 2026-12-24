# Vérifie le partage de profils par code, la liste des jeux et le changement de profil au lancement d'un jeu, avec un faux PC
# et de faux jeux : rien n'est changé sur le PC, aucun jeu n'est lancé, le presse-papiers n'est pas touché.
#   powershell -STA -File Tests-Jeux.ps1
#   powershell -STA -File Tests-Jeux.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorJeux-$PID"
$CleTest = "HKCU:\Software\OptiMonorTests-$PID"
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
# Les lignes d'un code relu ou de la petite fenêtre, en texte.
function Format-Lignes($Lignes) {
    @($Lignes | ForEach-Object { "$($_.Nom)$(if ($_.Apres) { " : $($_.Avant) → $($_.Apres)" })$(if ($_.Controle) { " = $($_.Controle.Text)" })$(if ($_.Detail) { " ($($_.Detail))" })$(if ($_.Souci) { ' !' })" }) -join ' | '
}
function Get-Fiche {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    @($UI.LignesFiche.Children | ForEach-Object {
            if ($_.Tag -eq 'Vide') { return $_.Text }
            $droite = $_.FindName('Droite').Children
            "$($_.FindName('Nom').Text)$(if ($_.FindName('Apres').Text) { " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" })$(if ($droite.Count) { " = $(if ($droite[0].Text) { $droite[0].Text } else { $droite[0].SelectedItem.Content })" })"
        }) -join ' | '
}
function Write-Fichier([string]$Chemin, [string]$Texte = 'x') { [void][IO.Directory]::CreateDirectory((Split-Path $Chemin)); [IO.File]::WriteAllText($Chemin, $Texte) }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }
    $Donnees = $Temp

    # ---- Faux PC ----
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](125, 250, 500, 1000, 2000, 4000, 8000) }
    function Test-GHub { $true }
    function Read-Souris { if ($script:FausseSouris) { $script:FausseSouris.PSObject.Copy() } }
    function Set-FrequenceSouris($Souris, [int]$Frequence) { $script:FausseSouris.Frequence = $Frequence }
    $Equilibre = @($ModesPuissance.Keys)[1]; $Performances = @($ModesPuissance.Keys)[2]
    $script:FausseAlim = @{ Plans = @(@{ Id = 'p1'; Actif = $true; Nom = 'Utilisation normale' }); Mode = $Equilibre; Ecran = '600'; Veille = '1800'; Portable = $false; Secteur = '1' }
    function Read-Alimentation { $script:FausseAlim.Clone() }
    function Set-Alimentation($Valeurs) { foreach ($cle in $Valeurs.Keys) { $script:FausseAlim[$cle] = $Valeurs[$cle] } }
    function New-FauxEcran([string]$Id, [int]$Frequence, [int[]]$Frequences, [bool]$Principal, [int]$X, $Hdr) { [pscustomobject]@{ Id = $Id; Peripherique = "\\.\$Id"; Nom = "Modèle $Id"; Largeur = 1920; Hauteur = 1080; Frequence = $Frequence; Frequences = $Frequences; Principal = $Principal; X = $X; Y = 0; HdrPossible = $null -ne $Hdr; Hdr = [bool]$Hdr } }
    $MesEcrans = @((New-FauxEcran 'P' 60 (60, 144, 240) $true 0 $false), (New-FauxEcran 'S' 60 (60, 75) $false -1920))
    $script:Faux = $MesEcrans
    function Read-Ecrans { $script:Faux }
    function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives) { ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Frequence = $Frequence; [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null } }
    function Set-FrequenceDirecte { }
    function Start-Hdr([string]$Peripherique, [bool]$Actif) { ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Hdr = $Actif; [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null } }
    $script:FauxEtats = @{}; foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Active' }
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Invoke-Changements($Actions) { foreach ($a in $Actions) { $script:FauxEtats[$a.Id] = $a.Voulu; [pscustomobject]@{ Id = $a.Id; Nom = $a.Id; Voulu = $a.Voulu; Ok = $true; Message = '' } } }
    $script:FauxJeu = $false; $script:Demandes = @(); $script:Demarrages = @(); $script:Relances = 0
    function Read-Etat { if ($script:FauxJeu) { [pscustomobject]@{ MemeDemarrage = $true; Services = @(); Applis = @() } } }
    function Read-EtatsLanceurs { @{} }
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) { $script:Demandes += $Arguments; $false }   # aucune demande d'autorisation ne doit passer par ici
    function Get-ApplisOuvertes { }
    function Get-Taches { }
    function Get-ServicesConcernes { }
    function Set-Demarrage([bool]$Actif) { $script:Demarrages += $Actif }
    function Get-CommandeDemarrage { $ExeBatteries }
    function Start-Logos { $script:Relances++ }
    function Stop-AnciensLogos { }
    function Read-Batteries { Complete-Batteries @() '' }
    function Read-AutresLogiciels { }
    $script:PressePapiers = ''
    function Read-PressePapiers { $script:PressePapiers }
    function Set-PressePapiers([string]$Texte) { $script:PressePapiers = $Texte }
    $script:Recherches = 0
    ${function:Update-JeuxVrai} = ${function:Update-Jeux}
    function Update-Jeux([scriptblock]$Ensuite) { $script:Recherches++ }

    $script:Profils = Read-Profils
    Update-Etats; Update-Souris; Show-Ecrans; Update-Profils
    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    $UI.OngletProfils.IsChecked = $true
    Wait-Fenetre -Secondes 0.3
    $fortnite = Get-ProfilsMode Jeu | Where-Object { $_.Nom -eq 'Fortnite' }

    Write-Host "`nPartager un profil"
    $script:Profils.Choix.Jeu = $fortnite.Id
    $fortnite.Souris.Frequence = 8000
    $fortnite.Ecrans.Liste = @([pscustomobject]@{ Id = 'S'; Titre = 'Second screen'; Frequence = 60; Hdr = $null }, [pscustomobject]@{ Id = 'P'; Titre = 'First screen'; Frequence = 240; Hdr = $false }, [pscustomobject]@{ Id = 'Z'; Titre = 'Télé du salon'; Frequence = 120; Hdr = $true })
    $fortnite.Alimentation = @{ Ecran = '600'; Veille = '0'; Mode = $Performances }
    $fortnite.Reglages.Etats = @{ XboxEnregistrement = 'Desactive'; ModeJeuWindows = 'Active'; Bluetooth = 'Active'; Uac = 'Desactive' }
    $fortnite.Applis = @{ Discord = 'Fermer' }
    $code = ConvertTo-CodeProfil $fortnite
    Test-Egal 'le code, écran principal d''abord' $code 'OPTIMONOR1; nom=Fortnite; mode=jeu; souris=8000max; ecran1=240max,hdr0; ecran2=60; eteindre=600; veille=0; energie=performances; lanceur=Epic; oui=ModeJeuWindows,Bluetooth; non=XboxEnregistrement; FIN'
    Test-Egal 'rien de personnel : ni PC, ni écran, ni appli' ($code -match "$([regex]::Escape($env:COMPUTERNAME))|screen|Télé|Modèle|Discord|PRO X") 'False'
    $lu = ConvertFrom-CodeProfil $code
    Test-Egal 'relu ici : les mêmes valeurs' (Format-Lignes $lu.Lignes) 'Souris = 8000 Hz | First screen = 240 Hz | First screen, HDR = HDR désactivé | Second screen = 60 Hz | Extinction de l''écran = 10 min | Mise en veille du PC = jamais | Mode d''alimentation = performances | Lanceur de jeux = Epic Games (Fortnite) | Mode Jeu de Windows = activé | Bluetooth = activé | Enregistrement Xbox (Game DVR) = désactivé'
    Test-Egal 'même contenu une fois importé' (ConvertTo-CodeProfil $lu.Profil) $code
    Invoke-Clic $Colonnes.Jeu.Partager
    Test-Egal 'le lien copie le code et montre ce qu''il contient' "$($script:PressePapiers -eq $code) $($UI.TitreFiche.Text) / $(@((Get-Fiche) -split ' \| ').Count) lignes / $($UI.ValiderFiche.Visibility)" 'True Code du profil « Fortnite » copié / 11 lignes / Collapsed'
    Save-Image '1-partager'
    Invoke-Clic $UI.FermerFiche
    $vide = New-Profil 'Vide' 'Jeu'; $vide.Souris.Frequence = 0; $script:Profils.Liste += $vide; $script:Profils.Choix.Jeu = $vide.Id; $script:PressePapiers = 'intact'
    Invoke-Clic $Colonnes.Jeu.Partager
    Test-Egal 'profil vide : rien à partager' "$($script:PressePapiers) $(Get-Fiche) $($UI.Statut.Text)" 'intact fermée Le profil « Vide » ne règle encore rien : il n''y a rien à partager.'

    Write-Host "`nSur le PC d'un ami"
    $lireCode = { param($texte) $r = ConvertFrom-CodeProfil $texte; if ($r.Erreur) { $r.Erreur } else { "$(Format-Lignes $r.Lignes)$(if ($r.Ignores) { " // $($r.Ignores -join ', ')" })" } }
    $script:Faux = @(New-FauxEcran 'A' 60 (60, 100, 144) $true 0); Show-Ecrans
    $script:FausseSouris.Frequences = [int[]](125, 250, 500, 1000); Update-Souris
    Test-Egal 'le maximum devient le sien, un écran en moins, pas de HDR' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=8000max; ecran1=240max,hdr1; ecran2=75max; FIN') 'Souris : 8000 Hz → 1000 Hz (Le maximum de ta souris.) | First screen : 240 Hz → 144 Hz (Le maximum de ton écran.) // le HDR, que ton écran n''a pas, un écran de plus que toi'
    Test-Egal 'sinon la même, ou juste en dessous' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=4000; ecran1=120; FIN') 'Souris : 4000 Hz → 1000 Hz (Le plus proche sur ta souris.) | First screen : 120 Hz → 100 Hz (Le plus proche sur ton écran.)'
    $script:FausseAlim.Portable = $true; $script:FausseAlim.Ecran = '600,300'; $script:FausseAlim.Veille = '1800,900'; $script:Alimentation = $null
    Test-Egal 'portable : sa durée sur batterie est gardée' (ConvertFrom-CodeProfil 'OPTIMONOR1; nom=F; mode=bureau; eteindre=120; FIN').Profil.Alimentation.Ecran '120,300'
    $ecarts = { param($cible) $script:Alimentation = $null; @(Get-EcartsAlimentation $cible | ForEach-Object { "$($_.Id)=$($_.Valeur)" }) -join ' ' }
    $duFixe = "$(& $ecarts @{ Ecran = '600'; Veille = '900' })"; Set-Alimentation @{ Ecran = '600,600'; Veille = '900,900' }
    Test-Egal 'profil d''un PC fixe sur un portable : les deux durées, et rien à refaire ensuite' "$duFixe / $(& $ecarts @{ Ecran = '600'; Veille = '900' })" 'Ecran=600,600 Veille=900,900 / '
    $script:FausseAlim.Portable = $false; $script:FausseAlim.Ecran = '600'; $script:FausseAlim.Veille = '1800'; $script:Alimentation = $null
    Test-Egal 'profil d''un portable sur un PC fixe : la durée sur secteur' (& $ecarts @{ Ecran = '600,300'; Veille = '900,300' }) 'Veille=900'
    $script:Alimentation = $null
    $sauvee = $script:FausseSouris; $script:FausseSouris = $null; $script:Souris = $null
    Test-Egal 'souris Logitech absente : la valeur est gardée, et c''est dit' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=2000; FIN') 'Souris = 2000 Hz (Ta souris Logitech n''est pas détectée pour l''instant.)'
    $script:FausseSouris = $sauvee; $script:FausseSouris.Frequences = [int[]](125, 250, 500, 1000, 2000, 4000, 8000)
    $script:Faux = $MesEcrans; Show-Ecrans; Update-Souris
    Test-Egal 'message coupé par une messagerie, texte autour' (& $lireCode "Tiens mon profil !`r`n> OPTIMONOR1; nom=F; mode=jeu;`r`n> souris=8000max;`tFIN`r`nBonne partie") 'Souris = 8000 Hz'

    Write-Host "`nCodes abîmés ou piégés"
    Test-Egal 'pas de code' (& $lireCode 'bonjour') 'Copie d''abord le code reçu (ou tout le message), puis reclique sur « Importer un profil ».'
    Test-Egal 'code coupé' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=80') 'Ce code est incomplet. Copie-le en entier, jusqu''à « FIN », puis recommence.'
    Test-Egal 'version future' (& $lireCode 'OPTIMONOR2; x=1; FIN') 'Ce code vient d''une version plus récente d''Opti Monor. Mets l''application à jour, puis recommence.'
    Test-Egal 'sans mode' (& $lireCode 'OPTIMONOR1; nom=F; souris=8000; FIN') 'Ce code est abîmé : il ne dit pas s''il est pour le mode Jeu ou Bureautique.'
    Test-Egal 'Windows Update et accès à distance : jamais changés par un code, et c''est dit' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=1000; oui=BureauDistance,PartageReseau; non=MisesAJour,PilotesWindowsUpdate; FIN') 'Souris = 1000 Hz // « Bureau à distance », qu''un code ne peut pas changer, « Partage réseau », qu''un code ne peut pas changer, « Windows Update automatique », qu''un code ne peut pas changer, « Pilotes par Windows Update », qu''un code ne peut pas changer'
    $prive = New-Profil 'Privé' 'Jeu'; $prive.Souris.Frequence = 1000; $prive.Reglages.Etats = @{ MisesAJour = 'Desactive'; BureauDistance = 'Active'; Bluetooth = 'Active' }
    Test-Egal 'ni donnés dans le tien' (ConvertTo-CodeProfil $prive) 'OPTIMONOR1; nom=Privé; mode=jeu; souris=1000; oui=Bluetooth; FIN'
    Test-Egal 'mais ton propre profil les garde' "$(@($Rangees.Values | Where-Object { $_.Reglage.HorsPartage -and (Test-ReglageProfil $_.Reglage) }).Count)" '5'
    Test-Egal 'sécurité, mises à jour et BIOS : jamais touchés par un code' (& $lireCode "OPTIMONOR1; nom=F; mode=jeu; non=$((@($Rangees.Values | Where-Object { $_.Reglage.HorsProfil }).Reglage.Id) -join ','); FIN") 'Ce code ne contient rien que ton PC puisse utiliser.'
    Test-Egal 'valeurs impossibles ignorées' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; souris=9999; ecran1=99999; ecran2=abc; eteindre=7; veille=-1; energie=turbo; lanceur=../../x; oui=Inconnu,Uac; non=XboxEnregistrement; FIN') 'Enregistrement Xbox (Game DVR) = désactivé // un lanceur de jeux inconnu, 2 réglages qui n''existent pas ici'
    Test-Egal 'un réglage à la fois activé et désactivé : le premier compte' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; oui=Bluetooth,Bluetooth; non=Bluetooth; FIN') 'Bluetooth = activé // un réglage qui n''existe pas ici'
    Test-Egal 'un réglage risqué garde son avertissement' (& $lireCode 'OPTIMONOR1; nom=F; mode=jeu; non=Bluetooth; FIN') 'Bluetooth = désactivé !'
    Test-Egal 'nom trop long, vide ou bizarre' "$((ConvertFrom-CodeProfil "OPTIMONOR1; nom=$('A' * 50); mode=jeu; souris=1000; FIN").Profil.Nom.Length) $((ConvertFrom-CodeProfil 'OPTIMONOR1; nom=; mode=jeu; souris=1000; FIN').Profil.Nom) $((ConvertFrom-CodeProfil 'OPTIMONOR1; nom=<a b="$(x)">; mode=jeu; souris=1000; FIN').Profil.Nom)" '30 Profil reçu <a b="$(x)">'
    Test-Egal 'un lanceur dans un profil Bureautique est ignoré' (& $lireCode 'OPTIMONOR1; nom=F; mode=bureau; lanceur=Epic; souris=1000; FIN') 'Souris = 1000 Hz'
    $chrono = [Diagnostics.Stopwatch]::StartNew(); [void](& $lireCode ('OPTIMONOR1; ' * 200000)); Test-Egal 'presse-papiers énorme : pas de blocage' ($chrono.ElapsedMilliseconds -lt 5000) 'True'

    Write-Host "`nImporter"
    $script:PressePapiers = 'rien'; Invoke-Clic $UI.BoutonImporter
    Test-Egal 'sans code copié : un message, pas de fenêtre' "$(Get-Fiche) $($UI.Statut.Text)" 'fermée Copie d''abord le code reçu (ou tout le message), puis reclique sur « Importer un profil ».'
    $script:PressePapiers = $code; $nombre = $script:Profils.Liste.Count
    Invoke-Clic $UI.BoutonImporter
    Test-Egal 'avant d''ajouter : tout est montré, rien n''est fait' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($script:Profils.Liste.Count - $nombre)" 'Ajouter le profil « Fortnite (2) » / Ajouter ce profil / 0'
    Test-Egal 'changement automatique coupé : rien ne bouge sans un clic' ($UI.TexteFiche.Text -like '*Rien ne change sur ton PC tant que tu ne l''appliques pas.*') 'True'
    Save-Image '2-importer'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'ajouté et choisi, pas appliqué' "$((Get-ProfilChoisi Jeu).Nom) $($script:Profils.Liste.Count - $nombre) $($script:FausseSouris.Frequence) $($UI.Statut.Text)" 'Fortnite (2) 1 1000 Profil « Fortnite (2) » ajouté et choisi : il s''appliquera en passant en mode Jeu.'
    Test-Egal 'il est enregistré' (@((Read-Profils).Liste | Where-Object { $_.Nom -eq 'Fortnite (2)' })[0].Souris.Frequence) 8000
    $script:Profils.Liste = @($script:Profils.Liste | Where-Object { $_.Nom -notin 'Fortnite (2)', 'Vide' }); $script:Profils.Choix.Jeu = @(Get-ProfilsMode Jeu | Where-Object { $_.Nom -eq 'Jeu' })[0].Id; Save-Profils; Update-Profils

    Write-Host "`nLes jeux installés"
    $steam = "$Temp\Steam"; $autre = "$Temp\Jeux [SSD]\SteamLibrary"
    Write-Fichier "$steam\steamapps\libraryfolders.vdf" "`"libraryfolders`" { `"0`" { `"path`" `"$($steam -replace '\\', '\\')`" } `"1`" { `"path`" `"$($autre -replace '\\', '\\')`" } `"2`" { `"path`" `"X:\\Debranche`" } }"
    $manifeste = { param($biblio, $id, $nom, $dossier, $present = $true) Write-Fichier "$biblio\steamapps\appmanifest_$id.acf" "`"AppState`" { `"appid`" `"$id`" `"name`" `"$nom`" `"installdir`" `"$dossier`" }"; if ($present) { [void][IO.Directory]::CreateDirectory("$biblio\steamapps\common\$dossier") } }
    & $manifeste $steam 730 "Counter-Strike® 2" 'Counter-Strike Global Offensive'; & $manifeste $autre 999 'appid_999' 'Mon Jeu'; & $manifeste $steam 431960 'Wallpaper Engine' 'wallpaper_engine'
    & $manifeste $steam 12 'Parti' 'Parti' $false; & $manifeste $steam 13 'Rust Dedicated Server' 'rust_ds'
    [void][IO.Directory]::CreateDirectory("$Temp\Epic Games\Fortnite\Binaries"); [void][IO.Directory]::CreateDirectory("$Temp\Epic Games\UE_5"); [void][IO.Directory]::CreateDirectory("$Temp\Riot Games\VALORANT\live"); [void][IO.Directory]::CreateDirectory("$Temp\Riot Games\League of Legends")
    Write-Fichier "$Temp\manifestes\a.item" (@{ DisplayName = 'Fortnite'; InstallLocation = "$Temp/Epic Games/Fortnite"; AppName = 'Fortnite'; AppCategories = @('public', 'games') } | ConvertTo-Json)
    Write-Fichier "$Temp\manifestes\b.item" (@{ DisplayName = 'Unreal Engine'; InstallLocation = "$Temp\Epic Games\UE_5"; AppName = 'UE_5'; AppCategories = @('engines') } | ConvertTo-Json)
    Write-Fichier "$Temp\manifestes\c.item" 'pas du json'
    Write-Fichier "$Temp\riot.json" (@{ associated_client = @{ "$Temp/Riot Games/VALORANT/live/" = 'x'; "$Temp/Riot Games/League of Legends/" = 'x'; 'X:/Parti/' = 'x' } } | ConvertTo-Json)
    $exes = "$Temp\Epic Games\Fortnite\Binaries\FortniteClient-Win64-Shipping.exe", "$Temp\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe", "$Temp\Roblox\Versions\version-8f3a\RobloxPlayerBeta.exe", "$Temp\.lunarclient\jre\aabbccddeeff00112233\zulu17.34.19\bin\javaw.exe", "$Temp\Mes jeux\Super_Jeu-Win64-Shipping.exe", "$steam\steamapps\common\Counter-Strike Global Offensive\cs2.exe"
    $rang = 0; foreach ($exe in $exes) { Write-Fichier $exe; [void](New-Item -Path "$CleTest\Jeux\$rang" -Force); Set-ItemProperty -LiteralPath "$CleTest\Jeux\$rang" -Name MatchedExeFullPath -Value $exe; $rang++ }
    [void](New-Item -Path "$CleTest\Jeux\parti" -Force); Set-ItemProperty -LiteralPath "$CleTest\Jeux\parti" -Name MatchedExeFullPath -Value 'X:\parti.exe'
    $SourcesJeux.Steam = $steam; $SourcesJeux.Epic = "$Temp\manifestes"; $SourcesJeux.Epic2 = "$Temp\epic2.jsonl"; $SourcesJeux.Riot = "$Temp\riot.json"; $SourcesJeux.Windows = "$CleTest\Jeux"
    Write-Fichier "$Temp\Emulateur\retro.exe"
    $jeux = @(Read-Jeux @([pscustomobject]@{ Nom = 'Mon émulateur'; Chemin = "$Temp\Emulateur\retro.exe" }))
    $court = { param($liste) @($liste | ForEach-Object { "$($_.Nom) [$($_.Lanceur)]" } | Sort-Object) -join ', ' }
    Test-Egal 'Steam, Epic, Riot, Windows et ajouté à la main, sans doublon' (& $court $jeux) 'Counter-Strike 2 [Steam], Fortnite [Epic], League of Legends [Riot], Lunar Client (Minecraft) [], Mon émulateur [], Mon Jeu [Steam], RobloxPlayerBeta [], Rust Dedicated Server [aucun], Super Jeu [], VALORANT [Riot], Wallpaper Engine [aucun]'
    Test-Egal 'un dossier de version change à chaque mise à jour' ((@($jeux | Where-Object { $_.Nom -match 'Roblox|Lunar' }).Motif -replace [regex]::Escape($Temp), '' | Sort-Object) -join ' ') '\.lunarclient\jre\*\*\bin\javaw.exe \Roblox\Versions\*\RobloxPlayerBeta.exe'
    Test-Egal 'une source illisible n''empêche pas les autres' $(function Read-JeuxSteam { throw 'panne' }; $n = @(Read-Jeux @()).Count; $n) 7
    . (Join-Path $PSScriptRoot 'Jeux.ps1'); $SourcesJeux.Steam = $steam; $SourcesJeux.Epic = "$Temp\manifestes"; $SourcesJeux.Epic2 = "$Temp\epic2.jsonl"; $SourcesJeux.Riot = "$Temp\riot.json"; $SourcesJeux.Windows = "$CleTest\Jeux"
    $vide = @{ Steam = $null; Epic = 'X:\rien'; Epic2 = 'X:\rien.jsonl'; Riot = 'X:\rien.json'; Windows = "$CleTest\Rien" }; $gardees = $SourcesJeux; $SourcesJeux = $vide
    Test-Egal 'PC sans aucun jeu' @(Read-Jeux @()).Count 0
    # Le nouveau lanceur d'Epic : une ligne par morceau installé.
    $SourcesJeux.Epic2 = "$Temp\epic2.jsonl"; [void][IO.Directory]::CreateDirectory("$Temp\Epic Games\Parti")
    Write-Fichier "$Temp\Epic Games\WeWere\We Were Here Together.exe"; Write-Fichier "$Temp\Epic Games\UE_5\UE.exe"; Write-Fichier "$Temp\Epic Games\Fortnite\Binaries\FortniteBootstrapper.exe"
    $epic = { param($dossier, $exe, $espace = 'x') @{ dir = "$Temp\Epic Games\$dossier"; launchExecutable = $exe; namespace = $espace; complete = $true } | ConvertTo-Json -Compress }
    Write-Fichier $SourcesJeux.Epic2 ((@('{"version":1,"entries":6}', (& $epic 'WeWere' 'We Were Here Together.exe'), (& $epic 'Fortnite' ''), (& $epic 'Fortnite' 'Binaries/FortniteBootstrapper.exe' 'fn'), (& $epic 'UE_5' 'UE.exe' 'ue'), (& $epic 'Parti' 'parti.exe'), '{"dir":') -join "`n") + "`n")
    $flux = [IO.File]::Open($SourcesJeux.Epic2, 'Open', 'ReadWrite', 'ReadWrite')   # Epic est ouvert et y écrit
    Test-Egal 'nouveau lanceur Epic : un jeu par dossier, sans ses morceaux ni Unreal Engine' (& $court @(Read-Jeux @())) 'Fortnite [Epic], We Were Here Together [Epic]'
    $flux.Dispose()
    Test-Egal 'lanceurs présents d''après leurs fichiers' "$(Test-TraceLanceur 'Epic') $(Test-TraceLanceur 'Steam') $(Test-TraceLanceur 'Riot') $(Test-TraceLanceur 'GOG')" 'True False False False'
    $script:NomsInstalles = @('Riot Client', 'SteamVR'); Test-Egal 'ou d''après la liste des programmes de Windows' (('Steam', 'Epic', 'Riot', 'GOG', 'Maison' | ForEach-Object { "$_=$(Test-LanceurPresent @{ Id = $_ })" }) -join ' ') 'Steam=False Epic=True Riot=True GOG=False Maison=True'
    $script:NomsInstalles = $null
    $SourcesJeux.Steam = 'X:\Steam'
    Test-Egal 'Steam sur un disque débranché : pas d''erreur' "$(@(Get-BibliothequesSteam).Count) $(Test-TraceLanceur 'Steam')" '0 False'
    $SourcesJeux = $gardees

    Write-Host "`nQuel profil pour quel jeu"
    $script:ChoixJeux = $null; (Get-ChoixJeux).Trouves = $jeux
    $riot = @(Get-ProfilsMode Jeu | Where-Object { $_.Nom -eq 'Riot Games' })[0]
    $par = { param($nom) $id = Get-ProfilDuJeu ($jeux | Where-Object { $_.Nom -eq $nom }); if ($id -in '', 'aucun') { "($id)" } else { ($script:Profils.Liste | Where-Object { $_.Id -eq $id }).Nom } }
    Test-Egal 'celui de son lanceur, sinon le profil Jeu choisi' "$(& $par 'Fortnite') / $(& $par 'VALORANT') / $(& $par 'Counter-Strike 2') / $(& $par 'Super Jeu') / $(& $par 'Wallpaper Engine')" 'Fortnite / Riot Games / Steam / () / (aucun)'
    Set-ProfilDuJeu ($jeux | Where-Object { $_.Nom -eq 'VALORANT' }) ''
    Set-ProfilDuJeu ($jeux | Where-Object { $_.Nom -eq 'Super Jeu' }) $riot.Id
    Test-Egal 'un choix passe avant' "$(& $par 'VALORANT') / $(& $par 'Super Jeu')" '() / Riot Games'
    Test-Egal 'tant que c''est coupé, rien à surveiller' (Test-Path $FichierVeille) 'False'
    $script:ChoixJeux = $null
    Test-Egal 'les choix sont retenus' "$((Get-ChoixJeux).Trouves.Count) $(& $par 'VALORANT') $(& $par 'Super Jeu')" '11 () Riot Games'
    $sauves = $script:Profils.Liste; $script:Profils.Liste = @($sauves | Where-Object { $_.Id -ne $riot.Id })
    Test-Egal 'profil supprimé : retour au choix de départ' (& $par 'Super Jeu') '()'
    $script:Profils.Liste = $sauves

    Write-Host "`nActiver"
    Test-Egal 'coupé au départ' "$($LignesAutomatique.Actif.Bascule.IsChecked) $((Read-Barre).Jeux)" 'False False'
    Update-LignesAutomatique
    Test-Egal 'ce qui a été trouvé' "$($LignesAutomatique.Jeux.Detail.Text) $($LignesAutomatique.Partie.Bloc.Visibility)" '9 jeux trouvés. Fortnite, Steam et Riot Games appellent le profil fait pour eux ; les autres, le profil Jeu choisi. Collapsed'
    $script:Demarrages = @(); $script:Relances = 0
    $LignesAutomatique.Actif.Bascule.IsChecked = $true
    Test-Egal 'le programme de veille démarre, et démarrera avec Windows' "$((Read-Barre).Jeux) $((Read-Barre).Actif) $($script:Demarrages) $($script:Relances)" 'True False True 1'
    $veille = (Read-Json $FichierVeille).Jeux
    Test-Egal 'la liste à surveiller : les jeux, puis les bibliothèques Steam entières' "$($veille.Count) $($veille[-1].Nom) $($veille[-2].Nom) $($veille[-3].Nom -ne '*') $(($script:Profils.Liste | Where-Object { $_.Id -eq $veille[-1].Profil }).Nom)" '13 * * True Steam'
    $date = (Get-Item $FichierVeille).LastWriteTimeUtc; Start-Sleep -Milliseconds 30; Save-Profils
    Test-Egal 'rien de neuf : le fichier n''est pas réécrit' ((Get-Item $FichierVeille).LastWriteTimeUtc -eq $date) 'True'
    $riot.Lanceur = ''; Save-Profils
    Test-Egal 'un profil change : la liste suit' (@((Read-Json $FichierVeille).Jeux | Where-Object { $_.Nom -eq 'League of Legends' })[0].Profil -eq $riot.Id) 'False'
    $riot.Lanceur = 'Riot'; Save-Profils
    Set-LogosBarre $true; Set-LogosBarre $false
    Test-Egal 'couper les logos ne coupe pas les jeux' "$((Read-Barre).Jeux) $($script:Demarrages[-1])" 'True True'
    Invoke-Clic $LignesAutomatique.Jeux.Droite.Children[0]
    Test-Egal 'un menu par jeu, les applis en dernier' (((Get-Fiche) -split ' \| ')[0, 4, 9, 10] -join ' | ') 'Counter-Strike 2 = Profil « Steam » | Mon émulateur = Profil Jeu choisi | Rust Dedicated Server = Ne rien changer | Wallpaper Engine = Ne rien changer'
    Save-Image '3-jeux'
    $menu = $UI.LignesFiche.Children[1].FindName('Droite').Children[0]; $menu.SelectedItem = $menu.Items | Where-Object { $_.Content -eq 'Ne rien changer' }
    Test-Egal 'choisi dans le menu' "$($UI.LignesFiche.Children[1].FindName('Nom').Text) $(& $par 'Fortnite')" 'Fortnite (aucun)'
    $menu.SelectedItem = $menu.Items | Where-Object { $_.Content -eq 'Profil « Fortnite »' }
    $script:Exe = $exes[-1]; function Select-Programme { $script:Exe }
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'ajouter un jeu déjà connu' $UI.Statut.Text 'Counter-Strike 2 est déjà dans la liste.'
    Write-Fichier "$Temp\Emulateur 2\PCSX2_x64.exe"; $script:Exe = "$Temp\Emulateur 2\PCSX2_x64.exe"
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'ajouter un jeu' "$($UI.Statut.Text) $((Read-Json $FichierJeux).Ajoutes.Nom) $(@((Read-Json $FichierVeille).Jeux | Where-Object { $_.Nom -eq 'PCSX2' }).Count)" 'PCSX2 ajouté. PCSX2 1'
    Invoke-Clic $UI.FermerFiche
    $UI.PageProfils.ScrollToEnd(); Save-Image '4-onglet'

    Write-Host "`nUn jeu s'ouvre"
    $fortnite.Ecrans.Liste = @([pscustomobject]@{ Id = 'P'; Titre = 'First screen'; Frequence = 240; Hdr = $true }); $fortnite.Alimentation = @{ Mode = $Performances }; $fortnite.Reglages.Etats = @{ XboxEnregistrement = 'Desactive'; Bluetooth = 'Desactive' }; Save-Profils
    $bureau = Get-ProfilChoisi Bureau; $bureau.Souris.Frequence = 0; Save-Profils
    $script:FausseSouris.Frequence = 2000   # la valeur d'avant le jeu, à retrouver à la fin
    $etatPc = { "$($script:FausseSouris.Frequence) $($script:Faux[0].Frequence) $($script:Faux[0].Hdr) $($ModesPuissance[$script:FausseAlim.Mode].Court) $($script:FauxEtats.XboxEnregistrement) $($script:FauxEtats.Bluetooth)" }
    $demander = { param($sens, $nom, $id) Write-Json $FichierDemande @{ Sens = $sens; Nom = $nom; Profil = $id }; Invoke-Demande; Wait-Libre }
    $script:Demandes = @()
    & $demander 'Jeu' 'Fortnite' $fortnite.Id
    Test-Egal 'souris, écran, HDR, alimentation et réglages sans autorisation' (& $etatPc) '8000 240 True performances Desactive Active'
    Test-Egal 'aucune demande d''autorisation, aucune fenêtre' "$($script:Demandes.Count) $(Get-Fiche)" '0 fermée'
    Test-Egal 'la demande est prise, la partie est notée' "$(Test-Path $FichierDemande) $((Read-Partie).Nom) $((Read-Partie).Profil)" 'False Fortnite Fortnite'
    $a = Read-Json $FichierAnnonce
    Test-Egal 'la notification' "$($a.Titre) / $($a.Texte)" 'Fortnite : profil « Fortnite » / Souris : 8000 Hz, Mode d''alimentation : performances, First screen, HDR : HDR activé... (5 changements).'
    Test-Egal 'dernier changement : ce qui n''a pas été touché est dit' ((Read-Json $FichierDernier).Texte) 'Fortnite est ouvert. Pas changé, car Windows aurait demandé ton autorisation : Bluetooth.'
    Update-LignesAutomatique; Update-Mode
    Test-Egal 'visible dans l''onglet et sur l''accueil' "$($LignesAutomatique.Partie.Bloc.Visibility) / $($UI.TexteBureau.Text)" 'Visible / Fortnite est ouvert : le profil « Fortnite » s''est appliqué tout seul.'
    $UI.PageProfils.ScrollToEnd(); Save-Image '5-en-jeu'

    Write-Host "`nLe jeu se ferme"
    Remove-Item $FichierAnnonce
    & $demander 'Fin' 'Fortnite' $fortnite.Id
    Test-Egal 'tout redevient comme avant' (& $etatPc) '2000 60 False équilibré Active Active'
    Test-Egal 'notification, plus de partie, rien à remettre' "$((Read-Json $FichierAnnonce).Titre) $(Test-Path $FichierPartie) $(Test-Avant)" 'Fortnite est fermé False False'
    Remove-Item $FichierAnnonce
    & $demander 'Fin' 'Fortnite' $fortnite.Id
    Test-Egal 'une fin sans partie : rien' "$(& $etatPc) $(Test-Path $FichierAnnonce)" '2000 60 False équilibré Active Active False'
    & $demander 'Jeu' 'Super Jeu' ''
    Test-Egal 'profil Jeu choisi : le sien' "$((Read-Partie).Profil) $($script:FausseSouris.Frequence)" 'Jeu 8000'
    & $demander 'Jeu' 'VALORANT' 'profil-supprime'
    Test-Egal 'un autre jeu prend la suite, profil disparu : le choisi' "$((Read-Partie).Nom) $((Read-Partie).Profil)" 'VALORANT Jeu'
    & $demander 'Fin' 'VALORANT' ''
    Test-Egal 'et à la fin, la valeur d''avant le premier' (& $etatPc) '2000 60 False équilibré Active Active'

    Write-Host "`nLe retour ne réussit pas du premier coup"
    $annonce = { $a = Read-Json $FichierAnnonce; if ($a) { [IO.File]::Delete($FichierAnnonce); $a.Texte } else { 'rien' } }
    & $demander 'Jeu' 'Fortnite' $fortnite.Id; [void](& $annonce)
    $gardee = $script:FausseSouris; $script:FausseSouris = $null   # le PC vient de redémarrer : G HUB ne voit pas encore la souris
    & $demander 'Fin' 'Fortnite' ''
    Test-Egal 'souris pas encore là : le reste revient, la partie reste à finir' "$($script:Faux[0].Frequence) $($script:FauxEtats.XboxEnregistrement) $((Read-Partie).Essais) $($script:Profils.Avant.Souris) $(@($script:Profils.Avant.Ecrans.Keys).Count)" '60 Active 1 2000 0'
    Test-Egal 'pas encore signalé comme un échec' (& $annonce) 'Profil « Bureautique » : Mode d''alimentation : équilibré, First screen, HDR : HDR désactivé, First screen : 60 Hz... (4 changements).'
    Update-Mode; Test-Egal 'l''accueil le dit' $UI.TexteBureau.Text 'Fortnite est fermé, mais tout n''est pas encore remis : nouvel essai dans une minute ou deux.'
    $script:FausseSouris = $gardee; & $demander 'Fin' 'Fortnite' ''
    Test-Egal 'deuxième essai : c''est fini' "$($script:FausseSouris.Frequence) $(Test-Path $FichierPartie) $($null -eq $script:Profils.Avant.Souris) / $(& $annonce)" '2000 False True / Profil « Bureautique » : Souris : 2000 Hz.'
    & $demander 'Jeu' 'Fortnite' $fortnite.Id; $script:FausseSouris = $null; [void](& $annonce)
    & $demander 'Fin' 'Fortnite' ''; [void](& $annonce); & $demander 'Fin' 'Fortnite' ''; $deuxieme = & $annonce; & $demander 'Fin' 'Fortnite' ''
    Test-Egal 'trois essais au plus, puis c''est dit' "$deuxieme / $(& $annonce) / $(Test-Path $FichierPartie) $($script:Profils.Avant.Souris)" 'rien / Profil « Bureautique » : Pas changé : Souris. / False 2000'
    $script:FausseSouris = $gardee; Start-Profil (Get-ProfilChoisi Bureau); Wait-Libre
    Test-Egal 'la souris revient : un clic suffit' "$($script:FausseSouris.Frequence) $(Test-Avant)" '2000 False'
    [IO.File]::WriteAllBytes($FichierPartie, [byte[]]::new(80)); $script:Profils.Avant.Souris = 4000; Save-Profils
    & $demander 'Fin' 'Le jeu' ''
    Test-Egal 'partie abîmée par un écran bleu : la Bureautique revient quand même' "$($script:FausseSouris.Frequence) $(Test-Path $FichierPartie)" '4000 False'
    $script:FausseSouris.Frequence = 2000

    Write-Host "`nLe jeu a déjà changé l'écran lui-même"
    $script:Faux[0] | Add-Member -NotePropertyName Temporaire -NotePropertyValue $true -Force; $script:Faux[0].Frequence = 100
    & $demander 'Jeu' 'Fortnite' $fortnite.Id
    Test-Egal 'plein écran exclusif : cet écran n''est ni changé, ni noté' "$($script:Faux[0].Frequence) $($script:Faux[0].Hdr) [$(@($script:Profils.Avant.Ecrans.Keys) + @($script:Profils.Avant.Hdr.Keys))] $($script:FausseSouris.Frequence)" '100 False [] 8000'
    Test-Egal 'et c''est dit' "$(@((Read-Json $FichierDernier).Onglets[0].Lignes | Where-Object { $_.Souci }).Souci) / $((& $annonce) -like '*Pas changé : First screen.*')" 'Le jeu règle lui-même cet écran : rien n''y a été changé. / True'
    $script:Faux[0].Temporaire = $false; $script:Faux[0].Frequence = 60   # le jeu se ferme : Windows remet l'image du bureau
    & $demander 'Fin' 'Fortnite' ''; [void](& $annonce)
    Test-Egal 'à la fermeture, l''écran est comme avant' (& $etatPc) '2000 60 False équilibré Active Active'

    Write-Host "`nLe mode choisi à la main passe avant"
    $script:FauxJeu = $true
    & $demander 'Jeu' 'Fortnite' $fortnite.Id
    Test-Egal 'déjà en mode Jeu : rien ne change' "$(& $etatPc) $(Test-Path $FichierPartie)" '2000 60 False équilibré Active Active False'
    Write-Json $FichierPartie @{ Nom = 'Fortnite'; Profil = 'Jeu' }; & $demander 'Fin' 'Fortnite' ''
    Test-Egal 'mode Jeu lancé à part : la fin du jeu ne sera pas redemandée' "$(& $etatPc) $(Test-Path $FichierPartie)" '2000 60 False équilibré Active Active False'
    $script:FauxJeu = $false; Update-Mode
    & $demander 'Jeu' 'Fortnite' $fortnite.Id
    $script:ModeVoulu = 'Jeu'; $script:ChoixPassage = @(); Start-Passage; Wait-Libre
    Test-Egal 'autorisation refusée : le mode n''a pas changé, la fermeture du jeu compte encore' (Test-Path $FichierPartie) 'True'
    $script:ModeVoulu = 'Bureau'; $script:ChoixPassage = @(); Start-Passage; Wait-Libre
    Test-Egal 'mode changé à la main pendant le jeu : sa fermeture ne changera plus rien' (Test-Path $FichierPartie) 'False'
    $script:Profils.Avant = New-Avant; $script:Profils.Avant.Reglages.Bluetooth = 'Desactive'; Save-Profils   # changé en mode Jeu avec autorisation, puis le PC a redémarré
    & $demander 'Jeu' 'Fortnite' $fortnite.Id; & $demander 'Fin' 'Fortnite' $fortnite.Id
    Test-Egal 'un réglage à autorisation reste à remettre' "$($script:Profils.Avant.Reglages.Keys) $($script:Profils.Avant.Souris)" 'Bluetooth '
    $script:Profils.Avant = New-Avant; Save-Profils
    $script:Occupe = $true; Write-Json $FichierDemande @{ Sens = 'Jeu'; Nom = 'Fortnite'; Profil = '' }; Invoke-Demande
    Test-Egal 'l''application est occupée : la demande attend' (Test-Path $FichierDemande) 'True'
    $script:Occupe = $false; Invoke-Demande; Wait-Libre
    Test-Egal 'puis elle passe' "$(Test-Path $FichierDemande) $($script:FausseSouris.Frequence)" 'False 8000'
    [IO.File]::WriteAllText($FichierDemande, '{ abîmé'); Invoke-Demande
    Test-Egal 'demande illisible : jetée' (Test-Path $FichierDemande) 'False'
    function Get-ApplisOuvertes { [pscustomobject]@{ Nom = 'Brave'; Mo = 10; Config = @{}; Lanceur = '' } }
    Show-Passage Jeu; $annulee = $UI.TitreFiche.Text; Close-Fiche
    function Get-ApplisOuvertes { }
    $fin = try { & $demander Fin Fortnite ''; $script:FausseSouris.Frequence } catch { "bloquée : $($_.Exception.Message)" }
    try { & $demander Jeu Fortnite '' } catch { }
    Test-Egal 'fenêtre « Passer en mode Jeu » annulée : le changement automatique marche encore' "$annulee / $fin $($script:FausseSouris.Frequence) $([bool]$script:Passage)" 'Passer en mode Jeu / 2000 8000 False'
    $script:PressePapiers = 'OPTIMONOR1; nom=Ami; mode=jeu; souris=1000; FIN'; Invoke-Clic $UI.BoutonImporter; $texteJeu = $UI.TexteFiche.Text; Invoke-Clic $UI.FermerFiche
    $script:PressePapiers = 'OPTIMONOR1; nom=Ami; mode=bureau; souris=1000; FIN'; Invoke-Clic $UI.BoutonImporter; $texteBureau = $UI.TexteFiche.Text; Invoke-Clic $UI.FermerFiche
    Test-Egal 'importer quand le changement automatique est activé : c''est dit' "$($texteJeu -like '*il s''appliquera au prochain jeu que tu ouvriras.*') $($texteBureau -like '*il s''appliquera quand ton jeu se fermera.*')" 'True True'
    $LignesAutomatique.Actif.Bascule.IsChecked = $false; Wait-Libre
    Test-Egal 'coupé en pleine partie : tout redevient comme avant' "$($script:FausseSouris.Frequence) $((Read-Barre).Jeux) $($script:Demarrages[-1]) $(Test-Path $FichierPartie)" '2000 False False False'

    Write-Host "`nLe menu de l'icône à côté de l'horloge"
    $FichierRaccourci = Join-Path $Temp 'raccourci.json'
    $vraiPassage = ${function:Show-Passage}; $vraieRecherche = ${function:Start-Recherche}
    $script:Passages = @(); function Show-Passage([string]$Mode) { $script:Passages += $Mode }
    $script:Cherche = 0; function Start-Recherche([bool]$Auto) { $script:Cherche++ }
    $choisir = { param($action) [IO.File]::WriteAllText($FichierRaccourci, "{`"Action`":`"$action`"}"); Invoke-Raccourci; ($Pages.Keys | Where-Object { $UI[$_].IsChecked }) }
    Test-Egal 'chaque choix ouvre le bon endroit' "$(& $choisir Jeu) $(& $choisir Bureau) $(& $choisir MisesAJour) $(& $choisir Icone) / $($script:Passages) / $($script:Cherche) $(Test-Path $FichierRaccourci)" 'OngletAccueil OngletAccueil OngletMaj OngletBarreTaches / Jeu Bureau / 1 False'
    $script:Passages = @(); $script:Occupe = $true; [void](& $choisir Jeu); $attend = "$(Test-Path $FichierRaccourci) $($script:Passages.Count)"
    $script:Occupe = $false; Invoke-Raccourci
    Test-Egal 'occupée : il attend, puis passe' "$attend / $(Test-Path $FichierRaccourci) $($script:Passages)" 'True 0 / False Jeu'
    [IO.File]::WriteAllText($FichierRaccourci, '{"Action":"Jeu"}'); [IO.File]::SetLastWriteTime($FichierRaccourci, (Get-Date).AddMinutes(-5)); $script:Passages = @(); Invoke-Raccourci
    Test-Egal 'trop vieux ou abîmé : oublié' "$(Test-Path $FichierRaccourci) $($script:Passages.Count) $(& $choisir 'rien"')" 'False 0 OngletAccueil'
    ${function:Show-Passage} = $vraiPassage; ${function:Start-Recherche} = $vraieRecherche

    Write-Host "`nVoir les jeux s'ouvrir (Lanceur\Jeux.cs)"
    $programme = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($ExeBatteries))
    $partout = [Reflection.BindingFlags]'Static,Instance,Public,NonPublic'
    $tJeu = $programme.GetType('Jeu'); $tVeille = $programme.GetType('Veille'); $tJeux = $programme.GetType('Jeux')
    Write-Json $FichierVeille @{ Jeux = @(
            @{ Nom = 'Outil'; Motif = 'C:\Steam\steamapps\common\outil\*'; Profil = 'aucun' }, @{ Nom = 'Fortnite'; Motif = 'C:\Epic Games\Fortnite\*'; Profil = 'f1' }
            @{ Nom = 'Roblox'; Motif = 'C:\Roblox\Versions\*\RobloxPlayerBeta.exe'; Profil = '' }, @{ Nom = '*'; Motif = 'C:\Steam\steamapps\common\*'; Profil = 's1' }, @{ Nom = 'trop court'; Motif = 'C:\' }, @{ Motif = 'C:\sans nom' }) }
    $v = [Activator]::CreateInstance($tVeille, $true)
    $tVeille.GetField('Jeux', $partout).SetValue($v, $tJeux.GetMethod('Lire', $partout).Invoke($null, @([IO.File]::ReadAllText($FichierVeille))))
    Test-Egal 'liste lue, lignes incomplètes laissées' $tVeille.GetField('Jeux', $partout).GetValue($v).Count 4
    $reconnaitre = { param($chemin) $j = $tVeille.GetMethod('Reconnaitre', $partout).Invoke($v, @($chemin)); if ($j) { "$($tJeu.GetField('Nom').GetValue($j)) $($tJeu.GetField('Profil').GetValue($j))".Trim() } else { 'rien' } }
    Test-Egal 'tout le dossier, sans tenir compte des majuscules' "$(& $reconnaitre 'c:\epic games\FORTNITE\EasyAntiCheat\setup.exe'), $(& $reconnaitre 'C:\Epic Games\Fortnite2\x.exe'), $(& $reconnaitre 'C:\Epic Games\Launcher\EpicGamesLauncher.exe')" 'Fortnite f1, rien, rien'
    Test-Egal 'dossier de version : un seul niveau' "$(& $reconnaitre 'C:\Roblox\Versions\version-99\RobloxPlayerBeta.exe'), $(& $reconnaitre 'C:\Roblox\Versions\a\b\RobloxPlayerBeta.exe'), $(& $reconnaitre 'C:\Roblox\Versions\version-99\RobloxStudio.exe')" 'Roblox, rien, rien'
    Test-Egal 'jeu Steam installé depuis, appli Steam' "$(& $reconnaitre 'C:\Steam\steamapps\common\Nouveau Jeu\bin\jeu.exe'), $(& $reconnaitre 'C:\Steam\steamapps\common\outil\outil.exe'), $(& $reconnaitre '')" 'Nouveau Jeu s1, Outil aucun, rien'
    $script:Tourne = $true
    $ouvert = [Management.Automation.LanguagePrimitives]::ConvertTo({ $script:Tourne }, [Func`2].MakeGenericType($tJeu, [bool]))
    $depart = [datetime]::UtcNow
    $etape = { param($chemin, $seconde) $p = @($chemin, $ouvert, $depart.AddSeconds($seconde), $null); $sens = $tVeille.GetMethod('Etape', $partout).Invoke($v, $p); if ($sens) { "$sens $($tJeu.GetField('Nom').GetValue($p[3]))" } else { '-' } }
    $bureauWindows = 'C:\Windows\explorer.exe'
    Test-Egal 'ouverture, puis plus rien tant qu''il est là' "$(& $etape 'C:\Epic Games\Fortnite\Launcher.exe' 0), $(& $etape 'C:\Epic Games\Fortnite\Jeu.exe' 2), $(& $etape $bureauWindows 60), $(& $etape $null 62)" 'Jeu Fortnite, -, -, -'
    $script:Tourne = $false
    Test-Egal 'fermé depuis 10 secondes' "$(& $etape $bureauWindows 64), $(& $etape $bureauWindows 71), $(& $etape $bureauWindows 73), $(& $etape $bureauWindows 75)" '-, -, Fin Fortnite, -'
    Test-Egal 'une appli Steam ne compte pas' "$(& $etape 'C:\Steam\steamapps\common\outil\outil.exe' 80), $(& $etape $bureauWindows 100)" '-, -'
    Test-Egal 'd''un jeu à l''autre' "$(& $etape 'C:\Epic Games\Fortnite\Jeu.exe' 110), $(& $etape 'C:\Roblox\Versions\v\RobloxPlayerBeta.exe' 112), $(& $etape $bureauWindows 114), $(& $etape $bureauWindows 125)" 'Jeu Fortnite, Jeu Roblox, -, Fin Roblox'
    # Ce programme redémarre pendant une partie : seul le nom du jeu est connu.
    $retrouver = { param($nom, $chemin) $j = $tVeille.GetMethod('Retrouver', $partout).Invoke($v, @($nom)); $m = $tJeu.GetField('Motif').GetValue($j); "$($tJeu.GetField('Nom').GetValue($j)) $(if ($m) { $m.IsMatch($chemin) } else { 'sans motif' })" }
    Test-Egal 'jeu retrouvé dans la liste, ou dans la bibliothèque Steam' "$(& $retrouver 'Fortnite' 'C:\Epic Games\Fortnite\Jeu.exe'), $(& $retrouver 'Nouveau (Jeu)' 'c:\steam\steamapps\common\nouveau (jeu)\bin\jeu.exe'), $(& $retrouver 'Nouveau (Jeu)' 'C:\Steam\steamapps\common\Autre\jeu.exe')" 'Fortnite True, Nouveau (Jeu) True, Nouveau (Jeu) False'
    Test-Egal 'retours redemandés de moins en moins souvent' (@(foreach ($n in 0..8) { $tJeux.GetMethod('Attente', $partout).Invoke($null, [object[]]@([int]$n)) }) -join ' ') '1 2 4 8 16 32 60 60 60'
    foreach ($c in @{ Nom = 'donnees'; Valeur = "$Temp" }, @{ Nom = 'exe'; Valeur = '' }) { $tJeux.GetField($c.Nom, $partout).SetValue($null, $c.Valeur) }
    $veilleVraie = $tJeux.GetField('veille', $partout).GetValue($null)
    $reprendre = { param($octets) [IO.File]::WriteAllBytes("$Temp\partie.json", $octets); $tVeille.GetField('EnCours', $partout).SetValue($veilleVraie, $null); [void]$tJeux.GetMethod('Reprendre', $partout).Invoke($null, @()); $j = $tVeille.GetField('EnCours', $partout).GetValue($veilleVraie); if ($j) { $tJeu.GetField('Nom').GetValue($j) } else { 'rien' } }
    Test-Egal 'partie reprise, même abîmée' "$(& $reprendre ([Text.Encoding]::UTF8.GetBytes('{"Nom":"Été"}'))), $(& $reprendre ([byte[]]::new(60))), $(& $reprendre ([Text.Encoding]::UTF8.GetBytes('{ abîmé')))" 'Été, Le jeu, Le jeu'
    [IO.File]::Delete("$Temp\partie.json")
    # Fenêtre ouverte mais occupée : la demande attend, aucun deuxième Opti Monor n'est lancé. « exe » est un faux programme qui laisse une trace.
    [IO.File]::WriteAllText("$Temp\trace.cs", 'class T { static void Main() { System.IO.File.WriteAllText(System.AppDomain.CurrentDomain.BaseDirectory + "lance.txt", "x"); } }')
    & "$([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory())csc.exe" /nologo /target:winexe "/out:$Temp\trace.exe" "$Temp\trace.cs"
    $tJeux.GetField('exe', $partout).SetValue($null, "$Temp\trace.exe"); $tVeille.GetField('EnCours', $partout).SetValue($veilleVraie, $null)
    $attendre = { Write-Json "$Temp\demande.json" @{ Sens = 'Jeu'; Nom = 'x' }; $tJeux.GetField('depot', $partout).SetValue($null, [datetime]::UtcNow.AddSeconds(-20)); [void]$tJeux.GetMethod('Tour', $partout).Invoke($null, @()); Start-Sleep -Milliseconds 900; "$(Test-Path "$Temp\lance.txt") $($tJeux.GetField('depot', $partout).GetValue($null) -ne [datetime]::MinValue)"; Remove-Item "$Temp\lance.txt", "$Temp\demande.json" -ErrorAction SilentlyContinue }
    $neuf = $false; $fenetreOuverte = [Threading.Mutex]::new($false, 'OptiMonor.Application', [ref]$neuf)
    Test-Egal 'fenêtre occupée depuis longtemps : on attend encore' (& $attendre) 'False True'
    $fenetreOuverte.Dispose()
    if ($neuf) { Test-Egal 'fenêtre fermée entre-temps : Opti Monor est lancé' (& $attendre) 'True False' }   # sinon la vraie application est ouverte sur ce PC
    Write-Json (Join-Path $Temp 'annonce.json') @{ Titre = 'Été'; Texte = 'Ça marche.' }
    Test-Egal 'la notification est lue une seule fois' "$($tJeux.GetMethod('Annonce', $partout).Invoke($null, @("$Temp")) -join ' / ') $(Test-Path "$Temp\annonce.json") $($null -eq $tJeux.GetMethod('Annonce', $partout).Invoke($null, @("$Temp")))" 'Été / Ça marche. False True'
    $argument = [object[]]@([uint32]$PID); Test-Egal 'le programme d''un processus' ($tJeux.GetMethod('Chemin', $partout).Invoke($null, $argument) -eq (Get-Process -Id $PID).Path) 'True'
    $jeuOuvert = [Activator]::CreateInstance($tJeu, $true); $estOuvert = { param($motif) $tJeu.GetField('Motif').SetValue($jeuOuvert, $tVeille.GetMethod('Traduire', $partout).Invoke($null, @("$motif"))); $tJeux.GetMethod('EstOuvert', $partout).Invoke($null, @($jeuOuvert)) }
    Test-Egal 'encore ouvert ou non' "$(& $estOuvert (Get-Process -Id $PID).Path) $(& $estOuvert 'C:\Un jeu\qui n''existe pas\*')" 'True False'
    # La vraie boucle, avec l'option coupée : le jeu en cours est oublié, son profil reviendra donc si l'option est remise pendant la partie.
    $tVeille.GetField('EnCours', $partout).SetValue($veilleVraie, $jeuOuvert)
    $x = [Linq.Expressions.Expression]; $coupee = $x::Lambda([Func[bool]], $x::Constant($false), [Linq.Expressions.ParameterExpression[]]@()).Compile()
    $boucle = $x::Lambda([Threading.ThreadStart], $x::Call($tJeux.GetMethod('Surveiller', $partout), [Linq.Expressions.Expression[]]@($x::Constant("$Temp"), $x::Constant(''), $x::Constant($coupee))), [Linq.Expressions.ParameterExpression[]]@()).Compile()
    $fil = [Threading.Thread]::new($boucle); $fil.IsBackground = $true; $fil.Start(); Start-Sleep -Milliseconds 300
    Test-Egal 'option coupée en pleine partie : le jeu est oublié' ($null -eq $tVeille.GetField('EnCours', $partout).GetValue($veilleVraie)) 'True'
    $fil.Abort()

    Write-Host "`nLe programme de la barre des tâches"
    $T = $programme.GetType('Programme'); $reglages = Join-Path $Temp 'essai-reglages.json'
    foreach ($c in @{ Nom = 'reglages'; Valeur = $reglages }, @{ Nom = 'auDemarrage'; Valeur = $true }) { $T.GetField($c.Nom, $partout).SetValue($null, $c.Valeur) }
    $script:Date = [datetime]::UtcNow.AddHours(-1)
    $lireBarre = { param($texte) [IO.File]::WriteAllText($reglages, $texte); (Get-Item $reglages).LastWriteTimeUtc = $script:Date = $script:Date.AddSeconds(5); $vivant = $T.GetMethod('LireReglages', $partout).Invoke($null, @()); "$vivant $($T.GetField('affiches', $partout).GetValue($null)) $($T.GetField('jeux', $partout).GetValue($null))" }
    Test-Egal 'lancé par Windows, logos pas voulus au démarrage : seulement les jeux' (& $lireBarre '{"Actif":true,"Demarrage":false,"Jeux":true}') 'True False True'
    Test-Egal 'l''application s''ouvre : les logos reviennent' (& $lireBarre '{"Actif":true,"Demarrage":false,"Jeux":true,"Prevenir":true}') 'True True True'
    Test-Egal 'logos coupés, jeux gardés, puis tout coupé' "$(& $lireBarre '{"Actif":false,"Jeux":true}'), $(& $lireBarre '{"Actif":false,"Jeux":false}')" 'True False True, False False True'

    Write-Host "`nPour de vrai, sans fenêtre (rien à régler dans le profil)"
    $copie = Join-Path $Temp 'Copie [SSD]'; $app = Join-Path $copie 'Application'
    [void][IO.Directory]::CreateDirectory("$app\Lanceur"); [void][IO.Directory]::CreateDirectory("$app\Donnees")
    $source = [WildcardPattern]::Escape((Split-Path $PSScriptRoot)); $ici = [WildcardPattern]::Escape($PSScriptRoot)   # d'un dossier à crochets vers un autre
    Copy-Item -Path "$ici\*.ps1", "$ici\*.psd1", "$ici\*.xaml" -Destination $app; Copy-Item -Path "$ici\Lanceur\*" -Destination "$app\Lanceur"; Copy-Item -Path "$source\*.exe", "$source\*.ps1", "$source\*.psd1" -Destination $copie
    $neutre = { param($nom, $mode) $p = New-Profil $nom $mode; $p.Souris.Frequence = 0; $p.Date = '2026-01-01T00:00:00'; $p }
    $faux = @{ Liste = @((& $neutre 'Bureautique' 'Bureau'), (& $neutre 'Essai' 'Jeu')); Modeles = $true; Avant = New-Avant }; $faux.Choix = @{ Bureau = $faux.Liste[0].Id; Jeu = $faux.Liste[1].Id }
    $faux | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$app\Donnees\profils.json" -Encoding UTF8
    # Une mise à jour en cours, celle de Tests-MiseAJour.ps1 par exemple, tient le même verrou : l'application attendrait son tour.
    $libre = { $v = $null; $pris = [Threading.Mutex]::TryOpenExisting('OptiMonor.Automatique', [ref]$v); if ($v) { $v.Dispose() }; -not $pris }
    $tour = { param($sens)
        for ($i = 0; $i -lt 300 -and -not (& $libre); $i++) { Start-Sleep -Milliseconds 100 }
        Write-Json "$app\Donnees\demande.json" @{ Sens = $sens; Nom = 'Jeu test'; Profil = '' }
        $p = Start-Process -FilePath "$copie\Opti Monor.exe" -ArgumentList automatique -PassThru; [void]$p.Handle
        if (-not $p.WaitForExit(30000)) { $p.Kill(); 'bloqué'; return }
        "$($p.ExitCode) $(foreach ($f in 'demande.json', 'partie.json', 'erreurs.txt') { [IO.File]::Exists("$app\Donnees\$f") })"
    }
    $chrono = [Diagnostics.Stopwatch]::StartNew()
    Test-Egal 'ouverture : la demande est prise, la partie notée, puis l''application se ferme' (& $tour 'Jeu') '0 False True False'
    Write-Host "       ($([math]::Round($chrono.Elapsed.TotalSeconds, 1)) s)"
    Test-Egal 'fermeture : plus de partie' (& $tour 'Fin') '0 False False False'
    if (Test-Path -LiteralPath "$app\Donnees\erreurs.txt") { Get-Content -LiteralPath "$app\Donnees\erreurs.txt" -Encoding UTF8 | Select-Object -First 12 | Write-Host }

    Write-Host "`nLa vraie liste de ce PC (lecture seule)"
    $script:RechercheJeux = $null; $script:Fini = $false; $script:ChoixJeux = $null; Remove-Item $FichierJeux -ErrorAction SilentlyContinue
    Update-JeuxVrai { $script:Fini = $true }; Wait-Fenetre { $script:Fini } 40
    Test-Egal 'recherche terminée, sans fichier oublié' "$($script:Fini) $(Test-Path $FichierJeuxTrouves) $(Test-Path $FichierJeux)" 'True False True'

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp, $CleTest -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
