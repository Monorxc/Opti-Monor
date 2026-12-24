# Vérifie les raccourcis du bureau et du menu Démarrer : seuls ceux d'Opti Monor sont touchés, et il n'y en a jamais deux.
# Rien n'est changé sur ce PC : le bureau et le menu Démarrer sont des dossiers temporaires.
#   powershell -STA -File Tests-Liens.ps1
#   powershell -STA -File Tests-Liens.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorLiens-$PID"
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
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre -Secondes 0.05 }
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
    $vraisDossiers = @($PlacesLien.Values | ForEach-Object { $_.Dossier })
    foreach ($place in $PlacesLien.Keys) { $PlacesLien[$place].Dossier = Join-Path $Temp "$place [1]"; [void][IO.Directory]::CreateDirectory($PlacesLien[$place].Dossier) }
    foreach ($f in 'Start-Autorise', 'Invoke-Services', 'Set-Alimentation', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Start-Tache', 'Start-Fond', 'Invoke-Icones', 'Invoke-Changements', 'Start-Logos', 'Stop-AnciensLogos') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Read-Souris { }
    function Read-Batteries { }
    $avant = @($vraisDossiers | ForEach-Object { [IO.Directory]::GetFiles($_, '*.lnk') } | ForEach-Object { "$_ $([IO.File]::GetLastWriteTimeUtc($_).Ticks)" }) -join '|'
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    $bureau = $PlacesLien.Bureau.Dossier; $menu = $PlacesLien.Demarrer.Dossier
    $lier = { param($fichier, $cible) $l = (New-Object -ComObject WScript.Shell).CreateShortcut($fichier); $l.TargetPath = $cible; $l.Save() }
    $cible = { param($fichier) (New-Object -ComObject WScript.Shell).CreateShortcut($fichier).TargetPath }
    $noms = { param($dossier) @([IO.Directory]::GetFiles($dossier) | ForEach-Object { Split-Path $_ -Leaf } | Sort-Object) -join ', ' }
    $basculer = { param($place) $LignesLien[$place].Bascule.IsChecked = -not $LignesLien[$place].Bascule.IsChecked; Wait-Fenetre -Secondes 0.05 }
    $etat = { "$($LignesLien.Bureau.Bascule.IsChecked) $($LignesLien.Demarrer.Bascule.IsChecked)" }
    Test-Egal 'pas encore lus : on ne peut pas cliquer' "$($LignesLien.Bureau.Bascule.IsEnabled) $($LignesLien.Bureau.Ligne.Detail.Text)" 'False Je regarde…'
    # Les vrais, lus à part, sans rien changer.
    $script:LuVrai = $null; Read-Apart Read-Liens { param($lecture) $script:LuVrai = $lecture }; Wait-Fenetre { $script:LuVrai } 30
    Test-Egal 'lecture à part, sur ce PC' "[$($script:LuVrai.Erreur)] $(@(($script:LuVrai.Lu | Select-Object -Last 1).Keys | Sort-Object) -join ',')" '[] Bureau,Demarrer'
    function Read-Apart($Fonction, $Ensuite) { & $Ensuite @{ Lu = $null; Erreur = 'x' } }; Open-Liens; Test-Egal 'Windows ne répond pas : c''est dit' "$($LignesLien.Bureau.Bascule.IsEnabled) $($LignesLien.Bureau.Ligne.Detail.Text)" 'False Windows n''a pas répondu. Rouvre cet onglet pour réessayer.'
    function Read-Apart($Fonction, $Ensuite) { if ($Fonction -eq 'Read-Liens') { & $Ensuite @{ Lu = @(Read-Liens); Erreur = '' } } }

    Write-Host 'Mettre et enlever'
    [IO.File]::WriteAllText("$bureau\Abîmé.lnk", 'pas un raccourci'); & $lier "$bureau\Opti Monor.lnk" "$env:windir\notepad.exe"
    $UI.OngletApplication.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    Test-Egal 'aucun : les deux sont éteints, et cliquables' "$(& $etat) $($LignesLien.Bureau.Bascule.IsEnabled) / $($LignesLien.Bureau.Ligne.Detail.Text)" 'False False True / Pour ouvrir Opti Monor sans passer par son dossier.'
    Save-Image '60-raccourcis'
    & $basculer Bureau
    Test-Egal 'sur le bureau, à côté de celui qui a pris le nom' "$(& $noms $bureau) / $(& $etat) / $($UI.Statut.Text)" 'Abîmé.lnk, Opti Monor (2).lnk, Opti Monor.lnk / True False / Le raccourci est sur ton bureau.'
    Add-Lien $bureau; Test-Egal 'jamais deux' (& $noms $bureau) 'Abîmé.lnk, Opti Monor (2).lnk, Opti Monor.lnk'
    $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$bureau\Opti Monor (2).lnk")
    Test-Egal 'il ouvre celui-ci, depuis son dossier, avec son icône' "$($l.TargetPath -eq $ExeLien) $([IO.File]::Exists($l.TargetPath)) $($l.WorkingDirectory -eq $DossierApplication) $($l.IconLocation -eq "$ExeLien,0")" 'True True True True'
    & $basculer Demarrer; Test-Egal 'dans le menu Démarrer' "$(& $noms $menu) / $(& $etat)" 'Opti Monor.lnk / True True'
    [IO.File]::Move("$menu\Opti Monor.lnk", "$menu\Mon appli.lnk"); Open-Liens; Test-Egal 'renommé à la main : toujours reconnu' (& $etat) 'True True'
    & $basculer Demarrer; Test-Egal 'et enlevé' "[$(& $noms $menu)] $(& $etat) $($UI.Statut.Text)" '[] True False Raccourci enlevé.'
    & $basculer Bureau; Test-Egal 'ceux des autres programmes restent' "$(& $noms $bureau) / $((& $cible "$bureau\Opti Monor.lnk") -like '*\notepad.exe') / $(& $etat)" 'Abîmé.lnk, Opti Monor.lnk / True / False False'

    Write-Host "`nUn dossier déplacé, ou deux copies"
    & $lier "$menu\Jeux.lnk" 'C:\Ancien dossier absent\Opti Monor.exe'; Open-Liens
    Test-Egal 'il ne mène plus nulle part : c''est dit' "$(& $etat) / $($LignesLien.Demarrer.Ligne.Detail.Text)" 'False False / Celui que tu as mène à un ancien dossier. Active-le pour le réparer.'
    & $basculer Demarrer; Test-Egal 'réparé, sans en ajouter un' "$(& $noms $menu) $((& $cible "$menu\Jeux.lnk") -eq $ExeLien) $(& $etat) / $($LignesLien.Demarrer.Ligne.Detail.Text -like 'Pour l''ouvrir en tapant*')" 'Jeux.lnk True False True / True'
    $autre = Join-Path $Temp 'Autre\Opti Monor.exe'; [void][IO.Directory]::CreateDirectory((Split-Path $autre)); [IO.File]::WriteAllText($autre, 'x'); & $lier "$bureau\Autre copie.lnk" $autre; Open-Liens
    Test-Egal 'une autre copie qui existe : ni comptée, ni touchée' "$(& $etat) $(Remove-Liens $bureau)$((& $cible "$bureau\Autre copie.lnk") -eq $autre)" 'False True True'
    $PlacesLien.Bureau.Dossier = Join-Path $Temp 'absent'; & $basculer Bureau
    Test-Egal 'Windows refuse : c''est dit, et l''interrupteur revient' "$($UI.Statut.Text -like 'Windows n''a pas laissé changer ce raccourci : *') $(& $etat)" 'True False True'

    Update-Index; Test-Egal 'trouvé par la recherche' "$(@(Find-Reglages 'raccourci bureau')[0].Titre), $(@(Find-Reglages 'epingler')[0].Titre)" 'Raccourci sur le bureau, Dans le menu Démarrer'
    Test-Egal 'le vrai bureau et le vrai menu n''ont pas bougé' ((@($vraisDossiers | ForEach-Object { [IO.Directory]::GetFiles($_, '*.lnk') } | ForEach-Object { "$_ $([IO.File]::GetLastWriteTimeUtc($_).Ticks)" }) -join '|') -ceq $avant) 'True'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    $script:Occupe = $false; $script:Essai = $null
    if ($Fenetre) { $Fenetre.Close() }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
