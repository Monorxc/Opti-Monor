# Vérifie la fenêtre « Réglages conseillés pour ton PC » et les conseils selon le PC, avec de faux composants. Rien n'est changé dans Windows.
#   powershell -STA -File Tests-Adaptation.ps1
#   powershell -STA -File Tests-Adaptation.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorAdaptation-$PID"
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
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.4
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
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }   # jamais le vrai moteur en administrateur
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }
    $Donnees = $Temp

    # ---- Faux PC ----
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](1000, 2000, 8000) }
    function Test-GHub { $true }
    function Read-Souris { $script:FausseSouris.PSObject.Copy() }
    function Read-Alimentation { @{ Plans = @(@{ Id = $PlanNormal; Actif = $true; Nom = 'Utilisation normale' }); Mode = @($ModesPuissance.Keys)[1]; Ecran = '600'; Veille = '1800'; Portable = $false; Secteur = '1' } }
    function New-FauxEcran([string]$Id, [int]$Hz, [int[]]$Possibles, [bool]$Principal, [int]$X) { [pscustomobject]@{ Id = $Id; Peripherique = "\\.\$Id"; Nom = "Modèle $Id"; Largeur = 1920; Hauteur = 1080; Frequence = $Hz; Frequences = $Possibles; Principal = $Principal; X = $X; Y = 0; HdrPossible = $false; Hdr = $false } }
    $script:Faux = @((New-FauxEcran 'P' 60 (60, 144) $true 0), (New-FauxEcran 'G' 60 (60, 75) $false -1920))
    function Read-Ecrans { $script:Faux }
    $script:FauxEtats = @{}
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Set-Etats([string]$Commun, $Autres = @{}) { foreach ($id in $Rangees.Keys) { $conseil = $Rangees[$id].Reglage.Conseil; $script:FauxEtats[$id] = if ($Autres.ContainsKey($id)) { $Autres[$id] } elseif ($Commun -eq 'Conseil') { if ($conseil) { $conseil } else { 'Active' } } else { $Commun } }; Update-Etats }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Read-Etat { }
    function Read-Evenements { }
    function Get-CarteGraphique { [pscustomobject]@{ Marque = 'NVIDIA'; Nom = $script:FausseCarte; Memoire = 12GB; Version = '610.10' } }
    function Read-Batteries { }; function Update-Jeux { }; function Start-Fond { }
    $script:FausseCarte = 'NVIDIA GeForce RTX 4070'
    $script:Coupes = @(); function Test-CoupeAilleurs($Reglage) { $Reglage.Id -in $script:Coupes }
    $script:Demandes = @(); function Start-Changements($Demandes) { $script:Demandes = @($Demandes | ForEach-Object { "$($_.Id)=$($_.Voulu)" }) }
    $fauxEtat = @{ Processeur = '12th Gen Intel(R) Core(TM) i5-12400F'; Intel = $true; Barrettes = @(@{ Reference = 'KF436C16'; Base = 2400; Actuelle = 3600 }, @{ Reference = 'KF436C16'; Base = 2400; Actuelle = 3600 }); Cartes = @(@{ Nom = 'NVIDIA GeForce RTX 4070'; Marque = 'NVIDIA'; Memoire = 12282; Visible = 12282 }); HagsPossible = $true; Hags = $false; Noyau = $false; Uefi = $true; SecureBoot = $true; Bios = [pscustomobject]@{ Marque = 'MSI'; Modele = 'B660M'; Bios = 'A.10'; Date = [datetime]::Now.AddDays(-10) }; Chiffre = $false }
    # Un PC fixe ordinaire ; chaque test change ce qui l'intéresse.
    function New-FauxMateriel($Change = @{}) { $m = @{ Portable = $false; Coeurs = 6; Memoire = 16; Edition = 'Professional'; Disque = 'SSD'; WiFi = $true; EnWiFi = $false; Bluetooth = $true; Associes = 0; Imprimantes = @(); LecteursReseau = 0; Distance = $false; Machines = @() }; foreach ($cle in $Change.Keys) { $m[$cle] = $Change[$cle] }; $m }
    $script:FauxLus = @(@{ Etat = $fauxEtat; Materiel = New-FauxMateriel })
    function Start-LecturePc([scriptblock]$Ensuite) { & $Ensuite $script:FauxLus }
    function Read-Fiche { "[$($UI.TitreFiche.Text)] " + ((Get-LignesOuvertes | ForEach-Object { if ($_.Groupe) { "== $($_.Groupe)" } else { "$($_.Nom)$(if ($_.Apres) { " > $($_.Apres)" })$(if ($_.Controle.IsChecked) { ' [x]' })" } }) -join ', ') }
    function Get-LignesOuvertes { ($UI.OngletsFiche.Children | Where-Object { $_.IsChecked }).Tag.Lignes }
    function Select-OngletFiche([string]$Nom) { ($UI.OngletsFiche.Children | Where-Object { $_.Tag.Nom -eq $Nom }).IsChecked = $true }
    function Read-Conseil([string]$Id) { "$($Rangees[$Id].Conseil.Text) / $($Rangees[$Id].Description.Text.Replace($Rangees[$Id].Reglage.Description, '').Trim())" }
    function Set-Pc($Change) { $script:MaterielPc = New-FauxMateriel $Change; Update-ConseilsPc }

    $script:Profils = Read-Profils
    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.Show(); $Fenetre.UpdateLayout()
    Update-Profils; Show-Ecrans; Update-Souris

    Write-Host "`nLe nom des pièces"
    $noms = 'AMD Ryzen 7 7800X3D 8-Core Processor', '12th Gen Intel(R) Core(TM) i7-12700K', 'Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz', 'AMD Ryzen 7 5800H with Radeon Graphics', 'AMD Ryzen AI 9 HX 370 w/ Radeon 890M', 'Intel(R) Core(TM) Ultra 7 155H', ''
    Test-Egal 'processeurs' (($noms | ForEach-Object { Format-Processeur $_ }) -join ', ') 'Ryzen 7 7800X3D, Core i7-12700K, Core i7-9700K, Ryzen 7 5800H, Ryzen AI 9 HX 370, Core Ultra 7 155H, '
    Test-Egal 'cartes graphiques' (('NVIDIA GeForce RTX 4070', 'AMD Radeon RX 7900 XTX', 'AMD Radeon(TM) Graphics', 'Intel(R) Arc(TM) A770 Graphics' | ForEach-Object { Format-NomCarte $_ }) -join ', ') 'GeForce RTX 4070, Radeon RX 7900 XTX, Radeon Graphics, Arc A770 Graphics'

    Write-Host "`nLes conseils suivent le PC"
    Test-Egal 'PC pas encore lu : les conseils de tout le monde' "$(Read-Conseil 'WiFi') $(Read-Conseil 'BureauDistance')" 'Selon ton usage /  Conseillé : désactivé / '
    Set-Pc @{ WiFi = $false; Bluetooth = $false }
    Test-Egal 'ni Wi-Fi ni Bluetooth' "$(Read-Conseil 'WiFi') $(Read-Conseil 'Bluetooth')" 'Sans effet ici / Ce PC n''a pas de carte Wi-Fi. Sans effet ici / Ce PC n''a pas de Bluetooth.'
    Set-Pc @{ EnWiFi = $true; Associes = 2; Imprimantes = @('HP Envy'); LecteursReseau = 1; Distance = $true; Machines = @('WSL', 'Docker'); Disque = 'HDD' }
    Test-Egal 'connecté en Wi-Fi, appareils associés' "$(Read-Conseil 'WiFi') $(Read-Conseil 'Bluetooth')" 'Conseillé : activé / Tu es connecté en Wi-Fi. Conseillé : activé / Tu y as associé 2 appareils.'
    Test-Egal 'imprimante et lecteur réseau' "$(Read-Conseil 'Impression') $(Read-Conseil 'PartageReseau')" 'Conseillé : activé / Tu as une imprimante : HP Envy. Conseillé : activé / Tu as un lecteur réseau.'
    Test-Egal 'Bureau à distance utilisé, WSL, disque dur' "$(Read-Conseil 'BureauDistance') $(Read-Conseil 'Virtualisation') $(Read-Conseil 'SysMain')" 'Selon ton usage / Tu as autorisé le contrôle de ce PC à distance. Conseillé : activé / WSL et Docker en ont besoin sur ce PC. Conseillé : activé / Ton Windows est sur un disque dur : garde-le.'
    Set-Pc @{ Portable = $true; Edition = 'Core'; Associes = 1 }
    Test-Egal 'portable sous Windows Famille' "$(Read-Conseil 'PilotesWindowsUpdate') $(Read-Conseil 'AccelerationSouris') $(Read-Conseil 'BureauDistance') $(Read-Conseil 'Bluetooth')" 'Selon ton usage / Sur un portable, les pilotes du fabricant arrivent par là. Conseillé : désactivé / Avec le pavé tactile, elle aide plutôt. Conseillé : désactivé / Windows Famille ne peut pas être contrôlé de cette façon. Conseillé : activé / Tu y as associé un appareil.'
    Set-Etats 'Active'; Invoke-Clic $UI.BoutonConseil
    Test-Egal '« Conseillé pour jouer » suit aussi le PC' "$($Rangees.PilotesWindowsUpdate.Voulu) $($Rangees.XboxEnregistrement.Voulu)" ' Desactive'
    Set-Pc @{}; Invoke-Clic $UI.BoutonConseil; Test-Egal 'sur un PC fixe' $Rangees.PilotesWindowsUpdate.Voulu 'Desactive'
    Invoke-Clic $UI.BoutonAnnuler
    Set-Pc @{ WiFi = $false; Bluetooth = $false }; $UI.OngletReglages.IsChecked = $true; Save-Image '1-reglages'

    Write-Host "`nPremier lancement"
    $script:MaterielPc = $null; $script:EtatPc = $null
    $UI.OngletAccueil.IsChecked = $true
    Test-Egal 'avant la lecture, la ligne attend' "$($UI.LienPc.IsEnabled) $($UI.LienPc.Tag)" 'False Lecture de tes composants...'
    Set-Etats 'Conseil' @{ XboxEnregistrement = 'Active'; Telemetrie = 'Partiel'; ModeJeuWindows = 'Desactive'; MisesAJour = 'Desactive'; Recherche = 'Desactive'; SmartScreen = 'Desactive'; PilotesWindowsUpdate = 'Verrouille'; Publicite = 'Absent' }
    $script:Coupes = @('SmartScreen')
    $script:Occupe = $true; Start-Adaptation; Test-Egal 'pas pendant un changement en cours' $UI.Fiche.Visibility 'Collapsed'; $script:Occupe = $false
    $UI.OngletSouris.IsChecked = $true; Start-Adaptation; Test-Egal 'ni si on est déjà ailleurs' $UI.Fiche.Visibility 'Collapsed'; $UI.OngletAccueil.IsChecked = $true
    Show-Fiche @{ Titre = 'Autre'; Texte = 'x' }; Start-Adaptation; Test-Egal 'ni par-dessus une autre fenêtre' $UI.TitreFiche.Text 'Autre'; Close-Fiche
    Test-Egal 'et rien n''est encore noté' (Test-Path $FichierAdaptation) 'False'
    Start-Adaptation
    Test-Egal 'la fenêtre s''ouvre toute seule' (Read-Fiche) '[Réglages conseillés pour ton PC] == Conseillé sur ce PC, Enregistrement Xbox (Game DVR) > désactivé [x], Mode Jeu de Windows > activé [x], == À toi de voir : laisse-les si c''est voulu, Windows Update automatique > activé, Windows Search (indexation) > activé'
    Test-Egal 'un bouton qui compte' "$($UI.ValiderFiche.Content) $($UI.ValiderFiche.IsEnabled) $($UI.FermerFiche.Content)" 'Appliquer ces 2 réglages True Plus tard'
    Save-Image '2-propositions'
    Test-Egal 'la vie privée se choisit dans son onglet, pas ici' $script:Proposees.Contains('Telemetrie') 'False'
    $script:Proposees.ModeJeuWindows.Bascule.IsChecked = $false
    Test-Egal 'un seul coché' $UI.ValiderFiche.Content 'Appliquer ce réglage'
    $script:Proposees.XboxEnregistrement.Bascule.IsChecked = $false; Test-Egal 'rien de coché' "$($UI.ValiderFiche.Content) $($UI.ValiderFiche.IsEnabled)" 'Appliquer False'
    $script:Proposees.XboxEnregistrement.Bascule.IsChecked = $true; $script:Proposees.Recherche.Bascule.IsChecked = $true
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'seulement ce qui est coché est appliqué' ($script:Demandes -join ', ') 'XboxEnregistrement=Desactive, Recherche=Active'
    Start-Adaptation; Test-Egal 'elle ne revient pas au lancement suivant' $UI.Fiche.Visibility 'Collapsed'
    Test-Egal 'la ligne de l''Accueil' "$($UI.LienPc.IsEnabled) $($UI.LienPc.Tag)" 'True Core i5-12400F, GeForce RTX 4070, 16 Go. 2 réglages sont conseillés ici.'
    Show-Fiche @{ Titre = 'Autre'; Texte = 'x'; Valider = 'OK' }; Test-Egal 'le bouton des autres fenêtres marche toujours' $UI.ValiderFiche.IsEnabled 'True'; Close-Fiche

    Write-Host "`nÀ faire toi-même"
    Invoke-Clic $UI.LienPc; Select-OngletFiche 'À faire toi-même'
    Test-Egal 'écran bridé, conseils du BIOS et de Windows, démarrage' (Read-Fiche) '[Réglages conseillés pour ton PC] First screen : 144 Hz possibles, Planification graphique (HAGS), Ce qui se lance avec Windows'
    Save-Image '3-a-faire'
    Invoke-Clic (Get-LignesOuvertes)[0].Controle; Test-Egal '« Voir » mène à l''écran' "$($UI.Fiche.Visibility) $($UI.OngletEcrans.IsChecked)" 'Collapsed True'
    $script:Profils.Liste | Where-Object { $_.Mode -eq 'Jeu' } | Select-Object -First 1 | ForEach-Object { $_.Ecrans.Liste = @([pscustomobject]@{ Id = 'P'; Titre = 'First screen'; Frequence = 144; Hdr = $null }) }
    Test-Egal 'un profil Jeu s''en charge : plus rien à dire' @(Get-EcransLents).Count 0
    $script:Faux[1].Frequences = [int[]](60, 240); Update-Ecrans; Test-Egal 'l''autre écran peut faire bien plus' "$((Get-EcransLents).Carte.Titre) $((Get-EcransLents).Max)" 'Second screen 240'
    Show-Adaptation; Select-OngletFiche 'À faire toi-même'; Invoke-Clic (Get-LignesOuvertes)[1].Controle; Test-Egal '« Voir » mène au conseil' $UI.OngletConseils.IsChecked 'True'

    Write-Host "`nTon PC"
    $UI.OngletAccueil.IsChecked = $true; Show-Adaptation; Select-OngletFiche 'Ton PC'
    Test-Egal 'la fiche' ((Get-LignesOuvertes | Select-Object -First 7 | ForEach-Object { "$($_.Nom) ($($_.Detail))" }) -join ', ') "Core i5-12400F (Processeur, 6 cœurs), GeForce RTX 4070 (Carte graphique, 12 Go, pilote 610.10), 16 Go (Mémoire à 3600 MHz, 2 barrettes), MSI B660M (Carte mère, BIOS A.10 du $('{0:dd/MM/yyyy}' -f $fauxEtat.Bios.Date)), 1920 × 1080 à 60 Hz (First screen, Modèle P, jusqu'à 144 Hz), 1920 × 1080 à 60 Hz (Second screen, Modèle G, jusqu'à 240 Hz), PRO X TEST (Souris à 1000 Hz, jusqu'à 8000 Hz)"
    Test-Egal 'Windows et le reste' "$((Get-LignesOuvertes)[7].Nom -match '^Windows \d+ Pro ') $((Get-LignesOuvertes)[7].Detail) $((Get-LignesOuvertes)[8].Nom) $((Get-LignesOuvertes)[8].Detail)" 'True Windows, sur un SSD PC fixe Avec une carte Wi-Fi, avec Bluetooth'
    Save-Image '4-ton-pc'; Close-Fiche

    Write-Host "`nUne pièce changée"
    $script:FausseCarte = 'AMD Radeon RX 9070 XT'; $script:FauxLus = @(@{ Etat = $fauxEtat; Materiel = New-FauxMateriel @{ Memoire = 32 } }); Start-Adaptation
    Test-Egal 'c''est dit sur l''Accueil, sans ouvrir la fenêtre' "$($UI.Fiche.Visibility) $($UI.LienPc.Tag)" 'Collapsed Nouveau depuis la dernière fois : carte graphique Radeon RX 9070 XT, mémoire 32 Go. Regarde ce qui est conseillé maintenant.'
    Save-Image '5-accueil'
    Invoke-Clic $UI.LienPc; Close-Fiche; Start-Adaptation; Test-Egal 'plus après l''avoir ouverte' ($UI.LienPc.Tag -match '^Core i5-12400F, Radeon RX 9070 XT, 32 Go') 'True'
    Set-Etats 'Conseil'; Update-LienPc; Test-Egal 'tout suit les conseils' $UI.LienPc.Tag 'Core i5-12400F, Radeon RX 9070 XT, 32 Go. Windows suit déjà les conseils pour ce PC.'
    Show-Adaptation; Test-Egal 'la fenêtre s''ouvre alors sur ce qui reste à faire' "$(($UI.OngletsFiche.Children | Where-Object { $_.IsChecked }).Tag.Nom) $($UI.ValiderFiche.Visibility) $($UI.FermerFiche.Content)" 'À faire toi-même Collapsed Fermer'
    Select-OngletFiche 'Réglages'; Test-Egal 'et l''autre onglet le dit' $UI.LignesFiche.Children[0].Text 'Windows suit déjà tout ce qui est conseillé pour ce PC.'; Close-Fiche

    Write-Host "`nQuand la lecture échoue"
    $script:MaterielPc = $null; $script:FauxLus = @(@{ Erreur = [pscustomobject]@{ Message = 'panne d''essai' } }); Start-Adaptation
    Test-Egal 'la ligne le dit, et reste grisée' "$($UI.LienPc.IsEnabled) $($UI.LienPc.Tag)" 'False Tes composants n''ont pas pu être lus. Les conseils sont les mêmes que pour tous les PC.'
    Remove-Item -LiteralPath (Join-Path $PSScriptRoot 'Donnees\erreurs.txt') -ErrorAction SilentlyContinue
    & { function Get-CimInstance { throw 'WMI en panne' }; function Get-ItemProperty { throw 'registre' }; function Get-ChildItem { throw 'registre' }; $script:Panne = try { Read-MaterielPc } catch { "ERREUR $($_.Exception.Message)" } }
    Test-Egal 'une source en panne n''arrête pas les autres' "$($script:Panne.Portable) $($script:Panne.Memoire) $($script:Panne.Imprimantes.Count) $($script:Panne.Distance) $($script:Panne.Disque)" 'False 0 0 False '
    Set-Pc $script:Panne; Test-Egal 'et la fenêtre s''ouvre quand même' $(Show-Adaptation; $UI.TitreFiche.Text) 'Réglages conseillés pour ton PC'; Close-Fiche

    Write-Host "`nCe PC, pour de vrai (lecture seule)"
    $travail = [PowerShell]::Create().AddScript({ param($dossier) $ErrorActionPreference = 'Stop'; foreach ($f in 'Moteur', 'MisesAJour', 'Conseils', 'Adaptation') { . "$dossier\$f.ps1" }; @{ Etat = Read-EtatPc; Materiel = Read-MaterielPc } }.ToString()).AddArgument($PSScriptRoot)
    $vrai = @($travail.Invoke())[0]; $erreurs = @($travail.Streams.Error).Count; $travail.Dispose()
    Test-Egal 'lu en arrière-plan, sans erreur' "$erreurs $($vrai.Materiel.Coeurs -gt 0) $($vrai.Materiel.Memoire -gt 0) $([bool]$vrai.Etat.Processeur) $([bool]$vrai.Materiel.Edition)" '0 True True True True'

    Write-Host "`nDossier copié depuis un autre PC, ou Windows réinstallé"
    $FichierEtat = Join-Path $Temp 'etat.json'; $quoi = { (@(Get-ChildItem -LiteralPath $Temp -Recurse -File | Where-Object { $_.Name -match '^(suivi|peripheriques|services|departs|partie|etat)\.' } | ForEach-Object { $_.FullName.Substring($Temp.Length + 1) -replace '\d{8}-\d{6}', 'DATE' }) | Sort-Object) -join ', ' }
    foreach ($f in $FichierSuivi, "$FichierSuivi.bak", $FichierPeripheriques, $FichierServices, $FichierDeparts, $FichierPartie, $FichierEtat) { [IO.File]::WriteAllText($f, '{}') }
    $avantPc = & $quoi
    Test-Egal 'première ouverture : le dossier est celui de ce Windows et de ce compte' "[$(Test-AutrePc)] $((Read-Json $FichierPc).Windows.Length) $((Read-Json $FichierPc).Compte.Length) $((& $quoi) -eq $avantPc)" '[] 16 16 True'
    Test-Egal 'les numéros de Windows et du compte ne sont pas écrits en clair' "$([IO.File]::ReadAllText($FichierPc) -match [regex]::Escape((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Cryptography').MachineGuid)) $([IO.File]::ReadAllText($FichierPc) -match 'S-1-')" 'False False'
    Test-Egal 'ouvertures suivantes : rien' "[$(Test-AutrePc)] $((& $quoi) -eq $avantPc)" '[] True'
    function Read-IdentiteWindows { $script:FauxWindows }; function Read-IdentiteCompte { $script:FauxCompte }
    $passer = { param($windows, $compte) $script:FauxWindows = $windows; $script:FauxCompte = $compte; $script:AutrePc = Test-AutrePc; $n = "$($script:AutrePc)"; if ($n) { Switch-Avant }; Show-AutrePc; $n }
    $noter = { param($texte) [IO.File]::WriteAllText($FichierSuivi, $texte); $script:Profils.Avant.Souris = $texte; Save-Profils }
    $ouEn = { "$([IO.File]::ReadAllText($FichierSuivi)) $($script:Profils.Avant.Souris)" }
    Write-Json $FichierPc @{ Windows = 'MAISON' }; & $noter '1000'
    Test-Egal 'dossier d''avant la 1.11.3 : le compte est ajouté, rien ne bouge' "[$(& $passer 'MAISON' 'MOI')] $((Read-Json $FichierPc).Compte) $((& $quoi) -eq $avantPc) $(& $ouEn)" '[] MOI True 1000 1000'
    Test-Egal 'autre PC : les états d''origine sont mis de côté' "$(& $passer 'BUREAU' 'MOI') $(& $quoi) [$($script:Profils.Avant.Souris)]" 'Pc autre-pc-MAISON-MOI\departs.json, autre-pc-MAISON-MOI\etat.json, autre-pc-MAISON-MOI\partie.json, autre-pc-MAISON-MOI\peripheriques.json, autre-pc-MAISON-MOI\services.json, autre-pc-MAISON-MOI\suivi.json, autre-pc-MAISON-MOI\suivi.json.bak []'
    Test-Egal 'et c''est dit, une seule fois' "$($UI.Statut.Text) [$($script:AutrePc)] [$(& $passer 'BUREAU' 'MOI')]" 'Nouveau PC, ou Windows réinstallé : tes profils sont gardés, et l''état d''origine de tes réglages sera noté à nouveau ici. [] []'
    & $noter '2000'
    Test-Egal 'de retour sur le premier PC : tout est remis en place' "$(& $passer 'MAISON' 'MOI') $(& $ouEn) $([IO.Directory]::Exists("$Temp\autre-pc-MAISON-MOI")) $([IO.File]::Exists($FichierAvant)) / $($UI.Statut.Text)" 'Repris 1000 1000 False False / Ce dossier a servi ailleurs entre-temps : l''état d''origine de tes réglages, noté ici la dernière fois, est repris.'
    Test-Egal 'un autre compte de ce PC a le sien' "$(& $passer 'MAISON' 'TOI') $([IO.File]::Exists($FichierSuivi)) / $($UI.Statut.Text)" 'Compte False / Ce dossier sert aussi à un autre compte de ce PC : l''état d''origine de tes réglages sera noté à part, pour toi.'
    & $noter '3000'
    Test-Egal 'chacun retrouve le sien' "$(& $passer 'BUREAU' 'MOI') $(& $ouEn), $(& $passer 'MAISON' 'TOI') $(& $ouEn), $(& $passer 'MAISON' 'MOI') $(& $ouEn)" 'Repris 2000 2000, Repris 3000 3000, Repris 1000 1000'
    [void][IO.Directory]::CreateDirectory("$Temp\autre-pc-MAISON-MOI"); [IO.File]::WriteAllText("$Temp\autre-pc-MAISON-MOI\suivi.json", 'vieux')
    Test-Egal 'mis de côté deux fois : celui en place reste, l''autre n''est pas perdu' "$(& $passer 'MAISON' 'MOI') $(& $ouEn) $(@(Get-ChildItem -LiteralPath $Temp -Directory -Filter 'autre-pc-MAISON-MOI-*' | ForEach-Object { [IO.File]::ReadAllText("$($_.FullName)\suivi.json") }))" ' 1000 1000 vieux'
    $script:FauxCompte = 'TOI'; Sync-AutrePc; Test-Egal 'fenêtre restée ouverte pendant qu''un autre compte se sert du dossier' "$(& $ouEn) $($UI.Statut.Text -like 'Ce dossier a servi ailleurs*')" '3000 3000 True'

    Write-Host "`nLe dossier de l'application"
    $protege = Join-Path $Temp 'Protégé [1]'; [void][IO.Directory]::CreateDirectory($protege); $moiMeme = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    & icacls.exe $protege /deny "*${moiMeme}:(WD,AD)" | Out-Null
    Test-Egal 'écriture possible, ou refusée par Windows' "$(Test-Ecriture $Temp) $(Test-Ecriture "$Temp\neuf") $(Test-Ecriture $protege) $(@(Get-ChildItem -LiteralPath $Temp -Filter 'essai-*').Count)" 'True True False 0'
    & icacls.exe $protege /remove:d "*$moiMeme" | Out-Null
    $vrais = $Donnees, $DossierApplication, ${function:Test-Admin}, ${function:Test-Ecriture}, ${function:Test-LecteurReseau}
    $script:Ecrit = $true; $script:Reseau = $false; $script:Eleve = $false
    function Test-Admin { $script:Eleve }; function Test-Ecriture { $script:Ecrit }; function Test-LecteurReseau { $script:Reseau }
    Test-Egal 'dossier ordinaire : rien à dire' "[$(Get-RefusDossier)]" '[]'
    $script:Ecrit = $false; $DossierApplication = 'C:\Program Files\Opti Monor'
    Test-Egal 'rangé dans Program Files : le dit' ((Get-RefusDossier) -replace '\n+', ' | ') 'Windows empêche Opti Monor d''écrire dans son dossier : | C:\Program Files\Opti Monor | Il ne pourrait ni garder tes choix, ni remettre tes réglages comme avant. | Déplace le dossier entier dans tes Documents, par exemple, puis rouvre-le de là.'
    $DossierApplication = "$env:USERPROFILE\Documents\Opti Monor"
    Test-Egal 'bloqué dans les Documents : ailleurs' "$((Get-RefusDossier) -like 'Windows ou ton antivirus empêche*') $((Get-RefusDossier) -like "*directement dans $env:SystemDrive\, puis*")" 'True True'
    $script:Ecrit = $true; $script:Reseau = $true; $DossierApplication = 'Z:\Opti Monor'
    Test-Egal 'lecteur réseau : le dit' ((Get-RefusDossier) -replace '\n+', ' | ') 'Opti Monor est rangé sur un lecteur réseau : | Z:\Opti Monor | Windows ne montre pas ce lecteur aux administrateurs : le Mode Jeu et beaucoup de réglages ne marcheraient pas. | Copie le dossier entier sur ce PC, dans tes Documents par exemple, puis ouvre-le de là.'
    $script:Eleve = $true; Test-Egal 'déjà administrateur : le lecteur est visible' "[$(Get-RefusDossier)]" '[]'
    $DossierApplication = $vrais[1]; Set-Item function:Test-Admin $vrais[2]; Set-Item function:Test-Ecriture $vrais[3]; Set-Item function:Test-LecteurReseau $vrais[4]
    Test-Egal 'disque du PC, partage sans lettre : pas un lecteur réseau' "$(Test-LecteurReseau $env:SystemRoot) $(Test-LecteurReseau '\\serveur\partage\Opti Monor')" 'False False'

    Write-Host "`nPC dont une partie de Windows est en panne (WMI)"
    $sansWmi = "function Get-CimInstance { [CmdletBinding()] param([Parameter(ValueFromRemainingArguments)]`$Reste) Write-Error 'Classe non valide' }; . '$($PSScriptRoot -replace "'", "''")\Application.ps1'; Update-Etats; 'ouverte, ' + (`$Rangees.Count -gt 20) + ', ' + (`$Rangees.Virtualisation.Etat.Text -replace [char]0xC9, 'E')"   # sans accent : la console est partagée avec les autres séries
    $copie = Join-Path $Temp 'Panne [SSD]'; [void][IO.Directory]::CreateDirectory("$copie\Application\Lanceur")   # sa liste d'erreurs va dans une copie, dont le dossier a des crochets
    $ici = [WildcardPattern]::Escape($PSScriptRoot); $dessus = [WildcardPattern]::Escape((Split-Path $PSScriptRoot))
    Copy-Item -Path "$ici\*.ps1", "$ici\*.psd1", "$ici\*.xaml" -Destination "$copie\Application"; Copy-Item -Path "$ici\Lanceur\*" -Destination "$copie\Application\Lanceur"; Copy-Item -Path "$dessus\*.ps1", "$dessus\*.psd1", "$dessus\Opti Monor.exe" -Destination $copie   # le .exe contient les parties en C#
    $ouverture = @(& powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -Command $sansWmi.Replace(($PSScriptRoot -replace "'", "''"), ("$copie\Application" -replace "'", "''")))
    Test-Egal 'l''application s''ouvre, l''état illisible est dit inconnu' $ouverture[-1] 'ouverte, True, Etat inconnu'
    Test-Egal 'et l''erreur est notée' ((Get-Content -LiteralPath "$copie\Application\Donnees\erreurs.txt" -Raw -Encoding UTF8) -like '*Classe non valide*') 'True'

    Write-Host "`nProfils selon le PC"
    $installes = @('Steam'); function Test-TraceLanceur([string]$Id) { $Id -in $installes }; $script:NomsInstalles = @('EA app')
    Remove-Item -LiteralPath $FichierProfils, "$FichierProfils.bak" -ErrorAction SilentlyContinue
    $jeux = { param($p) ($p.Liste | Where-Object { $_.Mode -eq 'Jeu' } | ForEach-Object { $_.Nom }) -join ', ' }
    $p = Read-Profils; Test-Egal 'un profil seulement pour les lanceurs installés' "$(& $jeux $p) / $($p.Modeles -join ',')" 'Jeu, Steam / Steam'
    $script:Profils = $p; Save-Profils; $installes = @('Steam', 'Epic'); $p = Read-Profils
    Test-Egal 'un lanceur installé plus tard' "$(& $jeux $p) / $($p.Modeles -join ',')" 'Jeu, Steam, Fortnite / Steam,Epic'
    $p.Liste = @($p.Liste | Where-Object { $_.Nom -ne 'Steam' }); $script:Profils = $p; Save-Profils; Test-Egal 'supprimé, il ne revient pas' (& $jeux (Read-Profils)) 'Jeu, Fortnite'
    $json = [IO.File]::ReadAllText($FichierProfils) | ConvertFrom-Json; $json.Modeles = $true; $installes = @('Steam', 'Epic', 'Riot'); $json | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $FichierProfils -Encoding UTF8
    Test-Egal 'fichier de la 2.0 : rien n''est ajouté' (& $jeux (Read-Profils)) 'Jeu, Fortnite'
    $installes = @('Steam'); Test-Egal 'le menu : les lanceurs installés, et celui déjà choisi' (((Get-OptionsLanceur 'GOG') | ForEach-Object { $_.Texte }) -join ', ') 'Tous les lanceurs, Steam, EA app, GOG Galaxy'
    $script:Profils = Read-Profils; $script:Souris = Read-Souris
    function Get-PlafondSouris { 2000 }; Set-SourisParDefaut; Test-Egal 'petit processeur : 2000 Hz en jeu' ((Get-ProfilsMode Jeu)[0].Souris.Frequence) 2000
    $script:Profils.Liste | ForEach-Object { $_.Souris.Frequence = $null }; function Get-PlafondSouris { [int]::MaxValue }; Set-SourisParDefaut; Test-Egal 'sinon le maximum' "$((Get-ProfilsMode Jeu)[0].Souris.Frequence) $((Get-ProfilsMode Bureau)[0].Souris.Frequence)" '8000 1000'

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
