# Vérifie l'onglet Écrans avec de faux écrans : aucune vraie fréquence n'est changée.
#   powershell -File Tests-Ecrans.ps1
#   powershell -File Tests-Ecrans.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorEcrans-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -eq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

function New-FauxEcran([string]$Id, [string]$Nom, [int]$L, [int]$H, [int]$Hz, [int[]]$Liste, [int]$X, [bool]$Principal, [bool]$Hdr) {
    [pscustomobject]@{ Id = $Id; Peripherique = "\\.\$Id"; Nom = $Nom; Largeur = $L; Hauteur = $H; Frequence = $Hz; Frequences = $Liste; Principal = $Principal; X = $X; Y = 0; HdrPossible = $Hdr; Hdr = $false }
}

# Laisse vivre la fenêtre jusqu'à ce que la condition soit vraie.
function Wait-Fenetre([scriptblock]$Condition = { $false }, [double]$Secondes = 5) {
    $limite = [datetime]::Now.AddSeconds($Secondes)
    while ([datetime]::Now -lt $limite) {
        $Fenetre.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 20
    }
}
function Wait-Libre { Wait-Fenetre { -not $script:Occupe } }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }
function Select-Test([string]$Id, [int]$Hz) {
    $bouton = $Cartes[$Id].Frequences.Children | Where-Object { $_.Tag.Frequence -eq $Hz }
    $bouton.IsChecked = -not $bouton.IsChecked
    Wait-Libre
}
function Get-Hz([string]$Id) { ($script:Faux | Where-Object { $_.Id -eq $Id }).Frequence }
function Get-Active([string]$Id) { ($Cartes[$Id].Frequences.Children | Where-Object { $_.IsChecked }).Content }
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
    $Donnees = $Temp
    $FichierEcrans = Join-Path $Temp 'ecrans.json'
    $FichierProfils = Join-Path $Temp 'profils.json'; $script:Profils = Read-Profils
    $DureeEssai = 2

    # Faux écrans, donnés exprès dans le désordre.
    $script:Faux = @(
        New-FauxEcran 'V' 'DELL P2419H' 1080 1920 60 (50, 60, 75) 3440 $false
        New-FauxEcran 'P' 'ASUS PG27AQDP' 2560 1440 144 (60, 100, 120, 144, 165, 180, 200, 240, 360, 420, 480) 0 $true $true
        New-FauxEcran 'U' 'LG UltraWide' 3440 1440 100 (50, 60, 75, 100) -3440 $false
    )
    $script:Appels = @(); $script:Refus = 420; $script:Direct = $null
    function Read-Ecrans { $script:Faux }
    function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives) {
        $script:Appels += "$Peripherique $Frequence $Memoriser"
        $e = $script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }
        $erreur = if (-not $e) { 'écran absent' } elseif ($Frequence -eq $script:Refus) { "refus $Frequence" } else { $e.Frequence = $Frequence; $null }
        [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $erreur }
    }
    function Start-Hdr([string]$Peripherique, [bool]$Actif) {
        $script:Appels += "$Peripherique HDR $Actif"
        if (-not $script:RefusHdr) { ($script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }).Hdr = $Actif }
        [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $script:RefusHdr }
    }
    function Read-Accueil { }   # ni souris ni batteries ici
    function Get-Dessin { ($UI.ListeEcrans.Children | ForEach-Object { $b = $_; ($Cartes.Values | Where-Object { $_.Bloc -eq $b }).Titre }) -join ', ' }
    function Set-FrequenceDirecte([string]$Peripherique, [int]$Frequence) { $script:Direct = "$Peripherique $Frequence" }

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    Wait-Fenetre -Secondes 0.3
    Save-Image '1-reglages'

    Write-Host "`nOuverture de l'onglet"
    Test-Egal 'au démarrage : page Accueil' "$($UI[$Pages.OngletAccueil.Page].Visibility) $($UI.PageEcrans.Visibility) $($UI.Pied.Visibility)" 'Visible Collapsed Collapsed'
    $UI.OngletReglages.IsChecked = $true
    Test-Egal 'page Réglages, avec ses boutons en bas' "$($UI.Defilement.Visibility) $($UI.Pied.Visibility) $($UI.ChoixReglages.Visibility)" 'Visible Visible Visible'
    $UI.OngletEcrans.IsChecked = $true
    Wait-Fenetre -Secondes 0.3
    Test-Egal 'page Écrans affichée' "$($UI.Defilement.Visibility) $($UI.PageEcrans.Visibility) $($UI.ChoixReglages.Visibility)" 'Collapsed Visible Collapsed'
    Test-Egal 'numérotés : le principal d''abord' ($Cartes.Keys -join ' ') 'P U V'
    Test-Egal 'dessinés comme sur le bureau, principal au milieu' "$(Get-Dessin) / $($UI.ListeEcrans.Columns) $($UI.ListeEcrans.FirstColumn)" 'Second screen, First screen, Third screen / 3 0'
    Test-Egal 'titres' (($Cartes.Values | ForEach-Object { $_.Titre }) -join ', ') 'First screen, Second screen, Third screen'
    Test-Egal 'fréquence en cours allumée' "$(Get-Active P) $(Get-Active U) $(Get-Active V)" '144 Hz 100 Hz 60 Hz'
    Test-Egal 'habituelles retenues sur le disque' ((Read-Habituelles).P, (Read-Habituelles).U, (Read-Habituelles).V -join ' ') '144 100 60'
    Test-Egal 'dessin vertical pour l''écran vertical' ($Cartes['V'].Dalle.Height -gt $Cartes['V'].Dalle.Width) $true
    Test-Egal 'rien à remettre' $UI.BoutonHabituel.IsEnabled $false
    Save-Image '2-trois-ecrans'

    Write-Host "`nEssai d'une fréquence"
    Select-Test P 144
    Test-Egal 'recliquer sur la fréquence en cours ne change rien' "$($script:Appels.Count) $(Get-Active P)" '0 144 Hz'
    Select-Test P 420
    Test-Egal 'refus : message, pas d''essai' "$($UI.Statut.Text) $([bool]$script:Essai) $(Get-Active P)" 'refus 420 False 144 Hz'
    Select-Test P 360
    Test-Egal 'essai sans mémoriser' $script:Appels[-1] '\\.\P 360 False'
    Test-Egal 'question posée' $UI.Statut.Text 'Garder 360 Hz sur First screen ?'
    Test-Egal 'boutons de l''essai' "$($UI.ChoixEssai.Visibility) $($UI.BoutonRevenir.Content) $($UI.BoutonGarder.Content)" 'Visible Revenir à 144 Hz Garder 360 Hz'
    Test-Egal 'le reste est bloqué' "$($UI.ModeJeu.IsEnabled) $($UI.ListeEcrans.IsEnabled) $($UI.BoutonHabituel.IsEnabled)" 'False False False'
    Save-Image '3-essai'
    $UI.OngletReglages.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'la question suit sur l''autre onglet' "$($UI.ChoixEssai.Visibility) $($UI.ChoixReglages.Visibility) $($UI.Statut.Text)" 'Visible Collapsed Garder 360 Hz sur First screen ?'
    $UI.OngletEcrans.IsChecked = $true
    Invoke-Clic $UI.BoutonGarder; Wait-Libre
    Test-Egal 'garder : mémorisé' "$($script:Appels[-1]) $(Get-Hz P) $([bool]$script:Essai)" '\\.\P 360 True 360 False'
    Test-Egal 'le Mode Jeu est de nouveau disponible' $UI.ModeJeu.IsEnabled $true
    Test-Egal 'proposé pour un profil' "$($UI.SauverPied.Visibility) $($script:Changements[0].Partie) $($script:Changements[0].Id) $($script:Changements[0].Avant) $($script:Changements[0].Valeur)" 'Visible Frequence P 144 Hz 360'
    Save-Image '4-garde'
    Select-Test U 75
    Invoke-Clic $UI.BoutonRevenir; Wait-Libre
    Test-Egal 'revenir' "$(Get-Hz U) $(Get-Active U) $([bool]$script:Essai)" '100 100 Hz False'
    Select-Test V 75
    Wait-Fenetre { -not $script:Essai } 5
    Test-Egal 'sans réponse : retour automatique' "$(Get-Hz V) $(Get-Active V)" '60 60 Hz'

    Write-Host "`nFréquence habituelle"
    $nombre = $script:Appels.Count
    Select-Test P 144
    Test-Egal 'l''habituelle s''applique sans essai' "$($script:Appels.Count - $nombre) $($script:Appels[-1]) $([bool]$script:Essai)" '1 \\.\P 144 True False'
    foreach ($paire in @('P', 240), @('U', 60), @('V', 50)) { Select-Test $paire[0] $paire[1]; Invoke-Clic $UI.BoutonGarder; Wait-Libre }
    Test-Egal 'texte du bouton' $UI.BoutonHabituel.Content "Remettre l'habituel (100 / 144 / 60 Hz)"
    Invoke-Clic $UI.BoutonHabituel; Wait-Libre
    Test-Egal 'tout remis d''un coup' "$(Get-Hz P) $(Get-Hz U) $(Get-Hz V)" '144 100 60'
    Select-Test P 240; Invoke-Clic $UI.BoutonGarder; Wait-Libre
    Invoke-Clic $Cartes['P'].LienHabituelle
    Test-Egal 'nouvelle habituelle enregistrée' "$((Read-Habituelles).P) $($UI.BoutonHabituel.IsEnabled)" '240 False'
    Set-Content -LiteralPath $FichierEcrans -Value 'abîmé {'
    Test-Egal 'fichier abîmé : on repart de zéro' (Read-Habituelles).Count 0

    Write-Host "`nHDR"
    Test-Egal 'seulement sur l''écran qui le propose' "$($Cartes.P.Hdr.Visibility) $($Cartes.U.Hdr.Visibility) / $($Cartes.U.TexteHdr.Text)" 'Visible Collapsed / Pas de HDR sur cet écran'
    $Cartes.P.Hdr.IsChecked = $true; Wait-Libre
    Test-Egal 'activé' "$($script:Appels[-1]) $($Cartes.P.Hdr.IsChecked) $($UI.Statut.Text)" '\\.\P HDR True True First screen : HDR activé.'
    Test-Egal 'HDR proposé pour un profil' "$($UI.SauverPied.Visibility) $($script:Changements[0].Partie) $($script:Changements[0].Avant) $($script:Changements[0].Valeur)" 'Visible Hdr HDR désactivé True'
    $script:RefusHdr = 'refus de Windows'; $Cartes.P.Hdr.IsChecked = $false; Wait-Libre
    Test-Egal 'refus : l''interrupteur revient' "$($Cartes.P.Hdr.IsChecked) $($UI.Statut.Text)" 'True First screen : refus de Windows'
    $script:RefusHdr = $null

    Write-Host "`nPlace des écrans"
    $tous = $script:Faux; $script:Faux = @($tous | Where-Object { $_.Id -ne 'V' }); Update-Ecrans; Wait-Fenetre -Secondes 0.2
    Test-Egal 'second à gauche : le principal reste au milieu' "$(Get-Dessin) / $($UI.ListeEcrans.Columns) $($UI.ListeEcrans.FirstColumn)" 'Second screen, First screen / 3 0'
    Save-Image '2b-second-a-gauche'
    $script:Faux = @($tous | Where-Object { $_.Id -ne 'U' }); Update-Ecrans; Wait-Fenetre -Secondes 0.2
    Test-Egal 'second à droite' "$(Get-Dessin) / $($UI.ListeEcrans.Columns) $($UI.ListeEcrans.FirstColumn)" 'First screen, Second screen / 3 1'
    $script:Faux = $tous; Update-Ecrans; Wait-Fenetre -Secondes 0.2

    Write-Host "`nÉcrans branchés ou débranchés"
    Select-Test U 75
    $tous = $script:Faux; $script:Faux = @($tous | Where-Object { $_.Id -ne 'U' }); Update-Ecrans
    Test-Egal 'débranché pendant l''essai : carte retirée' ($Cartes.Keys -join ' ') 'P V'
    Invoke-Clic $UI.BoutonRevenir; Wait-Libre
    Test-Egal 'le retour est quand même tenté' "$($script:Appels[-1]) / $($UI.Statut.Text)" '\\.\U 100 False / Retour à 100 Hz impossible : écran absent'
    $script:Faux = @(New-FauxEcran 'N' 'Écran intégré' 1920 1200 165 (60, 165) 0 $true); Update-Ecrans
    Test-Egal 'un seul écran' "$($Cartes.Keys -join ' ') $($UI.ListeEcrans.Columns) $($UI.BoutonHabituel.Content)" "N 1 Remettre l'habituel (165 Hz)"
    Save-Image '5-portable'
    $script:Faux = @(); Update-Ecrans
    Test-Egal 'aucun écran' "$($UI.AucunEcran.Visibility) $($UI.BoutonHabituel.IsEnabled)" 'Visible False'

    Write-Host "`nFermeture pendant un essai"
    $script:Faux = $tous; Update-Ecrans
    Select-Test V 75
    $Fenetre.Close()
    Test-Egal 'l''ancienne fréquence est remise' $script:Direct '\\.\V 60'

    Write-Host "`nVrais écrans de ce PC (lecture seule)"
    Test-Egal 'doublons 59/60 retirés' ([OptiMonor.Affichage]::Nettoyer((50, 59, 60, 143, 144, 240), 240) -join ' ') '50 60 144 240'
    Test-Egal 'la fréquence active est toujours gardée' ([OptiMonor.Affichage]::Nettoyer((50, 59, 60), 59) -join ' ') '50 59 60'
    $reels = @([OptiMonor.Affichage]::Lire())
    Test-Egal 'au moins un écran, un seul principal' "$($reels.Count -ge 1) $(@($reels | Where-Object { $_.Principal }).Count)" 'True 1'
    Test-Egal 'fréquence active dans la liste' @($reels | Where-Object { $_.Frequence -notin $_.Frequences }).Count 0
    foreach ($e in $reels) { Write-Host "       $($e.Nom) $($e.Largeur) x $($e.Hauteur) : $($e.Frequence) Hz parmi $($e.Frequences -join ', ')" }
}
finally {
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
