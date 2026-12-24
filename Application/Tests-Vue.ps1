# Vérifie le profil affiché (menu sous « Opti Monor »), les changements qui attendent et « Appliquer les paramètres »,
# avec une fausse souris, de faux écrans et de faux réglages : rien n'est changé sur le PC.
#   powershell -STA -File Tests-Vue.ps1
#   powershell -STA -File Tests-Vue.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorVue-$PID"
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
function Wait-Libre { Wait-Fenetre { -not $script:Occupe -and (-not $script:Passage -or $script:Essai) } }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
function Select-Souris([int]$Hz) { $b = $UI.FrequencesSouris.Children | Where-Object { $_.Tag -eq $Hz }; $b.IsChecked = -not $b.IsChecked }
function Select-Hz([string]$Id, [int]$Hz) { $b = $Cartes[$Id].Frequences.Children | Where-Object { $_.Tag.Frequence -eq $Hz }; $b.IsChecked = -not $b.IsChecked }
function Select-Menu($Menu, [string]$Texte) { $Menu.SelectedItem = $Menu.Items | Where-Object { $_.Content -eq $Texte }; Wait-Libre }
function Set-Interrupteur([string]$Id) { $b = $Rangees[$Id].Bascule; $b.IsChecked = $b.IsChecked -ne $true; $b.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }
function Get-Actif($Boutons) { "$(($Boutons.Children | Where-Object { $_.IsChecked }).Content)" }
function Show-Profil([string]$Nom) { $id = ($script:Profils.Liste | Where-Object { $_.Nom -eq $Nom }).Id; $UI.ChoixVue.SelectedItem = $UI.ChoixVue.Items | Where-Object { $_.Tag -eq $id }; Wait-Libre }
function Get-Profil([string]$Nom) { $script:Profils.Liste | Where-Object { $_.Nom -eq $Nom } }
function Get-Vu { "$($UI.ModeVu.Text)$($UI.NomVu.Text)$(if ($UI.CadreVu.Visibility -eq 'Visible') { ' (autre)' })$(if ($UI.PointVu.Visibility -eq 'Visible') { ' *' })" }
# Le bandeau du bas : son texte, puis ses boutons.
function Get-Bas {
    if ($UI.Pied.Visibility -ne 'Visible') { return 'rien' }
    $boutons = @(foreach ($groupe in 'ChoixEssai', 'ChoixReglages', 'ChoixAutreVue') { if ($UI[$groupe].Visibility -eq 'Visible') { $UI[$groupe].Children | Where-Object { $_ -is [Windows.Controls.Button] -and $_.Visibility -eq 'Visible' } | ForEach-Object { $_.Content } } })
    if ($UI.SauverPied.Visibility -eq 'Visible') { $boutons += $UI.SauverPied.Content }
    "$(if ($UI.TexteAttente.Visibility -eq 'Visible') { $UI.TexteAttente.Text } else { $UI.Statut.Text }) [$($boutons -join '] [')]"
}
function Get-Fiche([string]$Onglet) {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    if ($Onglet) { ($UI.OngletsFiche.Children | Where-Object { $_.Tag.Nom -eq $Onglet }).IsChecked = $true }
    "$($UI.TitreFiche.Text) / " + (@($UI.LignesFiche.Children | ForEach-Object { if ($_.Tag -eq 'Groupe') { return "[$($_.Text)]" }; if ($_.Tag -eq 'Vide') { return $_.Text }; $t = $_.FindName('Nom').Text; if ($Onglet -and $_.FindName('Detail').Text) { $t += " ($($_.FindName('Detail').Text))" }; if ($_.FindName('Apres').Text) { $t += " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" }; if ($_.FindName('Souci').Text) { $t += " ! $($_.FindName('Souci').Text)" }; $t }) -join ' | ')
}
function Get-OngletsFiche { ($UI.OngletsFiche.Children | ForEach-Object { "$(if ($_.IsChecked) { '*' })$($_.Tag.Nom)$(if ($_.Tag.Compte.Text) { " $($_.Tag.Compte.Text)" })" }) -join ', ' }
# « Appliquer les paramètres », puis « Appliquer » dans la fenêtre qui montre ce que ça change dans Windows.
function Invoke-Appliquer { Invoke-Clic $UI.BoutonAppliquer; if ($UI.ValiderFiche.Content -ne 'Appliquer') { throw 'la fenêtre « avant » ne s''est pas ouverte' }; Invoke-Clic $UI.ValiderFiche }
function Get-Pc { "$($script:FausseSouris.Frequence) $($script:Faux[0].Frequence) $($script:Faux[0].Hdr) $($script:FausseAlim.Ecran) $($script:FauxEtats.Bluetooth)" }
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.4
    $racine = $Fenetre.Content
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $image.Render($racine)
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
    function Get-Lanceurs { }
    $script:Profils = Read-Profils
    $DureeEssai = 1

    # ---- Faux PC ----
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](125, 1000, 4000, 8000) }
    function Test-GHub { $true }
    function Read-Souris { if ($script:FausseSouris) { $script:FausseSouris.PSObject.Copy() } }
    function Set-FrequenceSouris($Souris, [int]$Frequence) { $script:Ordre += 'souris'; $script:FausseSouris.Frequence = $Frequence }
    $script:FausseAlim = @{ Plans = @(@{ Id = 'p1'; Actif = $true; Nom = 'Utilisation normale' }); Mode = '00000000-0000-0000-0000-000000000000'; Ecran = '300'; Veille = '900'; Portable = $false; Secteur = '1'; VeillePossible = $true }
    function Read-Alimentation { $script:FausseAlim.Clone() }
    function Set-Alimentation($Valeurs) { $script:Ordre += 'alimentation'; foreach ($cle in $Valeurs.Keys) { $script:FausseAlim[$cle] = $Valeurs[$cle] } }
    $script:Faux = @(
        [pscustomobject]@{ Id = 'P'; Peripherique = '\\.\P'; Nom = 'Ecran jeu'; Largeur = 2560; Hauteur = 1440; Frequence = 60; Frequences = [int[]](60, 144, 240); Principal = $true; X = 0; Y = 0; HdrPossible = $true; Hdr = $false }
        [pscustomobject]@{ Id = 'S'; Peripherique = '\\.\S'; Nom = 'Ecran bureau'; Largeur = 1920; Hauteur = 1080; Frequence = 60; Frequences = [int[]](60, 75); Principal = $false; X = -1920; Y = 0; HdrPossible = $false; Hdr = $false }
    )
    function Read-Ecrans { $script:Faux }
    function Start-Frequence([string]$Peripherique, [int]$Frequence) { $script:Ordre += "ecran $Frequence"; ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Frequence = $Frequence; [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null } }
    function Start-Hdr([string]$Peripherique, [bool]$Actif) { $script:Ordre += 'hdr'; ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Hdr = $Actif; [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $null } }
    function Set-FrequenceDirecte { }
    $script:FauxEtats = @{}; foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Active' }
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    # Le détail dans Windows : Tests-Effets.ps1. Ici, un seul service, celui de Bluetooth.
    function Get-ServicesWindows { }
    function Get-EffetsReglage($Reglage, [string]$Voulu, $Services, $Suivi, $Prevus) {
        if ($Reglage.Id -ne 'Bluetooth' -or -not $script:AvecEffets) { return }
        $mots = @{ Active = 'en marche, manuel'; Desactive = 'arrêté, désactivé' }
        @{ Cle = 'Services bthserv'; Partie = 'Services'; Id = 'Bluetooth'; Reglage = $Reglage.Nom; Nom = 'Service Bluetooth'; Detail = 'bthserv'; Avant = $mots[$script:FauxEtats.Bluetooth]; Apres = $mots[$Voulu] }
    }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Invoke-Changements($Actions) { $script:Ordre += 'reglages'; foreach ($a in $Actions) { $ok = $a.Id -ne $script:Refuse; if ($ok) { $script:FauxEtats[$a.Id] = $a.Voulu }; [pscustomobject]@{ Id = $a.Id; Nom = $a.Id; Voulu = $a.Voulu; Ok = $ok; Message = $(if (-not $ok) { 'refus de Windows' }) } } }
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }
    function Read-Etat { if ($script:FauxJeu) { [pscustomobject]@{ MemeDemarrage = $true; Services = @(); Applis = @() } } }
    function Get-ApplisOuvertes { }
    function Get-Taches { }
    function Get-ServicesConcernes { }
    function Read-Batteries { }
    $script:Passages = @(); $vraiPassage = ${function:Show-Passage}
    function Start-Tache { $script:Passages += $args -join ' '; $false }
    $script:Reponse = $true; function Confirm-Choix([string]$Texte) { $script:Question = $Texte; $script:Reponse }
    $script:Ordre = @()

    $jeu = Get-Profil 'Jeu'; $bureau = Get-Profil 'Bureautique'
    $jeu.Souris.Frequence = 8000; $jeu.Ecrans.Liste = @([pscustomobject]@{ Id = 'P'; Titre = 'First screen'; Frequence = 240; Hdr = $true }); $jeu.Alimentation = @{ Ecran = '0' }; $jeu.Reglages.Etats = @{ Bluetooth = 'Desactive' }
    $jeu.Date = $bureau.Date = '2026-12-23T10:00:00'
    $test2 = New-Profil 'Test 2' 'Bureau'; $script:Profils.Liste += $test2; $test2.Date = $jeu.Date
    Update-Etats; Update-Mode; Update-Profils
    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show(); Wait-Fenetre -Secondes 0.3
    foreach ($o in 'Souris', 'Ecrans', 'Alimentation', 'Accueil') { $UI["Onglet$o"].IsChecked = $true }
    $bt = $Rangees.Bluetooth.Reglage.Nom
    $seul = $Rangees.Values | Where-Object { -not (Test-ReglageProfil $_.Reglage) } | Select-Object -First 1   # un réglage qui ne suit pas les profils

    Write-Host "`nLe menu"
    Test-Egal 'le profil actif au départ, rien en bas' "$(Get-Vu) / $(Get-Bas)" 'Bureau : Bureautique / rien'
    $noms = { ($UI.ChoixVue.Items | ForEach-Object { if ($_.Content -is [string]) { "$($_.Content)$(if (-not $_.IsEnabled) { ':' })" } else { ($_.Content.Children | ForEach-Object { $_.Text }) -join '-' } }) -join ', ' }
    Test-Egal 'les profils par mode' (& $noms) 'Mode Bureautique:, actif-Bureautique, Test 2, Mode Jeu:, choisi-Jeu, + Nouveau profil'
    Test-Egal 'lu à voix haute' "$([Windows.Automation.AutomationProperties]::GetName($UI.ChoixVue)) / $([Windows.Automation.AutomationProperties]::GetName($UI.ChoixVue.SelectedItem))" 'Profil affiché / Bureautique, Bureautique, actif'
    $UI.ChoixVue.IsDropDownOpen = $true; Save-Image '1-menu'; $UI.ChoixVue.IsDropDownOpen = $false

    Write-Host "`nVoir un autre profil"
    $UI.OngletBatteries.IsChecked = $true
    Show-Profil 'Jeu'
    Test-Egal 'depuis un onglet sans profil : ouvre Profils' "$($UI.OngletProfils.IsChecked) $(Get-Vu)" 'True Jeu : Jeu (autre)'
    Test-Egal 'rien ne change sur le PC, et c''est dit' "$(Get-Pc) $($script:Ordre.Count) / $(Get-Bas)" '1000 60 False 300 Active 0 / Tu regardes « Jeu », en mode Jeu. Ton PC ne change pas. [Revenir à « Bureautique »] [Utiliser ce profil]'
    $UI.OngletSouris.IsChecked = $true
    Test-Egal 'souris' "$($UI.NombreSouris.Text) $(Get-Actif $UI.FrequencesSouris) $($UI.DetailSouris.Text) $($UI.RetirerSouris.Visibility)" '8000 8000 Hz Dans le profil « Jeu » Visible'
    $UI.OngletEcrans.IsChecked = $true
    $ecran = { param($id) $c = $Cartes[$id]; "$($c.Nombre.Text) $(Get-Actif $c.Frequences) $($c.Hdr.IsChecked) / $($c.Habituelle.Text) / $(if ($c.LienHabituelle.Visibility -eq 'Visible') { $c.LienHabituelle.Content })" }
    Test-Egal 'écran réglé par le profil' (& $ecran P) '240 240 Hz True /  / Retirer de ce profil'
    Test-Egal 'écran qu''il ne règle pas' "$(& $ecran S)" '–   / Pas dans ce profil / '
    Test-Egal 'pas de retour aux fréquences du PC ici' $UI.BoutonHabituel.Visibility 'Collapsed'
    Save-Image '2-ecrans-jeu'
    $UI.OngletAlimentation.IsChecked = $true
    $alim = { ($LignesAlimentation.Ecran, $LignesAlimentation.Veille, $LignesAlimentation.Mode | ForEach-Object { $_.Menus[0].SelectedItem.Content }) -join ', ' }
    Test-Egal 'alimentation' "$(& $alim) / $($LignesAlimentation.Plan.Menus[0].IsEnabled)" 'jamais, Pas dans ce profil, Pas dans ce profil / False'
    $UI.OngletReglages.IsChecked = $true
    $ligne = { param($c) "$($c.Etat.Text) $($c.Bascule.IsChecked) $($c.Bascule.IsEnabled) $($c.Conseil.Visibility) $(if ($c.Retirer) { $c.Retirer.Visibility })".Trim() }
    Test-Egal 'réglage retenu par le profil' (& $ligne $Rangees.Bluetooth) 'Désactivé False True Collapsed Visible'
    Test-Egal 'réglage absent du profil' (& $ligne $Rangees.XboxEnregistrement) 'Pas dans ce profil  True Collapsed'
    Test-Egal 'réglage de tout le PC : montré, pas modifiable' (& $ligne $seul) 'Activé, pour tout le PC True False Collapsed'
    Test-Egal 'origine et « tout activer » : pour le PC seulement' "$($UI.BoutonOrigine.Visibility) $($UI.BoutonTout.Visibility) $($UI.BoutonConseil.Visibility)" 'Collapsed Collapsed Visible'
    Save-Image '3-reglages-jeu'

    Write-Host "`nChanger un autre profil"
    Set-Interrupteur XboxEnregistrement
    Test-Egal 'premier clic : l''ajoute, activé' "$($Rangees.XboxEnregistrement.Etat.Text) / $(Get-Vu)" 'Sera activé / Jeu : Jeu (autre) *'
    Set-Interrupteur XboxEnregistrement
    Test-Egal 'deuxième clic : désactivé' "$($Rangees.XboxEnregistrement.Etat.Text) / $(Get-Bas)" "Sera désactivé / $($Rangees.XboxEnregistrement.Reglage.Nom) : pas réglé → désactivé, dans « Jeu » seulement : ton PC ne change pas. [Annuler] [Appliquer les paramètres]"
    Invoke-Clic $Rangees.Bluetooth.Retirer
    $UI.OngletSouris.IsChecked = $true; Select-Souris 4000
    $UI.OngletEcrans.IsChecked = $true; $Cartes.P.Hdr.IsChecked = $false
    Test-Egal 'tout attend, d''un onglet à l''autre' (Get-Bas) '4 changements, dans « Jeu » seulement : ton PC ne change pas. [Annuler] [Appliquer les paramètres]'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'enregistré dans ce profil' "$($jeu.Souris.Frequence) $($jeu.Ecrans.Liste[0].Frequence) $($jeu.Ecrans.Liste[0].Hdr) $($jeu.Reglages.Etats.XboxEnregistrement) [$($jeu.Reglages.Etats.Bluetooth)]" '4000 240 False Desactive []'
    Test-Egal 'rien n''a bougé sur le PC' "$(Get-Pc) $($script:Ordre.Count)" '1000 60 False 300 Active 0'
    Test-Egal 'dit en bas, sans fenêtre' "$(Get-Bas) $(Get-Fiche)" '4 changements gardés dans « Jeu », pour ton prochain passage en mode Jeu. [Revenir à « Bureautique »] [Utiliser ce profil] fermée'
    Test-Egal 'écrit sur le disque' ((Read-Profils).Liste | Where-Object { $_.Nom -eq 'Jeu' }).Souris.Frequence '4000'
    Invoke-Clic $Cartes.P.LienHabituelle; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'écran retiré du profil' "$($jeu.Ecrans.Liste[0].Frequence) [$($jeu.Ecrans.Liste[0].Hdr)] / $(& $ecran P)" '0 [] / –   / Pas dans ce profil / '
    $Cartes.P.Hdr.IsChecked = $false
    Test-Egal 'HDR absent du profil : le premier clic propose de l''activer' "$($Cartes.P.Hdr.IsChecked) $(Get-Bas)" 'True First screen, HDR : pas réglé → HDR activé, dans « Jeu » seulement : ton PC ne change pas. [Annuler] [Appliquer les paramètres]'
    Invoke-Clic $UI.BoutonAnnuler
    Test-Egal 'annuler' "[$($Cartes.P.Hdr.IsChecked)] $(Get-Vu)" '[] Jeu : Jeu (autre)'
    $UI.OngletAlimentation.IsChecked = $true; Select-Menu $LignesAlimentation.Ecran.Menus[0] 'Pas dans ce profil'; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'durée retirée du profil' $jeu.Alimentation.Count '0'
    $UI.OngletSouris.IsChecked = $true; Invoke-Clic $UI.RetirerSouris
    Test-Egal 'souris retirée' "$($UI.NombreSouris.Text) $(Get-Actif $UI.FrequencesSouris) / $(Get-Bas)" '–  / Souris : 4000 Hz → retiré du profil, dans « Jeu » seulement : ton PC ne change pas. [Annuler] [Appliquer les paramètres]'

    Write-Host "`nUn changement attend"
    Show-Profil 'Test 2'
    Test-Egal 'demandé avant de montrer un autre profil' "$(Get-Fiche) / $($UI.ValiderFiche.Content), $($UI.AutreFiche.Content), $($UI.FermerFiche.Content) / $(Get-Vu)" 'Un changement n''est pas encore appliqué / Souris : 4000 Hz → retiré du profil / Appliquer les paramètres, L''abandonner, Annuler / Jeu : Jeu (autre) *'
    Save-Image '4-attente'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler : rien ne bouge' "$(Get-Vu) $($UI.NombreSouris.Text)" 'Jeu : Jeu (autre) * –'
    Show-Profil 'Test 2'; Invoke-Clic $UI.AutreFiche
    Test-Egal 'abandonner : passe à l''autre' "$(Get-Vu) $($jeu.Souris.Frequence) / $($UI.DetailSouris.Text)" 'Bureau : Test 2 (autre) 4000 / Le profil « Test 2 » n''y touche pas.'
    Select-Souris 8000; Show-Profil 'Bureautique'; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'appliquer : gardé, puis passe à l''autre' "$(Get-Vu) $($test2.Souris.Frequence) $($UI.NombreSouris.Text) $(Get-Pc)" 'Bureau : Bureautique 8000 1000 1000 60 False 300 Active'

    Write-Host "`nLe profil actif : le PC change"
    Select-Souris 4000
    $UI.OngletEcrans.IsChecked = $true; $Cartes.P.Hdr.IsChecked = $true; Select-Hz P 144
    $UI.OngletAlimentation.IsChecked = $true; Select-Menu $LignesAlimentation.Ecran.Menus[0] 'jamais'
    $UI.OngletReglages.IsChecked = $true; Set-Interrupteur Bluetooth; Set-Interrupteur $seul.Reglage.Id
    Test-Egal 'rien avant le bouton' "$(Get-Pc) $($script:Ordre.Count) / $(Get-Bas)" '1000 60 False 300 Active 0 / 6 changements pas encore appliqués. [Annuler] [Appliquer les paramètres]'
    $UI.OngletBatteries.IsChecked = $true
    Test-Egal 'un onglet sans profil n''en parle pas, le point reste' "$(Get-Bas) $(Get-Vu)" 'rien Bureau : Bureautique *'
    $UI.OngletAccueil.IsChecked = $true
    $script:AvecEffets = $true; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'd''abord montré, rien n''est fait' "$($UI.TitreFiche.Text) [$(Get-OngletsFiche)] $($UI.ValiderFiche.Content) / $(Get-Pc) $($script:Ordre.Count)" 'Appliquer ces 6 changements ? [*Réglages 6, Services 1] Appliquer / 1000 60 False 300 Active 0'
    Test-Egal 'dit où dans Windows' $UI.TexteFiche.Text 'Rien n''est encore fait. Dans Windows, ça change 1 service.'
    Test-Egal 'le service, avant et après' (Get-Fiche 'Services') "Appliquer ces 6 changements ? / Service Bluetooth (bthserv) : en marche, manuel → arrêté, désactivé"
    Save-Image '5-avant'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler : rien n''est fait, tout attend encore' "$(Get-Pc) $($script:Ordre.Count) / $(Get-Vu)" '1000 60 False 300 Active 0 / Bureau : Bureautique *'
    $script:AvecEffets = $false; Invoke-Appliquer
    Test-Egal 'une fréquence jamais vue s''essaie' "$(Get-Bas) $($UI.ChoixVue.IsEnabled)" 'Garder 144 Hz sur First screen ? [Revenir à 60 Hz] [Garder 144 Hz] False'
    Invoke-Clic $UI.BoutonGarder; Wait-Libre
    Test-Egal 'tout est fait, dans l''ordre' "$(Get-Pc) $($script:FauxEtats[$seul.Reglage.Id]) / $($script:Ordre -join ', ')" '4000 144 True 0 Desactive Desactive / souris, alimentation, hdr, ecran 144, ecran 144, reglages'
    Test-Egal 'gardé dans le profil, sauf ce qui vaut pour tout le PC' "$($bureau.Souris.Frequence) $($bureau.Ecrans.Liste[0].Frequence) $($bureau.Ecrans.Liste[0].Hdr) $($bureau.Alimentation.Ecran) $($bureau.Reglages.Etats.Bluetooth) [$($bureau.Reglages.Etats[$seul.Reglage.Id])]" '4000 144 True 0 Desactive []'
    Test-Egal 'compte rendu' "$(Get-Fiche) / $($UI.TexteFiche.Text)" "Paramètres appliqués / Souris : 1000 Hz → 4000 Hz | Extinction de l'écran : 5 min → jamais | First screen, HDR : HDR désactivé → HDR activé | First screen : 60 Hz → 144 Hz | $($seul.Reglage.Nom) : activé → désactivé | $bt : activé → désactivé / 6 changements. Gardé dans « Bureautique »."
    Test-Egal 'proposé pour un profil, l''actuel en premier' "$($UI.SauverFiche.Visibility) $(($UI.ListeSauver.Items | ForEach-Object { $_.Content }) -join ', ')" 'Visible Bureautique (actuel), Test 2 (Bureautique), Jeu'
    Save-Image '5-applique'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'puis plus rien n''attend' "$(Get-Vu) $(Get-Bas)" 'Bureau : Bureautique 6 changements appliqués. Gardé dans « Bureautique ». [Sauvegarder dans un profil…]'

    Write-Host "`nQuand ça se passe mal"
    $UI.OngletReglages.IsChecked = $true; $script:Refuse = 'Bluetooth'; Set-Interrupteur Bluetooth; Invoke-Appliquer
    Test-Egal 'refusé : dit, pas gardé, prêt à réessayer' "$($bureau.Reglages.Etats.Bluetooth) $($Rangees.Bluetooth.Etat.Text) / $(Get-Bas)" "Desactive Sera activé / $bt : refus de Windows [Annuler] [Appliquer les paramètres]"
    Set-Interrupteur XboxEnregistrement; Invoke-Appliquer
    Test-Egal 'une partie seulement' "$(Get-Fiche) / $($UI.TexteFiche.Text) / $(Get-Vu)" "Une partie des paramètres est appliquée / $($Rangees.XboxEnregistrement.Reglage.Nom) : activé → désactivé | $bt ! refus de Windows / 1 changement. Gardé dans « Bureautique ». / Bureau : Bureautique *"
    Invoke-Clic $UI.FermerFiche; $script:Refuse = ''; Invoke-Clic $UI.BoutonAnnuler
    $alerte = $Rangees.Bluetooth.Reglage.AlerteActiver; $Rangees.Bluetooth.Reglage.AlerteActiver = 'attention'
    Set-Interrupteur Bluetooth; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'l''avertissement est dans la fenêtre d''avant' "$((Get-Fiche) -like '*! attention') $($script:FauxEtats.Bluetooth)" 'True Desactive'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'avertissement refusé : rien n''est fait, le choix reste' "$($script:FauxEtats.Bluetooth) $($Rangees.Bluetooth.Voulu)" 'Desactive Active'
    $Rangees.Bluetooth.Reglage.AlerteActiver = $alerte; Invoke-Clic $UI.BoutonAnnuler

    Write-Host "`nL'onglet Profils"
    $UI.OngletProfils.IsChecked = $true; Set-Statut ''
    Select-Menu $Colonnes.Bureau.Lignes.Souris.Menu '1000 Hz'
    Test-Egal 'le profil actif changé ici : proposé en bas' "$($script:FausseSouris.Frequence) / $(Get-Bas)" '4000 / « Bureautique » a changé, mais pas encore ton PC. [Appliquer les paramètres]'
    Select-Menu $Colonnes.Bureau.Lignes.Souris.Menu '4000 Hz'
    Test-Egal 'remis comme avant : plus rien à appliquer' (Get-Bas) 'rien'
    Select-Menu $Colonnes.Bureau.Lignes.Souris.Menu '1000 Hz'; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'appliqué' "$($script:FausseSouris.Frequence) $(Get-Fiche)" '1000 Profil « Bureautique » appliqué / Souris : 4000 Hz → 1000 Hz'
    Invoke-Clic $UI.FermerFiche
    Show-Profil 'Test 2'
    Test-Egal 'la colonne montre le profil affiché' "$($Colonnes.Bureau.NomProfil.Text), $(($Colonnes.Bureau.Choix.Children | Where-Object { $_ -is [Windows.Controls.Primitives.ToggleButton] } | ForEach-Object { "$($_.Content)$(if ($_.IsChecked) { '*' })" }) -join ' ') / $($Colonnes.Jeu.NomProfil.Text)" 'Test 2, Bureautique (choisi) Test 2* / Jeu'
    $UI.OngletSouris.IsChecked = $true; Select-Souris 4000; $UI.OngletProfils.IsChecked = $true
    Select-Menu $Colonnes.Bureau.Lignes.Souris.Menu '125 Hz'
    Test-Egal 'un menu remplace le choix qui attendait' "$($test2.Souris.Frequence) $(Get-Vu) / $(Get-Bas)" '125 Bureau : Test 2 (autre) / Enregistré dans « Test 2 ». [Revenir à « Bureautique »] [Utiliser ce profil]'
    Invoke-Clic $UI.BoutonUtiliser
    Test-Egal 'utiliser, même mode : montré avant' "$(Get-Vu) $(Get-Fiche) $($script:FausseSouris.Frequence)" 'Bureau : Test 2 Passer au profil « Test 2 » / Souris : 1000 Hz → 125 Hz 1000'
    Invoke-Clic $UI.ValiderFiche; Invoke-Clic $UI.FermerFiche
    Test-Egal 'puis appliqué' "$($script:FausseSouris.Frequence) $($script:Profils.Choix.Bureau -eq $test2.Id)" '125 True'
    $UI.ChoixVue.SelectedItem = $UI.ChoixVue.Items | Where-Object { $_.Tag -eq '+' }
    Test-Egal 'nouveau profil depuis le menu' "$(Get-Vu) $($Colonnes.Bureau.Saisie.Visibility)" 'Bureau : Test 2 Visible'
    $Colonnes.Bureau.Nom.Text = 'Montage'; Invoke-Clic $Colonnes.Bureau.ValiderNom
    Test-Egal 'créé, choisi, affiché' "$(Get-Vu) / $(& $noms)" 'Bureau : Montage / Mode Bureautique:, Bureautique, Test 2, actif-Montage, Mode Jeu:, choisi-Jeu, + Nouveau profil'

    Write-Host "`nLe mode change"
    $UI.OngletSouris.IsChecked = $true; Select-Souris 1000
    $script:FauxJeu = $true; Update-Mode; Update-Pied
    Test-Egal 'un jeu démarre pendant qu''un changement attend : le profil affiché ne bouge pas' "$(Get-Vu) / $(Get-Bas)" 'Bureau : Montage (autre) * / Souris : 125 Hz → 1000 Hz, dans « Montage » seulement : ton PC ne change pas. [Annuler] [Appliquer les paramètres]'
    Invoke-Clic $UI.BoutonAnnuler; Invoke-Clic $UI.BoutonRetourVue
    Test-Egal 'revenir : le profil du jeu, état du PC' "$(Get-Vu) $($UI.NombreSouris.Text) $(Get-Bas)" 'Jeu : Jeu 125 rien'
    Select-Souris 8000; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'en jeu : la valeur d''avant est retenue pour le retour' "$($script:FausseSouris.Frequence) $($jeu.Souris.Frequence) $($script:Profils.Avant.Souris)" '8000 8000 125'
    $script:FauxJeu = $false; Update-Mode; Update-Pied
    Test-Egal 'sans rien en attente, l''affichage suit le mode' (Get-Vu) 'Bureau : Montage'

    Write-Host "`nSouris absente, fenêtre étroite, fermeture"
    Show-Profil 'Jeu'; $gardee = $script:FausseSouris; $script:FausseSouris = $null; Update-Souris
    Test-Egal 'la fréquence du profil est quand même dite' ($UI.TexteSansSouris.Text -like '*Le profil « Jeu » la règle à 8000 Hz.') 'True'
    $script:FausseSouris = $gardee; Update-Souris; Show-Profil 'Montage'
    $Fenetre.Width = 760; $Fenetre.Height = 600; Wait-Fenetre -Secondes 0.3
    Test-Egal 'étroite : seulement l''icône' "$($UI.TexteVu.Visibility) $($UI.FlecheVu.Visibility) $($UI.IconeBureauVu.Visibility) $($UI.IconeJeuVu.Visibility)" 'Collapsed Collapsed Visible Collapsed'
    Save-Image '6-etroite'
    Select-Souris 4000; $Fenetre.Close()
    Test-Egal 'fermer avec un changement en attente : demandé' "$($Fenetre.IsVisible) $(Get-Fiche)" 'True Un changement n''est pas encore appliqué / Souris : 8000 Hz → 4000 Hz'
    Invoke-Clic $UI.ValiderFiche; Wait-Fenetre { -not $Fenetre.IsVisible } 3
    Test-Egal 'appliqué, puis fermée' "$($Fenetre.IsVisible) $($script:FausseSouris.Frequence) $((Get-Profil 'Montage').Souris.Frequence)" 'False 4000 4000'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    if ($Fenetre.IsVisible) { $script:Occupe = $false; Clear-EnAttente; $Fenetre.Close() }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
