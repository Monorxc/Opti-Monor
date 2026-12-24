# Vérifie ce qui travaille à côté : la vue « Services », les services protégés, le nettoyage indépendant et « Tout mettre à jour ».
# Rien de vrai n'est changé : les services, le nettoyage, winget et les demandes d'autorisation sont faux. Seule la lecture des services de ce PC est vraie.
#   powershell -STA -File Tests-Services.ps1 [-Captures C:\un\dossier]
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorServices-$PID"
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
function Wait-Libre { Wait-Fenetre { -not $script:Occupe } 30 }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
function Set-Interrupteur($Bouton, [bool]$Actif) { $Bouton.IsChecked = $Actif; Wait-Libre }
function Get-Fiche {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    @($UI.LignesFiche.Children | ForEach-Object {
            $t = $_.FindName('Nom').Text
            if ($_.FindName('Apres').Text) { $t += " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" }
            if ($_.FindName('Souci').Text) { $t += " ! $($_.FindName('Souci').Text)" }
            $t
        }) -join ' | '
}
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
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services', 'Start-Tache', 'Start-Fond', 'Invoke-Winget', 'Open-Setup', 'Open-Page', 'Open-Logiciel', 'Start-MajApp', 'Start-Inventaire') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    function Read-Etat { }; function Read-Souris { }; function Read-Ecrans { }; function Read-Accueil { }; function Read-Batteries { }
    function Get-EtatReglage($Reglage, $Suivi) { 'Active' }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Confirm-Choix([string]$Texte) { $true }
    $script:Profils = Read-Profils
    Update-Etats

    Write-Host "`nLa liste des services"
    $listeServices = (Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Services.psd1')).Windows
    Test-Egal 'complète' (@($listeServices | Where-Object { -not $_.Id -or -not $_.Noms -or -not $_.Nom -or -not $_.Texte -or $_.Avis -notin 'Inutile', 'Usage' } | ForEach-Object { $_.Id }) -join ' ') ''
    Test-Egal 'aucun en double' (@(@($listeServices.Id | Group-Object) + @($listeServices.Noms | Group-Object) | Where-Object Count -gt 1 | ForEach-Object Name) -join ' ') ''
    # Un réglage d'Opti Monor et cette liste ne doivent jamais se contredire sur un même service.
    $regles = @($Rangees.Values | ForEach-Object { $_.Reglage.Services } | ForEach-Object { if ($_ -is [string]) { $_ } else { $_.Nom } })
    Test-Egal 'aucun déjà réglé ailleurs' "$($regles.Count -gt 0) $(@($listeServices.Noms | Where-Object { $_ -in $regles }) -join ' ')" 'True '
    $vitaux = 'RpcSs', 'DcomLaunch', 'LSM', 'EventLog', 'PlugPlay', 'Power', 'ProfSvc', 'SamSs', 'Schedule', 'gpsvc', 'WinDefend', 'mpssvc', 'BFE', 'Dhcp', 'Dnscache', 'nsi', 'AudioSrv', 'AudioEndpointBuilder', 'CryptSvc', 'Winmgmt', 'Themes', 'UserManager', 'CoreMessagingRegistrar', 'TextInputManagementService'
    Test-Egal 'aucun vital' (@($listeServices.Noms | Where-Object { $_ -in $vitaux }) -join ' ') ''
    $duree = [Diagnostics.Stopwatch]::StartNew(); $vrais = @(Read-Services); $duree.Stop()
    Write-Host "       $($vrais.Count) lignes lues en $($duree.ElapsedMilliseconds) ms"
    Test-Egal 'les vrais services de ce PC se lisent' "$($vrais.Count -gt 5) $(@($vrais | Where-Object { $_.Etat -notin 'Automatique', 'Manuel', 'Desactive' -or -not $_.Nom }).Count)" 'True 0'

    $jumeaux = @(foreach ($n in 'UnMaj', 'DeuxMaj', 'Seul') { @{ Entree = @{ Source = 'Service'; Affichage = "$n Service" }; Fiche = @{ Nom = $(if ($n -eq 'Seul') { 'Seul' } else { 'Mises à jour' }); Texte = 'Texte.' } } })
    Add-NomWindows $jumeaux
    Test-Egal 'deux services au même nom : celui de Windows les distingue' (($jumeaux | ForEach-Object { $_.Fiche.Texte }) -join ' / ') 'Texte. Service « UnMaj Service ». / Texte. Service « DeuxMaj Service ». / Texte.'
    $jumeaux = @(foreach ($n in 'GamingServices', 'GamingServicesNet') { @{ Entree = @{ Source = 'Service'; Nom = $n; Affichage = 'Gaming Services' }; Fiche = @{ Nom = 'Jeux Xbox'; Texte = 'Texte.' } } }) +
    @(foreach ($n in 'AlphaStartupTask', 'BetaTask', 'Task') { @{ Entree = @{ Source = 'Store'; Nom = "Un.Appli_abc\$n" }; Fiche = @{ Nom = 'Appli'; Texte = 'Texte.' } } }) + @(@{ Entree = @{ Source = 'CU'; Nom = 'Appli' }; Fiche = @{ Nom = 'Appli'; Texte = 'Texte.' } })
    Add-NomWindows $jumeaux
    Test-Egal 'même nom dans Windows aussi, et les parties d''une appli du Store' (($jumeaux | ForEach-Object { $_.Fiche.Texte -replace '^Texte\. ?' }) -join ' / ') 'Service « GamingServices ». / Service « GamingServicesNet ». / Partie « Alpha ». / Partie « Beta ». / Partie « Task ». / '

    Write-Host "`nLe programme en administrateur, sur des services qui n'existent pas"
    $compte = Join-Path $Temp 'compte.tsv'; $absent = "OptiMonorAbsent$PID"
    $p = Start-Process powershell.exe -WindowStyle Hidden -PassThru -Wait -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $PSScriptRoot 'Services.ps1')`" -ServicesVoulus `"$absent=Manuel|a/b=Manuel|$absent=Bizarre`" -CompteServices `"$compte`""
    Test-Egal 'refusés un par un, sans s''arrêter' "$($p.ExitCode) $(([IO.File]::ReadAllLines($compte) -replace "`t", ',') -join ' | ')" "0 $absent,KO,Windows a refusé (code 1060) | a/b,KO,demande inconnue | $absent,KO,demande inconnue"

    Write-Host "`nLa vue Services"
    # Démarrages du faux PC, et ce que le faux programme administrateur en fait.
    $script:FauxDeparts = @{ MapsBroker = 'AutoDiffere'; TrkWks = 'Automatique'; SCardSvr = 'Manuel'; CertPropSvc = 'Desactive'; JeuUpdate = 'Automatique'; Garde = 'Manuel'; Verrouille = 'Automatique' }
    $script:FauxMarche = 'MapsBroker', 'JeuUpdate', 'Verrouille'
    function Read-DepartService([string]$Nom) { $script:FauxDeparts[$Nom] }
    function Test-ServiceEnMarche([string]$Nom) { $Nom -in $script:FauxMarche }
    function Read-Services {
        $avant = Read-DepartsAvant
        New-ServiceLu Cartes MapsBroker 'Cartes téléchargées' 'Met à jour les cartes.' Inutile Windows '' $null $avant
        New-ServiceLu Liens TrkWks 'Suivi des raccourcis' 'Retrouve un fichier.' Usage Windows '' $null $avant
        New-ServiceLu Puce @('SCardSvr', 'CertPropSvc') 'Cartes à puce' 'Lecteurs.' Inutile Windows '' $null $avant
        New-ServiceLu JeuUpdate JeuUpdate 'Mises à jour du jeu' 'C:\Jeu\maj.exe' Garder Logiciel '' @{ Nom = 'JeuUpdate' } $avant
        New-ServiceLu Garde Garde 'Autre logiciel' 'C:\Autre\a.exe' '' Logiciel 'Le programme n''existe plus : c''est un reste, tu peux le couper.' @{ Nom = 'Garde' } $avant
        New-ServiceLu Verrouille Verrouille 'Service du Store' 'Une appli du Store.' '' Logiciel '' @{ Nom = 'Verrouille'; Verrou = $ProtegeParWindows } $avant
    }
    $script:Lancements = @(); $script:RefusService = ''
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
        $script:Lancements += $Arguments
        if ($Arguments -match '-ServicesVoulus "([^"]*)" -CompteServices "([^"]+)"') {
            $fichier = $matches[2]
            [IO.File]::WriteAllLines($fichier, [string[]]@(foreach ($v in $matches[1] -split '\|' -ne '') { $n, $d = $v -split '='; if ($n -eq $script:RefusService) { "$n`tKO`tWindows interdit de changer ce service" } else { $script:FauxDeparts[$n] = $d; "$n`tOK`t" } }))
        }
        & $Ensuite $null; Update-Pied; $true
    }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    $UI.VueServices.IsChecked = $true; $UI.OngletApplis.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    $noms = { param($genre) @($UI["ListeServices$genre"].Children | ForEach-Object { $b = $_; ($LignesReglables.Values | Where-Object { $_.Bloc -eq $b }).Service.Nom }) -join ', ' }
    $options = { param($id) @(Get-OptionsService $LignesReglables[$id].Service | ForEach-Object { $_.Texte }) -join ' ' }
    Test-Egal 'services de Windows : les inutiles d''abord' (& $noms Windows) 'Cartes à puce, Cartes téléchargées, Suivi des raccourcis'
    Test-Egal 'services des logiciels : ceux qui partent avec Windows d''abord' (& $noms Logiciel) 'Mises à jour du jeu, Service du Store, Autre logiciel'
    Test-Egal 'résumé' $UI.TexteReglables.Text '2 services de tes logiciels partent avec Windows. 2 services de Windows ne te servent sûrement à rien.'
    Test-Egal '« Automatique » seulement s''il l''était, ou pour un logiciel' "$(& $options Cartes) / $(& $options Puce) / $(& $options Garde)" 'Automatique Manuel Désactivé / Manuel Désactivé / Automatique Manuel Désactivé'
    Test-Egal 'état et conseil' $LignesReglables.Cartes.Detail.Text "Met à jour les cartes.`nEn marche. Conseillé : désactiver."
    Test-Egal 'un reste se voit' ($LignesReglables.Garde.Detail.Text -replace "`n", ' ') 'C:\Autre\a.exe Le programme n''existe plus : c''est un reste, tu peux le couper.'
    Test-Egal 'protégé : une explication, pas un menu gris' "$($LignesReglables.Verrouille.Menu.Visibility) $($LignesReglables.Verrouille.Pourquoi.Visibility) $($LignesReglables.Cartes.Pourquoi.Visibility)" 'Collapsed Visible Collapsed'
    Test-Egal 'rien à remettre au départ' $UI.BoutonOrigineServices.Visibility 'Collapsed'
    Save-Image 'services-1'

    Test-Egal 'les conseillés se désactivent en une fois' "$($UI.BoutonConseilles.Visibility) $($UI.BoutonConseilles.Content)" 'Visible Désactiver les conseillés'
    Set-ServiceVoulu Liens Manuel; $LignesReglables.Puce.Service.Texte = 'Lecteurs. À garder si tu as une carte.'
    Invoke-Clic $UI.BoutonConseilles
    Test-Egal 'la liste, sans cocher celui qui sert à certains' "$(Get-Fiche) / $(@($script:ChoixServices | ForEach-Object { $_.Coche }) -join ' ') / $($script:Lancements.Count)" 'Cartes à puce : Manuel → Désactivé | Cartes téléchargées : Automatique → Désactivé / False True / 0'
    Save-Image 'services-1b'
    $bascules = @($UI.LignesFiche.Children | ForEach-Object { $_.FindName('Droite').Children[0] })
    $bascules[1].IsChecked = $false; Test-Egal 'rien de coché : rien à faire' $UI.ValiderFiche.IsEnabled 'False'
    $bascules[1].IsChecked = $true; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'seulement celui qui est coché' "$($script:Lancements.Count) $($script:Lancements[0] -match '-ServicesVoulus "MapsBroker=Desactive"') $($UI.Statut.Text)" '1 True Cartes téléchargées : Automatique → Désactivé.'
    Test-Egal 'un autre choix en attente est gardé' "$($LignesReglables.Liens.Voulu) $($UI.BoutonAppliquer.Content)" 'Manuel Appliquer 1 changement'
    Test-Egal 'un seul reste : son menu suffit' $UI.BoutonConseilles.Visibility 'Collapsed'
    Clear-ServicesVoulus; Invoke-Clic $UI.BoutonOrigineServices; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'remis comme avant' "$($script:FauxDeparts.MapsBroker) $($UI.BoutonOrigineServices.Visibility) $($UI.BoutonConseilles.Visibility)" 'AutoDiffere Collapsed Visible'
    Close-Fiche; $script:Lancements = @()

    Set-ServiceVoulu Cartes Desactive; Set-ServiceVoulu Puce Desactive; Set-ServiceVoulu JeuUpdate Desactive; Set-ServiceVoulu Liens Manuel
    Test-Egal 'rien n''est fait avant « Appliquer »' "$($script:Lancements.Count) $($UI.BoutonAppliquer.IsEnabled) $($UI.BoutonAppliquer.Content)" '0 True Appliquer 4 changements'
    Set-ServiceVoulu Liens Automatique
    Test-Egal 'revenir au départ retire le changement' $UI.BoutonAppliquer.Content 'Appliquer 3 changements'
    Save-Image 'services-2'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'la liste avant de demander l''autorisation' (Get-Fiche) 'Cartes à puce : Manuel → Désactivé | Cartes téléchargées : Automatique → Désactivé | Mises à jour du jeu : Automatique → Désactivé ! Il est conseillé de le garder. C:\Jeu\maj.exe'
    Save-Image 'services-3'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'une seule demande, sans celui qui l''était déjà' "$($script:Lancements.Count) $($script:Lancements[0] -match 'SCardSvr=Desactive\|MapsBroker=Desactive\|JeuUpdate=Desactive"' -and $script:Lancements[0] -notmatch 'CertPropSvc')" '1 True'
    Test-Egal 'ce qui a changé' "$($UI.TitreFiche.Text) / $(Get-Fiche)" 'Services changés / Cartes à puce : Manuel → Désactivé | Cartes téléchargées : Automatique → Désactivé | Mises à jour du jeu : Automatique → Désactivé'
    Invoke-Clic $UI.FermerFiche
    $gardes = ConvertTo-Table (Read-JsonGarde $FichierDeparts)
    Test-Egal 'le démarrage d''avant est retenu, « différé » compris' (@($gardes.Keys | Sort-Object | ForEach-Object { "$_=$($gardes[$_])" }) -join ' ') 'JeuUpdate=Automatique MapsBroker=AutoDiffere SCardSvr=Manuel'
    Test-Egal 'coupé ici, il reste dans « Au démarrage »' ((Read-ServicesCoupes) -join ' ') 'JeuUpdate'
    Test-Egal 'avant : noté sur la ligne' ($LignesReglables.Cartes.Detail.Text -like '*Avant : automatique.*') 'True'
    Test-Egal 'le bouton pour revenir apparaît' $UI.BoutonOrigineServices.Visibility 'Visible'

    $script:RefusService = 'JeuUpdate'; $script:Lancements = @()
    Invoke-Clic $UI.BoutonOrigineServices; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'tout remettre : chacun son départ exact' ($script:Lancements[0] -match 'SCardSvr=Manuel\|MapsBroker=AutoDiffere\|JeuUpdate=Automatique"') 'True'
    Test-Egal 'un refus est dit, le reste est fait' "$($UI.TitreFiche.Text) / $(Get-Fiche) / $($UI.Statut.Text)" 'Une partie des services a changé / Cartes à puce : Désactivé → Manuel | Cartes téléchargées : Désactivé → Automatique | Mises à jour du jeu ! Windows interdit de changer ce service / 2 services changés.'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'celui qui reste à remettre est toujours retenu' "$((ConvertTo-Table (Read-JsonGarde $FichierDeparts)).Keys -join ' ') $($UI.BoutonOrigineServices.Visibility)" 'JeuUpdate Visible'
    Set-ServiceVoulu Cartes Manuel; Invoke-Clic $UI.BoutonAnnuler
    Test-Egal 'annuler' "$(@(Get-ServicesVoulus).Count) $($LignesReglables.Cartes.Menu.SelectedItem.Content)" '0 Automatique'

    Write-Host "`nUn groupe de services changé à moitié"
    foreach ($n in 'SCardSvr', 'CertPropSvc') { $script:FauxDeparts[$n] = 'Manuel' }; $script:FauxDeparts.JeuUpdate = 'Automatique'; $script:RefusService = 'SCardSvr'; Update-Services
    Set-ServiceVoulu Puce Desactive; Set-ServiceVoulu Cartes Desactive; Invoke-Clic $UI.BoutonAppliquer; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'dit, avec le compte' "$($UI.TitreFiche.Text) / $(Get-Fiche) / $($UI.Statut.Text)" 'Une partie des services a changé / Cartes à puce ! Changé en partie : 1 service sur 2. Windows interdit de changer ce service | Cartes téléchargées : Automatique → Désactivé / Cartes téléchargées : Automatique → Désactivé.'
    Invoke-Clic $UI.FermerFiche; $script:RefusService = ''; $script:Lancements = @()
    Test-Egal 'la ligne le dit' ($LignesReglables.Puce.Detail.Text -like '*Changé en partie seulement.*') 'True'
    Invoke-Clic $UI.BoutonOrigineServices; $avantRetour = Get-Fiche; Invoke-Clic $UI.ValiderFiche; Invoke-Clic $UI.FermerFiche
    Test-Egal 'et « Remettre comme avant » ne l''oublie pas' "$avantRetour / $($script:Lancements[0] -match '"CertPropSvc=Manuel\|MapsBroker=AutoDiffere"') $($script:FauxDeparts.CertPropSvc) $($UI.BoutonOrigineServices.Visibility)" 'Cartes à puce : Manuel, en partie → Manuel | Cartes téléchargées : Désactivé → Automatique / True Manuel Collapsed'
    Set-ServiceVoulu Cartes Desactive; $UI.VueAcceleration.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'ailleurs, le bas de la fenêtre ne parle plus des services' ($UI.BoutonAppliquer.Content -like '*1 changement*') 'False'
    $UI.VueServices.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'de retour, le choix en attente est gardé' $UI.BoutonAppliquer.Content 'Appliquer 1 changement'
    Clear-ServicesVoulus

    Write-Host "`nPourquoi un service ne se change pas"
    Invoke-Clic $LignesReglables.Verrouille.Pourquoi
    Test-Egal 'expliqué, avec un arrêt pour cette fois' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($UI.AutreFiche.Content)" 'Pourquoi Service du Store ne se coupe pas ici / L''arrêter pour cette fois / Ouvrir les applis installées'
    Save-Image 'services-4'
    Close-Fiche
    Show-Protege @{ Entree = @{ Nom = 'av'; Verrou = 'Géré par ton antivirus' }; Fiche = @{ Nom = 'Mon antivirus'; Texte = '' } }; $a = $UI.TitreFiche.Text
    Show-Protege @{ Entree = @{ Nom = 'x'; Verrou = 'Géré par une organisation' }; Fiche = @{ Nom = 'Appli'; Texte = '' } }
    Test-Egal 'antivirus, organisation' "$a / $($UI.TitreFiche.Text)" 'Mon antivirus se règle dans ton antivirus / Appli est géré par une organisation'
    Close-Fiche

    Write-Host "`nNettoyage : il travaille tout seul"
    $script:FauxProcessus = [pscustomobject]@{ HasExited = $false; Handle = 1 }; $script:Demandes = @(); $script:RefusUac = $false
    function Start-Autorise($Options) { if ($script:RefusUac) { throw 'annulé' }; $script:Demandes += $Options.ArgumentList; $script:FauxProcessus }
    $script:FauxTemp = @{ Libere = 3MB; Garde = 6GB; Complet = $true }
    function Measure-Temp { $script:FauxTemp }
    $UI.OngletNettoyage.IsChecked = $true; Wait-Fenetre { $UI.TailleTemp.Text } 3
    Test-Egal 'ce qui partirait est dit avant de nettoyer' $UI.TailleTemp.Text "Ton dossier temporaire : environ 3 Mo à libérer, $(Format-Taille 6GB) de moins de 12 heures à garder."
    Test-Egal 'jamais nettoyé : rien à montrer' "[$($UI.TexteNettoyage.Text)] $($UI.DetailNettoyage.Visibility)" '[] Collapsed'
    $script:RefusUac = $true; Invoke-Clic $UI.BoutonNettoyer
    Test-Egal 'autorisation refusée' "$($UI.Statut.Text) $($UI.BoutonNettoyer.Content)" 'Autorisation administrateur refusée : rien n''a été nettoyé. Nettoyer maintenant'
    $script:RefusUac = $false; Invoke-Clic $UI.BoutonNettoyer
    Test-Egal 'lancé : la fenêtre reste libre' "$([bool]$script:Occupe) $($UI.BoutonNettoyer.IsEnabled) $($UI.BoutonNettoyer.Content) $($script:Demandes.Count)" 'False False Nettoyage en cours... 1'
    Test-Egal 'un installeur attend la fin du dossier temporaire' "$(Test-NettoyageTemp) $($UI.Statut.Text)" 'True Le nettoyage vide le dossier temporaire : réessaie dans quelques secondes.'
    [IO.File]::WriteAllText($FichierNettoyage, "PID 4`r`n== Fichiers temporaires`r`n[OK] C:\Temp : 120 Mo libérés`r`n== Nettoyage de disque`r`n", [Text.Encoding]::UTF8)
    Update-SuiviNettoyage
    Test-Egal 'l''étape en cours est dite' $UI.TexteNettoyage.Text 'Nettoyage en cours : nettoyage de disque. Tu peux continuer à te servir d''Opti Monor, ou même le fermer.'
    Test-Egal 'le dossier temporaire est fini : un installeur peut partir' (Test-NettoyageTemp) 'False'
    Save-Image 'nettoyage-1'
    $UI.OngletApplis.IsChecked = $true; Set-ServiceVoulu Cartes Desactive
    Test-Egal 'pendant ce temps, un autre réglage se prépare' "$($UI.BoutonAppliquer.IsEnabled) $($UI.BoutonAppliquer.Content)" 'True Appliquer 1 changement'
    Clear-ServicesVoulus
    [IO.File]::AppendAllText($FichierNettoyage, "[OK] Nettoyage de disque`r`nESPACE 100,1 101,4`r`nFIN`r`n", [Text.Encoding]::UTF8)
    $script:FauxProcessus.HasExited = $true; Wait-Fenetre { -not $script:NettoyageEnCours } 4
    Test-Egal 'fini, dans un autre onglet : dit en bas, sans rien couper' "$($UI.Statut.Text) / $(Get-Fiche)" "Nettoyage terminé. Espace libre sur $env:SystemDrive : 100,1 Go → 101,4 Go. / fermée"
    $script:FauxTemp = @{ Libere = 2GB; Garde = 0; Complet = $false }
    $UI.OngletNettoyage.IsChecked = $true; Wait-Fenetre { $UI.TailleTemp.Text -match 'au moins' } 3
    Test-Egal 'recompté ; dossier énorme : au moins' $UI.TailleTemp.Text "Ton dossier temporaire : au moins $(Format-Taille 2GB) à libérer."
    $script:FauxTemp = @{ Libere = 0; Garde = 6GB; Complet = $true }
    $UI.OngletApplis.IsChecked = $true; Wait-Fenetre -Secondes 0.05; $UI.OngletNettoyage.IsChecked = $true; Wait-Fenetre { $UI.TailleTemp.Text -match 'rien' } 3
    Test-Egal 'rien à libérer' $UI.TailleTemp.Text "Ton dossier temporaire : rien à libérer, $(Format-Taille 6GB) de moins de 12 heures à garder."
    Test-Egal 'le dernier nettoyage reste noté' "$($UI.TexteNettoyage.Text -like 'Dernier nettoyage le * Espace libre*') $($UI.BoutonNettoyer.Content)" 'True Nettoyer maintenant'
    Save-Image 'nettoyage-2'
    Invoke-Clic $UI.DetailNettoyage
    Test-Egal 'son détail' (($UI.TitreFiche.Text) + ' / ' + (Get-Fiche)) 'Nettoyage /  | C:\Temp : 120 Mo libérés |  | Nettoyage de disque'
    Save-Image 'nettoyage-3'
    Close-Fiche
    [IO.File]::WriteAllText($FichierNettoyage, "PID $PID`r`n== Fichiers temporaires`r`n", [Text.Encoding]::UTF8); Resume-Nettoyage
    Test-Egal 'Opti Monor rouvert pendant un nettoyage : il le retrouve' "$([bool]$script:NettoyageEnCours) $($UI.BoutonNettoyer.IsEnabled)" 'True False'
    [IO.File]::WriteAllText($FichierNettoyage, "PID 4`r`n== Fichiers temporaires`r`n", [Text.Encoding]::UTF8); Update-SuiviNettoyage
    Test-Egal 'arrêté en route : c''est dit' "$([bool]$script:NettoyageEnCours) $($UI.Statut.Text)" 'False Nettoyage terminé. Il s''est arrêté avant la fin.'
    Close-Fiche

    Write-Host "`nTout mettre à jour"
    $script:Dispo = @(
        @{ Cle = 'OptiMonor'; Nom = 'Opti Monor'; Genre = 'OptiMonor'; Section = 'Dispo'; Etat = @{ Cle = 'OptiMonor'; Installee = '1.9'; Derniere = '1.10'; Nouveau = $true } }
        @{ Cle = 'Pilote'; Nom = 'Pilote AMD'; Genre = 'Pilote'; Section = 'Dispo'; Etat = @{ Cle = 'Pilote'; Installee = '26.1'; Derniere = '26.2'; Nouveau = $true; Page = 'https://exemple' } }
        @{ Cle = 'winget:A.A'; Nom = 'Alpha'; Genre = 'Autre'; Id = 'A.A'; Section = 'Dispo'; Etat = @{ Installee = '1'; Derniere = '2'; Nouveau = $true } }
        @{ Cle = 'winget:B.B'; Nom = 'Beta'; Genre = 'Autre'; Id = 'B.B'; Section = 'Dispo'; Etat = @{ Installee = '3'; Derniere = '4'; Nouveau = $true } }
    )
    function Get-SuivisMaj { $script:Dispo }
    function Get-LogicielCarte { @{ Nom = 'AMD Software' } }
    function Get-ObstacleMaj { $script:Obstacle }
    $script:Appels = @()
    function Invoke-Winget([string]$Id) { $script:Appels += $Id; $script:FauxWinget = [pscustomobject]@{ HasExited = $false; ExitCode = 0; Handle = 1 }; $script:FauxWinget }
    function Open-Logiciel($l) { $script:Appels += $l.Nom }
    function Start-MajApp { $script:Appels += 'OptiMonor' }
    function Start-Inventaire { }
    $UI.OngletMaj.IsChecked = $true; Update-LignesMaj; Update-PiedMaj; Wait-Fenetre -Secondes 0.1
    Test-Egal 'le bouton compte' "$($UI.BoutonToutMaj.Visibility) $($UI.BoutonToutMaj.Content)" 'Visible Tout mettre à jour (4)'
    Save-Image 'maj-1'
    Invoke-Clic $UI.BoutonToutMaj
    Test-Egal 'rien ne part sans confirmer, Opti Monor en dernier' "$($script:Appels.Count) $(Get-Fiche)" '0 Alpha : 1 → 2 | Beta : 3 → 4 | Pilote AMD : 26.1 → 26.2 | Opti Monor : 1.9 → 1.10'
    Save-Image 'maj-2'
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'tout décocher, pour n''en garder que quelques-uns' "$(@($script:ChoixMaj | Where-Object { $_.Coche }).Count) $($UI.ValiderFiche.IsEnabled) $($UI.AutreFiche.Content) $($UI.Fiche.Visibility)" '0 False Tout cocher Visible'
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'tout recocher' "$(@($script:ChoixMaj | Where-Object { $_.Coche }).Count) $($UI.ValiderFiche.IsEnabled) $($UI.AutreFiche.Content)" '4 True Tout décocher'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'un seul à la fois' "$($script:Appels -join ' ') / $($UI.BoutonToutMaj.Content)" 'A.A / Arrêter (1 sur 3)'
    $script:FauxWinget.ExitCode = 1; $script:FauxWinget.HasExited = $true; Wait-Fenetre { $script:Appels.Count -gt 1 } 3
    Test-Egal 'un échec n''arrête pas la suite' ($script:Appels -join ' ') 'A.A B.B'
    $script:FauxWinget.HasExited = $true; Wait-Fenetre { -not $script:FileMaj } 3
    Test-Egal 'le bilan, puis Opti Monor sur demande' "$($script:Appels -join ' ') / $($UI.TitreFiche.Text) / $(Get-Fiche)" 'A.A B.B AMD Software / Il reste Opti Monor / Alpha ! L''installation n''est pas allée au bout. Si tu ne l''as pas annulée, passe par le site. | Beta : 3 → 4 | Pilote AMD'
    Save-Image 'maj-3'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'Opti Monor en dernier' $script:Appels[-1] 'OptiMonor'
    $script:Appels = @(); Invoke-Clic $UI.BoutonToutMaj; foreach ($c in $script:ChoixMaj) { if ($c.Genre -eq 'OptiMonor') { $c.Coche = $false } }; Invoke-Clic $UI.ValiderFiche; Invoke-Clic $UI.BoutonToutMaj
    Test-Egal 'arrêter : après celui en cours' "$($UI.BoutonToutMaj.Content) / $($UI.Statut.Text)" 'Arrêt après celui-ci / Arrêt demandé : je m''arrête après Alpha.'
    $script:FauxWinget.HasExited = $true; Wait-Fenetre { -not $script:FileMaj } 3
    Test-Egal 'arrêté : le reste est dit' "$($script:Appels -join ' ') / $($UI.TexteFiche.Text)" 'A.A / Arrêté avant la fin : il reste 2 mises à jour.'
    Close-Fiche
    $script:Obstacle = 'Le dossier est protégé.'; $script:Dispo = @($script:Dispo[0]); Update-LignesMaj; Update-PiedMaj; Invoke-Clic $UI.BoutonToutMaj
    Test-Egal 'Opti Monor impossible : décoché, et dit' "$($UI.BoutonToutMaj.Content) $($script:ChoixMaj[0].Coche) $($UI.ValiderFiche.IsEnabled) $($UI.LignesFiche.Children[0].FindName('Detail').Text)" 'Mettre à jour False False Le dossier est protégé.'
    Close-Fiche
    $script:Dispo = @(); Update-LignesMaj; Update-PiedMaj
    Test-Egal 'rien à faire : pas de bouton' $UI.BoutonToutMaj.Visibility 'Collapsed'

    Write-Host "`nFermer les lanceurs"
    $script:FauxOuverts = @([pscustomobject]@{ Nom = 'Steam'; Mo = 300; Lanceur = 'Steam' }, [pscustomobject]@{ Nom = 'Discord'; Mo = 900; Lanceur = '' }, [pscustomobject]@{ Nom = 'EA app'; Mo = 200; Lanceur = 'EA' })
    function Get-ApplisOuvertes { $script:FauxOuverts }
    function Test-JeuSteam { $script:JeuSteam }
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
        $script:Lancements += "$([bool]$Admin) $Arguments"; [IO.File]::WriteAllText($FichierBilan, $script:FauxBilan, [Text.Encoding]::UTF8); & $Ensuite $null; $true
    }
    $script:JeuSteam = $true; $UI.OngletAccueil.IsChecked = $true; Invoke-Clic $UI.LienLanceurs
    Test-Egal 'seulement les lanceurs, Steam décoché pendant un jeu' "$($UI.TitreFiche.Text) / $(Get-Fiche) / $(@($script:LanceursOuverts | ForEach-Object { $_.Coche }) -join ' ')" 'Fermer les 2 lanceurs de jeux ? / Steam | EA app / False True'
    Save-Image 'lanceurs-1'
    Close-Fiche; $script:JeuSteam = $false; $script:Lancements = @(); $script:FauxBilan = '{"Applis":[{"Nom":"Steam","Resultat":"fermee","Mo":300},{"Nom":"EA app","Resultat":"echec","Mo":200}]}'
    Invoke-Clic $UI.LienLanceurs; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'fermés sans administrateur, sans changer de mode' "$($script:Lancements[0] -match '^False .*-Fermer "Steam\|EA app" -Action Fermer$') $($UI.Statut.Text)" 'True Steam est fermé, environ 300 Mo de mémoire libérés. Resté ouvert : EA app.'
    $script:FauxOuverts = @(); Invoke-Clic $UI.LienLanceurs
    Test-Egal 'aucun ouvert' "$(Get-Fiche) $($UI.Statut.Text)" 'fermée Aucun lanceur de jeux n''est ouvert.'
    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
