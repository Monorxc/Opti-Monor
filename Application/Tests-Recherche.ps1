# Vérifie la recherche : trouver, « Aller », et le champ de chaque section. Rien n'est changé sur le PC.
#   powershell -STA -File Tests-Recherche.ps1
#   powershell -STA -File Tests-Recherche.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorRecherche-$PID"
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
# Tape dans le champ du menu et attend les résultats.
function Set-Frappe([string]$Texte) { $UI.ChampRecherche.Text = $Texte; Wait-Fenetre { -not $script:MinuteurFrappe.IsEnabled } 2; Wait-Fenetre -Secondes 0.05 }
function Get-Resultats([int]$Nombre = 99) { @($UI.ListeRecherche.Children | Select-Object -First $Nombre | ForEach-Object { "$($_.FindName('Titre').Text) [$(($_.FindName('Detail').Text -split "`n")[0])]" }) -join ', ' }
function Invoke-Aller([int]$Rang = 0) { $UI.ListeRecherche.Children[$Rang].FindName('Droite').Children[0].RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre { -not $script:Visee } 9 }
function Get-Onglet { ($Pages.Keys | Where-Object { $UI[$_].IsChecked }) -replace '^Onglet' }
function Get-Visibles($Lignes) { @($Lignes.GetEnumerator() | Where-Object { $_.Value.Bloc.Visibility -eq 'Visible' } | ForEach-Object { $_.Key }) -join ' ' }
# Le cadre lumineux entoure-t-il cette ligne ?
function Test-Cadre($Bloc, [string]$Page) {
    if ($UI.Repere.Visibility -ne 'Visible') { return 'éteint' }
    $haut = $Bloc.TransformToAncestor($UI[$Page]).Transform([Windows.Point]::new(0, 0)).Y
    if ([math]::Abs($UI.Repere.Margin.Top - $haut) -lt 8 -and $haut -ge 0 -and $haut + $Bloc.ActualHeight -le $UI[$Page].ViewportHeight + 1) { 'sur la ligne' } else { "ailleurs : cadre $($UI.Repere.Margin.Top), ligne $haut" }
}

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils', 'Outils', 'Peripheriques') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    foreach ($f in 'Set-Alimentation', 'Start-Sommeil', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Set-EtatAppli', 'Invoke-Winget', 'Open-Outil', 'Checkpoint-Computer', 'Start-Tache', 'Open-Page') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    function Start-Fond { 'en cours' }
    function Read-Souris { }
    function Read-Batteries { }
    function Start-Direct { }

    # ------------------------------------------------------------ Mots ------
    Write-Host 'Mots'
    Test-Egal 'Accents, majuscules et ponctuation' (Get-TexteSimple "L'Écran : HDR (Œil) + 200") 'l ecran hdr oeil + 200'
    Test-Egal 'Wi-Fi se cherche aussi en un mot' (Get-TexteCherche 'Wi-Fi') 'wi fi wifi'
    Test-Egal 'Un pluriel cherche le singulier' ((Get-MotsCherches 'les batteries') -join '|') 'batterie'
    Test-Egal 'Des petits mots seuls restent' ((Get-MotsCherches 'au') -join '|') 'au'
    Test-Egal 'Rien de tapé' @(Get-MotsCherches '  ').Count 0

    # -------------------------------------------------- Index et résultats ------
    Write-Host 'Trouver'
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    Test-Egal 'Fenêtre large : champ dans le menu, pas d''onglet' "$($UI.PlaceRechercheMenu.Child.Name) $($UI.PlaceRechercheMenu.Visibility) $($UI.OngletRecherche.Visibility)" 'ChampRecherche Visible Collapsed'
    Update-Index
    $sansTitre = @($script:IndexRecherche | Where-Object { -not $_.Titre -or -not $_.Lieu -or -not $Pages[$_.Onglet] })
    Test-Egal 'Chaque réglage a un nom et un endroit' $sansTitre.Count 0
    Test-Egal 'Tous les réglages Windows y sont' @($script:IndexRecherche | Where-Object { $_.Onglet -in 'OngletReglages', 'OngletConfidentialite' -and $_.Cible -is [Windows.Controls.Border] -and $_.Cible -in $Rangees.Values.Bloc }).Count @($Rangees.Values | Where-Object { -not ($_.Reglage.Presence -and $_.Lu -eq 'Absent') }).Count   # sauf ceux d'un programme qui n'est pas là
    $doublons = @($script:IndexRecherche | Group-Object { "$($_.Onglet)|$($_.Vue)|$($_.Simple)" } | Where-Object { $_.Count -gt 1 })
    Test-Egal 'Aucun doublon' ($doublons.Name -join ', ') ''
    # Chaque mot ajouté dans Recherche.psd1 porte sur un titre qui existe dans l'application.
    $sources = (Get-ChildItem -LiteralPath $PSScriptRoot -File | Where-Object { $_.Name -match '\.(ps1|psd1|xaml)$' -and $_.Name -notmatch '^(Recherche|Tests)' } | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }) -join "`n"
    Test-Egal 'Les mots ajoutés visent de vrais titres' (@($script:TextesRecherche.Mots.Keys | Where-Object { -not $sources.Contains($_) -and -not $sources.Contains($_.Replace('''', '''''')) }) -join ', ') ''
    Test-Egal 'Les cibles existent dans la fenêtre' (@($script:TextesRecherche.Entrees | Where-Object { $_.Cible -and -not $UI[$_.Cible] -and $_.Cible -notin @(Get-SuivisMaj | ForEach-Object { $_.Nom }) } | ForEach-Object { $_.Cible }) -join ', ') ''
    Test-Egal 'Les onglets et les vues aussi' (@($script:TextesRecherche.Entrees | Where-Object { -not $Pages[$_.Onglet] -or ($_.Vue -and -not $UI[$_.Vue]) } | ForEach-Object { $_.Titre }) -join ', ') ''
    $ligne = New-Ligne 'Mon outil' 'À quoi il sert' @((New-Bouton 'Site' '' { }), (New-Choix 'Choix' @(@{ Texte = 'Rouge'; Valeur = 1 }) 1 '' { }))
    Test-Egal 'Titre et explication d''abord, boutons ignorés' ((Get-TextesLigne $ligne.Bloc) -join '|') 'Mon outil|À quoi il sert|Rouge'
    foreach ($cas in @('bluetooth', 'Bluetooth'), @('BLUETOOTH', 'Bluetooth'), @('wifi', 'Wi-Fi'), @('wi-fi', 'Wi-Fi'), @('4000 hz', 'Fréquence de la souris'), @('hdr', 'HDR'), @('ecran bleu', 'Écrans bleus'), @('mode alimentation', 'Mode d''alimentation'), @('autorun', 'Autoruns'), @('windows search', 'Windows Search (indexation)'), @('indexation', 'Windows Search (indexation)'), @('wuauserv', 'Service Windows Update'), @('windows update', 'Windows Update automatique'), @('imprimante', 'Impression'), @('bloquer les mises à jour', 'Windows Update automatique'), @('gaming', 'Passer en mode Jeu')) {
        Test-Egal "« $($cas[0]) »" (Find-Reglages $cas[0] | Select-Object -First 1).Titre $cas[1]
    }
    Test-Egal 'Faute de frappe' "$((Find-Reglages 'bluetoht' | Select-Object -First 1).Titre) $script:Corrige" 'Bluetooth bluetooth'
    Test-Egal 'Mot inconnu : rien, pas tout' @(Find-Reglages 'zzzzzz').Count 0
    Test-Egal 'Deux mots : les deux doivent y être' @(Find-Reglages 'bluetooth zzzzzz').Count 0

    # ------------------------------------------------- Page de résultats ------
    Write-Host 'Résultats et « Aller »'
    $UI.OngletSouris.IsChecked = $true
    Set-Frappe 'bluetooth'
    Test-Egal 'Taper ouvre les résultats' (Get-Onglet) 'Recherche'
    Test-Egal 'Titre et endroit du premier' (Get-Resultats 1) 'Bluetooth [Réglages › Bureautique et appareils]'
    Test-Egal 'Nombre de résultats' ($UI.TexteRecherche.Text -match '^\d+ résultats? pour « bluetooth »\.$') $true
    Save-Image '01-resultats'
    Invoke-Aller
    Test-Egal 'Aller ouvre Réglages' (Get-Onglet) 'Reglages'
    Test-Egal 'La ligne est montrée et brille' (Test-Cadre $Rangees.Bluetooth.Bloc 'Defilement') 'sur la ligne'
    Test-Egal 'Rien n''a été changé' "$($Rangees.Bluetooth.Voulu)" ''
    Test-Egal 'Le texte cherché reste' $UI.ChampRecherche.Text 'bluetooth'
    Save-Image '02-aller'
    Wait-Fenetre { $UI.Repere.Visibility -ne 'Visible' } 4
    Test-Egal 'La lueur s''éteint' $UI.Repere.Visibility 'Collapsed'
    $UI.OngletSouris.IsChecked = $true
    Test-Egal 'Changer d''onglet vide le champ' "$($UI.ChampRecherche.Text)|$(Get-Onglet)" '|Souris'
    Set-Frappe 'mpo'; Set-Frappe ''
    Test-Egal 'Effacer revient où on était' (Get-Onglet) 'Souris'
    Set-Frappe 'zzzzzz'
    Test-Egal 'Rien trouvé : le dit' "$($UI.ListeRecherche.Children.Count) $($UI.TexteRecherche.Text)" '0 Rien pour « zzzzzz ». Essaie un mot plus court, ou un autre mot pour la même chose.'
    Set-Frappe 'bluetoht'
    Test-Egal 'Faute de frappe : le dit' $UI.TexteRecherche.Text 'Rien pour « bluetoht ». Voici les résultats pour « bluetooth ».'
    Set-Frappe 'e'
    Test-Egal 'Trop de résultats : les 25 premiers' "$($UI.ListeRecherche.Children.Count) $($UI.TexteRecherche.Text -match '^\d+ résultats pour « e »\. Voici les 25 premiers')" '25 True'
    Set-Frappe 'overlays'; Invoke-Aller
    Test-Egal 'Aller choisit aussi la vue' "$(Get-Onglet) $($UI.VueOverlays.IsChecked) $($UI.PanneauOverlays.Visibility)" 'Applis True Visible'

    # Une section qui met du temps à se remplir : « Aller » attend sa ligne.
    $Pages.OngletAlimentation.Ouvrir = {
        $UI.ListeVeille.Children.Clear()
        $script:Lent = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(700) }
        $script:Lent.Add_Tick({ $script:Lent.Stop(); foreach ($t in 'Éteindre l''écran après', 'Mettre le PC en veille après') { [void]$UI.ListeVeille.Children.Add((New-Ligne $t 'détail').Bloc) } })
        $script:Lent.Start()
    }
    Set-Frappe 'veille après'; Invoke-Aller
    Test-Egal 'Section lente : la ligne est attendue' "$(Get-Onglet) $(Test-Cadre $UI.ListeVeille.Children[1] 'PageAlimentation')" 'Alimentation sur la ligne'
    $script:Visee = @{ Entree = (New-Entree 'Nulle part' '' 'OngletAlimentation' '' '' '' $null); Fin = [datetime]::Now.AddSeconds(-1) }
    Test-Egal 'Ligne introuvable : abandonne sans erreur' "$(Show-Visee) $script:Visee" 'True '

    # ------------------------------------------------ Retour et avancer ------
    Write-Host 'Retour et avancer'
    $Visites.Clear(); $script:Visite = -1
    function Get-Trajet { "$(Get-Onglet) $($UI.BoutonRetour.IsEnabled) $($UI.BoutonAvancer.IsEnabled)" }
    function Invoke-Fleche([string]$Nom) { $UI[$Nom].RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre -Secondes 0.05 }
    $UI.OngletAccueil.IsChecked = $true
    Test-Egal 'Au départ, les deux flèches sont grisées' (Get-Trajet) 'Accueil False False'
    $UI.OngletSouris.IsChecked = $true; $UI.OngletEcrans.IsChecked = $true
    Test-Egal 'Deux onglets plus loin : retour possible' (Get-Trajet) 'Ecrans True False'
    Test-Egal 'Au survol, elle dit où elle va' "$($UI.BoutonRetour.ToolTip)|$($UI.BoutonAvancer.ToolTip)" 'Retour : Souris (Alt + ←)|'
    Invoke-Fleche BoutonRetour
    Test-Egal 'Retour' "$(Get-Trajet), $($UI.PageSouris.Visibility), $($UI.BoutonAvancer.ToolTip)" 'Souris True True, Visible, Avancer : Écrans (Alt + →)'
    Invoke-Fleche BoutonRetour; Test-Egal 'Encore : jusqu''au premier' (Get-Trajet) 'Accueil False True'
    Move-Visite -1; Test-Egal 'Pas plus loin' (Get-Trajet) 'Accueil False True'
    Invoke-Fleche BoutonAvancer; Invoke-Fleche BoutonAvancer; Test-Egal 'Avancer deux fois' (Get-Trajet) 'Ecrans True False'
    Invoke-Fleche BoutonRetour; $UI.OngletProfils.IsChecked = $true
    Test-Egal 'Ouvrir un onglet après un retour oublie la suite' "$(Get-Trajet) $(($Visites | ForEach-Object { $_.Onglet -replace '^Onglet' }) -join ' ')" 'Profils True False Accueil Souris Profils'
    Set-Frappe 'bluetooth'; Invoke-Aller; $UI.OngletFps.IsChecked = $true; Invoke-Fleche BoutonRetour
    Test-Egal 'Retour au réglage trouvé' "$(Get-Trajet)|$($UI.ChampRecherche.Text)" 'Reglages True True|'
    Invoke-Fleche BoutonRetour
    Test-Egal 'puis aux résultats, avec les mêmes mots' "$(Get-Trajet) $($UI.ChampRecherche.Text) $(Get-Resultats 1)" 'Recherche True True bluetooth Bluetooth [Réglages › Bureautique et appareils]'
    Invoke-Fleche BoutonRetour; Test-Egal 'puis à l''onglet d''avant, champ vidé' "$(Get-Trajet)|$($UI.ChampRecherche.Text)" 'Profils True True|'
    Set-Frappe 'mpo'; Set-Frappe ''
    Test-Egal 'Une recherche effacée ne compte pas' "$(Get-Trajet) $(($Visites | ForEach-Object { $_.Onglet -replace '^Onglet' }) -join ' ')" 'Profils True False Accueil Souris Profils'
    $UI.Fiche.Visibility = 'Visible'; Move-Visite -1; $la = Get-Onglet; $UI.Fiche.Visibility = 'Collapsed'
    Test-Egal 'Rien derrière une petite fenêtre ouverte' $la 'Profils'
    $bouton = { param($cote) $e = [Windows.Input.MouseButtonEventArgs]::new([Windows.Input.Mouse]::PrimaryDevice, 0, $cote); $e.RoutedEvent = [Windows.Input.Mouse]::PreviewMouseDownEvent; $UI.Racine.RaiseEvent($e); Get-Onglet }
    Test-Egal 'Les boutons de côté de la souris' "$(& $bouton XButton1) $(& $bouton XButton1) $(& $bouton XButton2) $(& $bouton Left)" 'Souris Accueil Souris Souris'
    foreach ($i in 1..40) { $UI.OngletFps.IsChecked = $true; $UI.OngletProfils.IsChecked = $true }
    Test-Egal 'Pas plus de 50 onglets retenus' "$($Visites.Count) $script:Visite" '50 49'

    # ------------------------------------------------- Champ d'une section ------
    Write-Host 'Champ d''une section'
    Test-Egal 'Les sections qui ont un champ' (($Filtres.Keys | Sort-Object) -replace '^Onglet' -join ' ') 'Alimentation Applis BarreTaches Batteries Confidentialite Conseils Evenements Maj Materiel Nettoyage Outils Peripheriques Profils Reglages'
    $UI.OngletReglages.IsChecked = $true
    $ici = [ordered]@{}; foreach ($id in $Rangees.Keys) { if ($Rangees[$id].Reglage.Onglet -eq 'OngletReglages') { $ici[$id] = $Rangees[$id] } }
    $tous = Get-Visibles $ici
    $Filtres.OngletReglages.Champ.Text = 'xbox'
    Test-Egal 'Ne montre que ce qui correspond' (Get-Visibles $ici) 'XboxEnregistrement XboxServices'
    $titres = @($UI.Liste.Children | Where-Object { $_ -is [Windows.Controls.TextBlock] -and $_.Visibility -eq 'Visible' })
    Test-Egal 'Les groupes vides s''effacent' ($titres.Text -join ', ') 'Jeux'
    Test-Egal 'Leurs cadres aussi' @($UI.Liste.Children | Where-Object { $_ -is [Windows.Controls.Border] -and $_.Visibility -eq 'Visible' }).Count 1
    Save-Image '03-section'
    $Filtres.OngletReglages.Champ.Text = 'windows'
    Test-Egal 'Le nom d''un groupe compte' ((Get-Visibles $ici) -match '\bMisesAJour\b.*\bVirtualisation\b') $true
    $Filtres.OngletReglages.Champ.Text = 'zzzzzz'
    Test-Egal 'Rien ici : le dit et propose partout' "$(Get-Visibles $ici)|$($Filtres.OngletReglages.Message.Visibility) $($Filtres.OngletReglages.Texte.Text)" '|Visible Rien ici pour « zzzzzz ».'
    Save-Image '04-section-rien'
    $Filtres.OngletReglages.Champ.Text = ''
    Test-Egal 'Champ vide : tout revient' "$(Get-Visibles $ici)|$($Filtres.OngletReglages.Message.Visibility)|$(@($UI.Liste.Children | Where-Object { $_.Visibility -ne 'Visible' }).Count)" "$tous|Collapsed|0"
    $Filtres.OngletReglages.Champ.Text = 'souris'
    $UI.OngletSouris.IsChecked = $true
    Test-Egal 'Changer d''onglet efface le filtre' "$($Filtres.OngletReglages.Champ.Text)|$(Get-Visibles $ici)" "|$tous"
    $UI.OngletReglages.IsChecked = $true
    $Filtres.OngletReglages.Champ.Text = 'hdr'
    $Filtres.OngletReglages.Partout.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre { -not $script:MinuteurFrappe.IsEnabled } 2
    Test-Egal 'Chercher partout' "$(Get-Onglet) $($UI.ChampRecherche.Text) $(Get-Resultats 1)" 'Recherche hdr HDR [Écrans]'

    # Ce que l'application cachait déjà ne réapparaît pas avec la fin du filtre.
    $UI.OngletNettoyage.IsChecked = $true
    $cachee = New-Ligne 'Cachée par l''application' ''; $cachee.Bloc.Visibility = 'Collapsed'; [void]$UI.ListeRevo.Children.Add($cachee.Bloc)
    $Filtres.OngletNettoyage.Champ.Text = 'temp'; $Filtres.OngletNettoyage.Champ.Text = ''
    Test-Egal 'Une ligne cachée le reste' $cachee.Bloc.Visibility 'Collapsed'
    # Une liste refaite pendant le filtre : il repasse tout seul.
    $Filtres.OngletNettoyage.Champ.Text = 'temp'
    $neuve = New-Ligne 'Arrivée après' ''; [void]$UI.ListeRevo.Children.Insert(0, $neuve.Bloc)
    Wait-Fenetre { $neuve.Bloc.Visibility -ne 'Visible' } 2
    Test-Egal 'Une ligne arrivée pendant le filtre est triée' $neuve.Bloc.Visibility 'Collapsed'
    $Filtres.OngletNettoyage.Champ.Text = ''

    # ---------------------------------------------------- Fenêtre étroite ------
    Write-Host 'Fenêtre étroite'
    $Fenetre.Width = 900; Wait-Fenetre -Secondes 0.2
    Test-Egal 'Une icône ouvre la recherche' "$($UI.OngletRecherche.Visibility) $($UI.PlaceRecherchePage.Child.Name) $($UI.PlaceRechercheMenu.Visibility)" 'Visible ChampRecherche Collapsed'
    $UI.OngletRecherche.IsChecked = $true
    Test-Egal 'Page vide : dit quoi taper' ($UI.TexteRecherche.Text -match '^Tape un mot') $true
    Set-Frappe 'hdr'; Save-Image '05-etroite'
    Test-Egal 'Résultats dans la page' (Get-Resultats 1) 'HDR [Écrans]'
    Set-Frappe ''
    Test-Egal 'Effacer ne quitte pas la page' (Get-Onglet) 'Recherche'
    $Fenetre.Width = 1180; Wait-Fenetre -Secondes 0.2
    Test-Egal 'De nouveau large : le champ revient dans le menu' "$($UI.PlaceRechercheMenu.Child.Name) $($UI.OngletRecherche.Visibility)" 'ChampRecherche Collapsed'
    function Get-Descendants($Element) { for ($i = 0; $i -lt [Windows.Media.VisualTreeHelper]::GetChildrenCount($Element); $i++) { $enfant = [Windows.Media.VisualTreeHelper]::GetChild($Element, $i); $enfant; Get-Descendants $enfant } }
    # Tous les onglets tiennent dans la plus petite hauteur permise.
    # 574 : un portable en 1366 x 768 agrandi à 125 %. 472 : à 150 %. 432, plus bas : 1280 x 720 à 150 %. Là, Application.ps1 baisse le minimum de la fenêtre.
    # Ce que le menu montre vraiment, sans défiler : la zone des onglets s'arrête avant le bord du menu.
    function Test-DernierVisible { $o = $UI.OngletConseils; $o.TransformToAncestor($UI.DefilementMenu).Transform([Windows.Point]::new(0, $o.ActualHeight)).Y -le $UI.DefilementMenu.ActualHeight + 1 }
    foreach ($h in 900, 700, 574, 560, 472) {
        $Fenetre.MinHeight = [math]::Min(560, $h); $Fenetre.Height = $h; Wait-Fenetre -Secondes 0.2
        Test-Egal "Hauteur $h : le dernier onglet est visible" (Test-DernierVisible) $true
        $coupes = foreach ($nom in $Pages.Keys) { if ($UI[$nom].Visibility -eq 'Visible') { foreach ($e in Get-Descendants $UI[$nom]) { if ([Windows.Controls.Primitives.LayoutInformation]::GetLayoutClip($e)) { "$nom $($e.GetType().Name)" } } } }
        Test-Egal "Hauteur $h : rien n'est coupé dans les onglets" ($coupes -join ', ') ''
        Save-Image "06-hauteur-$h"
    }
    Test-Egal 'Très petit écran : le nom laisse sa place' "$($UI.Enseigne.Visibility)" 'Collapsed'
    $Fenetre.MinHeight = 432; $Fenetre.Height = 432; $Fenetre.Width = 850; Wait-Fenetre -Secondes 0.2
    Test-Egal 'Très petit écran, menu réduit : le dernier onglet est visible' (Test-DernierVisible) $true
    Save-Image '07-tres-petit'
    $Fenetre.Height = 900; Wait-Fenetre -Secondes 0.2
    Test-Egal 'De nouveau grand : le nom revient' "$($UI.Enseigne.Visibility)" 'Visible'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message) ($($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber))" -ForegroundColor Red; Write-Host $_.ScriptStackTrace }
finally { if ($Fenetre) { $script:Occupe = $false; $Fenetre.Close() }; Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "$script:Echecs échec(s)" -ForegroundColor Red; exit 1 }
Write-Host 'Tout est bon' -ForegroundColor Green
