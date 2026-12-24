# Vérifie les thèmes : lisibilité de chaque couleur, choix enregistrés, logo. Rien n'est lu ni changé dans Windows.
#   powershell -STA -File Tests-Apparence.ps1
#   powershell -STA -File Tests-Apparence.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre dans chaque thème
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorApparence-$PID"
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
    $script:Fond = $null; function Get-ImageFondEcran { $script:Fond }
    $script:Windows = 'Sombre'; function Get-ThemeWindows { $script:Windows }

    Write-Host "`nLisible dans tous les thèmes"
    $lumiere = { param($c) $v = foreach ($x in $c.R, $c.G, $c.B) { $x /= 255; if ($x -le 0.03928) { $x / 12.92 } else { [math]::Pow(($x + 0.055) / 1.055, 2.4) } }; 0.2126 * $v[0] + 0.7152 * $v[1] + 0.0722 * $v[2] }
    $contraste = { param($a, $b) $l = @((& $lumiere ([Windows.Media.ColorConverter]::ConvertFromString($a))), (& $lumiere ([Windows.Media.ColorConverter]::ConvertFromString($b)))) | Sort-Object; ($l[1] + 0.05) / ($l[0] + 0.05) }
    $pires = @{}
    foreach ($clair in $false, $true) { foreach ($d in 'Orange', 'Rouge', 'Aucun') { foreach ($t in 0.0, 0.45, 0.8) {
        $p = Get-Palette $clair $d $t
        # Le pire endroit : au centre d'un halo, à nu, sous un panneau, sous le menu.
        foreach ($h in $p.HaloHaut, $p.HaloBas) {
            $sous = Add-Couleur $p.Fond "$($h.GradientStops[0].Color)"
            foreach ($f in $sous, (Add-Couleur $sous $p.Panneau), (Add-Couleur $sous $p.FondMenu), $p.Flottant) {
                foreach ($c in 'Texte', 'Discret', 'Alerte', 'AccentBureau', 'AccentJeu', 'Charge', 'Moyenne', 'Basse', 'Critique') {
                    $v = & $contraste $p[$c] $f; $cle = "$(if ($clair) { 'clair' } else { 'sombre' }) $c"
                    if (-not $pires[$cle] -or $v -lt $pires[$cle].V) { $pires[$cle] = @{ V = $v; Ou = "$d $t $f" } }
                }
            }
        }
        foreach ($m in 'Bureau', 'Jeu') { $v = & $contraste $p.SurAccent $p["Accent$m"]; $cle = "$(if ($clair) { 'clair' } else { 'sombre' }) bouton $m"; if (-not $pires[$cle] -or $v -lt $pires[$cle].V) { $pires[$cle] = @{ V = $v; Ou = $d } } }
    } } }
    foreach ($cle in $pires.Keys | Sort-Object) {
        # 4,5 pour ce qui se lit ; 3 pour une couleur qui accompagne un texte déjà lisible (jauge, pastille).
        $voulu = if ($cle -match ' (Texte|Discret|Alerte|bouton \w+)$') { 4.5 } else { 3 }
        Test-Egal "$cle ($([math]::Round($pires[$cle].V, 2)) au pire)" $(if ($pires[$cle].V -ge $voulu) { 'lisible' } else { "$([math]::Round($pires[$cle].V, 2)) sur $($pires[$cle].Ou)" }) 'lisible'
    }

    Write-Host "`nAucune couleur oubliée"
    $connues = @((Get-Palette $false Orange 0.45).Keys) + 'Accent'
    Test-Egal 'mêmes couleurs dans les deux thèmes' "$(Compare-Object @((Get-Palette $false Orange 0.45).Keys | Sort-Object) @((Get-Palette $true Orange 0.45).Keys | Sort-Object))" ''
    $textes = Get-ChildItem $PSScriptRoot -File | Where-Object { $_.Name -eq 'Interface.xaml' -or ($_.Extension -eq '.ps1' -and $_.Name -notlike 'Tests*') } | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }
    $xaml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Interface.xaml'))
    $styles = @([regex]::Matches($xaml, 'x:Key="([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
    $citees = $textes | ForEach-Object { [regex]::Matches($_, '\{DynamicResource ([\w-]+)\}') } | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
    Test-Egal "les $($citees.Count) couleurs citées existent" "$($citees | Where-Object { $_ -notin $connues -and $_ -notin $styles })" ''
    # Deux exceptions voulues : le rouge du bouton Fermer, comme dans Windows, et la lueur qui montre un réglage trouvé par la recherche.
    Test-Egal 'pas d''autre couleur en dur dans la fenêtre' "$([regex]::Matches(($xaml -replace '(?s)<!--.*?-->'), '="#[0-9A-Fa-f]{6,8}"') | ForEach-Object Value | Sort-Object -Unique)" '="#00B4FF" ="#C42B1C"'
    $logo = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Lanceur\Logo.cs'))
    Test-Egal 'le même M dans la fenêtre et dans l''icône' ([regex]::Match($xaml, 'x:Key="Signature">([^<]+)<').Groups[1].Value -ceq [regex]::Match($logo, 'Signature = "([^"]+)"').Groups[1].Value) 'True'

    Write-Host "`nChoix enregistrés"
    $lire = { $a = Read-Apparence; "$($a.Theme) $($a.Degrade) $($a.Transparence) $($a.Flou) $($a.FondEcran) $($a.Ouverture)" }
    Test-Egal 'au départ' (& $lire) 'Sombre Orange 45 16 False True'
    foreach ($e in @('abîmé', '{"Theme": "Som', 'Sombre Orange 45 16 False True'), @('valeurs folles', '{"Theme":"Rose","Degrade":3,"Transparence":900,"Flou":"x","FondEcran":"oui","Ouverture":null}', 'Sombre Orange 80 16 False True'), @('en partie', '{"Theme":"Clair","Transparence":-5,"Ouverture":false}', 'Clair Orange 0 16 False False')) {
        Set-Content -LiteralPath $FichierApparence -Value $e[1] -Encoding UTF8
        Test-Egal "fichier $($e[0])" (& $lire) $e[2]
    }
    Get-ChildItem $Temp -Filter 'apparence*' | Remove-Item

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show(); Wait-Fenetre -Secondes 0.2
    $etat = { "$($script:Apparence.Theme) $($script:Apparence.Degrade) $($script:Apparence.Transparence)" }
    $couleur = { param($cle) "$($Fenetre.FindResource($cle).Color)" }
    $menuSombre = & $couleur 'FondMenu'
    Save-Image 'sombre'
    Update-Apparence
    Invoke-Clic $BoutonsApparence['Theme Clair']; Invoke-Clic $BoutonsApparence['Degrade Rouge']; Wait-Fenetre -Secondes 0.1
    Test-Egal 'clair, dégradé rouge : tout de suite' "$(& $etat) $(& $couleur 'Texte') $($Couleurs.Bureau) $($BoutonsApparence['Theme Clair'].IsChecked) $($BoutonsApparence['Theme Sombre'].IsChecked)" 'Clair Rouge 45 #FF1B1D22 #1C67B8 True False'
    Save-Image 'clair'
    Wait-Fenetre { Test-Path $FichierApparence } 3; Remove-Item -LiteralPath $FichierApparence
    $script:ReglagesApparence.Transparence.FindName('Ligne').Value = 80
    Test-Egal 'la transparence se voit en glissant' "$($script:Apparence.Transparence) $((& $couleur 'FondMenu') -ne $menuSombre) $(Test-Path $FichierApparence)" '80 True False'
    Wait-Fenetre { Test-Path $FichierApparence } 3
    Test-Egal '... et s''enregistre à la fin' (& $lire) 'Clair Rouge 80 16 False True'
    Invoke-Clic $BoutonsApparence['Theme Windows']; Test-Egal 'comme Windows, sombre' (& $couleur 'Texte') '#FFF1F2F4'
    $script:Windows = 'Clair'; $Fenetre.GetType().GetMethod('OnActivated', [Reflection.BindingFlags]'Instance, NonPublic').Invoke($Fenetre, @([EventArgs]::Empty))
    Test-Egal 'Windows passe en clair : suivi au retour sur la fenêtre' (& $couleur 'Texte') '#FF1B1D22'

    Write-Host "`nLe fond d'écran"
    $script:ReglagesApparence.FondEcran.Bouton.IsChecked = $true
    Test-Egal 'Windows n''en a pas : c''est dit' "$($script:ReglagesApparence.FondEcran.Detail.Text) $($Fenetre.FindResource('FondEcran').GetType().Name)" 'Windows n''a pas d''image de fond en ce moment. SolidColorBrush'
    $image = { param([byte]$gris) $b = [byte[]]::new(160 * 90 * 4); for ($i = 0; $i -lt $b.Count; $i++) { $b[$i] = if ($i % 4 -eq 3) { 255 } else { $gris } }; [Windows.Media.Imaging.BitmapSource]::Create(160, 90, 96, 96, [Windows.Media.PixelFormats]::Bgra32, $null, $b, 640) }
    $script:Fond = & $image 255; Set-Apparence FondEcran $true
    Test-Egal 'image toute blanche, thème clair : bien visible' $Fenetre.FindResource('FondEcran').Opacity '0.7'
    Invoke-Clic $BoutonsApparence['Theme Sombre']
    Test-Egal 'la même en sombre : presque effacée, le texte reste lisible' ($Fenetre.FindResource('FondEcran').Opacity -lt 0.3) 'True'
    $script:Fond = & $image 0; Set-Apparence FondEcran $true
    Test-Egal 'image toute noire, thème sombre : bien visible' $Fenetre.FindResource('FondEcran').Opacity '0.7'
    foreach ($n in 'noire', 'blanche') { foreach ($clair in $false, $true) {
        $force = Get-ForceFondEcran (& $image $(if ($n -eq 'noire') { 0 } else { 255 })) $clair; $p = Get-Palette $clair Orange 0.8
        $sous = Add-Couleur $p.Fond (Set-Alpha $(if ($n -eq 'noire') { '#000000' } else { '#FFFFFF' }) $force)
        $v = [math]::Min((& $contraste $p.Discret $sous), (& $contraste $p.Discret (Add-Couleur $sous $p.Panneau)))
        Test-Egal "image $n, thème $(if ($clair) { 'clair' } else { 'sombre' }) ($([math]::Round($v, 2)))" $(if ($v -ge 4.5) { 'lisible' } else { "$v" }) 'lisible'
    } }

    Write-Host "`nLe flou et le cadre"
    $rapide = ([Windows.Media.RenderCapability]::Tier -shr 16) -ge 2
    Show-Fiche @{ Titre = 'Essai'; Texte = ''; Lignes = @() }; Wait-Fenetre -Secondes 0.1
    Test-Egal 'flou derrière une petite fenêtre' $(if ($UI.Corps.Effect) { $UI.Corps.Effect.Radius }) $(if ($rapide) { 16 })
    Close-Fiche; Wait-Fenetre -Secondes 0.1; Test-Egal 'plus rien ensuite' "$($UI.Corps.Effect)" ''
    Invoke-Clic $UI.ApparenceDepart; Test-Egal 'réglages de départ' "$(& $etat) $($script:Apparence.FondEcran)" 'Sombre Orange 45 False'
    $Fenetre.Width = $Fenetre.MinWidth; $Fenetre.Height = $Fenetre.MinHeight; Wait-Fenetre -Secondes 0.2
    $visible = { param($e) $p = $e.TransformToAncestor($Fenetre.Content).Transform([Windows.Point]::new(0, 0)); $e.IsVisible -and $p.X -ge 0 -and $p.Y -ge 0 -and $p.X + $e.ActualWidth -le $Fenetre.Content.ActualWidth + 1 -and $p.Y + $e.ActualHeight -le $Fenetre.Content.ActualHeight + 1 }
    Test-Egal "toute petite fenêtre ($($Fenetre.MinWidth) x $($Fenetre.MinHeight)) : l'essentiel reste atteignable" "$(foreach ($n in 'ChoixVue', 'OngletAccueil', 'BoutonApparence', 'BoutonReduire', 'BoutonAgrandir', 'BoutonFermer') { if (-not $UI[$n]) { "$n absent" } elseif (-not (& $visible $UI[$n])) { $n } })" ''
    Save-Image 'petite'

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
