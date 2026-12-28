# Vérifie la vue « Au démarrage », les onglets Outils et Mises à jour, la confidentialité et le point de restauration.
# Tout se passe dans une clé de registre et un dossier de test : aucun vrai programme n'est lancé, coupé ou installé.
#   powershell -STA -File Tests-Outils.ps1
#   powershell -STA -File Tests-Outils.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorOutils-$PID"
$CleTest = "HKCU:\Software\OptiMonorTestOutils-$PID"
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
function Invoke-Interrupteur($Bouton) { $Bouton.IsChecked = -not $Bouton.IsChecked; Invoke-Clic $Bouton }   # un vrai clic bascule d'abord le bouton
function Save-Image([string]$Nom, [string]$Page) {
    if (-not $Captures) { return }
    foreach ($bas in $false, $true) {
        if ($Page) { if ($bas) { $UI[$Page].ScrollToBottom() } else { $UI[$Page].ScrollToTop() } } elseif ($bas) { return }
        Wait-Fenetre -Secondes 0.4
        $racine = $Fenetre.Content
        $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
        $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
        $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
        $image.Render($fond); $image.Render($racine)
        $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
        $flux = [IO.File]::Create((Join-Path $Captures "$Nom$(if ($bas) { '-bas' }).png")); $png.Save($flux); $flux.Close()
    }
}
# Les boutons d'une ligne : « Site, Installer ».
function Get-Boutons($Ligne) { @($Ligne.Droite.Children | ForEach-Object { "$($_.Content -replace [char]0xE72C, '(o)' -replace [char]0xED1A, '(x)')$(if (-not $_.IsEnabled) { ' (gris)' })" }) -join ', ' }
function Get-Bouton($Ligne, [string]$Texte) { $Ligne.Droite.Children | Where-Object { $_.Content -eq $Texte } | Select-Object -First 1 }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils', 'Outils') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    $script:Maj = $null; $script:OutilsPresents = $null
    # Rien de ce qui est réel ne doit bouger ni s'ouvrir.
    foreach ($f in 'Set-Alimentation', 'Start-Sommeil', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Open-Outil', 'Show-Dossier', 'Checkpoint-Computer', 'Enable-ComputerRestore') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    $script:Demandes = @()
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) { $script:Demandes += "$(if ($Admin) { 'admin ' })$($Arguments -replace '-File "[^"]*\\', '-File "')"; $script:Suite = $Ensuite; $script:Accepte }
    $script:Accepte = $true
    $script:Fonds = @()
    function Start-Fond([string]$Script, [string]$Arguments, [scriptblock]$Ensuite, [int]$Secondes) { $script:Fonds += $Script; $script:SuiteFond = $Ensuite; 'en cours' }
    function Read-Souris { }
    function Read-Batteries { }
    $script:PagesOuvertes = @()
    function Open-Page([string]$Adresse) { $script:PagesOuvertes += $Adresse }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()

    # ------------------------------------------------------ Au démarrage ------
    Write-Host 'Au démarrage : lire'
    $programme = Join-Path $Temp 'Jeu Truc\truc.exe'; New-Item -ItemType Directory -Path (Split-Path $programme) | Out-Null; Copy-Item "$env:SystemRoot\System32\where.exe" $programme
    $dossierDemarrage = Join-Path $Temp 'Demarrage'; New-Item -ItemType Directory -Path $dossierDemarrage | Out-Null
    Set-Content -LiteralPath (Join-Path $dossierDemarrage 'desktop.ini') -Value 'x'; Set-Content -LiteralPath (Join-Path $dossierDemarrage 'mon script.cmd') -Value 'x'
    $SourcesDemarrage.CU = @{ Cle = "$CleTest\Run"; Etats = "$CleTest\Etats" }
    $SourcesDemarrage.LM = @{ Cle = "$CleTest\RunLM"; Etats = "$CleTest\EtatsLM"; Admin = $true }
    $SourcesDemarrage.LM32 = @{ Cle = "$CleTest\Absent"; Etats = "$CleTest\EtatsLM32"; Admin = $true }
    $SourcesDemarrage.DossierCU = @{ Dossier = $dossierDemarrage; Etats = "$CleTest\EtatsDossier" }
    $SourcesDemarrage.DossierLM = @{ Dossier = (Join-Path $Temp 'absent'); Etats = "$CleTest\x"; Admin = $true }
    $SourcesDemarrage.Store = @{ Cle = "$CleTest\Store" }
    foreach ($c in 'Run', 'RunLM', 'Etats', 'EtatsLM', 'Store\40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet', 'Store\Societe.Appli_8wekyb3d8bbwe\Demarrage', 'Store\Societe.Appli_8wekyb3d8bbwe\AutreChose') { New-Item -Path "$CleTest\$c" -Force | Out-Null }
    $run = @{
        'Discord' = "`"$programme`" --processStart Discord.exe"; 'Truc' = "`"$programme`""; 'EpicGamesLauncher' = "`"$programme`" -silent"
        'Disparu' = '"C:\Dossier inexistant\vieux.exe" /auto'; 'Cloud2BatteryMonitor' = $programme
    }
    foreach ($n in $run.Keys) { New-ItemProperty -LiteralPath "$CleTest\Run" -Name $n -Value $run[$n] | Out-Null }
    New-ItemProperty -LiteralPath "$CleTest\RunLM" -Name 'SecurityHealth' -Value '%windir%\system32\SecurityHealthSystray.exe' -PropertyType ExpandString | Out-Null
    New-ItemProperty -LiteralPath "$CleTest\Etats" -Name 'Discord' -Value ([byte[]](6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)) | Out-Null
    New-ItemProperty -LiteralPath "$CleTest\Etats" -Name 'Truc' -Value ([byte[]](3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8)) | Out-Null
    New-ItemProperty -LiteralPath "$CleTest\Etats" -Name 'Vieux reste' -Value ([byte[]](2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)) | Out-Null
    foreach ($p in @('40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet', 2), @('Societe.Appli_8wekyb3d8bbwe\Demarrage', 4)) { New-ItemProperty -LiteralPath "$CleTest\Store\$($p[0])" -Name State -Value $p[1] | Out-Null; New-ItemProperty -LiteralPath "$CleTest\Store\$($p[0])" -Name UserEnabledStartupOnce -Value 1 | Out-Null }
    $script:FausseTache = $true
    function Get-EntreesTaches { New-EntreeDemarrage Tache '\MSIAfterburner' '"C:\Windows\System32\where.exe" /s' $script:FausseTache }
    # Les faux services : Start 2 = part avec Windows, 3 = manuel, 4 = désactivé.
    $script:FauxServices = [ordered]@{ 'nordvpn-service' = 2; NvTelemetryContainer = 2; MonAntivirus = 2; NordUpdaterService = 4; AutreManuel = 3 }
    function Get-EntreesServices {
        $coupes = @(Read-ServicesCoupes)
        foreach ($n in $script:FauxServices.Keys) { $d = $script:FauxServices[$n]; if ($d -ne 3 -or $n -in $coupes) { New-EntreeDemarrage Service $n "`"$programme`"" ($d -eq 2) $(if ($n -eq 'MonAntivirus') { 'Géré par ton antivirus' }) "Service $n" } }
    }
    # Ce qui tourne sur le faux PC, et ce que « Lancer » ouvre.
    $script:FauxProgrammes = @(); function Read-Programmes { $script:FauxProgrammes }
    $script:FauxEnMarche = @(); function Get-Service([string]$Name) { [pscustomobject]@{ Status = $(if ($Name -in $script:FauxEnMarche) { 'Running' } else { 'Stopped' }); StartType = $script:FauxDepart } }
    $script:Ouvertures = @(); $script:PanneLancement = ''; function Open-Lancement([string]$Programme, [string]$Arguments) { if ($script:PanneLancement) { throw $script:PanneLancement }; $script:Ouvertures += "$($Programme.Replace($Temp, '')) $Arguments".Trim() }
    $script:FauxStore = 'Societe.Appli_8wekyb3d8bbwe!App'; function Start-LectureStore([string]$Famille, [scriptblock]$Ensuite) { & $Ensuite @($script:FauxStore | Where-Object { $_ -like "$Famille!*" }) }
    $AttenteLancement = 0.05
    $lecture = ${function:Start-LectureDemarrage}
    function Start-LectureDemarrage([scriptblock]$Ensuite, $Suivi) { & $Ensuite @(Read-ElementsDemarrage) $Suivi }

    $vue = { param($quoi) @($UI["Liste$quoi"].Children | ForEach-Object { $b = $_; (@($LignesDemarrage.Values) + @($LignesServices.Values) + @($LignesCoupees.Values) | Where-Object { $_.Bloc -eq $b }).Nom.Text }) -join ', ' }
    $UI.VueAcceleration.IsChecked = $true; $UI.OngletApplis.IsChecked = $true; Wait-Fenetre -Secondes 0.1   # charge aussi la liste des applis
    $UI.VueDemarrage.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'ce qui se lance' (& $vue Demarrage) 'Appli, Discord, Disparu, EarTrumpet, Epic Games, HyperX Cloud 2 Battery Monitor, mon script, MSI Afterburner, Sécurité Windows'
    Test-Egal 'ce qui est coupé' (& $vue Coupes) "Mises à jour de NordVPN, $([Diagnostics.FileVersionInfo]::GetVersionInfo($programme).FileDescription)"
    Test-Egal 'services des autres logiciels' "$($UI.TitreServices.Text) : $(& $vue Services)" 'Services d''autres logiciels (3) : NordVPN, Service MonAntivirus, Statistiques de NVIDIA'
    Test-Egal 'résumé' $UI.TexteDemarrage.Text '9 programmes et 3 services se lancent avec Windows, dont 3 à couper sans risque.'
    Test-Egal 'service verrouillé' "$($LignesServices.'Service|MonAntivirus'.Etat.Text) $($LignesServices.'Service|MonAntivirus'.Bascule.Visibility) $($LignesServices.'Service|MonAntivirus'.Pourquoi.Visibility)" 'Géré par ton antivirus Collapsed Visible'
    $l = $LignesDemarrage
    Test-Egal 'programme disparu signalé' ($l.'CU|Disparu'.Description.Text -replace "`n", ' / ') 'C:\Dossier inexistant\vieux.exe / Le programme n''existe plus : c''est un reste, tu peux le couper.'
    Test-Egal 'avis' "$($l.'CU|EpicGamesLauncher'.Conseil.Text) ; $($l.'CU|Disparu'.Conseil.Text) ; $($l.'LM|SecurityHealth'.Conseil.Text) ; $($l.'CU|Discord'.Conseil.Text)" 'Conseillé : couper ; Conseillé : couper ; Conseillé : garder ; Selon ton usage'
    Test-Egal 'géré par une organisation' "$($l.'Store|Societe.Appli_8wekyb3d8bbwe\Demarrage'.Etat.Text) $($l.'Store|Societe.Appli_8wekyb3d8bbwe\Demarrage'.Bascule.Visibility)" 'Géré par une organisation Collapsed'
    Test-Egal 'tâche planifiée' ($l.'Tache|\MSIAfterburner'.Description.Text -like '*Lancé par une tâche planifiée.') 'True'
    Test-Egal 'tâche inconnue : la phrase ne se colle pas au chemin' ((Get-FicheDemarrage (New-EntreeDemarrage Tache '\Machin' '"C:\Dossier inexistant\a.ps1"' $true -Aussi $true)).Texte -match '\.ps1"?\nCette tâche') 'True'
    # Le nom ne doit pas venir du dossier où le programme est rangé.
    $fiche = { param($source, $nom, $commande, $aussi) $f = Get-FicheDemarrage (New-EntreeDemarrage $source $nom $commande $true -Aussi ([bool]$aussi)); "$($f.Nom) [$($f.Avis)]" }
    Test-Egal 'TeamSpeak n''est pas Teams, OneDrive n''est qu''un dossier' ((@('TeamSpeak', "`"$env:ProgramFiles\TeamSpeak\where.exe`""), @('Outil', "`"$env:USERPROFILE\OneDrive\outil.exe`""), @('OneDrive', "`"$env:LOCALAPPDATA\Microsoft\OneDrive\OneDrive.exe`" /background"), @('com.squirrel.Teams.Teams', 'Teams.exe') | ForEach-Object { (& $fiche CU $_[0] $_[1]) -replace ' \[.*' }) -join ', ') 'TeamSpeak, Outil, OneDrive, Microsoft Teams'
    Test-Egal 'une tâche qui fait aussi les mises à jour n''est pas conseillée à la coupure' "$(& $fiche Tache '\Adobe Acrobat Update Task' $programme $true) $(& $fiche Tache '\Creative Cloud' $programme $true) $(& $fiche Tache '\Creative Cloud' $programme $false)" 'Mises à jour d''Acrobat Reader [] Creative Cloud [] Creative Cloud [Inutile]'
    Test-Egal 'chaque partie d''iCloud a son nom' (('iCloudCKKSStartupTask', 'iCloudDriveStartupTask', 'iCloudHomeStartupTask', 'iCloudPhotosStartupTask', 'iCloudPhotoStreamsStartupTask' | ForEach-Object { & $fiche Store "AppleInc.iCloud_nzyj5cx40ttqa\$_" '' }) -join ', ') 'iCloud (mots de passe) [], iCloud Drive [], iCloud [], iCloud Photos [], iCloud (flux de photos) []'
    Test-Egal 'TrayCompact fait partie d''Opti Monor' (& $fiche CU 'TrayCompact' "`"$programme`" TrayCompact.exe") 'TrayCompact (Opti Monor) [Garder]'
    Test-Egal 'et c''est expliqué' ((Get-FicheDemarrage (New-EntreeDemarrage Tache '\Truc' $programme $true -Aussi $true)).Texte -like '* la couper arrête tout.') 'True'
    $absent = 'QZXWVU'.ToCharArray() | Where-Object { -not [IO.Directory]::Exists("$($_):\") } | Select-Object -First 1
    Test-Egal 'disque débranché : le programme n''est pas dit supprimé' "$(Test-FichierAbsent "$($absent):\Jeux\outil.exe") $(Test-FichierAbsent 'C:\Dossier inexistant\vieux.exe') $(Test-FichierAbsent $PSCommandPath)" 'False True False'
    $script = { param($c) $f = Get-FicheDemarrage (New-EntreeDemarrage CU 'Essai' $c $true); "$($f.Texte)$(if ($f.Souci) { ' !' })" }
    Test-Egal 'un script lancé par PowerShell ou cmd' (@("`"conhost.exe`" --headless powershell.exe -NoProfile -WindowStyle Hidden -File `"$PSCommandPath`"", "powershell.exe -File $env:SystemRoot\absent.ps1", '"cmd.exe" /c echo rien', "`"$env:SystemRoot\System32\rundll32.exe`" `"$env:SystemRoot\System32\shell32.dll`",Essai") | ForEach-Object { & $script $_ }) "$PSCommandPath|$env:SystemRoot\absent.ps1 !|`"cmd.exe`" /c echo rien|$env:SystemRoot\System32\shell32.dll".Split('|')
    Test-Egal 'Applis puis Événements : les titres clairs restent' (Find-Connu 'Microsoft-Windows-Kernel-Power' 41).Nom 'Arrêt brutal du PC'
    Save-Image '1-demarrage' 'PageApplis'

    Write-Host "`nAu démarrage : changer"
    $octets = { param($n, $cle = 'Etats') $v = (Get-Item "$CleTest\$cle").GetValue($n); if ($v) { "$($v[0]) $([BitConverter]::ToInt64($v, 4) -gt 0) $($v.Count)" } else { 'rien' } }
    Invoke-Interrupteur $l.'CU|Discord'.Bascule
    Test-Egal 'couper, comme le Gestionnaire des tâches' "$(& $octets Discord) / $((Get-Item "$CleTest\Run").GetValue('Discord') -eq $run.Discord) / $($UI.Statut.Text)" '7 True 12 / True / Discord ne se lancera plus avec Windows. Pour l''ouvrir quand tu en as besoin : « Lancer », dans « Coupés ».'
    Test-Egal 'la ligne passe en bas' "$([bool]$LignesDemarrage.'CU|Discord') $([bool]$LignesCoupees.'CU|Discord') $($LignesCoupees.'CU|Discord'.Bascule.IsChecked)" 'False True False'
    Invoke-Interrupteur $LignesCoupees.'CU|Discord'.Bascule
    Test-Egal 'remettre comme avant' "$(& $octets Discord) / $($UI.Statut.Text)" '6 False 12 / Discord se lancera avec Windows.'
    Invoke-Interrupteur $LignesDemarrage.'CU|EpicGamesLauncher'.Bascule
    Test-Egal 'jamais réglé jusque-là' (& $octets EpicGamesLauncher) '3 True 12'
    Invoke-Interrupteur $LignesDemarrage.'DossierCU|mon script.cmd'.Bascule
    Test-Egal 'fichier du dossier Démarrage' "$(& $octets 'mon script.cmd' 'EtatsDossier') $(Test-Path -LiteralPath (Join-Path $dossierDemarrage 'mon script.cmd'))" '3 True 12 True'
    Invoke-Interrupteur $LignesDemarrage.'Store|40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet'.Bascule
    $store = Get-ItemProperty "$CleTest\Store\40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet"
    Test-Egal 'appli du Store' "$($store.State) $($store.UserEnabledStartupOnce)" '1 1'
    Invoke-Interrupteur $LignesDemarrage.'LM|SecurityHealth'.Bascule
    Test-Egal 'pour tous les comptes : avec autorisation' "$($script:Demandes -join '|') / $(& $octets SecurityHealth EtatsLM)" 'admin -File "Demarrage.ps1" -EntreeSource LM -EntreeNom "SecurityHealth" -EntreeEtat Coupe / rien'
    Test-Egal 'la ligne attend la vraie réponse' $LignesDemarrage.'LM|SecurityHealth'.Bascule.IsChecked 'True'
    Set-EntreeDemarrage LM SecurityHealth $false; & $script:Suite $null
    Test-Egal 'une fois fait' "$([bool]$LignesCoupees.'LM|SecurityHealth') $($UI.Statut.Text)" 'True Sécurité Windows ne se lancera plus avec Windows. Pour l''ouvrir quand tu en as besoin : « Lancer », dans « Coupés ».'
    $script:Demandes = @(); $script:Accepte = $false
    Invoke-Interrupteur $LignesDemarrage.'Tache|\MSIAfterburner'.Bascule
    Test-Egal 'autorisation refusée' "$($script:Demandes -join '|') / $($LignesDemarrage.'Tache|\MSIAfterburner'.Bascule.IsChecked) / $($UI.Statut.Text)" 'admin -File "Demarrage.ps1" -EntreeSource Tache -EntreeNom "\MSIAfterburner" -EntreeEtat Coupe / True / Autorisation refusée : rien n''a changé pour MSI Afterburner.'
    $script:Accepte = $true; $script:Demandes = @()
    Invoke-Interrupteur $LignesServices.'Service|nordvpn-service'.Bascule
    $script:FauxServices['nordvpn-service'] = 3; & $script:Suite $null
    Test-Egal 'couper un service : il passe en manuel et reste dans la liste' "$($script:Demandes -join '|') / $([bool]$LignesCoupees.'Service|nordvpn-service') $([bool]$LignesCoupees.'Service|AutreManuel') / $($UI.Statut.Text)" 'admin -File "Demarrage.ps1" -EntreeSource Service -EntreeNom "nordvpn-service" -EntreeEtat Coupe / True False / NordVPN ne se lancera plus avec Windows, à partir du prochain redémarrage. Pour l''ouvrir quand tu en as besoin : « Lancer », dans « Coupés ».'
    Invoke-Interrupteur $LignesCoupees.'Service|nordvpn-service'.Bascule
    & $script:Suite $null
    Test-Egal 'refusé par Windows : la ligne ne ment pas' "$([bool]$LignesCoupees.'Service|nordvpn-service') $($LignesCoupees.'Service|nordvpn-service'.Bascule.IsChecked) / $($UI.Statut.Text)" 'True False / NordVPN : le changement n''a pas été pris en compte.'
    $script:FauxServices['nordvpn-service'] = 2; Update-Demarrage
    Test-Egal 'remis en route' ([bool]$LignesServices.'Service|nordvpn-service') 'True'
    # Notre propre programme : sa tâche disparaît quand plus rien n'en a besoin.
    $gardes = @{}; foreach ($f in 'Get-EntreesTaches', 'Set-DemarrageLogos', 'Read-Barre') { $gardes[$f] = (Get-Item "function:$f").ScriptBlock }
    $script:FauxLogos = $true; $script:LogosUtiles = $true
    function Get-EntreesTaches { if ($script:FauxLogos) { New-EntreeDemarrage Tache "\$NomDemarrage" "`"$ExeBatteries`" demarrage" $true } }
    function Set-DemarrageLogos([bool]$Actif) { $script:FauxLogos = $script:LogosUtiles }
    function Read-Barre { @{ Actif = $true; Demarrage = $false; Jeux = $script:LogosUtiles; Icones = $false; Raccourcis = $script:LogosUtiles } }
    Update-Demarrage; Invoke-Interrupteur $LignesDemarrage."Tache|\$NomDemarrage".Bascule
    $encore = $UI.Statut.Text; $script:LogosUtiles = $false; Update-Demarrage; Invoke-Interrupteur $LignesDemarrage."Tache|\$NomDemarrage".Bascule
    Test-Egal 'couper nos logos : ce qui en a encore besoin est dit' $encore 'Les logos ne s''afficheront plus au démarrage. Leur programme se lance encore, pour le profil qui change tout seul, l''icône d''Opti Monor.'
    Test-Egal 'plus rien n''en a besoin : la ligne part, sans parler d''échec' "$([bool]$LignesDemarrage."Tache|\$NomDemarrage") $($UI.Statut.Text)" 'False Les logos ne s''afficheront plus au démarrage. Pour les remettre : onglet Batteries.'
    foreach ($f in $gardes.Keys) { Set-Item "function:$f" $gardes[$f] }; Update-Demarrage
    $crochets = [IO.Directory]::CreateDirectory("$Temp\Jeux [SSD]").FullName
    Start-Process cmd.exe -ArgumentList '/c echo recu' -WindowStyle Hidden -Wait -RedirectStandardOutput (New-Sortie "$crochets\sortie.txt")
    Test-Egal 'un dossier avec des crochets' ([IO.File]::ReadAllText("$crochets\sortie.txt").Trim()) 'recu'

    Write-Host "`nAu démarrage : lancer à la main"
    $bouton = { param($cle) $c = $LignesCoupees[$cle]; "$($c.Etat.Text)/$($c.Conseil.Text)/$($c.Lancer.Visibility)" }
    Test-Egal 'proposé pour ce qui est coupé, pas pour le reste' "$(& $bouton 'CU|Truc') $($LignesDemarrage.'CU|Discord'.Lancer.Visibility) $($LignesServices.'Service|MonAntivirus'.Lancer.Visibility)" 'Coupé/Selon ton usage/Visible Collapsed Collapsed'
    $lancer = { param($cle) $LignesCoupees[$cle].Lancer.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }
    $script:Ouvertures = @(); & $lancer 'CU|EpicGamesLauncher'
    Test-Egal 'ouvert comme Windows l''aurait fait' "$($script:Ouvertures -join '|') / $($UI.Statut.Text)" '\Jeu Truc\truc.exe -silent / Epic Games s''ouvre...'
    $script:FauxProgrammes = @(@{ Nom = 'truc.exe'; Chemin = $programme }); Wait-Fenetre { $UI.Statut.Text -notlike '*...' } 3
    Test-Egal 'il tourne : dit, et plus de bouton' "$($UI.Statut.Text) / $(& $bouton 'CU|EpicGamesLauncher') $(& $octets EpicGamesLauncher)" 'Epic Games est ouvert, pour cette fois : il ne part toujours pas avec Windows. / Coupé/Ouvert en ce moment/Collapsed 3 True 12'
    $script:FauxProgrammes = @(); $script:Ouvertures = @(); Update-Demarrage; & $lancer 'DossierCU|mon script.cmd'; Wait-Fenetre { $UI.Statut.Text -notlike '*...' } 3
    Test-Egal 'fichier du dossier Démarrage, fini aussitôt' "$($script:Ouvertures -join '|') / $($UI.Statut.Text)" '\Demarrage\mon script.cmd / mon script a été lancé.'
    $script:PanneLancement = 'L''opération a été annulée par l''utilisateur.'; & $lancer 'CU|Truc'; $script:PanneLancement = ''
    Test-Egal 'refusé' ($UI.Statut.Text -like '* ne s''est pas ouvert : L''opération a été annulée par l''utilisateur.') 'True'
    Invoke-Interrupteur $LignesDemarrage.'CU|Disparu'.Bascule
    Test-Egal 'programme disparu : rien à lancer' "$(& $bouton 'CU|Disparu') $($UI.Statut.Text)" 'Coupé/Conseillé : couper/Collapsed Disparu ne se lancera plus avec Windows. Tu peux le remettre ici quand tu veux.'
    $script:Ouvertures = @(); & $lancer 'Store|40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet'
    Test-Egal 'appli du Store absente du menu Démarrer' "$($script:Ouvertures.Count) $($UI.Statut.Text)" '0 EarTrumpet ne peut pas s''ouvrir d''ici : passe par le menu Démarrer.'
    $script:FauxStore = '40459File.EarTrumpet_1sdd7yawvg6ne!EarTrumpet'; & $lancer 'Store|40459File.EarTrumpet_1sdd7yawvg6ne\EarTrumpet'
    $script:FauxProgrammes = @(@{ Nom = 'EarTrumpet.exe'; Chemin = 'C:\Program Files\WindowsApps\40459File.EarTrumpet_2.3_x86__1sdd7yawvg6ne\EarTrumpet\EarTrumpet.exe' }); Wait-Fenetre { $UI.Statut.Text -notlike '*...' } 3
    Test-Egal 'appli du Store' "$($script:Ouvertures -join '|') / $($UI.Statut.Text)" 'shell:AppsFolder\40459File.EarTrumpet_1sdd7yawvg6ne!EarTrumpet / EarTrumpet est ouvert, pour cette fois : il ne part toujours pas avec Windows.'
    $script:Demandes = @(); $script:Accepte = $false; & $lancer 'Service|NordUpdaterService'
    Test-Egal 'service : autorisation refusée' "$($script:Demandes -join '|') / $($UI.Statut.Text)" 'admin -File "Demarrage.ps1" -EntreeSource Service -EntreeNom "NordUpdaterService" -EntreeEtat Lancer / Autorisation refusée : Mises à jour de NordVPN n''est pas lancé.'
    $script:Accepte = $true; & $lancer 'Service|NordUpdaterService'; & $script:Suite $null; $premier = $UI.Statut.Text
    & $lancer 'Service|NordUpdaterService'; $script:FauxEnMarche = @('NordUpdaterService'); & $script:Suite $null
    Test-Egal 'service : raté, puis ouvert' "$premier / $($UI.Statut.Text) / $(& $bouton 'Service|NordUpdaterService')" 'Mises à jour de NordVPN n''a pas voulu s''ouvrir. / Mises à jour de NordVPN est ouvert, pour cette fois : il ne part toujours pas avec Windows. / Coupé/Ouvert en ce moment/Collapsed'
    $ouvert = { param($commande, $fichier, $source = 'CU') Test-EntreeOuverte (New-EntreeDemarrage $source 'x' $commande $false) @(@{ Nom = 'svchost.exe'; Chemin = '' }, @{ Nom = Split-Path $fichier -Leaf; Chemin = $(if ($fichier -like '*\*') { $fichier }) }) }
    Test-Egal 'reconnu : Discord derrière Update.exe, un anti-triche qui cache son chemin' "$(& $ouvert '"C:\D\Update.exe" --processStart Discord.exe' 'C:\D\app-1.2\Discord.exe') $(& $ouvert '"C:\Riot\vgtray.exe"' 'vgtray.exe') $(& $ouvert '"C:\A\x.exe" -y' 'C:\B\x.exe') $(& $ouvert '"C:\A\x.exe"' 'C:\A\y.exe')" 'True True False False'
    Test-Egal 'Vanguard : prévenu qu''il faut parfois redémarrer' "$((Get-FicheDemarrage (New-EntreeDemarrage LM 'Riot Vanguard' '"C:\Riot\vgtray.exe"' $false)).Suite -like '*redémarre le PC*') $((Get-FicheDemarrage (New-EntreeDemarrage Service 'vgc' '"C:\Riot\vgc.exe"' $false)).Nom)" 'True Riot Vanguard'
    # Ouvrir un service désactivé : permis un instant, puis remis comme il était, même si ça rate.
    $script:Suivi = @(); function Set-Service([string]$Name, [string]$StartupType) { $script:Suivi += $StartupType }; function Start-Service([string]$Name) { $script:Suivi += 'ouvre'; if ($script:PanneService) { throw 'non' } }
    $ordre = { param($depart, $panne) $script:FauxDepart = $depart; $script:PanneService = $panne; $script:Suivi = @(); try { Start-ServiceCoupe x } catch { $script:Suivi += 'raté' }; $script:Suivi -join ' ' }
    Test-Egal 'service désactivé ou manuel' "$(& $ordre Manual) / $(& $ordre Disabled) / $(& $ordre Disabled $true)" 'ouvre / Manual ouvre Disabled / Manual ouvre Disabled raté'
    Remove-Item Function:Set-Service, Function:Start-Service
    $script:FauxProgrammes = @(); $script:FauxEnMarche = @(); Update-Demarrage
    Save-Image '1b-lancer' 'PageApplis'

    # Une lecture lente qui revient après une plus récente ne compte pas.
    $rapide = ${function:Start-LectureDemarrage}; $script:Lentes = @()
    function Start-LectureDemarrage([scriptblock]$Ensuite, $Suivi) { $script:Lentes += @{ Ensuite = $Ensuite; Suivi = $Suivi } }
    Update-Demarrage; Update-Demarrage
    & $script:Lentes[1].Ensuite @(Read-ElementsDemarrage) $script:Lentes[1].Suivi; & $script:Lentes[0].Ensuite @() $script:Lentes[0].Suivi
    Test-Egal 'une lecture en retard ne compte pas' ($script:ElementsDemarrage.Count -gt 5) 'True'
    ${function:Start-LectureDemarrage} = $rapide
    $script:Occupe = $true; Update-Pied; $pendant = $UI.ListeDemarrage.IsEnabled; $script:Occupe = $false; Update-Pied
    Test-Egal 'grisé pendant une tâche, puis de nouveau actif' "$pendant $($UI.ListeDemarrage.IsEnabled) $($UI.ListeCoupes.IsEnabled)" 'False True True'
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'Demarrage.ps1') -EntreeSource Inconnue -EntreeNom x -EntreeEtat Coupe
    Test-Egal 'lancé à part avec une mauvaise demande' $LASTEXITCODE '1'

    # ------------------------------------------------------------ Outils ------
    Write-Host "`nOutils : trouver"
    $bureau = Join-Path $Temp 'Bureau'
    $poser = { param($chemin, $date) $f = Join-Path $bureau $chemin; New-Item -ItemType Directory -Path (Split-Path $f) -Force | Out-Null; Copy-Item "$env:SystemRoot\System32\where.exe" $f; (Get-Item $f).LastWriteTime = [datetime]$date; $f }
    $vieux = & $poser 'Outils\Autoruns.exe' '2019-06-28'; $recent = & $poser 'Suite\Autoruns64.exe' '2026-06-17'
    foreach ($f in 'Suite\autorunsc.exe', 'Suite\autorunsc64.exe', 'Suite\Autoruns64a.exe', 'Suite\Autoruns.exe', 'node_modules\x\geek.exe', 'a\b\c\d\e\geek.exe') { [void](& $poser $f '2026-06-17') }
    [void](& $poser 'geek (1).exe' '2020-01-01'); [void](& $poser 'RustDesk.exe' '2025-12-11'); $hw = & $poser 'Programmes\HWiNFO64\HWiNFO64.EXE' '2026-05-26'; $ab = & $poser 'Programmes\Afterburner\MSIAfterburner.exe' '2025-09-29'
    $installes = @(
        [pscustomobject]@{ Nom = 'HWiNFO® 64'; Version = '8.48'; Dossier = (Split-Path $hw); Icone = "$hw,0"; Retrait = '' }
        [pscustomobject]@{ Nom = 'MSI Afterburner 4.6.6'; Version = '4.6.6'; Dossier = ''; Icone = "`"$(Split-Path $ab)\uninstall.exe`""; Retrait = '' }
        [pscustomobject]@{ Nom = 'Parsec'; Version = '150'; Dossier = 'C:\Nulle part'; Icone = ''; Retrait = 'MsiExec.exe /X{1}' }
    )
    $r = Find-Outils $installes @((Join-Path $bureau 'Outils'), (Join-Path $bureau 'Suite'), $bureau)
    $dire = { param($cle) @($r[$cle] | ForEach-Object { "$(if ($_.Fichier) { Split-Path $_.Fichier -Leaf } else { 'introuvable' })$(if ($_.Installe) { '*' })" }) -join ', ' }
    Test-Egal 'copies : la plus récente d''abord, une par dossier' (& $dire Autoruns) 'Autoruns64.exe, Autoruns.exe'
    Test-Egal 'programme installé, par son icône ou son dossier' "$(& $dire HWiNFO) ; $(& $dire Afterburner)" 'HWiNFO64.EXE* ; MSIAfterburner.exe*'
    Test-Egal 'installé mais programme introuvable' (& $dire Parsec) 'introuvable*'
    Test-Egal 'ni trop profond, ni dans les dossiers de code' (& $dire Geek) 'geek (1).exe'
    ConvertTo-Json -InputObject $r -Depth 4 | Set-Content -LiteralPath (Join-Path $Temp 'inventaire.json') -Encoding UTF8

    Write-Host "`nOutils : réponse de winget"
    $table = @(
        'Échec de la tentative de mise à jour de la source : winget'
        'Nom                                              ID                                             Version            Disponible'
        '-------------------------------------------------------------------------------------------------------------------------------------'
        '7-Zip 26.02 (x64)                                7zip.7zip                                      26.02              26.03'
        'HWiNFO® 64                                       REALiX.HWiNFO                                  8.48               8.54'
        'Microsoft Windows Desktop Runtime - 8.0.19 (x64) Microsoft.DotNet.DesktopRuntime.8              8.0.19             8.0.31'
        'Ubisoft Connect                                  Ubisoft.Connect                                < 174.0.0.13368    174.0.0.13368'
        'Un nom beaucoup trop long pour la fenêtre        Editeur.Logiciel.Au.Nom.Coup…                  1.0                2.0'
        '19 mises à niveau disponibles.'
        '2 package(s) a(ont) des numéros de version qui ne peuvent pas être déterminés. Utilisez --include-unknown pour afficher tous les résultats.'
    )
    $lus = @(ConvertFrom-TableWinget $table)
    Test-Egal 'le tableau, ligne par ligne' (@($lus | ForEach-Object { "$($_.Nom)|$($_.Id)|$($_.Version)|$($_.Derniere)" }) -join ' ; ') '7-Zip 26.02 (x64)|7zip.7zip|26.02|26.03 ; HWiNFO® 64|REALiX.HWiNFO|8.48|8.54 ; Microsoft Windows Desktop Runtime - 8.0.19 (x64)|Microsoft.DotNet.DesktopRuntime.8|8.0.19|8.0.31 ; Ubisoft Connect|Ubisoft.Connect|avant 174.0.0.13368|174.0.0.13368'
    Test-Egal 'rien à mettre à jour' @(ConvertFrom-TableWinget 'Aucun package installé ne correspond aux critères.').Count '0'

    Write-Host "`nOnglet Outils"
    $script:Carte = [pscustomobject]@{ Marque = 'AMD'; Nom = 'RX'; Version = '1' }
    function Test-Winget { $true }
    function Test-LogosActifs { $true }
    function Get-ExeRevo { $programme }
    function Get-VersionExe([string]$Fichier) { if ($Fichier) { '2.7.2' } }
    ConvertTo-Json -InputObject ([ordered]@{ Date = '2026-12-22T20:00:00'; Revo = @{ Version = '2.7.5'; Page = 'https://www.revouninstaller.com/' }; Windows = @{ Installee = '2026-09-19T10:00:00' }; Winget = @{ Index = '2026-10-02'; Liste = $lus } }) -Depth 5 | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    $Rangees.MisesAJour.Lu = 'Partiel'
    # « Sur ton PC (2) : [Diagnostic] HWiNFO ; ... », dans l'ordre de l'écran.
    function Get-Rangement($Panneau) { @(foreach ($e in $Panneau.Children) { if ($e -is [Windows.Controls.TextBlock]) { $e.Text } else { @($e.Child.Children | ForEach-Object { if ($_ -is [Windows.Controls.TextBlock]) { "[$($_.Text)]" } else { $_.FindName('Titre').Text } }) -join ' ' } }) -join ' / ' }
    $fleche = [string][char]0xE72C; $oeil = [string][char]0xED1A
    $UI.OngletOutils.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    $o = $LignesOutils
    $dit = { param($l) @($l.Detail.Text, $l.Etat.Text | Where-Object { $_ }) -join ' / ' }
    Test-Egal 'première ouverture : le PC est lu, et rien ne passe pour absent en attendant' "$($script:Fonds -join ',') / $($UI.TexteOutils.Text) / $($UI.ListeOutils.Children.Count)" 'Outils.ps1 / Je regarde ce qui est déjà sur ton PC... / 0'
    Copy-Item (Join-Path $Temp 'inventaire.json') $FichierOutils; & $script:SuiteFond $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'sur ton PC d''abord, puis ce qui n''est pas installé' (Get-Rangement $UI.ListeOutils) 'Sur ton PC (7) / [Diagnostic] HWiNFO [Nettoyage] Revo Uninstaller Geek Uninstaller [Réglages de Windows] Autoruns [Pilotes et carte graphique] MSI Afterburner [Accès à distance] RustDesk Parsec / Pas installés (15) / [Diagnostic] CrystalDiskInfo WhoCrashed UserDiag LatencyMon [Tests de stabilité] OCCT CoreCycler MemTest86 [Nettoyage] Device Cleanup Tool [Réglages de Windows] O&O ShutUp10++ Winaero Tweaker [Pilotes et carte graphique] Display Driver Uninstaller (DDU) AMD Cleanup Utility [Périphériques] Logitech G HUB DSX [Musique] Spotify personnalisé'
    Test-Egal 'plus de texte d''attente' $UI.TexteOutils.Visibility 'Collapsed'
    Test-Egal 'mise à jour disponible' "$(& $dit $o.HWiNFO) [$(Get-Boutons $o.HWiNFO)]" 'Températures, fréquences et tensions en direct. / Version 8.48. La 8.54 est disponible. [Mettre à jour, Ouvrir]'
    Test-Egal 'pas sur ce PC' "$(& $dit $o.Occt) [$(Get-Boutons $o.Occt)]" 'Met le processeur, la mémoire et la carte graphique à l''épreuve, et compte les erreurs. [Site, Installer]'
    Test-Egal 'sans winget : le site' (Get-Boutons $o.UserDiag) 'Télécharger sur le site'
    Test-Egal 'rien à trouver sur le PC' "$(& $dit $o.MemTest86) [$(Get-Boutons $o.MemTest86)]" 'Teste la mémoire depuis une clé USB, avant que Windows démarre. [Télécharger sur le site]'
    Test-Egal 'plusieurs copies' "$($o.Autoruns.Etat.Text -replace 'Version [\d.]+', 'Version x') [$(Get-Boutons $o.Autoruns)]" 'Version x, sans installation. Tu en as 2 copies, la plus vieille de 2019. [Voir les copies, Ouvrir]'
    Test-Egal 'doublon signalé' ($o.Geek.Etat.Text -like '*Revo fait la même chose : un seul des deux suffit.') 'True'
    Test-Egal 'deux accès à distance' ($o.Parsec.Etat.Text -like '*Garde seulement celui que tu utilises : c''est plus sûr.') 'True'
    Test-Egal 'installé sans programme trouvé : rien à ouvrir' (Get-Boutons $o.Parsec) ''
    Test-Egal 'Revo : à jour et ouvrir' (Get-Boutons $o.Revo) 'Mettre à jour, Ouvrir'
    Test-Egal 'seulement ce qui va avec la carte' "$([bool]$o.AmdCleanup) $([bool]$o.NvCleanstall)" 'True False'
    Test-Egal 'montré seulement s''il est là' "$([bool]$o.Cloud2.Bloc.Parent) $([bool]$o.Geek.Bloc.Parent)" 'False True'
    Test-Egal 'plus de Battery Hub' "[$($o.BatteryHub)]" '[]'
    Save-Image '2-outils' 'PageOutils'
    Set-ChampFiltre OngletOutils 'crystal'; Wait-Fenetre -Secondes 0.1
    $vus = { @($UI.ListeOutils.Children | ForEach-Object { if ($_.Visibility -ne 'Visible') { return }; if ($_ -is [Windows.Controls.TextBlock]) { $_.Text } else { @($_.Child.Children | Where-Object { $_.Visibility -eq 'Visible' } | ForEach-Object { if ($_ -is [Windows.Controls.TextBlock]) { "[$($_.Text)]" } else { $_.FindName('Titre').Text } }) -join ' ' } }) -join ' / ' }
    Test-Egal 'filtrer : le bloc et la catégorie restent avec la ligne' (& $vus) 'Pas installés (15) / [Diagnostic] CrystalDiskInfo'
    Save-Image '2b-outils-filtre'
    Set-ChampFiltre OngletOutils ''; Wait-Fenetre -Secondes 0.1
    Test-Egal 'filtre vidé : tout revient' ((& $vus) -eq (Get-Rangement $UI.ListeOutils)) 'True'
    $script:Fonds = @(); $UI.OngletAccueil.IsChecked = $true; $UI.OngletOutils.IsChecked = $true
    $script:Inventaire = $null; $script:DateInventaire = (Get-Date).AddMinutes(-6); $UI.OngletAccueil.IsChecked = $true; $UI.OngletOutils.IsChecked = $true
    Test-Egal 'revenir : le PC est relu, mais pas plus d''une fois toutes les 5 minutes' ($script:Fonds -join ',') 'Outils.ps1'
    $script:Inventaire = $null
    Invoke-Clic (Get-Bouton $o.Autoruns 'Voir les copies')
    Test-Egal 'fenêtre des copies' "$($UI.TitreFiche.Text) / $(@($UI.LignesFiche.Children | ForEach-Object { ($_.FindName('Detail').Text -replace 'Version [\d.]+', 'Version x') }) -join ' ')" 'Autoruns : 2 copies / Version x, fichier du 17/06/2026. Version x, fichier du 28/06/2019.'
    Save-Image '3-copies'
    function Show-Dossier([string]$Fichier) { $script:Montre = $Fichier }
    Invoke-Clic $UI.LignesFiche.Children[1].FindName('Droite').Children[0]
    Test-Egal 'montrer la vieille copie' ($script:Montre -eq $vieux) 'True'
    Close-Fiche
    function Open-Outil([string]$Fichier) { $script:Ouvert = $Fichier }
    Invoke-Clic (Get-Bouton $o.Autoruns 'Ouvrir')
    Test-Egal 'ouvrir la plus récente' ($script:Ouvert -eq $recent) 'True'
    Invoke-Clic (Get-Bouton $o.UserDiag 'Télécharger sur le site')
    Test-Egal 'aller sur le site' $script:PagesOuvertes[-1] 'https://userdiag.com/'

    Write-Host "`nOnglet Mises à jour"
    Test-Egal 'le nombre se voit depuis les autres onglets' "$($UI.OngletMaj.Content) / $($UI.OngletOutils.Content) / $($UI.OngletMateriel.Content)" 'Mises à jour (5) / Outils / Carte graphique'
    Invoke-Clic $UI.BoutonOutils; Wait-Fenetre -Secondes 0.1
    $m = $LignesMaj
    Test-Egal '« Voir les mises à jour » y mène' $UI.OngletMaj.IsChecked 'True'
    Test-Egal 'rangé par ce qu''il y a à faire' (Get-Rangement $UI.ListeMaj) 'À mettre à jour (5) / Revo Uninstaller HWiNFO 7-Zip 26.02 (x64) Microsoft Windows Desktop Runtime - 8.0.19 (x64) Ubisoft Connect / À jour (2) / MSI Afterburner Parsec / Pas vérifié (2) / Opti Monor Pilote AMD / À vérifier toi-même (5) / BIOS de la carte mère Windows Geek Uninstaller Autoruns RustDesk'
    Test-Egal 'un outil à mettre à jour : les deux chemins' "$($m.HWiNFO.Detail.Text) [$(Get-Boutons $m.HWiNFO)]" 'Version 8.48. La version 8.54 est disponible. [(x), (o), Télécharger sur le site, Mettre à jour]'
    Test-Egal 'Revo aussi' (Get-Boutons $m.Revo) '(x), (o), Télécharger sur le site, Mettre à jour'
    Test-Egal 'un autre logiciel du PC' "$($m.'winget:7zip.7zip'.Detail.Text) [$(Get-Boutons $m.'winget:7zip.7zip')]" 'Version 26.02. La version 26.03 est disponible. [(x), Mettre à jour]'
    Test-Egal 'à jour : seulement la flèche' "$($m.Parsec.Detail.Text) [$(Get-Boutons $m.Parsec)]" 'Version 150, à jour. [(o)]'
    Test-Egal 'sans installation : à comparer sur le site' "$($m.Geek.Detail.Text -replace 'Version [\d.]+', 'Version x') [$(Get-Boutons $m.Geek)]" 'Version x, sans installation. Compare le numéro sur le site. [(o), Télécharger sur le site]'
    Test-Egal 'liste de winget trop vieille' ($UI.TexteMaj.Text -like 'La liste de winget date du 02/10/2026 : Windows Update est bloqué sur ce PC*') 'True'
    Save-Image '4-maj' 'PageMaj'
    Invoke-Clic (Get-Bouton $m.HWiNFO 'Télécharger sur le site')
    Test-Egal 'aller sur le site de l''outil' $script:PagesOuvertes[-1] 'https://www.hwinfo.com/download/'
    Set-ChampFiltre OngletMaj '7-zip'; Wait-Fenetre -Secondes 0.1
    Test-Egal 'filtrer : les autres parties s''effacent' (@($UI.ListeMaj.Children | Where-Object { $_.Visibility -eq 'Visible' -and $_ -is [Windows.Controls.TextBlock] } | ForEach-Object { $_.Text }) -join ' ') 'À mettre à jour (5)'
    Set-ChampFiltre OngletMaj ''
    $UI.OngletAccueil.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'la tuile de l''accueil compte pareil' "$($UI.ValeurMaj.Text) / $($UI.DetailTuileMaj.Text)" '5 disponibles / Revo Uninstaller, HWiNFO et 3 autres'
    Invoke-Clic $UI.TuileMaj
    Test-Egal 'et ouvre l''onglet' $UI.OngletMaj.IsChecked 'True'

    $gardee = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8
    Invoke-Clic (Get-Bouton $m.'winget:7zip.7zip' $oeil)
    Test-Egal 'laissé de côté : il ne compte plus' "$($UI.OngletMaj.Content) / $(@(Get-ChoixMaj | Where-Object { $_.Nom -like '7-Zip*' }).Count) / $((Get-Rangement $UI.ListeMaj) -replace '^.* / (?=Laissés)')" 'Mises à jour (4) / 0 / Laissés de côté (1) / 7-Zip 26.02 (x64)'
    Test-Egal 'il peut revenir' "$($m.'winget:7zip.7zip'.Detail.Text) [$(Get-Boutons $m.'winget:7zip.7zip')] $($UI.Statut.Text)" 'Version 26.02. La version 26.03 est disponible. [Proposer à nouveau] 7-Zip 26.02 (x64) ne sera plus proposé. Il est rangé en bas de la page, dans « Laissés de côté ».'
    Save-Image '4b-laisse' 'PageMaj'
    Invoke-Clic (Get-Bouton $m.HWiNFO $oeil)
    Test-Egal 'plusieurs, et c''est retenu' "$((Read-Options).MajIgnorees -join ' ') $($UI.OngletMaj.Content)" 'winget:7zip.7zip HWiNFO Mises à jour (3)'
    Invoke-Clic (Get-Bouton $m.HWiNFO 'Proposer à nouveau'); Invoke-Clic (Get-Bouton $m.'winget:7zip.7zip' 'Proposer à nouveau')
    Test-Egal 'tout est de nouveau proposé' "$(@(Get-MajIgnorees).Count) $($UI.OngletMaj.Content) $((Get-Rangement $UI.ListeMaj) -like '*Laissés*')" '0 Mises à jour (5) False'

    $script:Fonds = @(); Invoke-Clic $UI.BoutonRechercher
    Test-Egal 'pendant la recherche : les lignes restent à leur place' "$($script:Fonds -join ',') / $($UI.BoutonRechercher.Content) $($UI.BoutonRechercher.IsEnabled) / $($m.HWiNFO.Detail.Text) / $($UI.ListeMaj.Children[0].Text)" 'Outils.ps1,MisesAJour.ps1 / Recherche en cours... False / Installé : 8.48. Recherche en cours... / À mettre à jour (5)'
    $script:Recherche = $null; $script:Inventaire = $null
    Complete-Recherche $false $true
    Test-Egal 'bilan de la recherche' $UI.Statut.Text '5 mises à jour disponibles.'
    Complete-Recherche $false $false
    Test-Egal 'recherche interrompue : pas « rien de nouveau »' $UI.Statut.Text 'La recherche n''est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.'
    '{"Date":"2026-12-22T20:00:00","Revo":{"Erreur":"pas de réponse"},"Pilote":{"Erreur":"pas de réponse"},"Windows":null,"Winget":{"Index":"2026-10-02","Liste":[]}}' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    Complete-Recherche $false $true
    Test-Egal 'des sites muets : c''est dit' $UI.Statut.Text 'Rien de nouveau. 2 sites n''ont pas répondu : réessaie plus tard.'
    Test-Egal 'winget n''a rien trouvé : tout est à jour' "$($UI.OngletMaj.Content) / $($UI.ListeMaj.Children[0].Text) / $($m.HWiNFO.Detail.Text)" 'Mises à jour / À jour (3) / Version 8.48, à jour.'
    # Pas d'Internet : ce qui était connu reste proposé, et la recherche d'ouverture se refera toute seule.
    '{"Date":"2026-12-22T20:00:00","OptiMonor":{"Erreur":"p"},"Revo":{"Version":"2.7.5","Erreur":"p"},"Pilote":{"Erreur":"p"},"Windows":null,"Winget":{"Index":"2026-10-02","Liste":[{"Id":"REALiX.HWiNFO","Nom":"HWiNFO","Version":"8.48","Derniere":"8.54"}]}}' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    Complete-Recherche $false $true
    Test-Egal 'pas d''Internet : c''est dit, et rien n''est oublié' "$($UI.Statut.Text) / $($UI.OngletMaj.Content) / $($m.Revo.Detail.Text)" 'Aucun site n''a répondu : vérifie ta connexion à Internet, puis réessaie. En attendant, voici ce qui était connu. / Mises à jour (2) / Version 2.7.2. La version 2.7.5 est disponible.'
    Test-Egal 'la flèche ronde répond par la panne' $(Complete-RechercheUne @{ Cle = 'Revo'; Nom = 'Revo Uninstaller'; Source = 'Revo' } $true; $UI.Statut.Text) 'Revo Uninstaller : version 2.7.2. Recherche impossible : p.'
    Test-Egal 'une recherche demandée ne se relance pas seule' $MinuteurRepriseMaj.IsEnabled 'False'
    $reprises = foreach ($i in 1..4) { Complete-Recherche $true $true; $MinuteurRepriseMaj.IsEnabled; $MinuteurRepriseMaj.Stop() }
    Test-Egal 'à l''ouverture : trois nouveaux essais, puis plus rien' "$reprises" 'True True True False'
    $script:ReprisesMaj = 0; $script:Fonds = @(); $MinuteurRepriseMaj.Interval = [timespan]::FromMilliseconds(30); Complete-Recherche $true $true; Wait-Fenetre { $script:Fonds.Count } 3
    Test-Egal 'le nouvel essai part tout seul' "$($script:Fonds -join ',') $($script:RechercheAuto) $($MinuteurRepriseMaj.IsEnabled)" 'MisesAJour.ps1 True False'
    $script:Recherche = $null; $script:ReprisesMaj = 0
    $gardee | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; Complete-Recherche $true
    $geek = (Get-CatalogueOutils).Categories.Outils | Where-Object { $_.Cle -eq 'Geek' }; $avant = $script:OutilsPresents.Geek; $listes = $script:Maj.Winget.Liste
    $script:OutilsPresents.Geek = @([pscustomobject]@{ Fichier = 'C:\x\WinGet\Packages\GeekUninstaller.GeekUninstaller_y\geek.exe'; Version = '1.5.2'; Date = ''; Installe = $false }); $script:Maj.Winget.Liste = @([pscustomobject]@{ Nom = 'Geek'; Id = @($geek.Winget)[0]; Version = '1.5.2'; Derniere = '1.5.3' })
    Test-Egal 'outil rangé par winget : sa mise à jour est annoncée' (Get-EtatOutil $geek).Nouvelle '1.5.3'
    $script:OutilsPresents.Geek = $avant; $script:Maj.Winget.Liste = $listes; Update-Recherche

    Write-Host "`nSans installation : winget dit la dernière version, le site donne le fichier"
    Test-Egal 'comparer : neuve, à jour, ou on ne sait pas' (@(@('9.8.6', '9.6'), @('9.8.6', '9.8'), @('3.8.1146', '3.8.1146.0'), @('14.31', '14.4'), @('14.31', '14.3'), @('', '1.0')).ForEach({ "$(Get-AvisPortable $_[0] $_[1])," }) -join ' ') 'Neuve, , AJour, , Neuve, ,'
    $fauxInventaire = Join-Path $Temp 'portables.json'
    '{"Geek":[{"Fichier":"C:\\x\\geek.exe","Version":"1.4","Installe":false}],"Autoruns":[{"Fichier":"C:\\x\\WinGet\\Packages\\a\\Autoruns64.exe","Version":"14.11","Installe":false}],"HWiNFO":[{"Version":"8.48","Installe":true}],"UserDiag":[{"Version":"26.6","Installe":false}],"RustDesk":[]}' | Set-Content -LiteralPath $fauxInventaire -Encoding UTF8
    $tousIds = @(Get-IdsPortables (Join-Path $Temp 'absent.json'))
    Test-Egal 'demandés à winget : seulement ceux qu''il ne suit pas' "$(@(Get-IdsPortables $fauxInventaire) -join ' ') / $($tousIds.Count -gt 10) $('Spicetify.Spicetify' -in $tousIds)" 'GeekUninstaller.GeekUninstaller / True False'
    function winget.exe { if ($args[2] -like 'Geek*') { 'Nom              ID                              Version'; '-' * 40; 'Geek Uninstaller GeekUninstaller.GeekUninstaller 1.6.1.201' } else { 'Aucun package ne correspond aux critères.' } }
    Test-Egal 'sa réponse' (ConvertTo-Json -InputObject (Get-VersionsWinget 'GeekUninstaller.GeekUninstaller', 'Rien.Rien') -Compress) '{"GeekUninstaller.GeekUninstaller":"1.6.1.201"}'
    Remove-Item function:winget.exe
    $gardeMaj = $script:Maj; $gardeOcct = $script:OutilsPresents.Occt; $gardeRust = $script:OutilsPresents.RustDesk
    $script:Maj = [pscustomobject]@{ Date = '2026-12-24T10:00:00'; Winget = [pscustomobject]@{ Liste = @(); Connues = [pscustomobject]@{ 'GeekUninstaller.GeekUninstaller' = '1.6.1.201'; 'OCBase.OCCT.Personal' = '9.8.6' } } }
    $script:OutilsPresents.Geek = @([pscustomobject]@{ Fichier = 'C:\x\geek.exe'; Version = '1.4.7.142'; Date = ''; Installe = $false }); $script:OutilsPresents.Occt = @([pscustomobject]@{ Fichier = 'C:\x\OCCT.exe'; Version = '9.8'; Date = ''; Installe = $false }); $script:OutilsPresents.RustDesk = @([pscustomobject]@{ Fichier = 'C:\x\rustdesk-1.5.5-x86_64.exe'; Version = '1.5.5'; Date = ''; Installe = $true })
    Update-Recherche; Update-Outils
    Test-Egal 'en retard : annoncé, avec son site' "$($LignesMaj.Geek.Detail.Text) [$(Get-Boutons $LignesMaj.Geek)]" 'Version 1.4.7.142, sans installation. La version 1.6.1.201 est disponible. [(x), (o), Télécharger sur le site]'
    Test-Egal 'dans Outils aussi' "$($LignesOutils.Geek.Etat.Text -replace '(disponible\.).*', '$1') [$(Get-Boutons $LignesOutils.Geek)]" 'Version 1.4.7.142, sans installation. La 1.6.1.201 est disponible. [Télécharger sur le site, Ouvrir]'
    Test-Egal 'le fichier n''en dit pas assez : à comparer' "$($LignesMaj.Occt.Detail.Text) [$(Get-Boutons $LignesMaj.Occt)]" 'Version 9.8, sans installation. Compare le numéro sur le site. [(o), Télécharger sur le site]'
    Test-Egal 'RustDesk, que winget n''a plus : son site' "$($LignesMaj.RustDesk.Detail.Text) [$(Get-Boutons $LignesMaj.RustDesk)]" 'Version 1.5.5. Compare le numéro sur le site. [Télécharger sur le site]'
    $c = @(Get-ChoixMaj | Where-Object { $_.Genre -eq 'Site' })
    Test-Egal '« Tout mettre à jour » ouvre son site' "$($c.Count) $($c[0].Nom) $($c[0].Avant) > $($c[0].Apres) $($c[0].Page) $($c[0].Note)" '1 Geek Uninstaller 1.4.7.142 > 1.6.1.201 https://geekuninstaller.com/download Sans installation : son site s''ouvrira, et tu remplaceras le fichier.'
    $script:PagesOuvertes = @(); Start-FileMaj $c; Wait-Fenetre -Secondes 0.1
    Test-Egal 'et le dit à la fin' "$($script:PagesOuvertes -join ' ') / $($UI.TitreFiche.Text) / $($UI.LignesFiche.Children[0].FindName('Detail').Text)" 'https://geekuninstaller.com/download / Mises à jour / Son site est ouvert : télécharge le fichier et mets-le à la place de l''ancien.'
    Close-Fiche
    $script:OutilsPresents.Geek[0].Version = '1.6.1.201'; Update-Recherche; Update-Outils
    Test-Egal 'remplacé : à jour' "$($LignesMaj.Geek.Detail.Text) [$(Get-Boutons $LignesMaj.Geek)] $((Get-SuivisMaj | Where-Object { $_.Cle -eq 'Geek' }).Section)" 'Version 1.6.1.201, sans installation, à jour. [(o)] AJour'
    $script:Maj.Winget | Add-Member Erreur 'winget n''a pas répondu' -Force; Update-Recherche
    Test-Egal 'winget en panne : « à jour » n''est plus promis' $LignesMaj.Geek.Detail.Text 'Version 1.6.1.201, sans installation. Compare le numéro sur le site.'
    $script:Maj = $gardeMaj; $script:OutilsPresents.Geek = $avant; $script:OutilsPresents.Occt = $gardeOcct; $script:OutilsPresents.RustDesk = $gardeRust; Update-Recherche; Update-Outils

    Write-Host "`nLa flèche ronde d'un logiciel"
    $garde = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8
    $script:Fonds = @(); Invoke-Clic (Get-Bouton $m.HWiNFO $fleche)
    Test-Egal 'pendant : lui seul le dit' "$($script:Fonds -join ',') / $($UI.Statut.Text) / $($m.HWiNFO.Detail.Text) / $($m.Revo.Detail.Text) / $(Get-Boutons $m.HWiNFO) / $($UI.BoutonRechercher.IsEnabled)" 'MisesAJour.ps1,Outils.ps1 / HWiNFO : recherche d''une mise à jour... / Installé : 8.48. Recherche en cours... / Version 2.7.2. La version 2.7.5 est disponible. / (x), (o) (gris), Télécharger sur le site, Mettre à jour / False'
    $script:Inventaire = $null; $demande = $script:RechercheUne; $script:RechercheUne = $null; Complete-RechercheUne $demande $true
    Test-Egal 'du nouveau' $UI.Statut.Text 'HWiNFO : version 8.48. La version 8.54 est disponible.'
    $script:RechercheUne = $null; $garde -replace '8\.54', '8.48' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    Complete-RechercheUne @{ Cle = 'HWiNFO'; Nom = 'HWiNFO'; Source = 'Winget' } $true
    Test-Egal 'rien de nouveau : il passe dans « À jour »' "$($UI.Statut.Text) / $(Get-Boutons $m.HWiNFO) / $((Get-Rangement $UI.ListeMaj) -replace ' / Pas vérifié.*')" 'HWiNFO : version 8.48, à jour. / (o) / À mettre à jour (4) / Revo Uninstaller 7-Zip 26.02 (x64) Microsoft Windows Desktop Runtime - 8.0.19 (x64) Ubisoft Connect / À jour (3) / HWiNFO MSI Afterburner Parsec'
    '{"Winget":{"Erreur":"winget n''a pas répondu, code 1"}}' | Set-Content -LiteralPath $FichierMaj -Encoding UTF8
    Complete-RechercheUne @{ Cle = 'HWiNFO'; Nom = 'HWiNFO'; Source = 'Winget' } $true
    Test-Egal 'winget muet : c''est dit' "$($UI.Statut.Text) / $($UI.TexteMaj.Text)" 'HWiNFO : version 8.48. Recherche impossible : winget n''a pas répondu, code 1. / Tes logiciels n''ont pas pu être vérifiés : winget n''a pas répondu, code 1.'
    $garde | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; Read-Maj; Update-Recherche

    Write-Host "`nInstaller avec winget"
    $script:Winget = @()
    function Invoke-Winget([string]$Id, [bool]$Nouveau) { $script:Winget += "$(if ($Nouveau) { 'install' } else { 'upgrade' }) $Id"; $script:FauxWinget = [pscustomobject]@{ HasExited = $false; ExitCode = 0 }; $script:FauxWinget }
    Invoke-Clic (Get-Bouton $m.HWiNFO 'Mettre à jour')
    Test-Egal 'pendant : un seul à la fois' "$($script:Winget -join '|') / $($m.HWiNFO.Detail.Text) / $(Get-Boutons $m.'winget:7zip.7zip')" 'upgrade REALiX.HWiNFO / winget le télécharge chez l''éditeur. Son installation va s''ouvrir. / (x), Mettre à jour (gris)'
    $script:Maj | Add-Member Essai 'traduit' -Force   # ce qui est à l'écran ne va pas dans le fichier
    $script:Fonds = @(); $script:FauxWinget.HasExited = $true; Wait-Fenetre { -not $script:Installation } 3
    Test-Egal 'le fichier reste tel que la recherche l''a écrit' "$([IO.File]::ReadAllText($FichierMaj).Contains('traduit')) $([bool]$script:Maj.Essai)" 'False True'
    Test-Egal 'réussi : il n''est plus à mettre à jour, le PC est relu' "$($UI.Statut.Text) / $($UI.OngletMaj.Content) / $($script:Fonds -join ',') / $(@((Get-Content $FichierMaj -Raw -Encoding UTF8 | ConvertFrom-Json).Winget.Liste).Count)" 'HWiNFO : installation terminée. / Mises à jour (4) / Outils.ps1 / 3'
    $script:Inventaire = $null
    Invoke-Clic (Get-Bouton $m.'winget:7zip.7zip' 'Mettre à jour')
    Test-Egal 'un autre logiciel' "$($script:Winget[-1]) / $($m.'winget:7zip.7zip'.Detail.Text)" 'upgrade 7zip.7zip / winget le télécharge chez l''éditeur. Son installation va s''ouvrir.'
    $script:FauxWinget.HasExited = $true; Wait-Fenetre { -not $script:Installation } 3
    Test-Egal 'il quitte la liste' "$($UI.OngletMaj.Content) $((Get-Rangement $UI.ListeMaj) -like '*7-Zip*')" 'Mises à jour (3) False'
    $script:Inventaire = $null
    $UI.OngletOutils.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    foreach ($cas in @(-1978335215, 'l''éditeur a changé son fichier depuis, winget l''a refusé par sécurité. Passe par le site.'), @(-2145844844, 'winget ne trouve plus cette version. Passe par le site.'), @(-2147012889, 'le téléchargement n''a pas abouti. Vérifie ta connexion à Internet, puis réessaie.'), @(-1978335167, 'l''éditeur demande d''accepter ses conditions. Passe par le site pour les lire.'), @(-1978334964, 'l''installation n''est pas allée au bout. Si tu ne l''as pas annulée, passe par le site.')) {
        Invoke-Clic (Get-Bouton $o.Occt 'Installer'); $script:FauxWinget.ExitCode = $cas[0]; $script:FauxWinget.HasExited = $true; Wait-Fenetre { -not $script:Installation } 3
        Test-Egal "échec $('{0:X8}' -f $cas[0])" $UI.Statut.Text "OCCT : $($cas[1])"
    }
    Test-Egal 'installer, pas mettre à jour' $script:Winget[-1] 'install OCBase.OCCT.Personal'
    $script:WingetPresent = $false; Update-Outils
    Test-Egal 'PC sans winget' "$(Get-Boutons $o.Occt) / $($UI.TexteOutils.Text -like 'winget n''est pas sur ce PC*')" 'Télécharger sur le site / True'
    $UI.OngletMaj.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'sans winget : les outils se comparent sur leur site' "$($m.Afterburner.Detail.Text) [$(Get-Boutons $m.Afterburner)] / $($UI.TexteMaj.Text -like 'winget n''est pas sur ce PC*')" 'Version 4.6.6. Compare le numéro sur le site. [Télécharger sur le site] / True'
    $script:WingetPresent = $true; Update-Recherche

    Write-Host "`nRecherche une fois par jour"
    $contenu = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8; $essais = @()
    foreach ($cas in "{`"Date`":`"$((Get-Date).AddHours(-2).ToString('s'))`",`"OptiMonor`":null}", "{`"Date`":`"$((Get-Date).AddHours(-2).ToString('s'))`",`"Revo`":{`"Version`":`"2.7.5`"}}", "{`"Date`":`"$((Get-Date).AddHours(-30).ToString('s'))`",`"OptiMonor`":null}") {
        $cas | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; $script:Fonds = @(); $script:Recherche = $null
        Start-RechercheAuto; $essais += $script:Fonds.Count
    }
    Test-Egal 'récente, écrite par l''ancienne version, d''hier' "$essais" '0 1 1'
    $script:Recherche = $null; $contenu | Set-Content -LiteralPath $FichierMaj -Encoding UTF8; Read-Maj; Update-Recherche; Update-Outils

    Write-Host "`nWindows Update, confidentialité, point de restauration"
    $UI.OngletMaj.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    $lus = $Rangees.ServiceMaj.Lu, $Rangees.MisesAJour.Lu; $Rangees.ServiceMaj.Lu = 'Active'; $Rangees.MisesAJour.Lu = 'Desactive'; Update-Recherche   # peu importe ceux de ce PC
    Test-Egal 'où en est Windows' "$($LignesMaj.Windows.Detail.Text -replace '^Windows 1[01] \S+ \([\d.]+\)', 'Windows') [$(Get-Boutons $LignesMaj.Windows)]" 'Windows. Dernière mise à jour installée le 19/09/2026. Elles sont bloquées sur ce PC : pense à les rouvrir de temps en temps pour les correctifs de sécurité. [Voir le réglage, Ouvrir Windows Update]'
    Save-Image '5-materiel'
    $Rangees.ServiceMaj.Lu = 'Desactive'; Update-Recherche
    Test-Egal 'service désactivé : c''est dit, et rien n''envoie vers une page en erreur' "$($LignesMaj.Windows.Detail.Text -replace '^.*2026\. ') [$(Get-Boutons $LignesMaj.Windows)]" 'Le service Windows Update est désactivé, même la recherche à la main ne marche pas : rallume-le de temps en temps pour les correctifs de sécurité. [Voir le réglage]'
    $Rangees.ServiceMaj.Lu, $Rangees.MisesAJour.Lu = $lus; Update-Recherche
    $script:DatePoint = [datetime]'2026-12-19T23:13:00'; $script:FauxProtege = $true
    function Get-DernierPoint { $script:DatePoint }
    function Test-Protection { $script:FauxProtege }
    Invoke-Clic (Get-Bouton $LignesMaj.Windows 'Voir le réglage'); Wait-Fenetre -Secondes 0.1
    $y = $Rangees.MisesAJour.Bloc.TranslatePoint([Windows.Point]::new(0, 0), $UI.Defilement).Y
    Test-Egal 'voir le réglage' "$($UI.OngletReglages.IsChecked) $($y -ge 0 -and $y -lt $UI.Defilement.ActualHeight)" 'True True'
    Test-Egal 'groupe Confidentialité' (@('Telemetrie', 'Publicite', 'Suggestions', 'RechercheWeb' | ForEach-Object { $Rangees[$_].Nom.Text }) -join ', ') 'Télémétrie, Publicité ciblée, Suggestions de Windows, Internet dans la recherche de Démarrer'
    Test-Egal 'dernier point' ($script:LignePoint.Detail.Text -like '*Dernier point : le 19/12/2026 à 23:13.') 'True'
    Save-Image '6-reglages' 'Defilement'
    $script:Demandes = @()
    Invoke-Clic (Get-Bouton $script:LignePoint 'Créer un point')
    $script:DatePoint = [datetime]'2026-12-22T23:30:00'; & $script:Suite $null
    Test-Egal 'créer un point' "$($script:Demandes -join '|') / $($UI.Statut.Text)" 'admin -File "Restauration.ps1" -CreerPoint / Point de restauration créé le 22/12/2026 à 23:30.'
    Invoke-Clic (Get-Bouton $script:LignePoint 'Créer un point'); & $script:Suite $null
    Test-Egal 'Windows n''a rien créé' $UI.Statut.Text 'Windows n''a pas créé le point de restauration.'
    $script:FauxProtege = $false; Update-Restauration; $script:Demandes = @()
    function Confirm-Choix([string]$Texte) { $script:Question = $Texte; $script:Reponse }
    $script:Reponse = $false; Invoke-Clic (Get-Bouton $script:LignePoint 'Créer un point')
    Test-Egal 'protection coupée : rien sans accord' "$($script:Demandes.Count) $($script:Question -like '*l''allumer sur le disque de Windows*')" '0 True'
    $script:Reponse = $true; Invoke-Clic (Get-Bouton $script:LignePoint 'Créer un point')
    Test-Egal 'avec accord' ($script:Demandes -join '|') 'admin -File "Restauration.ps1" -CreerPoint -Proteger'
    $CleRestauration = "$CleTest\Restauration"; New-Item -Path $CleRestauration -Force | Out-Null
    $script:Vu = @()
    function Checkpoint-Computer([string]$Description, [string]$RestorePointType) { $script:Vu += "point $((Get-ItemProperty $CleRestauration).SystemRestorePointCreationFrequency)"; if ($script:Rate) { throw 'raté' } }
    function Enable-ComputerRestore([string]$Drive) { $script:Vu += "protege $Drive" }
    New-PointRestauration $true
    Test-Egal 'la limite de 24 h revient comme avant (absente)' "$($script:Vu -join ', ') / $((Get-Item $CleRestauration).GetValueNames().Count)" "protege $env:SystemDrive\, point 0 / 0"
    New-ItemProperty -LiteralPath $CleRestauration -Name SystemRestorePointCreationFrequency -Value 60 | Out-Null; $script:Rate = $true
    try { New-PointRestauration $false } catch { }
    Test-Egal 'même après un échec' (Get-ItemProperty $CleRestauration).SystemRestorePointCreationFrequency '60'

    Write-Host "`nCe PC, en vrai (lecture seule)"
    $Fenetre.Dispatcher.Invoke([Action] { }, 'ApplicationIdle')   # ce que les tests d'avant ont laissé en attente ne compte pas
    $script:Vrais = $null; & $lecture { param($trouve, $suivi) $script:Vrais = $trouve } $null
    $avant = [datetime]::Now; $gele = 0; while (-not $script:Vrais -and ([datetime]::Now - $avant).TotalSeconds -lt 15) { $debut = [datetime]::Now; $Fenetre.Dispatcher.Invoke([Action] { }, 'ApplicationIdle'); $gele = [math]::Max($gele, ([datetime]::Now - $debut).TotalMilliseconds); Start-Sleep -Milliseconds 20 }
    Test-Egal 'lecture à part : complète, sans erreur, sans figer la fenêtre' "$(@($script:Vrais | Where-Object { $_.Cle }).Count -gt 0) $(@($script:Vrais | Where-Object { $_.Erreur }).Count) $($gele -lt 400)" 'True 0 True'
    Write-Host "       (lu en $([int]([datetime]::Now - $avant).TotalMilliseconds) ms, fenêtre figée $([int]$gele) ms au plus)"
    $Fenetre.Close()
    . (Join-Path $PSScriptRoot 'Demarrage.ps1'); . (Join-Path $PSScriptRoot 'Outils.ps1'); . (Join-Path $PSScriptRoot 'Restauration.ps1')
    $chrono = [Diagnostics.Stopwatch]::StartNew()
    $reels = @(Read-Demarrage)
    Test-Egal 'programmes au démarrage' "$(@($reels | Where-Object { -not $_.Nom -or -not (Get-FicheDemarrage $_).Nom }).Count) sans nom, $($reels.Count -gt 0), $($chrono.ElapsedMilliseconds -lt 4000)" '0 sans nom, True, True'
    Write-Host "       ($($reels.Count) entrées en $($chrono.ElapsedMilliseconds) ms : $(@($reels | Where-Object Actif | ForEach-Object { (Get-FicheDemarrage $_).Nom } | Sort-Object) -join ', '))"
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $CleTest) { Remove-Item -LiteralPath $CleTest -Recurse -Force }
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
