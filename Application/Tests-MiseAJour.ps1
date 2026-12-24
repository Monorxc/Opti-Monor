# Vérifie la mise à jour d'Opti Monor : la version trouvée sur GitHub, le téléchargement, l'empreinte, puis un vrai remplacement
# de fichiers dans un dossier d'essai. Ni Internet, ni le vrai dossier de l'application ne sont touchés.
#   powershell -STA -File Tests-MiseAJour.ps1
#   powershell -STA -File Tests-MiseAJour.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorMaj-$PID"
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
function Get-Boutons($Ligne) { @($Ligne.Droite.Children | ForEach-Object { "$($_.Content -replace [char]0xE72C, '(o)')$(if (-not $_.IsEnabled) { ' (gris)' })" }) -join ', ' }
function Get-TexteFiche { "$($UI.TitreFiche.Text) / $($UI.TexteFiche.Text) / $(@($UI.LignesFiche.Children | Where-Object { $_.Tag -ne 'Groupe' } | ForEach-Object { "$($_.FindName('Nom').Text) ($($_.FindName('Detail').Text))" }) -join ' | ')" }

# Une fausse application : « Opti Monor.exe » écrit son numéro dans lance.txt quand il est ouvert.
function New-FauxDossier([string]$Dossier, [string]$Version, $Fichiers) {
    [void](New-Item -ItemType Directory -Path "$Dossier\Application\Lanceur" -Force)
    $code = Join-Path $Temp 'faux.cs'
    Set-Content -LiteralPath $code -Value "[assembly: System.Reflection.AssemblyVersion(`"$Version.0.0`")]`nstatic class F { static void Main() { System.IO.File.WriteAllText(System.IO.Path.Combine(System.AppDomain.CurrentDomain.BaseDirectory, `"lance.txt`"), `"$Version`"); } }"
    & (Join-Path ([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()) 'csc.exe') /nologo /target:winexe "/out:$Dossier\Opti Monor.exe" $code | Out-Null
    foreach ($f in $Fichiers.Keys) { [void](New-Item -ItemType Directory -Path (Split-Path "$Dossier\$f") -Force); [IO.File]::WriteAllText("$Dossier\$f", $Fichiers[$f]) }
}
function Read-Dossier([string]$Dossier) { @([IO.Directory]::GetFiles($Dossier, '*', 'AllDirectories') | Sort-Object | ForEach-Object { $nom = $_.Substring($Dossier.Length + 1); if ($nom -notlike '*.exe' -and $nom -notlike '*\Donnees\*') { "$nom=$([IO.File]::ReadAllText($_))" } }) -join ', ' }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    $vraieListe = Join-Path $DossierApplication 'Config.psd1'
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils', 'Outils') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    foreach ($f in 'Set-Alimentation', 'Start-Sommeil', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Open-Setup', 'Start-Tache', 'Start-Fond') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    function Read-Souris { }
    function Read-Batteries { }
    function Close-Application { $script:Fermee++ }
    $PauseAntivirus = 0
    $script:PagesOuvertes = @(); $script:Fermee = 0
    function Open-Page([string]$Adresse) { $script:PagesOuvertes += $Adresse }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()

    Write-Host 'Chercher sur GitHub'
    $script:Notes = "Première phrase.`r`n`r`n## Nouveautés`r`n- **Écrans bleus** : le ``pilote`` en cause.`r`n* **Recherche :** voir [la page](https://x.y/z).`r`n- Sans titre`r`n`r`n## Installer`r`n- **Pas** : une nouveauté"
    $script:Envoi = @{ tag_name = 'v2.2'; html_url = 'https://github.com/Monorxc/Opti-Monor/releases/tag/v2.2'; body = $script:Notes; assets = @(
            @{ name = 'notes.txt'; digest = 'sha256:00'; browser_download_url = 'https://github.com/Monorxc/Opti-Monor/releases/download/v2.2/notes.txt' }
            @{ name = 'Opti-Monor-2.2.zip'; digest = "sha256:$('ab' * 32)"; browser_download_url = 'https://github.com/Monorxc/Opti-Monor/releases/download/v2.2/Opti-Monor-2.2.zip' }) }
    function Get-Page([string]$Adresse) { ConvertTo-Json -InputObject $script:Envoi -Depth 5 }
    $lu = Get-DernierOptiMonor
    Test-Egal 'version, fichier et empreinte' "$($lu.Version) $($lu.Fichier) $($lu.Empreinte -eq 'ab' * 32)" '2.2 https://github.com/Monorxc/Opti-Monor/releases/download/v2.2/Opti-Monor-2.2.zip True'
    $script:Envoi.assets[1].browser_download_url = 'https://ailleurs.com/Opti-Monor-2.2.zip'
    Test-Egal 'un fichier venu d''ailleurs est ignoré' "[$((Get-DernierOptiMonor).Fichier)]" '[]'
    $script:Envoi.tag_name = ''
    Test-Egal 'réponse vide : erreur claire' $(try { Get-DernierOptiMonor } catch { $_.Exception.Message }) 'GitHub n''a pas donné de version'
    Test-Egal 'nouveautés : seulement leur partie, sans mise en forme' (@(Get-Nouveautes $script:Notes | ForEach-Object { "$($_.Nom) = $($_.Detail)" }) -join ' | ') 'Écrans bleus = Le pilote en cause. | Recherche = Voir la page. | Sans titre = '
    Test-Egal 'notes sans nouveautés' @(Get-Nouveautes 'Bonjour').Count 0

    Write-Host "`nPréparer deux versions d'essai"
    $DossierApplication = Join-Path $Temp 'Dossier installé'; $Donnees = Join-Path $DossierApplication 'Application\Donnees'; $DossierMaj = Join-Path $Donnees 'maj'; $FichierMajFaite = Join-Path $Donnees 'maj.json'; $FichierMaj = Join-Path $Temp 'Maj.json'
    $EmpreinteListe = 'x'
    $installer = {
        if (Test-Path -LiteralPath $DossierApplication) { Remove-Item -LiteralPath $DossierApplication -Recurse -Force }
        New-FauxDossier $DossierApplication '2.1' ([ordered]@{ 'Application\Application.ps1' = 'ancien'; 'Application\Pareil.ps1' = 'pareil'; 'Application\Disparu.ps1' = 'disparu'; 'Config.psd1' = 'liste 2.1'; 'journal.txt' = 'à moi'; 'Application\Donnees\profils.json' = 'mes profils' })
        $script:EmpreinteListe = (Get-FileHash -LiteralPath "$DossierApplication\Config.psd1").Hash
    }
    & $installer
    $paquet = Join-Path $Temp 'paquet'
    New-FauxDossier "$paquet\Opti Monor" '2.2' ([ordered]@{ 'Application\Application.ps1' = 'nouveau'; 'Application\Pareil.ps1' = 'pareil'; 'Application\Ajout\Neuf.ps1' = 'neuf'; 'Config.psd1' = 'liste 2.2'; 'Application\Donnees\profils.json' = 'piège' })
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Remplacer.ps1') -Destination "$paquet\Opti Monor\Application\Remplacer.ps1"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = Join-Path $Temp 'Opti-Monor-2.2.zip'; [IO.Compression.ZipFile]::CreateFromDirectory($paquet, $zip)
    $bonne = (Get-FileHash -LiteralPath $zip).Hash.ToLower()
    $annoncer = { param($version = '2.2', $empreinte = $bonne, $fichier = $zip) $script:Maj = [pscustomobject]@{ Date = '2026-12-23T10:00:00'; OptiMonor = [pscustomobject]@{ Version = $version; Page = 'https://p'; Fichier = ([uri]$fichier).AbsoluteUri; Empreinte = $empreinte; Notes = $script:Notes } }; ConvertTo-Json -InputObject $script:Maj -Depth 5 | Set-Content -LiteralPath $FichierMaj -Encoding UTF8 }
    Test-Egal 'version lue dans le programme' (Get-VersionOptiMonor) '2.1'

    Write-Host "`nProposer"
    & $annoncer
    $script:OutilsPresents = $null; $script:DateInventaire = [datetime]::MaxValue   # les outils du vrai PC n'ont rien à faire ici
    $UI.OngletMaj.IsChecked = $true; Update-Recherche
    Test-Egal 'dans « Mises à jour », en premier' "$($UI.ListeMaj.Children[0].Text) $($UI.ListeMaj.Children[1].Child.Children[0].FindName('Titre').Text) : $($LignesMaj.OptiMonor.Detail.Text) [$(Get-Boutons $LignesMaj.OptiMonor)]" 'À mettre à jour (1) Opti Monor : Version 2.1. La version 2.2 est disponible. [(o), Télécharger sur le site, Mettre à jour]'
    Test-Egal 'en bas du menu, sous le numéro' "$($UI.TexteVersion.Text) $($UI.TexteVersion.Visibility) / $($UI.BoutonMajApp.Visibility) $($UI.TexteMajApp.Text) / $($UI.BoutonMajApp.ToolTip)" 'Version 2.1 Visible / Visible Nouvelle mise à jour disponible / Opti Monor 2.2 : voir les nouveautés et mettre à jour'
    Test-Egal 'compté sur l''onglet' $UI.OngletMaj.Content 'Mises à jour (1)'
    Save-Image '1-proposer'
    Invoke-Clic $UI.BoutonMajApp
    Test-Egal 'fenêtre des nouveautés' (Get-TexteFiche) 'Opti Monor 2.2 est disponible / Tu as la version 2.1. L''application se ferme, se remplace et se rouvre en quelques secondes. Tes profils et tes réglages sont gardés. / Écrans bleus (Le pilote en cause.) | Recherche (Voir la page.) | Sans titre ()'
    Save-Image '2-nouveautes'
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'télécharger sur le site' $script:PagesOuvertes[-1] 'https://github.com/Monorxc/Opti-Monor/releases/latest'
    Test-Egal 'avec la marche à suivre' $UI.Statut.Text 'Prends le fichier ZIP « Opti-Monor ». Ferme Opti Monor, puis extrais-le par-dessus l''ancien dossier.'
    function Read-Barre { @{ Actif = $true; Jeux = $true } }; [IO.File]::WriteAllText("$DossierApplication\Config.psd1", 'ma liste')
    Open-SiteOptiMonor
    Test-Egal 'ce qui tourne depuis le dossier, et la liste modifiée' $UI.Statut.Text 'Prends le fichier ZIP « Opti-Monor ». Coupe les logos dans Batteries et « Changer de profil tout seul » dans Profils, ferme Opti Monor, puis extrais-le par-dessus l''ancien dossier. Tu as modifié la liste du mode Jeu : garde avant une copie de Config.psd1.'
    function Read-Barre { @{ Actif = $false; Jeux = $false } }; [IO.File]::WriteAllText("$DossierApplication\Config.psd1", 'liste 2.1'); Set-Statut ''
    $Fenetre.Width = 900; Wait-Fenetre -Secondes 0.3
    Test-Egal 'menu réduit : seulement l''icône' "$($UI.BoutonMajApp.Visibility) $($UI.TexteMajApp.Visibility) $($UI.IconeMajApp.Visibility) $($UI.TexteVersion.Visibility)" 'Visible Collapsed Visible Collapsed'
    Save-Image '3-menu-reduit'
    $Fenetre.Width = 1180; Wait-Fenetre -Secondes 0.3

    Write-Host "`nCe qui empêche le clic unique"
    [void](New-Item -ItemType Directory -Path "$DossierApplication\.git")
    Show-Nouveautes
    Test-Egal 'dossier du code : pas de remplacement' "$($UI.TexteFiche.Text) $($UI.ValiderFiche.Visibility) $($UI.AutreFiche.Visibility)" 'Tu as la version 2.1. Ce dossier contient le code d''Opti Monor : il se met à jour avec Git. Collapsed Visible'
    Invoke-Clic $UI.FermerFiche; Remove-Item -LiteralPath "$DossierApplication\.git"
    & $annoncer '2.2' ''; Start-MajApp
    Test-Egal 'pas d''empreinte : refusé' $UI.Statut.Text 'GitHub ne donne pas l''empreinte du fichier pour l''instant, impossible de le vérifier. Relance la recherche dans une heure. Essaie « Télécharger sur le site ».'
    & $annoncer '2.1'; Update-Recherche
    Test-Egal 'à jour : les nouveautés restent lisibles' "$($LignesMaj.OptiMonor.Detail.Text) [$(Get-Boutons $LignesMaj.OptiMonor)] $($UI.BoutonMajApp.Visibility) $($UI.TexteVersion.Text)" 'Version 2.1, à jour. [(o), Nouveautés] Collapsed Version 2.1, à jour'

    Write-Host "`nRecevoir"
    $script:Lances = @(); $vraiRemplacement = ${function:Start-Remplacement}
    function Start-Remplacement([string]$Script) { $script:Lances += $Script }
    $cliquer = { Start-MajApp; Wait-Fenetre { -not $script:Reception } 10; "$($script:Lances.Count) $($script:Fermee) $($UI.Statut.Text)" }
    & $annoncer '2.2' ('0' * 64)
    Test-Egal 'mauvaise empreinte : supprimé, rien n''est lancé' "$(& $cliquer) / $(@(Get-ChildItem $DossierMaj -ErrorAction SilentlyContinue).Count)" '0 0 Téléchargement impossible : le fichier reçu n''est pas celui publié sur GitHub, il a été supprimé. Essaie « Télécharger sur le site ». / 0'
    & $annoncer '2.2' $bonne (Join-Path $Temp 'absent.zip')
    Test-Egal 'fichier introuvable : dit' ((& $cliquer) -like '0 0 Téléchargement impossible : *') 'True'
    $vide = Join-Path $Temp 'vide.zip'; [void](New-Item -ItemType Directory "$Temp\rien"); Set-Content "$Temp\rien\a.txt" 'a'; [IO.Compression.ZipFile]::CreateFromDirectory("$Temp\rien", $vide)
    & $annoncer '2.2' (Get-FileHash -LiteralPath $vide).Hash.ToLower() $vide
    Test-Egal 'paquet incomplet : rien n''est lancé' (& $cliquer) '0 0 La mise à jour n''a pas commencé : le fichier reçu est incomplet. Essaie « Télécharger sur le site ».'
    & $annoncer; $script:Occupe = $true
    Test-Egal 'changement en cours : on attend' (& $cliquer) '0 0 Encore un instant : un changement est en cours.'
    $script:Occupe = $false
    Test-Egal 'reçu, vérifié, lancé, fenêtre fermée' (& $cliquer) '1 1 Installation de la nouvelle version...'
    Test-Egal 'lancé depuis la nouvelle version' ($script:Lances[0] -like '*\Donnees\maj\contenu\Opti Monor\Application\Remplacer.ps1') 'True'
    & $annoncer '2.2' $bonne (Join-Path $Temp 'absent.zip')
    Test-Egal 'déjà reçu : pas repris' ((& $cliquer) -like '2 2 *') 'True'
    $vraieAttente = ${function:Confirm-Attente}; function Confirm-Attente([string]$Quoi, [scriptblock]$Suite, $Argument) { $script:FausseAttente = @{ Quoi = $Quoi; Suite = $Suite; Argument = $Argument }; $false }
    [void](& $cliquer); $pendant = "$($script:Lances.Count) $($script:Fermee) $($script:FausseAttente.Quoi)"
    Set-Item function:Confirm-Attente $vraieAttente; & $script:FausseAttente.Suite $script:FausseAttente.Argument
    Test-Egal 'des changements en attente : la question d''abord, le remplacement ensuite' "$pendant / $($script:Lances.Count) $($script:Fermee)" '2 2 de mettre à jour / 3 3'

    Write-Host "`nRemplacer pour de vrai"
    Set-Item function:Start-Remplacement $vraiRemplacement
    # Le vrai lancement, avec un autre programme dans le rôle de la fenêtre qui se ferme. Remplacer.ps1 attend sa fin.
    function Start-Process($FilePath, $ArgumentList, $WindowStyle) { $script:Commande = "$ArgumentList" }
    Start-Remplacement $script:Lances[-1]
    Remove-Item function:Start-Process
    function Start-Remplacement([string]$Script) { }   # les clics suivants préparent seulement : $lancer et $demarrer s'occupent du reste
    Test-Egal 'commande' ($script:Commande -replace [regex]::Escape($Temp), 'T' -replace '[0-9A-F]{64}', 'EMPREINTE') "-NoProfile -ExecutionPolicy Bypass -File `"T\Dossier installé\Application\Donnees\maj\contenu\Opti Monor\Application\Remplacer.ps1`" -Application `"T\Dossier installé`" -Processus $PID -Avant `"2.1`" -Liste EMPREINTE -Relancer"
    $lancer = {
        $attendu = Start-Process powershell.exe -ArgumentList '-NoProfile -Command Start-Sleep 1' -WindowStyle Hidden -PassThru
        $p = Start-Process powershell.exe -WindowStyle Hidden -PassThru -ArgumentList ($script:Commande -replace "-Processus $PID", "-Processus $($attendu.Id)")
        [void]$p.Handle; [void]$p.WaitForExit(40000); $script:FenetreFermee = $attendu.HasExited
        $limite = [datetime]::Now.AddSeconds(3); while (-not (Test-Path "$DossierApplication\lance.txt") -and [datetime]::Now -lt $limite) { Start-Sleep -Milliseconds 50 }
        "$($p.ExitCode) lancé en $(if (Test-Path "$DossierApplication\lance.txt") { [IO.File]::ReadAllText("$DossierApplication\lance.txt"); Remove-Item "$DossierApplication\lance.txt" })"
    }
    Test-Egal 'terminé, nouvelle version ouverte' (& $lancer) '0 lancé en 2.2'
    Test-Egal 'après la fermeture de la fenêtre' $script:FenetreFermee 'True'
    Test-Egal 'fichiers : remplacés, ajoutés, et rien d''effacé' ((Read-Dossier $DossierApplication) -replace 'Application\\Remplacer.ps1=[\s\S]*?, Config', 'Remplacer, Config') 'Application\Ajout\Neuf.ps1=neuf, Application\Application.ps1=nouveau, Application\Disparu.ps1=disparu, Application\Pareil.ps1=pareil, Remplacer, Config.psd1=liste 2.2, journal.txt=à moi'
    Test-Egal 'données intactes' ([IO.File]::ReadAllText("$Donnees\profils.json")) 'mes profils'
    Test-Egal 'ancienne version gardée à part' (Read-Dossier "$Donnees\version-precedente") 'Application\Application.ps1=ancien, Config.psd1=liste 2.1'
    Test-Egal 'nouvelle version reconnue' (Get-VersionOptiMonor) '2.2'
    Show-MajFaite
    Test-Egal 'à la réouverture : dit une fois, et range' "$(Get-TexteFiche) $(Test-Path $FichierMajFaite) $(Test-Path $DossierMaj)" 'Opti Monor 2.2 est installé / Tes profils et tes réglages sont là. / Écrans bleus (Le pilote en cause.) | Recherche (Voir la page.) | Sans titre () False False'
    Save-Image '4-installee'
    Invoke-Clic $UI.FermerFiche; Show-MajFaite
    Test-Egal 'pas deux fois' $UI.Fiche.Visibility 'Collapsed'

    Write-Host "`nLa langue, quand on vient d'une version seulement en français"
    # Le morceau de Remplacer.ps1, avec un Windows dans une autre langue que celui de ce PC.
    $morceau = [regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Remplacer.ps1')), '(?s)\$langue = Join-Path.*?\n    \}').Value -replace '\$windows = .*', '$windows = $faux' -replace '\}$'
    $passeLangue = { param($Avant, $faux, $garde) $donnees = Join-Path $Temp 'langue'; [void][IO.Directory]::CreateDirectory($donnees); $f = "$donnees\langue.txt"; [IO.File]::Delete($f); if ($garde) { [IO.File]::WriteAllText($f, $garde) }; . ([scriptblock]::Create($morceau)); if ([IO.File]::Exists($f)) { [IO.File]::ReadAllText($f) } else { 'comme Windows' } }
    Test-Egal 'elle reste en français sur un Windows dans une autre langue' "$(& $passeLangue '1.10.16' @('en', 'en')) / $(& $passeLangue '1.2' @('en', 'de'))" 'fr / fr'
    Test-Egal 'rien n''est écrit si Windows est en français, ni ensuite, ni par-dessus un choix' "$(& $passeLangue '1.10.16' @('en', 'fr')) / $(& $passeLangue '1.11' @('en', 'en')) / $(& $passeLangue '1.10.16' @('en', 'en') 'en')" 'comme Windows / comme Windows / en'

    Write-Host "`nListe d'applis modifiée"
    & $installer; [IO.File]::WriteAllText("$DossierApplication\Config.psd1", 'ma liste')
    & $annoncer; [void](& $cliquer)
    function Start-Process($FilePath, $ArgumentList, $WindowStyle) { $script:Commande = "$ArgumentList" }
    Start-Remplacement "$DossierMaj\contenu\Opti Monor\Application\Remplacer.ps1"; Remove-Item function:Start-Process
    Test-Egal 'installée' (& $lancer) '0 lancé en 2.2'
    Test-Egal 'ma liste est gardée, la nouvelle à côté' "$([IO.File]::ReadAllText("$DossierApplication\Config.psd1")), $([IO.File]::ReadAllText("$DossierApplication\Config (nouvelle liste).psd1"))" 'ma liste, liste 2.2'
    Show-MajFaite
    Test-Egal 'et c''est dit' ($UI.TexteFiche.Text -like '*Ta liste d''applis modifiée a été gardée*') 'True'
    Invoke-Clic $UI.FermerFiche

    Write-Host "`nUn fichier bloqué au milieu"
    & $installer; $avant = Read-Dossier $DossierApplication
    & $annoncer; [void](& $cliquer)
    $verrou = [IO.File]::Open("$DossierApplication\Config.psd1", 'Open', 'Read', 'Read')   # lisible, mais ni déplaçable ni remplaçable
    try { Test-Egal 'échec, l''ancienne version est rouverte' (& $lancer) '1 lancé en 2.1' } finally { $verrou.Dispose() }
    Test-Egal 'tout est revenu comme avant' ((Read-Dossier $DossierApplication) -eq $avant) 'True'
    Test-Egal 'l''échange avait bien commencé' ([IO.Directory]::Exists("$Donnees\version-precedente\Application")) 'True'
    Test-Egal 'même le programme' (Get-VersionOptiMonor) '2.1'
    Show-MajFaite
    Test-Egal 'et c''est dit' ("$($UI.TitreFiche.Text) / $($UI.TexteFiche.Text)" -like 'La mise à jour n''a pas marché / * Rien n''a changé : tu as toujours la version 2.1.') 'True'
    Save-Image '5-echec'
    Invoke-Clic $UI.FermerFiche

    Write-Host "`nCoupée au milieu : PC éteint, ou PowerShell arrêté"
    # Remplacer.ps1 lancé sans attendre sa fin.
    $demarrer = { $p = Start-Process powershell.exe -WindowStyle Hidden -PassThru -ArgumentList ($script:Commande -replace "-Processus $PID", '-Processus 0'); [void]$p.Handle; $p }
    $attendreQue = { param($condition) $limite = [datetime]::Now.AddSeconds(20); while (-not (& $condition) -and [datetime]::Now -lt $limite) { Start-Sleep -Milliseconds 5 } }
    $ouverte = { $m = $null; $la = [Threading.Mutex]::TryOpenExisting('OptiMonor.Application', [ref]$m); if ($m) { $m.Dispose() }; $la }
    $dejaOuverte = & $ouverte   # la vraie application, sur ce PC
    & $installer; & $annoncer; [void](& $cliquer)
    $verrou = [IO.File]::Open("$DossierApplication\Config.psd1", 'Open', 'Read', 'Read')
    $p = & $demarrer; & $attendreQue { Test-Path "$Donnees\version-precedente\Application\Application.ps1" }; Start-Sleep -Milliseconds 300
    Test-Egal 'pendant l''échange, un double-clic n''ouvre rien' (& $ouverte) 'True'
    $p.Kill(); [void]$p.WaitForExit(5000); $verrou.Dispose()
    Test-Egal 'l''ancien programme est encore là, donc la mise à jour reste proposée' "$([IO.File]::ReadAllText("$DossierApplication\Application\Application.ps1")), $(Get-VersionOptiMonor), $((Get-EtatMaj OptiMonor).Nouveau)" 'nouveau, 2.1, True'
    [void](& $cliquer); $precedent = [IO.File]::Open("$Donnees\version-precedente\Application\Application.ps1", 'Open', 'Read', 'None')
    Test-Egal 'recommencer la termine, même si l''ancienne sauvegarde est tenue par un programme' (& $lancer) '0 lancé en 2.2'
    $precedent.Dispose()
    Test-Egal 'sauvegardes : une par essai' ((@(Get-ChildItem -LiteralPath $Donnees -Directory -Filter 'version-precedente*').Name | ForEach-Object { $_ -replace '\d{8}-\d{6}$', 'DATE' }) -join ', ') 'version-precedente, version-precedente-DATE'
    if (-not $dejaOuverte) { Test-Egal 'ensuite, l''icône ouvre de nouveau l''application' (& $ouverte) 'False' }

    Write-Host "`nUn antivirus s'en mêle"
    $deballe = Join-Path $Temp 'deballe'; [IO.Compression.ZipFile]::ExtractToDirectory($zip, $deballe)
    Test-Egal 'paquet entier' "$(Test-PaquetComplet $zip $deballe)" ''
    Remove-Item -LiteralPath "$deballe\Opti Monor\Application\Ajout\Neuf.ps1"
    Test-Egal 'un fichier retiré du paquet : dit avant de commencer' $(try { Test-PaquetComplet $zip $deballe } catch { $_.Exception.Message }) 'Neuf.ps1 a été retiré, sans doute par ton antivirus'
    & $installer; $avant = Read-Dossier $DossierApplication; & $annoncer; [void](& $cliquer)
    $p = & $demarrer; & $attendreQue { Test-Path "$DossierApplication\Application\Ajout\Neuf.ps1" }; Start-Sleep -Milliseconds 100; Remove-Item -LiteralPath "$DossierApplication\Application\Ajout\Neuf.ps1"; [void]$p.WaitForExit(30000)
    & $attendreQue { Test-Path "$DossierApplication\lance.txt" }; Start-Sleep -Milliseconds 100; $lance = [IO.File]::ReadAllText("$DossierApplication\lance.txt"); Remove-Item "$DossierApplication\lance.txt"
    Test-Egal 'un fichier retiré après sa copie : l''ancienne version revient' "$($p.ExitCode) $lance $((Read-Dossier $DossierApplication) -eq $avant) $((Read-Json $FichierMajFaite).Message)" '1 2.1 True Un fichier a été retiré, sans doute par ton antivirus : Neuf.ps1.'
    [IO.File]::WriteAllText("$paquet\Opti Monor\Opti Monor.exe", 'pas un programme'); $casse = Join-Path $Temp 'Opti-Monor-casse.zip'; [IO.Compression.ZipFile]::CreateFromDirectory($paquet, $casse)
    Remove-Item -LiteralPath $DossierMaj -Recurse -Force; & $annoncer '2.2' (Get-FileHash -LiteralPath $casse).Hash.ToLower() $casse; [void](& $cliquer)
    Test-Egal 'la nouvelle version ne s''ouvre pas : l''ancienne revient et s''ouvre' "$(& $lancer) $((Read-Dossier $DossierApplication) -eq $avant) $((Read-Json $FichierMajFaite).Message -like 'La nouvelle version n''a pas pu s''ouvrir : *')" '1 lancé en 2.1 True True'

    Write-Host "`nCe dossier"
    Test-Egal 'empreinte de Config.psd1 à jour dans MajApp.ps1' ([regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'MajApp.ps1')), "EmpreinteListe = '(\w+)'").Groups[1].Value) (Get-FileHash -LiteralPath $vraieListe).Hash
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
