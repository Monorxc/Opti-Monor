# Vérifie l'onglet Confidentialité avec de faux réglages, de fausses applis et de faux dossiers. Rien n'est changé sur le PC.
#   powershell -STA -File Tests-Confidentialite.ps1
#   powershell -STA -File Tests-Confidentialite.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorConfidentialite-$PID"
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
function Wait-Libre { Wait-Fenetre { -not $script:Occupe -and -not $script:Passage } 30 }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
function Set-Interrupteur($Bouton, [bool]$Actif) { $Bouton.IsChecked = $Actif; Wait-Libre }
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
function New-Faux([string]$Chemin) { $f = Join-Path $Temp $Chemin; [void](New-Item -ItemType Directory -Force -Path (Split-Path $f)); [IO.File]::WriteAllText($f, '') }
function Get-Haut { "$($UI.TitreConfidentialite.Text) / $($UI.DetailConfidentialite.Text) / $($UI.BoutonToutCouper.Visibility)" }
function Get-Applis { @($LignesConfidentialite.Values | ForEach-Object { "$($_.Programme.Nom) $($_.Etat.Text)" }) -join ' | ' }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    function Get-Lanceurs { }
    $script:Profils = Read-Profils
    $confidentiels = @(Get-RangeesConfidentialite | ForEach-Object { $_.Reglage.Id })
    $script:FauxEtats = @{}; foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Desactive' }
    foreach ($id in 'DiagnosticEdge', 'DiagnosticVisualStudio', 'DiagnosticDotNet', 'DiagnosticPowerShell') { $script:FauxEtats[$id] = 'Absent' }
    $script:FauxEtats.Telemetrie = 'Active'; $script:FauxEtats.TachesCollecte = 'Partiel'; $script:FauxEtats.Bluetooth = 'Active'; 
    $script:Demandes = @()
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Invoke-Changements($Actions) { $script:Demandes += @($Actions | ForEach-Object { "$($_.Id) $($_.Voulu)" }); foreach ($a in $Actions) { $script:FauxEtats[$a.Id] = $a.Voulu; [pscustomobject]@{ Id = $a.Id; Nom = $a.Id; Voulu = $a.Voulu; Ok = $true; Message = '' } } }
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }; function Start-Tache { throw 'interdit pendant les tests' }   # jamais le vrai moteur en administrateur
    function Get-ServicesWindows { }
    function Get-EffetsReglage { }
    function Read-Etat { }
    function Read-Souris { }
    function Read-Ecrans { }
    function Read-Accueil { }
    function Read-Batteries { }
    foreach ($f in 'Set-Reglage', 'Restore-Reglage', 'Set-TachePlanifiee', 'Set-DemarrageService') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }

    # ---- Fausses applis ----
    [IO.File]::WriteAllText("$Temp\editeur.json", "{`n    // mes réglages`n    `"telemetry.telemetryLevel`": `"error`",`n    `"taille`": 12`n}")
    [void](New-Item -ItemType Directory "$Temp\installeur")
    $CatalogueApplis = "$Temp\faux.psd1"
    @"
@{ Programmes = @(
    @{ Id = 'Editeur'; Nom = 'Éditeur test'; Processus = @('OptiMonorRien'); Presence = @('$Temp')
       Confidentialite = @{ Format = 'Json'; Fichier = '$Temp\editeur.json'; Commentaires = `$true; Creer = `$true; SansFermer = `$true; Cle = 'telemetry.telemetryLevel'; Oui = '"all"'; Non = '"off"'; EnPartie = @('"error"', '"crash"'); Detail = 'Détail.' } }
    @{ Id = 'Installeur'; Nom = 'Installeur test'; Processus = @(); Presence = @('$Temp')
       Confidentialite = @{ Format = 'Json'; Fichier = '$Temp\installeur\settings.json'; Commentaires = `$true; Creer = `$true; SansFermer = `$true; Cle = 'telemetry/disable'; Oui = 'false'; Non = 'true'; Detail = 'Détail.' } }
    @{ Id = 'Discussion'; Nom = 'Discussion test'; Processus = @(); Presence = @('$Temp'); Confidentialite = @{ Aide = 'Dans ses paramètres.'; Ouvrir = 'rien'; Bouton = 'Ouvrir' } }
    @{ Id = 'Autre'; Nom = 'Pas ici'; Processus = @(); Presence = @('$Temp\nulle-part'); Confidentialite = @{ Aide = 'Non.' } }
    @{ Id = 'Carte'; Nom = 'Autre onglet'; Processus = @('OptiMonorRien2'); Presence = @('$Temp'); Overlay = @{ Aide = 'Ailleurs.' } }
  ); Noms = @(); Windows = @{} }
"@ | Set-Content -LiteralPath $CatalogueApplis -Encoding UTF8

    # ---- Faux dossiers d'applis ----
    New-Faux 'apps\Lanceur\crashpad_handler.exe'; New-Faux 'apps\Lanceur\jeux\Course\UnityCrashHandler64.exe'
    New-Faux 'apps\Boite\boite.exe'; New-Faux 'apps\Boite\jeux\Tir\Engine\Binaries\CrashReportClient.exe'
    New-Faux 'apps\Calme\lisezmoi crash.txt'; New-Faux 'apps\Calme\crash.exe'
    New-Faux 'apps\Profond\1\2\3\4\sentry.dll'
    New-Faux 'apps\Discussion\sentry.dll'
    $dossiers = @(
        @{ Nom = 'Lanceur'; Dossier = "$Temp\apps\Lanceur" }, @{ Nom = 'Course'; Dossier = "$Temp\apps\Lanceur\jeux\Course" }
        @{ Nom = 'Boîte'; Dossier = "$Temp\apps\Boite" }, @{ Nom = 'Tir'; Dossier = "$Temp\apps\Boite\jeux\Tir" }
        @{ Nom = 'Calme'; Dossier = "$Temp\apps\Calme" }, @{ Nom = 'Profond'; Dossier = "$Temp\apps\Profond" }
        @{ Nom = 'Discussion test'; Dossier = "$Temp\apps\Discussion" }, @{ Nom = 'Parti'; Dossier = "$Temp\apps\Parti" }
    )

    Write-Host "`nModules de rapport"
    $vrais = @(Get-DossiersInstalles)
    Test-Egal 'ni disque entier, ni Windows, ni dossier commun' @($vrais | Where-Object { $_.Dossier -match '^[A-Z]:\\?$' -or $_.Dossier -like "$env:SystemRoot*" -or $_.Dossier -in $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:LOCALAPPDATA, $env:APPDATA }).Count 0
    function Get-DossiersInstalles { $script:Cherches++; $dossiers }
    Test-Egal 'le bon module, dans la bonne appli' ((Find-Rapporteurs | ForEach-Object { "$($_.Nom)=$($_.Module)" }) -join ', ') 'Course=Unity, Discussion test=Sentry, Lanceur=Crashpad, Tir=Unreal Engine'

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    Update-Etats; Wait-Fenetre -Secondes 0.3

    Write-Host "`nL'onglet"
    $script:Cherches = 0
    $UI.OngletConfidentialite.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    Test-Egal 'page affichée seule' (@($Pages.Values | Where-Object { $UI[$_.Page].Visibility -ne 'Collapsed' } | ForEach-Object { $_.Page }) -join ' ') 'PageConfidentialite'
    Test-Egal 'ses réglages ne sont que là' "$($confidentiels.Count -ge 15) $(@($UI.Liste.Children | Where-Object { $_ -is [Windows.Controls.Border] } | ForEach-Object { $_.Child.Children } | Where-Object { $_ -in @(Get-RangeesConfidentialite | ForEach-Object { $_.Bloc }) }).Count)" 'True 0'
    $n = $confidentiels.Count - 4   # sans les quatre programmes absents
    Test-Egal 'le résumé' (Get-Haut) "4 réglages sont encore activés / Activés dans Windows : 2 sur $n. Dans tes applis : 2 sur 2. Et une appli à vérifier toi-même. / Visible"
    Test-Egal 'programmes absents : ni ligne, ni titre' "$($Rangees.DiagnosticEdge.Bloc.Visibility) $(@($UI.ListeConfidentialite.Children | Where-Object { $_ -is [Windows.Controls.TextBlock] -and $_.Visibility -eq 'Visible' } | ForEach-Object { $_.Text }) -join ', ')" 'Collapsed Diagnostics envoyés à Microsoft, Ce que Windows retient de toi, Publicité et suggestions'
    Test-Egal 'les applis' (Get-Applis) 'Éditeur test Activé en partie | Installeur test Activé | Discussion test À vérifier dans l''appli'
    Test-Egal 'les autres : pas deux fois la même' (@($UI.ListeRapporteurs.Children | ForEach-Object { Get-TextesLigne $_ }) -join ', ') 'Course, Module trouvé : celui d''Unity., Lanceur, Module trouvé : celui de Crashpad., Tir, Module trouvé : celui d''Unreal Engine.'
    Save-Image '1-page'
    $UI.OngletReglages.IsChecked = $true; $UI.OngletConfidentialite.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'cherché une seule fois' $script:Cherches 1

    Write-Host "`nLes applis"
    Set-Interrupteur $LignesConfidentialite.Installeur.Bascule $false
    Test-Egal 'le fichier est créé' "$([IO.File]::ReadAllText("$Temp\installeur\settings.json") -replace '\s') $($LignesConfidentialite.Installeur.Etat.Text) / $($UI.Statut.Text)" '{"telemetry":{"disable":true}} Désactivé / Envoi de données de Installeur test : activé → désactivé.'
    Set-Interrupteur $LignesConfidentialite.Editeur.Bascule $false
    Test-Egal 'en partie, puis coupé, le reste du fichier intact' ([IO.File]::ReadAllText("$Temp\editeur.json")) "{`n    // mes réglages`n    `"telemetry.telemetryLevel`": `"off`",`n    `"taille`": 12`n}"
    Test-Egal 'le résumé suit' (Get-Haut) "2 réglages sont encore activés / Activés dans Windows : 2 sur $n. Dans tes applis : 0 sur 2. Et une appli à vérifier toi-même. / Visible"
    Set-Interrupteur $LignesConfidentialite.Installeur.Bascule $true
    Test-Egal 'rallumé' "$([IO.File]::ReadAllText("$Temp\installeur\settings.json") -replace '\s') $($LignesConfidentialite.Installeur.Etat.Text)" '{"telemetry":{"disable":false}} Activé'
    Set-Interrupteur $LignesConfidentialite.Installeur.Bascule $false

    [IO.File]::WriteAllText("$Temp\installeur\settings.json", ''); Update-RangeeAppli $LignesConfidentialite.Installeur 'Confidentialite'; $avant = $LignesConfidentialite.Installeur.Etat.Text
    Set-Interrupteur $LignesConfidentialite.Installeur.Bascule $false
    Test-Egal 'un fichier vide se remplit' "$avant $([IO.File]::ReadAllText("$Temp\installeur\settings.json") -replace '\s') $($LignesConfidentialite.Installeur.Etat.Text)" 'Activé {"telemetry":{"disable":true}} Désactivé'

    Write-Host "`nTout couper dans Windows"
    Invoke-Clic $UI.BoutonToutCouper
    Test-Egal 'montré d''abord' "$($UI.TitreFiche.Text) $(@($UI.LignesFiche.Children | ForEach-Object { $_.FindName('Nom').Text }) -join ', ') / $($script:Demandes.Count)" "Appliquer ces 2 changements ? $($Rangees.Telemetrie.Reglage.Nom), $($Rangees.TachesCollecte.Reglage.Nom) / 0"
    Save-Image '2-tout-couper'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler : rien n''est fait' "$($script:Demandes.Count) $($script:FauxEtats.Telemetrie)" '0 Active'
    Invoke-Clic $UI.BoutonToutCouper; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'seulement ce qui est encore activé, et rien des autres onglets' ($script:Demandes -join ', ') 'Telemetrie Desactive, TachesCollecte Desactive'
    if ($UI.Fiche.Visibility -eq 'Visible') { Invoke-Clic $UI.FermerFiche }
    Test-Egal 'plus rien à couper' (Get-Haut) "Tout ce qui se coupe ici est coupé / Activés dans Windows : 0 sur $n. Dans tes applis : 0 sur 2. Et une appli à vérifier toi-même. / Collapsed"
    $script:FauxEtats.VoixEnLigne = 'Inconnu'; Update-Etats
    Test-Egal 'illisible n''est pas « coupé »' (Get-Haut) "Tout ce qui se lit ici est coupé / Activés dans Windows : 0 sur $n. Dans tes applis : 0 sur 2. Un réglage n'a pas pu être lu. Et une appli à vérifier toi-même. / Collapsed"
    $script:FauxEtats.VoixEnLigne = 'Desactive'; $script:FauxEtats.TachesCollecte = 'Partiel'; Update-Etats
    Set-Interrupteur $Rangees.TachesCollecte.Bascule $true
    Test-Egal 'en partie : le premier clic propose de couper' "$($Rangees.TachesCollecte.Voulu) $($Rangees.TachesCollecte.Bascule.IsChecked)" 'Desactive False'
    Set-Voulu $Rangees.TachesCollecte $null; $script:FauxEtats.TachesCollecte = 'Desactive'; Update-Etats; Update-Pied
    Test-Egal 'pas gardé dans le profil : ça vaut pour tout le PC' "[$((Get-ProfilActif).Reglages.Etats.Telemetrie)]" '[]'

    Write-Host "`nL'onglet Réglages n'y touche pas"
    $UI.OngletReglages.IsChecked = $true
    foreach ($id in 'Telemetrie', 'SuiviApplis') { $script:FauxEtats[$id] = 'Desactive' }; $script:FauxEtats.RechercheWeb = 'Active'; Update-Etats
    foreach ($bouton in 'BoutonConseil', 'BoutonTout') {
        Invoke-Clic $UI[$bouton]
        Test-Egal "$bouton : rien de la confidentialité" (@(Get-RangeesConfidentialite | Where-Object { $_.Voulu -and $_.Voulu -ne $_.Lu } | ForEach-Object { $_.Reglage.Id }) -join ', ') ''
        Clear-EnAttente; Update-Vue
    }

    Write-Host "`nLe champ de la page"
    $UI.OngletConfidentialite.IsChecked = $true
    $Filtres.OngletConfidentialite.Champ.Text = 'publicit'; Update-Pied
    $visibles = @(Get-RangeesConfidentialite | Where-Object { $_.Bloc.Visibility -eq 'Visible' } | ForEach-Object { $_.Reglage.Id })
    Test-Egal 'ne montre que ce qui correspond, même après une mise à jour' "$($visibles -contains 'Publicite') $($visibles -contains 'Telemetrie') $($visibles -contains 'DiagnosticEdge')" 'True False False'
    $Filtres.OngletConfidentialite.Champ.Text = ''; Update-Pied
    Test-Egal 'champ vide : tout revient, sauf les programmes absents' "$($Rangees.Telemetrie.Bloc.Visibility) $($Rangees.DiagnosticEdge.Bloc.Visibility)" 'Visible Collapsed'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { if ($Fenetre) { $Fenetre.Close() }; Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
