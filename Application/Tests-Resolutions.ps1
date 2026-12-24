# Vérifie les résolutions avec de faux écrans et un faux pilote : rien ne change sur les vrais.
#   powershell -File Tests-Resolutions.ps1
#   powershell -File Tests-Resolutions.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorResolutions-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -eq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

function New-FauxEcran([string]$Id, [string]$Nom, [string]$Native, [int]$Hz, $Tailles, [int]$X, [bool]$Principal, [string]$Marque) {
    $l, $h = $Native -split 'x'
    $e = [pscustomobject]@{
        Id = $Id; Peripherique = "\\.\$Id"; Nom = $Nom; Largeur = [int]$l; Hauteur = [int]$h; Frequence = $Hz; Frequences = $Tailles[$Native]; Principal = $Principal; X = $X; Y = 0
        HdrPossible = $false; Hdr = $false; Temporaire = $false; Native = $Native; Marque = $Marque; Resolutions = @()
    }
    $e.Resolutions = @(foreach ($t in $Tailles.Keys) { [pscustomobject]@{ Cle = $t; Frequences = [int[]]$Tailles[$t] } })
    $e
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
function Get-Taille([string]$Id) { $e = $script:Faux | Where-Object { $_.Id -eq $Id }; "$($e.Largeur)x$($e.Hauteur) $($e.Frequence)" }
# Comme un clic dans le menu d'une carte, puis « Appliquer les paramètres ».
function Select-Taille([string]$Id, [string]$Taille) { $m = $Cartes[$Id].Taille; $m.SelectedItem = $m.Items | Where-Object { $_.Tag -eq $Taille }; Wait-Libre }
function Select-Hz([string]$Id, [int]$Hz) { $b = $Cartes[$Id].Frequences.Children | Where-Object { $_.Tag.Frequence -eq $Hz }; $b.IsChecked = -not $b.IsChecked; Wait-Libre }
function Invoke-Appliquer { Invoke-Clic $UI.BoutonAppliquer; Wait-Libre }
function Get-Carte([string]$Id) { "$($Cartes[$Id].Taille.SelectedItem.Content) / $(($Cartes[$Id].Frequences.Children | Where-Object { $_.IsChecked }).Content) / $($Cartes[$Id].Habituelle.Text)" }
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
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }   # jamais le vrai moteur en administrateur
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    function Read-Accueil { }   # ni souris ni batteries ici
    function Update-Souris { }
    $FichierEcrans = Join-Path $Temp 'ecrans.json'
    $FichierProfils = Join-Path $Temp 'profils.json'; $script:Profils = Read-Profils
    $DureeEssai = 2

    $script:Faux = @(
        New-FauxEcran 'P' 'Ecran jeu' '2560x1440' 240 ([ordered]@{ '3840x2160' = 60, 120; '2560x1440' = 60, 120, 240, 500; '1920x1080' = 60, 120, 240; '1280x960' = 60, 75, 143 }) 0 $true 'AMD'
        New-FauxEcran 'S' 'Ecran bureau' '1920x1080' 60 ([ordered]@{ '1920x1080' = 60, 75; '1280x720' = 50, 60 }) -1920 $false 'NVIDIA'
    )
    $script:Appels = @(); $script:Refus = ''; $script:Direct = $null
    function Read-Ecrans { $script:Faux }
    function Start-Frequence([string]$Peripherique, [int]$Frequence, [bool]$Memoriser, [int]$Tentatives, [string]$Taille) {
        $script:Appels += "$Peripherique $Taille $Frequence $Memoriser"
        $e = $script:Faux | Where-Object { $_.Peripherique -eq $Peripherique }
        $erreur = if ($Taille -and $Taille -eq $script:Refus) { "refus de $Taille" }
        if (-not $erreur) {
            if ($Taille) { $e.Largeur, $e.Hauteur = [int[]]($Taille -split 'x'); $e.Frequences = ($e.Resolutions | Where-Object { $_.Cle -eq $Taille }).Frequences }
            $e.Frequence = $Frequence
        }
        [pscustomobject]@{ IsCompleted = $true; IsFaulted = $false; Result = $erreur }
    }
    function Set-FrequenceDirecte([string]$Peripherique, [int]$Frequence, [string]$Taille) { $script:Direct = "$Peripherique $Taille $Frequence" }

    # Le faux pilote : il ajoute et enlève dans la liste du faux écran.
    $script:Pilote = @(); $script:RefusPilote = ''; $script:Muet = $false
    function Get-Edid([string]$Id) { "EDID$Id" }
    function Read-SurMesure([string]$Edid) { foreach ($r in $script:Pilote) { @{ Taille = $r.Cle; Frequence = $r.Frequences[0] } } }
    function Set-SurMesure([string]$Sens, [string]$Edid, [string]$Taille, [int]$Frequence) {
        $script:Appels += "$Sens $Edid $Taille $Frequence"
        if ($script:RefusPilote) { throw $script:RefusPilote }
        if ($Sens -eq 'creer') { $script:Pilote += [pscustomobject]@{ Cle = $Taille; Frequences = [int[]]$Frequence } } else { $script:Pilote = @($script:Pilote | Where-Object { $_.Cle -ne $Taille }) }
        if (-not $script:Muet) { $script:Faux[0].Resolutions = @($script:DuPilote) + $script:Pilote }
    }
    $script:DuPilote = $script:Faux[0].Resolutions
    function Start-Sleep([int]$Milliseconds) { if ($Milliseconds -lt 100) { [Threading.Thread]::Sleep($Milliseconds) } }   # l'attente de Windows, en accéléré

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    $UI.OngletEcrans.IsChecked = $true
    Wait-Fenetre -Secondes 0.3

    Write-Host "`nCalculs"
    Test-Egal 'écriture' "$(Format-Resolution '2560x1440') | $((Split-Resolution '1920x1080') -join '+') | $((Split-Resolution '') -join '+') | $((Split-Resolution 'n''importe') -join '+')" '2560 × 1440 | 1920+1080 | 0+0 | 0+0'
    Test-Egal 'fréquence la plus proche, la plus haute à égalité' "$(Get-FrequenceVoisine (60, 120, 240) 240) $(Get-FrequenceVoisine (60, 75, 144) 240) $(Get-FrequenceVoisine (60, 120) 90) $(Get-FrequenceVoisine (, 60) 500)" '240 144 120 60'
    Test-Egal 'écran sans identité : pas d''EDID' "[$(& (Get-Command Split-Resolution) '99x1')]" '[0 0]'

    Write-Host "`nMenu d'une carte"
    Test-Egal 'celle de la dalle d''abord, les plus grandes à la fin' (($Cartes.P.Taille.Items | ForEach-Object { $_.Content }) -join ' | ') '2560 × 1440 (native) | 1920 × 1080 | 1280 × 960 | 3840 × 2160 (réduite) | Sur mesure…'
    Test-Egal 'au départ' "$(Get-Carte P) / $($Cartes.P.Resolution.Text) / $($UI.Pied.Visibility)" '2560 × 1440 (native) / 240 Hz / Fréquence habituelle / Écran principal / Collapsed'
    Save-Image '1-depart'
    Select-Taille P '1920x1080'
    Test-Egal 'un choix prépare seulement' "$($script:Appels.Count) $(Get-Carte P) / $($UI.TexteAttente.Text)" '0 1920 × 1080 / 240 Hz / Encore en 2560 × 1440, 240 Hz pour l''instant / First screen, résolution : 2560 × 1440 → 1920 × 1080.'
    Test-Egal 'les fréquences sont celles de cette résolution' (($Cartes.P.Frequences.Children | ForEach-Object { $_.Content }) -join ' ') '60 Hz 120 Hz 240 Hz'
    Save-Image '2-choisie'
    Select-Taille P '1280x960'
    Test-Egal 'la fréquence n''y existe pas : la plus proche la remplace' "$(Get-Carte P) / $($UI.TexteAttente.Text)" '1280 × 960 / 143 Hz / Encore en 2560 × 1440, 240 Hz pour l''instant / 2 changements pas encore appliqués.'
    Select-Taille P '2560x1440'
    Test-Egal 'revenir au départ annule tout, la fréquence aussi' "$($ChoixEnAttente.Count) $(Get-Carte P) / $($UI.Pied.Visibility)" '0 2560 × 1440 (native) / 240 Hz / Fréquence habituelle / Collapsed'
    Select-Hz P 120; Select-Taille P '1920x1080'
    Test-Egal 'une fréquence choisie avant est gardée' (Get-Carte P) '1920 × 1080 / 120 Hz / Encore en 2560 × 1440, 240 Hz pour l''instant'
    Select-Taille P '1280x960'; Select-Hz P 60; Select-Hz P 60
    Test-Egal 'désélectionner une fréquence : la plus proche revient' (Get-Carte P) '1280 × 960 / 143 Hz / Encore en 2560 × 1440, 240 Hz pour l''instant'
    Invoke-Clic $UI.BoutonAnnuler

    Write-Host "`nEssai de 15 secondes"
    Select-Taille P '1920x1080'; Invoke-Appliquer
    Test-Egal 'essai sans mémoriser, en une fois' "$($script:Appels -join ' | ') / $(Get-Taille P)" '\\.\P 1920x1080 240 False / 1920x1080 240'
    Test-Egal 'question et boutons' "$($UI.Statut.Text) / $($UI.BoutonRevenir.Content) / $($UI.BoutonGarder.Content)" 'Garder 1920 × 1080, 240 Hz sur First screen ? / Revenir à 2560 × 1440, 240 Hz / Garder 1920 × 1080, 240 Hz'
    Save-Image '3-essai'
    Wait-Fenetre { -not $script:Essai -and -not $script:Passage } 5
    Test-Egal 'sans réponse : tout revient' "$(Get-Taille P) / $($script:Appels[-1]) / $($UI.Statut.Text) / $(@((Get-ProfilActif).Ecrans.Liste).Count)" '2560x1440 240 / \\.\P 2560x1440 240 False / First screen, résolution : retour à 2560 × 1440, 240 Hz. / 0'
    Select-Taille P '1920x1080'; Invoke-Appliquer; $script:Refus = '1920x1080'; Invoke-Clic $UI.BoutonGarder; Wait-Fenetre { -not $script:Essai -and -not $script:Passage } 5; $script:Refus = ''
    Test-Egal '« Garder » refusé par Windows : retour, et c''est dit' "$(Get-Taille P) / $($UI.Statut.Text) / $(@((Get-ProfilActif).Ecrans.Liste).Count)" '2560x1440 240 / First screen, résolution : refus de 1920x1080, retour à 2560 × 1440, 240 Hz. / 0'
    # La fenêtre dans une résolution de 800 × 600 : la question et ses deux boutons doivent rester en vue.
    $avant = $Fenetre.Width, $Fenetre.Height, $Fenetre.MinHeight
    Select-Taille P '1280x960'; Invoke-Appliquer; $Fenetre.MinHeight = 552; $Fenetre.Width = 800; $Fenetre.Height = 552; Wait-Fenetre -Secondes 0.2
    $dehors = @(foreach ($n in 'BoutonRevenir', 'BoutonGarder', 'Decompte', 'Statut') { $e = $UI[$n]; $p = $e.TransformToAncestor($Fenetre.Content).Transform([Windows.Point]::new(0, 0)); if (-not $e.IsVisible -or $p.X -lt 0 -or $p.X + $e.ActualWidth -gt $Fenetre.Content.ActualWidth + 1 -or $p.Y + $e.ActualHeight -gt $Fenetre.Content.ActualHeight + 1) { $n } })
    Test-Egal 'toute petite fenêtre : la question reste entière' "$($dehors -join ' ')" ''
    Save-Image '3-essai-petit'
    $Fenetre.Width, $Fenetre.Height, $Fenetre.MinHeight = $avant
    Invoke-Clic $UI.BoutonRevenir; Wait-Fenetre { -not $script:Essai -and -not $script:Passage } 5
    Select-Taille P '1280x960'; Invoke-Appliquer; Invoke-Clic $UI.BoutonGarder; Wait-Libre
    Test-Egal 'garder : mémorisé, résolution et fréquence' "$($script:Appels[-1]) / $(Get-Taille P) / $($UI.TitreFiche.Text) / $(($UI.LignesFiche.Children | ForEach-Object { "$($_.FindName('Nom').Text) $($_.FindName('Avant').Text) $($_.FindName('Apres').Text)" }) -join ', ')" '\\.\P 1280x960 143 True / 1280x960 143 / Paramètres appliqués / First screen, résolution 2560 × 1440 1280 × 960, First screen 240 Hz 143 Hz'
    Save-Image '4-bilan'
    Close-Fiche
    Test-Egal 'gardé dans le profil' "$((Get-ProfilActif).Ecrans.Liste.Resolution) $((Get-ProfilActif).Ecrans.Liste.Frequence)" '1280x960 143'
    Test-Egal 'relu depuis le disque' ((Read-Profils).Liste.Ecrans.Liste.Resolution -join ' ') '1280x960'
    Test-Egal 'la fréquence habituelle n''existe pas ici : rien à remettre' $UI.BoutonHabituel.IsEnabled 'False'
    Test-Egal 'le dessin garde la forme de l''écran' ([math]::Round($Cartes.P.Dalle.Width / $Cartes.P.Dalle.Height, 2)) ([math]::Round(16 / 9, 2))
    $nombre = $script:Appels.Count
    Select-Taille P '2560x1440'; Invoke-Appliquer
    Test-Egal 'retour à la dalle : la fréquence proche suit, avec un essai' "$($script:Appels.Count - $nombre) $($script:Appels[-1]) $([bool]$script:Essai)" '1 \\.\P 2560x1440 120 False True'
    Invoke-Clic $UI.BoutonGarder; Wait-Libre; Close-Fiche
    Select-Hz P 240; Invoke-Appliquer
    Test-Egal 'l''habituelle, sans essai' "$($script:Appels[-1]) $([bool]$script:Essai) $(Get-Taille P)" '\\.\P  240 True False 2560x1440 240'
    $script:Refus = '1920x1080'; Select-Taille P '1920x1080'; Invoke-Appliquer; $script:Refus = ''
    Test-Egal 'refus : message, rien ne bouge' "$($UI.Statut.Text) / $(Get-Taille P) / $([bool]$script:Essai) / $((Get-ProfilActif).Ecrans.Liste.Resolution)" 'First screen, résolution : refus de 1920x1080 / 2560x1440 240 / False / 2560x1440'

    Write-Host "`nDans les profils"
    $bureau = Get-ProfilActif; $jeu = Get-ProfilsMode Jeu | Select-Object -First 1
    Set-Vue $jeu.Id
    Test-Egal 'un profil qui ne la règle pas' "$(Get-Carte P) / $($Cartes.P.Taille.Items[0].Content) / $($Cartes.P.Taille.Items[-1].Content)" 'Résolution : pas réglée /  / Pas dans ce profil / Résolution : pas réglée / 3840 × 2160 (réduite)'
    Select-Taille P '1280x960'
    Test-Egal 'choisie pour lui seul' "$(Get-Carte P) / $($UI.TexteAttente.Text)" "1280 × 960 /  / Pas dans ce profil / First screen, résolution : pas réglé → 1280 × 960, dans « $($jeu.Nom) » seulement : ton PC ne change pas."
    $nombre = $script:Appels.Count; Invoke-Appliquer
    Test-Egal 'gardée, sans toucher à l''écran' "$($script:Appels.Count - $nombre) $($jeu.Ecrans.Liste.Resolution) [$($jeu.Ecrans.Liste.Frequence)]" '0 1280x960 [0]'
    Test-Egal 'dans le résumé du profil' (Format-ResumeProfil $jeu) 'Règle : First screen 1280 × 960.'
    Set-Vue $bureau.Id
    Test-Egal 'ce qu''il changerait' ((Get-Apercu $jeu | ForEach-Object { "$($_.Nom) $($_.Avant) $($_.Apres)" }) -join ', ') 'First screen, résolution 2560 × 1440 1280 × 960'
    $bureau.Ecrans.Liste = @()   # rien dans Bureautique : c'est la valeur d'avant le jeu qui doit revenir
    Start-Profil $jeu ''; Wait-Libre; Wait-Fenetre { -not $script:Passage } 5
    Test-Egal 'mode Jeu : appliquée sans essai, avec la fréquence la plus proche' "$($script:Appels[-1]) / $(Get-Taille P)" '\\.\P 1280x960 143 True / 1280x960 143'
    Test-Egal 'la valeur d''avant est retenue' "$($script:Profils.Avant.Resolutions.P) $($script:Profils.Avant.Ecrans.P) $((Read-Profils).Avant.Resolutions.P)" '2560x1440 240 2560x1440'
    Start-Profil $bureau ''; Wait-Libre; Wait-Fenetre { -not $script:Passage } 5
    Test-Egal 'retour en Bureautique : tout est remis' "$($script:Appels[-1]) / $(Get-Taille P) / $($script:Profils.Avant.Resolutions.Count) $($script:Profils.Avant.Ecrans.Count)" '\\.\P 2560x1440 240 True / 2560x1440 240 / 0 0'
    Save-DansProfil $bureau
    Test-Egal 'enregistrer l''état du PC : la résolution de la dalle n''est pas retenue' "[$($bureau.Ecrans.Liste.Resolution -join '')] $($bureau.Ecrans.Liste.Frequence -join ' ')" '[] 240 60'
    $jeu.Ecrans.Liste[0].Resolution = '999x777'
    Start-Profil $jeu ''; Wait-Libre; Wait-Fenetre { -not $script:Passage } 5
    Test-Egal 'résolution disparue : c''est dit, l''écran ne bouge pas' "$(Get-Taille P) / $(($UI.LignesFiche.Children | ForEach-Object { "$($_.FindName('Nom').Text) : $($_.FindName('Souci').Text)" }) -join ', ')" '2560x1440 240 / First screen, résolution : 999 × 777 n''est plus proposé par cet écran.'
    Close-Fiche; $jeu.Ecrans.Liste = @()
    $ligne = $Colonnes.Jeu.Lignes['Ecran P']
    $UI.OngletProfils.IsChecked = $true; Wait-Fenetre -Secondes 0.3
    $ligne = $Colonnes.Jeu.Lignes['Ecran P']
    $ligne.Taille.SelectedItem = $ligne.Taille.Items | Where-Object { $_.Tag -eq '1280x960' }; Wait-Libre
    Test-Egal 'menu de l''onglet Profils : enregistrée, et les fréquences suivent' "$($jeu.Ecrans.Liste.Resolution) / $(($Colonnes.Jeu.Lignes['Ecran P'].Menu.Items | ForEach-Object { $_.Content }) -join ' ')" '1280x960 / Ne pas changer 60 Hz 75 Hz 143 Hz'
    Save-Image '5-profils'
    $UI.OngletEcrans.IsChecked = $true

    Write-Host "`nSur mesure"
    $script:Appels = @()
    Select-Taille P '+'
    Test-Egal 'la fenêtre s''ouvre, le menu ne bouge pas' "$($UI.Fiche.Visibility) $($UI.TitreFiche.Text) / $(Get-Carte P)" 'Visible Résolution sur mesure, First screen / 2560 × 1440 (native) / 240 Hz / Fréquence habituelle'
    Test-Egal 'champs déjà remplis' (($script:SurMesure.Saisies | ForEach-Object { $_.Text }) -join ' ') '2560 1440 200'
    Save-Image '6-sur-mesure'
    $saisir = { param($l, $h, $hz) $script:SurMesure.Saisies[0].Text = "$l"; $script:SurMesure.Saisies[1].Text = "$h"; $script:SurMesure.Saisies[2].Text = "$hz"; Close-Fiche Valider; Wait-Libre; "$($UI.Fiche.Visibility) $($UI.LignesFiche.Children[2].FindName('Souci').Text)" }
    Test-Egal 'pas un nombre' (& $saisir 'abc' 1080 60) 'Visible Écris trois nombres, par exemple 1720, 1080 et 144.'
    Test-Egal 'ce qui était écrit est gardé' $script:SurMesure.Saisies[0].Text 'abc'
    Test-Egal 'plus grand que l''écran' (& $saisir 2600 1080 60) 'Visible Ton écran a 2560 × 1440 points : pas plus.'
    Test-Egal 'trop petit' (& $saisir 640 480 60) 'Visible Au moins 800 × 600, sinon Windows devient inutilisable.'
    Test-Egal 'impair' (& $saisir 1721 1080 60) 'Visible La largeur et la hauteur doivent être des nombres pairs.'
    Test-Egal 'fréquence impossible' (& $saisir 1720 1080 900) 'Visible La fréquence va de 24 à 500 Hz sur cet écran.'
    Test-Egal 'rien n''est encore demandé au pilote' $script:Appels.Count 0
    $script:RefusPilote = 'Le pilote AMD refuse.'
    Test-Egal 'refus du pilote : la raison, et une piste' (& $saisir 1720 1080 240) 'Visible Le pilote AMD refuse. Essaie une fréquence plus basse : le pilote AMD s''arrête parfois à 200 Hz.'
    Save-Image '7-refus'
    $script:RefusPilote = ''
    [void](& $saisir 1720 1080 200)
    Test-Egal 'ajoutée, prête à être essayée' "$($script:Appels[-1]) / $($UI.Fiche.Visibility) / $(Get-Carte P) / $($UI.Statut.Text)" 'creer EDIDP 1720x1080 200 / Collapsed / 1720 × 1080 / 200 Hz / Encore en 2560 × 1440, 240 Hz pour l''instant / 1720 × 1080, 200 Hz est ajoutée. « Appliquer les paramètres » l''essaie 15 secondes.'
    Save-Image '8-ajoutee'
    Invoke-Appliquer; Invoke-Clic $UI.BoutonGarder; Wait-Libre; Close-Fiche
    Test-Egal 'essayée puis gardée' (Get-Taille P) '1720x1080 200'
    Select-Taille P '+'
    Test-Egal 'utilisée : pas de bouton Enlever' "$(($UI.LignesFiche.Children | Select-Object -Last 1).FindName('Nom').Text) / $(($UI.LignesFiche.Children | Select-Object -Last 1).FindName('Detail').Text)" '1720 × 1080, 200 Hz / Utilisée en ce moment : choisis-en une autre avant de l''enlever.'
    Close-Fiche
    Select-Taille P '2560x1440'; Invoke-Appliquer; if ($script:Essai) { Invoke-Clic $UI.BoutonGarder; Wait-Libre }; Close-Fiche
    Select-Taille P '+'
    Save-Image '9-enlever'
    Invoke-Clic ($UI.LignesFiche.Children | Select-Object -Last 1).FindName('Droite').Children[0]; Wait-Libre
    Test-Egal 'enlevée' "$($script:Appels[-1]) / $($UI.Statut.Text) / $(@($Cartes.P.Taille.Items | Where-Object { $_.Tag -eq '1720x1080' }).Count)" 'enlever EDIDP 1720x1080 200 / First screen : 1720 × 1080, 200 Hz est enlevée. / 0'
    $nombre = $script:Appels.Count; Select-Taille P '+'; [void](& $saisir 1920 1080 120)
    Test-Egal 'elle existe déjà : seulement choisie' "$($script:Appels.Count - $nombre) $($UI.Statut.Text) $(Get-Carte P)" '0 1920 × 1080, 120 Hz existe déjà. « Appliquer les paramètres » l''essaie 15 secondes. 1920 × 1080 / 120 Hz / Encore en 2560 × 1440, 200 Hz pour l''instant'.Replace('200', "$(($script:Faux[0]).Frequence)")
    Invoke-Clic $UI.BoutonAnnuler
    $script:Muet = $true; Select-Taille P '+'; [void](& $saisir 1600 1024 60); $script:Muet = $false
    Test-Egal 'Windows ne suit pas : c''est dit' "$($UI.Statut.Text) $($ChoixEnAttente.Count)" '1600 × 1024, 60 Hz est dans le pilote, mais Windows ne la propose pas encore. Redémarre le PC si elle n''apparaît pas dans le menu. 0'
    Select-Taille S '+'
    Test-Egal 'écran sur une carte NVIDIA : où aller' "$($UI.TitreFiche.Text) / $($UI.TexteFiche.Text -like '*carte NVIDIA*Personnaliser*')" 'Résolution sur mesure, Second screen / True'
    Save-Image '10-nvidia'
    Close-Fiche

    Write-Host "`nFermeture pendant un essai"
    Select-Taille S '1280x720'; Invoke-Appliquer
    $Fenetre.Close()
    Test-Egal 'l''ancienne résolution est remise' $script:Direct '\\.\S 1920x1080 60'

    Write-Host "`nVrais écrans de ce PC (lecture seule)"
    $reels = @([OptiMonor.Affichage]::Lire())
    Test-Egal 'la résolution en cours est dans la liste, avec ses fréquences' @($reels | Where-Object { $e = $_; $r = $e.Resolutions | Where-Object { $_.Cle -eq "$($e.Largeur)x$($e.Hauteur)" }; "$($r.Frequences)" -ne "$($e.Frequences)" }).Count 0
    Test-Egal 'Windows accepterait la résolution en cours, pas une inventée' (($reels | ForEach-Object { "$([OptiMonor.Affichage]::Accepte($_.Peripherique, $_.Largeur, $_.Hauteur, $_.Frequence)) $([OptiMonor.Affichage]::Accepte($_.Peripherique, 1234, 890, 60))" } | Select-Object -Unique) -join ', ') 'True False'
    . (Join-Path $PSScriptRoot 'Resolutions.ps1')
    foreach ($e in $reels) { Write-Host "       $($e.Nom) : $($e.Marque), native $($e.Native), $($e.Resolutions.Count) résolutions, identité de $((Get-Edid $e.Id).Length / 2) octets" }
}
finally {
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
