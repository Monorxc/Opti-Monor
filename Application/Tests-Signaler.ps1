# Vérifie l'onglet « Opti Monor » : le message pour signaler un problème ne contient rien de personnel, et rien ne part tout seul.
# Ni le presse-papiers, ni le navigateur, ni le vrai dossier de l'application ne sont touchés.
#   powershell -STA -File Tests-Signaler.ps1
#   powershell -STA -File Tests-Signaler.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorSignaler-$PID"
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
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services', 'Set-Alimentation', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Start-Tache', 'Start-Fond') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    function Read-Souris { }
    function Read-Batteries { }
    $script:PagesOuvertes = @(); $script:Copie = $null; $script:Refuse = $false
    function Open-Page([string]$Adresse) { $script:PagesOuvertes += $Adresse }
    function Set-PressePapiers([string]$Texte) { if ($script:Refuse) { throw 'occupé' }; $script:Copie = $Texte }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()

    Write-Host 'Rien de personnel'
    $cacher = { param($t, $compte = 'Marie', $machine = 'DESKTOP-4KQ2', $dossier = 'D:\Jeux de Marie\MODE JEU', $profil = 'C:\Users\Marie') Hide-Personnel $t $compte $machine $dossier $profil }
    Test-Egal 'le dossier de l''application' (& $cacher 'à <ScriptBlock>, D:\Jeux de Marie\MODE JEU\Application\Vue.ps1 : ligne 12') 'à <ScriptBlock>, [Opti Monor]\Application\Vue.ps1 : ligne 12'
    Test-Egal 'le dossier de la personne, dans les deux sens' (& $cacher 'c:\users\marie\AppData\x.txt et C:/Users/Marie/x') 'C:\Users\(nom)\AppData\x.txt et C:\Users\(nom)/x'
    Test-Egal 'un autre compte, un nom avec un espace' (& $cacher 'Accès refusé : "C:\Users\Jean Paul\Desktop\a.txt", C:\\Users\\LEA~1\\b') 'Accès refusé : "C:\Users\(nom)\Desktop\a.txt", C:\\Users\\(nom)\\b'
    Test-Egal 'les dossiers communs restent' (& $cacher 'C:\Users\Public\Desktop\Jeu.lnk C:\Windows\System32') 'C:\Users\Public\Desktop\Jeu.lnk C:\Windows\System32'
    Test-Egal 'OneDrive d''une entreprise' (& $cacher 'C:\Users\Marie\OneDrive - Banque Machin\x') 'C:\Users\(nom)\OneDrive\x'
    Test-Egal 'le nom et le PC, mot entier seulement' (& $cacher 'DESKTOP-4KQ2\marie : Mariette, MARIE.') '(PC)\(nom) : Mariette, (nom).'
    Test-Egal 'un nom de deux lettres ne touche pas aux phrases' (& $cacher 'La TV est lente, C:\Users\TV\x' 'TV' 'TV' 'D:\Outils' 'C:\Users\TV') 'La TV est lente, C:\Users\(nom)\x'
    Test-Egal 'adresses, comptes, numéros de série' (& $cacher 'a.b+c@mail.example.fr S-1-5-21-1-2-3-1001 0C:1A:2b:3C:4d:5E USB\VID_046D&PID_C547\8&2F1A HID#VID_3285&PID_0A75#9&3b&0') '(adresse e-mail) (compte) (adresse) USB\VID_046D&PID_C547\(numéro) HID#VID_3285&PID_0A75#(numéro)'
    Test-Egal 'versions et heures intactes' (& $cacher '32.0.21030.2001, 24/12/2026 13:57:05, 2560 × 1440, S-1-5-18') '32.0.21030.2001, 24/12/2026 13:57:05, 2560 × 1440, S-1-5-18'
    Test-Egal 'texte vide' "[$(& $cacher '')]" '[]'

    Write-Host "`nLes erreurs notées"
    Test-Egal 'aucun fichier' @(Read-Erreurs).Count 0
    [IO.File]::WriteAllText($FichierErreurs, "22/12/2026 10:00:00`r`nVieille`r`nà A, C:\Users\Marie\a.ps1 : ligne 1`r`nà B`r`n`r`n23/12/2026 11:00:00`r`nSouvent`r`nà C`r`n`r`n24/12/2026 12:00:00`r`nSouvent`r`nà C`r`n`r`n24/12/2026 12:30:00`r`nSans trace`r`n`r`n`r`n")
    Test-Egal 'la plus récente d''abord, les répétées une seule fois' (@(Read-Erreurs | ForEach-Object { "$($_.Date) x$($_.Fois) $($_.Texte -replace "`n", ' | ')" }) -join ' // ') '24/12/2026 12:30:00 x1 Sans trace // 24/12/2026 12:00:00 x2 Souvent | à C // 22/12/2026 10:00:00 x1 Vieille | à A, C:\Users\Marie\a.ps1 : ligne 1 | à B'
    # Le fichier tel que l'application l'écrit vraiment.
    $vrai = $DossierScripts; $DossierScripts = Join-Path $Temp 'vrai'; $FichierAvant = $FichierErreurs; $FichierErreurs = Join-Path $DossierScripts 'Donnees\erreurs.txt'
    $fil = [Threading.Thread]::CurrentThread; $culture = $fil.CurrentCulture; $autre = $culture.Clone(); $autre.DateTimeFormat.TimeSeparator = 'h'; $autre.DateTimeFormat.DateSeparator = '.'; $fil.CurrentCulture = $autre   # l'heure réglée à la façon « 22h15 » dans Windows
    try { throw 'une panne' } catch { Write-Erreur $_; Write-Erreur $_ }
    $fil.CurrentCulture = $culture
    $DossierScripts = $vrai
    $luVrai = @(Read-Erreurs)
    Test-Egal 'comme Write-Erreur les écrit' "$($luVrai.Count) $($luVrai[0].Fois) $($luVrai[0].Texte -like "une panne`n*Tests-Signaler.ps1*")" '1 2 True'
    $FichierErreurs = $FichierAvant

    Write-Host "`nCe que Windows a noté"
    $faux = { param($source, $valeurs) [pscustomobject]@{ TimeCreated = [datetime]'2026-12-24T13:57:05'; ProviderName = $source; Properties = @($valeurs | ForEach-Object { @{ Value = $_ } }) } }
    $script:Journal = @(
        & $faux 'Application Error' 'Jeu.exe', '1.0', 'x', 'jeu.dll', '1.0', 'x', 'c0000005'
        & $faux 'Application Error' 'Batteries.exe', '1.10.0.0', 'x', 'KERNELBASE.dll', '10.0', 'x', 'e0434352'
        & $faux 'Application Error' 'explorer.exe', '10.0.1', 'x', 'TrayCompact.dll', '1.7', 'x', 'c0000005'
        & $faux 'Application Hang' 'Opti Monor.exe', '1.10.0.0'
        & $faux '.NET Runtime' "Application : Opti Monor.exe`nFramework Version : v4.0.30319`nException Info: System.IO.IOException`n   at A.B()"
        & $faux '.NET Runtime' "Application : Autre.exe`nException Info: System.Exception")
    function Get-WinEvent { $script:Journal }
    Test-Egal 'seulement nos programmes et l''explorateur' (@(Read-Plantages | ForEach-Object { $_.Texte -replace "`n", ' | ' }) -join ' // ') 'Batteries.exe 1.10.0.0 s''est arrêté : KERNELBASE.dll 10.0, code e0434352 // explorer.exe 10.0.1 s''est arrêté : TrayCompact.dll 1.7, code c0000005 // Opti Monor.exe 1.10.0.0 ne répondait plus // Application : Opti Monor.exe | Framework Version : v4.0.30319 | Exception Info: System.IO.IOException |    at A.B()'
    $script:Journal = @(& $faux '.NET Runtime' "Anwendung: Batteries.exe`r`nFrameworkversion: v4.0.30319`r`nAusnahmeinformationen: System.IO.IOException")
    Test-Egal 'dans une autre langue' ((Read-Plantages).Texte -replace "`n", ' | ') 'Anwendung: Batteries.exe | Frameworkversion: v4.0.30319 | Ausnahmeinformationen: System.IO.IOException'
    function Get-WinEvent { throw 'aucun événement' }
    Test-Egal 'journal vide' @(Read-Plantages).Count 0
    Remove-Item function:Get-WinEvent
    Test-Egal 'le vrai journal se lit' $(try { $null = @(Read-Plantages); 'oui' } catch { "$_" }) 'oui'

    Write-Host "`nLe message"
    $UI.OngletApplication.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    Test-Egal 'l''onglet s''ouvre' "$($UI.PageApplication.Visibility) $($LignesApplication.Version.Titre.Text)" "Visible Version $(Get-VersionOptiMonor)"
    Save-Image '30-application'
    [IO.File]::WriteAllText($FichierEssaiRig, "RIG 800`r`nrecepteur USB\VID_3285&PID_0A75\ABC123")
    $script:Journal = @(& $faux 'Application Hang' 'Opti Monor.exe', '1.10.0.0'); function Get-WinEvent { $script:Journal }
    Invoke-Clic $LignesApplication.Souci.Droite.Children[0]
    $rapport = $script:Message.Rapport.Text
    Test-Egal 'la fenêtre s''ouvre' "$($UI.Fiche.Visibility) $($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($UI.AutreFiche.Content)" 'Visible Signaler un problème / Copier et ouvrir GitHub / Copier'
    Test-Egal 'chaque partie y est' (@([regex]::Matches($rapport, '(?m)^\[(.+)\]\r$') | ForEach-Object { $_.Groups[1].Value }) -join ', ') 'PC, Opti Monor, Erreurs de l''application, Notés par Windows, Essai du casque RIG'
    Test-Egal 'rien d''illisible' ($rapport -match 'illisible') 'False'
    Test-Egal 'aucun nom ni dossier' "$($rapport -match 'Marie') $($rapport -match [regex]::Escape([Environment]::MachineName) -and [Environment]::MachineName.Length -gt 2) $($rapport -match 'Users\\(?!\(nom\))') $($rapport.Contains($DossierApplication)) $($rapport.Contains('ABC123'))" 'False False False False False'
    Test-Egal 'rien n''est copié ni ouvert avant le clic' "[$($script:Copie)] $($script:PagesOuvertes.Count)" '[] 0'
    $script:Message.Histoire.Text = "Je clique sur Souris`r`net ça se ferme."
    Save-Image '31-signaler'
    if ($Captures) { [IO.File]::WriteAllText((Join-Path $Captures 'rapport.txt'), $rapport) }
    $script:Refuse = $true; Invoke-Clic $UI.AutreFiche
    Test-Egal 'presse-papiers occupé : la fenêtre reste, avec le texte' "$($UI.Fiche.Visibility) $($script:Message.Histoire.Text.Length -gt 10) $($UI.Statut.Text)" 'Visible True Le message n''a pas pu être copié : une autre appli utilise le presse-papiers. Réessaie.'
    $script:Refuse = $false; $script:Message.Rapport.Text = "ligne``````piège"; Invoke-Clic $UI.AutreFiche
    Test-Egal 'copié tel qu''il est relu, sans ouvrir de page' "$($script:Copie -replace "`r`n", ' | ') $($script:PagesOuvertes.Count) $($UI.Fiche.Visibility)" "Je clique sur Souris | et ça se ferme. |  | ``````text | ligne'''piège | `````` 0 Collapsed"
    Invoke-Clic $LignesApplication.Souci.Droite.Children[0]; $script:Message.Rapport.Text = ''; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'rapport effacé : il n''y a que l''histoire, et la page s''ouvre sans rien dedans' "$($script:Copie) $($script:PagesOuvertes -join ',')" '(ce que je faisais, et ce qui ne va pas) https://github.com/Monorxc/Opti-Monor/issues/new'
    $lecture = @{ Lu = @() }
    $UI.OngletAccueil.IsChecked = $true
    function Read-Apart($Fonction, $Ensuite) { & $Ensuite $lecture }
    Start-Signaler
    Test-Egal 'parti sur un autre onglet : rien ne s''ouvre' $UI.Fiche.Visibility 'Collapsed'

    Write-Host "`nLa version"
    $script:Maj = [pscustomobject]@{ Date = '2026-12-23T10:00:00'; OptiMonor = [pscustomobject]@{ Version = '99.1'; Page = 'https://p'; Fichier = 'https://f'; Empreinte = 'x'; Notes = "## Nouveautés`n- **Un** : deux" } }
    $UI.OngletApplication.IsChecked = $true; Update-VersionApplication
    Test-Egal 'nouvelle version proposée' "$($LignesApplication.Version.Detail.Text) $(@($LignesApplication.Version.Droite.Children | ForEach-Object { $_.Content }) -join ', ')" 'La version 99.1 est disponible. Télécharger sur le site, Mettre à jour'
    $script:Maj.OptiMonor.Version = Get-VersionOptiMonor; Update-VersionApplication
    Test-Egal 'déjà à jour' "$($LignesApplication.Version.Detail.Text) $(@($LignesApplication.Version.Droite.Children | ForEach-Object { $_.Content }) -join ', ')" 'C''est la dernière. Nouveautés'
    foreach ($b in $LignesApplication.Projet, $LignesApplication.Connus) { Invoke-Clic $b.Droite.Children[0] }
    Test-Egal 'les pages du projet' ($script:PagesOuvertes[-2..-1] -join ' ') 'https://github.com/Monorxc/Opti-Monor https://github.com/Monorxc/Opti-Monor/issues?q=is%3Aissue'
    Update-Index
    Test-Egal 'trouvé par la recherche' (@(Find-Reglages 'bug')[0].Titre) 'Signaler un problème'
}
finally {
    $script:Occupe = $false; $script:Essai = $null
    if ($Fenetre) { $Fenetre.Close() }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon" -ForegroundColor Green
