# Vérifie l'onglet Barre des tâches : les icônes toujours visibles, dans un coin à part du registre, puis TrayCompact, remplacé par un faux programme.
# La vraie barre, ses icônes et le vrai TrayCompact ne sont pas touchés.
#   powershell -STA -File Tests-BarreTaches.ps1
#   powershell -STA -File Tests-BarreTaches.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorBarre-$PID"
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
    $Donnees = $Temp

    # ---- Faux PC ----
    $script:FausseSouris = [pscustomobject]@{ Id = 'dev0'; Prefixe = 'x'; Nom = 'PRO X TEST'; SansFil = $true; Branchee = $false; Integree = $false; Frequence = 1000; Frequences = [int[]](1000, 8000) }
    function Test-GHub { $true }
    $CleEssai = "Software\OptiMonorEssai-$PID"
    $CleDemarrage = "HKCU:\$CleEssai\Run"; $CleAutorisations = "HKCU:\$CleEssai\Approved"
    foreach ($c in $CleDemarrage, $CleAutorisations) { [void](New-Item -Path $c -Force) }

    Write-Host "`nLes icônes, dans un coin à part du registre"
    $icones = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'Lanceur\Batteries.exe'))).GetType('Icones')
    $partout = [Reflection.BindingFlags]'Static, Public, NonPublic'
    $icones.GetField('Cle', $partout).SetValue($null, "$CleEssai\Icones"); $icones.GetField('Ancienne', $partout).SetValue($null, "$CleEssai\Ancienne")
    $note = [IO.Path]::Combine($Temp, 'icones.tsv')
    $faire = { param($nom, $quoi) $icones.GetMethod($nom, $partout).Invoke($null, [object[]]$quoi) }
    $poser = { param($nom, $valeur) $c = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("$CleEssai\Icones\$nom"); if ($null -eq $valeur) { $c.DeleteValue('IsPromoted', $false) } else { $c.SetValue('IsPromoted', $valeur, 'DWord') }; $c.Dispose() }
    $voir = { (Get-ChildItem "HKCU:\$CleEssai\Icones" | Sort-Object PSChildName | ForEach-Object { "$($_.PSChildName)=$($_.GetValue('IsPromoted'))" }) -join ' ' }
    & $poser a 1; & $poser b 0; & $poser c $null
    Test-Egal 'option coupée : une nouvelle icône n''est pas touchée' "$(& $faire Montrer $note, $false) $(& $voir) $(Test-Path $note)" '0 a=1 b=0 c= False'
    Test-Egal 'activée : toutes visibles, avec ce qu''il y avait avant' "$(& $faire Montrer $note, $true) $(& $voir) / $((Get-Content $note) -join ' ' -replace "`t", ':')" '2 a=1 b=1 c=1 / b:0 c:'
    & $poser d $null; & $poser b 0
    Test-Egal 'nouveau programme : visible. Cachée à la main : elle le reste' "$(& $faire Montrer $note, $false) $(& $voir)" '1 a=1 b=0 c=1 d=1'
    Test-Egal 'rien de neuf : rien à faire' "$(& $faire Montrer $note, $false) $(& $faire Compter @())" '0 4'
    Remove-Item "HKCU:\$CleEssai\Icones\d"
    Test-Egal 'coupée : tout revient, même si Windows a oublié une icône' "$(& $faire Rendre $note) $(& $voir) $(Test-Path $note)" '1 a=1 b=0 c= False'
    Test-Egal 'coupée deux fois : sans effet' "$(& $faire Rendre $note) $(& $voir)" '0 a=1 b=0 c='
    [void](& $faire Montrer $note, $true); [void](& $faire Montrer $note, $true)
    Test-Egal 'activée deux fois : l''état d''origine n''est pas perdu' "$(& $faire Rendre $note) $(& $voir)" '2 a=1 b=0 c='
    Set-Content -LiteralPath $note -Value "a`t0", 'abîmé', "`t", "zz`t1"
    Test-Egal 'note abîmée : lue quand même' "$(& $faire Rendre $note) $(& $voir)" '1 a=0 b=0 c='
    Remove-Item "HKCU:\$CleEssai\Icones" -Recurse; [void](New-Item "HKCU:\$CleEssai\Ancienne"); $ancienne = { "[$((Get-ItemProperty "HKCU:\$CleEssai\Ancienne").EnableAutoTray)]" }
    Test-Egal 'Windows 10 : une seule valeur pour toutes' "$(& $faire Montrer $note, $true) $(& $ancienne) $(& $faire Montrer $note, $false) $(& $faire Rendre $note) $(& $ancienne)" '1 [0] 0 1 []'
    Set-ItemProperty "HKCU:\$CleEssai\Ancienne" EnableAutoTray 0
    Test-Egal 'Windows 10, déjà toutes visibles' "$(& $faire Montrer $note, $true) $(& $faire Rendre $note) $(& $ancienne)" '0 0 [0]'

    Write-Host "`nLes logos des batteries surveillent ce que la barre montre"
    $logos = $icones.Assembly.GetType('Programme'); $logos.GetField('cleWindows', $partout).SetValue($null, "$CleEssai\Windows\"); $montre = { $logos.GetMethod('Montre', $partout).Invoke($null, @()) }
    $rien = & $montre; [void](New-Item "HKCU:\$CleEssai\Windows\Explorer\Advanced", "HKCU:\$CleEssai\Windows\Search" -Force)
    Test-Egal 'rien d''écrit : même réponse, clés absentes ou vides' "$rien $($rien -ceq (& $montre))" ',,,,,,,,,, True'
    $vus = foreach ($e in $ElementsBarre) { if ($e.Valeur -ne 'TaskbarFlashing') { $avant = & $montre; Set-ItemProperty "HKCU:\$CleEssai\Windows\$(if ($e.Recherche) { 'Search' } else { 'Explorer\Advanced' })" $e.Valeur 5; if ($avant -ceq (& $montre)) { $e.Valeur } } }
    Test-Egal 'chaque élément qui déplace les boutons est vu' "[$vus]" '[]'

    Write-Host "`nL'option dans la fenêtre"
    $script:Demandes = @(); $script:PanneIcones = ''; $script:Demarrages = @(); $script:Relances = 0; $script:Onze = $true; $script:PagesWindows = @()
    function Invoke-Icones([string]$Action) { if ($script:PanneIcones) { throw $script:PanneIcones }; $script:Demandes += $Action }
    function Set-Demarrage([bool]$Actif) { $script:Demarrages += $Actif }
    function Start-Logos { $script:Relances++ }; function Stop-AnciensLogos { }   # sinon l'essai arrêterait les vrais logos
    function Test-Windows11 { $script:Onze }
    function Open-PageWindows([string]$Adresse) { $script:PagesWindows += $Adresse }
    function Read-Batteries { }; function Read-AutresLogiciels { }; function Update-Jeux { }
    function Read-Ecrans { [pscustomobject]@{ Id = 'P'; Peripherique = '\\.\P'; Nom = 'Modèle P'; Largeur = 2560; Hauteur = 1440; Frequence = 240; Frequences = [int[]](60, 240); Principal = $true; X = 0; Y = 0; HdrPossible = $true; Hdr = $false } }
    $script:Tourne = $true; function Test-TrayCompact { $script:Tourne }
    # Le faux TrayCompact note ce qu'on lui demande et retient son réglage. Il ne reste pas ouvert.
    $DossierBarre = Join-Path $Temp 'installe'; $FournisseurBarre = Join-Path $Temp 'fourni'; $RaccourciBarre = Join-Path $Temp 'TrayCompact.lnk'; $journal = Join-Path $Temp 'journal.txt'
    $csc = Join-Path ([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()) 'csc.exe'
    function New-FauxBarre([string]$Dossier, [string]$Version, [int]$Code) {
        [void][IO.Directory]::CreateDirectory($Dossier)
        Set-Content -LiteralPath "$Temp\faux.cs" -Encoding UTF8 -Value @"
using System; using System.IO; using System.Reflection;
[assembly: AssemblyInformationalVersion("$Version")]
static class P { static int Main(string[] a) {
    var ici = AppDomain.CurrentDomain.BaseDirectory; File.AppendAllText(@"$journal", string.Join(" ", a) + "\r\n");
    var ini = Path.Combine(ici, "TrayCompact.ini");
    if (a.Length > 0 && a[0] == "--profil" && !File.Exists(ini)) File.WriteAllText(ini, "[TrayCompact]\r\nEcart=32\r\nBarre=48\r\nIcones=16\r\nIconesEgales=20\r\nMemeTaille=0\r\nProfils=1\r\nProfil=0\r\n[Profil 1]\r\nNom=\"Normal\"\r\nEcart=24\r\n", System.Text.Encoding.Unicode);
    return a.Length > 0 && a[0] == "--leave" ? $Code : 0; } }
"@
        & $csc /nologo /target:winexe "/out:$Dossier\TrayCompact.exe" "$Temp\faux.cs"
        Set-Content -LiteralPath "$Dossier\TrayCompact-$Version.dll" -Value $Version
        # Comme après un téléchargement. Une seule fenêtre « Voulez-vous vraiment exécuter ce logiciel ? » bloquerait l'essai.
        Get-ChildItem -LiteralPath $Dossier -Filter 'TrayCompact*' | ForEach-Object { Set-Content -LiteralPath $_.FullName -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3" }
    }
    $marques = { param($dossier) @(Get-ChildItem -LiteralPath $dossier -Filter 'TrayCompact*' | Where-Object { Get-Item -LiteralPath $_.FullName -Stream Zone.Identifier -ErrorAction SilentlyContinue }).Count }
    $lireJournal = { $j = if (Test-Path $journal) { (Get-Content $journal) -join ' | ' }; Remove-Item $journal -ErrorAction SilentlyContinue; $j }
    $ligne = { param($liste, $titre) $UI[$liste].Children | Where-Object { $_.FindName('Titre').Text -eq $titre } }
    $droite = { param($liste, $titre) (& $ligne $liste $titre).FindName('Droite').Children }
    $boutons = { param($liste, $titre) (& $droite $liste $titre | Where-Object { $_ -is [Windows.Controls.Button] } | ForEach-Object { "$($_.Content)$(if (-not $_.IsEnabled) { ' (gris)' })" }) -join ', ' }
    $cliquer = { param($liste, $titre, $texte) Invoke-Clic (& $droite $liste $titre | Where-Object { $_.Content -eq $texte }) }
    $titres = { param($liste) ($UI[$liste].Children | ForEach-Object { $_.FindName('Titre').Text }) -join ' | ' }

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    $UI.OngletBarreTaches.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    $bascule = { (& $droite ListeIcones 'Toujours visibles')[0] }
    Test-Egal 'coupée au départ' "$((& $bascule).IsChecked) $(& $titres ListeIcones)" 'False Icône d''Opti Monor | Toujours visibles | Choisir une par une | Logos des batteries'
    (& $bascule).IsChecked = $true
    Test-Egal 'activée : tout de suite, puis à chaque démarrage' "$($script:Demandes) $((Read-Barre).Icones) $((Read-Barre).Actif) $($script:Demarrages) $($script:Relances) / $($UI.Statut.Text)" 'montrer True False True 1 / Toutes les icônes restent visibles, même celles des prochains programmes.'
    Set-LogosBarre $false; Set-DemarrageLogos $false
    Test-Egal 'couper les logos des batteries ne l''arrête pas' "$((Read-Barre).Icones) $($script:Demarrages -join ',')" 'True True,True,True'
    $script:PanneIcones = 'refusé'; $script:Demandes = @()
    (& $bascule).IsChecked = $false; Wait-Fenetre -Secondes 0.1
    Test-Egal 'raté : l''interrupteur revient' "$((& $bascule).IsChecked) $((Read-Barre).Icones) / $($UI.Statut.Text)" 'True True / Les icônes n''ont pas pu être changées : refusé'
    $script:PanneIcones = ''; (& $bascule).IsChecked = $false
    Test-Egal 'coupée' "$($script:Demandes) $((Read-Barre).Icones) $($script:Demarrages[-1]) / $($UI.Statut.Text)" 'rendre False False / Les icônes redeviennent comme avant, visibles ou derrière la flèche.'
    $icone = { (& $droite ListeIcones 'Icône d''Opti Monor')[0] }
    Save-Barre @{}; Update-Icones; $script:Demarrages = @(); $script:Relances = 0; $avant = (& $icone).IsChecked
    (& $icone).IsChecked = $true
    Test-Egal 'icône d''Opti Monor : coupée au départ, puis là même toute seule' "$avant / $((Read-Barre).Raccourcis) $($script:Demarrages) $($script:Relances) $((& $icone).IsChecked) / $($UI.Statut.Text)" 'False / True True 1 True / L''icône d''Opti Monor arrive à côté de l''horloge. Fais un clic droit dessus.'
    (& $icone).IsChecked = $false
    Test-Egal 'coupée' "$((Read-Barre).Raccourcis) $($script:Demarrages[-1]) $((& $icone).IsChecked) / $($UI.Statut.Text)" 'False False False / L''icône d''Opti Monor est retirée.'
    Test-Egal 'elle vient avec le reste, sauf si on l''a coupée' "$(Test-Raccourcis @{ Actif = $true }) $(Test-Raccourcis @{ Jeux = $true }) $(Test-Raccourcis @{ Icones = $true; Raccourcis = $false }) $(Test-Raccourcis @{})" 'True True False False'
    & $cliquer ListeIcones 'Choisir une par une' 'Ouvrir ce réglage Windows'; Test-Egal 'le réglage de Windows' "$($script:PagesWindows)" 'ms-settings:taskbar'

    Write-Host "`nLire le fichier de TrayCompact"
    $dire = { param($b) "$($b.Ecart)/$($b.Barre)/$($b.Icones)/$($b.IconesEgales)/$($b.Meme) profil $($b.Profil) [$(($b.Profils | ForEach-Object { "$($_.Nom) $($_.Ecart)/$($_.Barre)/$($_.Icones)" }) -join ', ')]" }
    Test-Egal 'normal' (& $dire (ConvertFrom-ReglageBarre "[TrayCompact]`r`nEcart=22`r`nBarre=40`r`nIcones=18`r`nIconesEgales=26`r`nMemeTaille=1`r`nProfils=2`r`nProfil=2`r`n[Profil 1]`r`nNom=`"A = B`"`r`nBarre=56`r`n[Profil 2]`r`nNom=`"Été`"`r`nEcart=20`r`n")) '22/40/18/26/True profil 2 [A = B 24/56/16, Été 20/48/16]'
    Test-Egal 'vide' (& $dire (ConvertFrom-ReglageBarre '')) '24/48/16/20/False profil 0 []'
    Test-Egal 'abîmé' (& $dire (ConvertFrom-ReglageBarre "Barre=9`n[TrayCompact]`nBarre=abc`nEcart=`nProfils=6`nProfil=-3`n[Profil 1]`nNom=`"x`"")) '24/48/16/20/False profil 0 [x 24/48/16]'

    Write-Host "`nTrayCompact se met en place tout seul"
    Test-Egal 'dossier absent : c''est dit' "$(& $titres ListeTaille) / $((& $ligne ListeTaille 'Taille de la barre et des icônes').FindName('Detail').Text)" 'Taille de la barre et des icônes / Il manque le dossier Application\Lanceur\TrayCompact. Un antivirus l''a peut-être retiré.'
    New-FauxBarre $FournisseurBarre '1.2.2' 0
    $UI.OngletAccueil.IsChecked = $true; $UI.OngletBarreTaches.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    $curseur = { param($titre) (& $droite ListeTaille $titre)[0].FindName('Ligne') }
    $valeurs = { "$((& $curseur 'Taille de la barre').Value) $((& $curseur 'Taille des icônes à côté de l''horloge').Value) $((& $curseur 'Écart entre ces icônes').Value)" }
    Save-Image '1-pas-encore-regle'
    Test-Egal 'les réglages sont là tout de suite, à la taille de Windows, et rien n''est fait' "$(& $titres ListeTaille) / $(& $valeurs) / $(Test-Path $DossierBarre)" 'Bouge un curseur, la barre suit | Taille de la barre | Taille des icônes à côté de l''horloge | Écart entre ces icônes | Tout à la même taille / 48 16 32 / False'
    & $cliquer ListeTaille 'Bouge un curseur, la barre suit' 'Comment ça marche'
    Test-Egal 'ce qu''il faut savoir, sans rien à valider' "$($UI.TitreFiche.Text) $($UI.LignesFiche.Children.Count) $($UI.ValiderFiche.Visibility) $(Test-Path $DossierBarre)" 'Comment la barre change de taille 4 Collapsed False'
    Save-Image '2-comment'; Close-Fiche
    (& $curseur 'Taille de la barre').Value = 44; Wait-Fenetre { $script:TravailBarre } 3
    Test-Egal 'premier réglage : il se met en place' "$($UI.Statut.Text) $((& $curseur 'Taille de la barre').Value) $($UI.ListeTaille.IsEnabled)" 'La barre se prépare, ça prend une seconde ou deux... 44 True'
    (& $curseur 'Taille de la barre').Value = 40; (& $curseur 'Écart entre ces icônes').Value = 24
    Wait-Fenetre { -not $script:TravailBarre } 10; Wait-Fenetre { @(Get-Content $journal -ErrorAction SilentlyContinue).Count -ge 2 } 3; Wait-Fenetre -Secondes 0.2
    Test-Egal 'puis règle la barre, avec la dernière valeur' "$($UI.Statut.Text) $(& $lireJournal) $(Test-Path $RaccourciBarre) $((Get-ChildItem $DossierBarre).Extension | Sort-Object)" 'Barre de 40 pixels, icônes de 16, écart de 24. --profil 0 | --regler 24 40 16 0 True .dll .exe .ini'
    Test-Egal 'les curseurs restent où ils étaient, le reste arrive' "$(& $valeurs) / $(& $titres ListeTaille)" '40 16 24 / Profil de la barre | Taille de la barre | Taille des icônes à côté de l''horloge | Écart entre ces icônes | Tout à la même taille | Garder ces tailles au démarrage de Windows | TrayCompact'
    Test-Egal 'il s''ouvrira avec Windows' "$((Get-ItemProperty $CleDemarrage).TrayCompact -replace [regex]::Escape($Temp))" '"\installe\TrayCompact.exe" --background'
    Test-Egal 'venu d''Internet : la copie installée n''est plus marquée, Windows ne demande rien' "$(& $marques $FournisseurBarre) $(& $marques $DossierBarre)" '2 0'
    $menu = { (& $droite ListeTaille 'Profil de la barre')[0] }
    Update-BarreTaches   # le faux TrayCompact n'a pas noté le réglage : la barre de Windows
    Test-Egal 'ses profils' "$((& $menu).SelectedItem.Content) : $((& $menu).Items.Content -join ', ')" 'Windows d''origine : Windows d''origine, Normal'

    Write-Host "`nRégler"
    foreach ($v in 47, 45, 42, 40) { (& $curseur 'Taille de la barre').Value = $v }; Wait-Fenetre -Secondes 0.7
    Set-Content -LiteralPath (Join-Path $DossierBarre 'TrayCompact.exe') -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"; Unlock-Barre
    Test-Egal 'mis en place par une version d''avant : corrigé aussi' "$(& $marques $DossierBarre) $((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'BarreTaches.ps1') -Raw) -match 'Start-Process')" '0 False'
    Test-Egal 'un curseur qui glisse : une seule demande' "$(& $lireJournal) / $($UI.Statut.Text)" '--regler 32 40 16 0 / Barre de 40 pixels, icônes de 16, écart de 32.'
    $UI.OngletAccueil.IsChecked = $true; $script:TailleBarre.Profil = 0
    [IO.File]::WriteAllText((Join-Path $DossierBarre 'TrayCompact.ini'), "[TrayCompact]`r`nEcart=32`r`nBarre=40`r`nIcones=16`r`nIconesEgales=20`r`nProfils=2`r`nProfil=0`r`n[Profil 1]`r`nNom=`"Normal`"`r`n[Profil 2]`r`nNom=`"Petite barre`"`r`nEcart=22`r`nBarre=36`r`nIcones=15`r`n", [Text.Encoding]::Unicode)
    $UI.OngletBarreTaches.IsChecked = $true; Wait-Fenetre -Secondes 0.1
    Test-Egal 'réglé sans profil' "$((& $menu).SelectedItem.Content) : $((& $menu).Items.Content -join ', ')" 'Sans profil : Windows d''origine, Normal, Petite barre, Sans profil'
    (& $menu).SelectedIndex = 2; Wait-Fenetre -Secondes 0.4
    Test-Egal 'choisir un profil' "$(& $lireJournal) / $($UI.Statut.Text) / $((& $curseur 'Taille de la barre').Value) $((& $curseur 'Écart entre ces icônes').Value) $((& $menu).Items.Count)" '--profil 2 / Profil « Petite barre » : barre de 36 pixels, icônes de 15, écart de 22. / 36 22 3'
    (& $curseur 'Taille des icônes à côté de l''horloge').Value = 20; Wait-Fenetre -Secondes 0.6
    Test-Egal 'le réglage se garde dans le profil' "$(& $lireJournal) / $($UI.Statut.Text) $($script:TailleBarre.Profils[1].Icones)" '--regler 22 36 20 0 / Barre de 36 pixels, icônes de 20, écart de 22. Gardé dans « Petite barre ». 20'
    (& $droite ListeTaille 'Tout à la même taille')[0].IsChecked = $true; Wait-Fenetre -Secondes 0.6
    Test-Egal 'tout à la même taille : sa taille à elle' "$(& $lireJournal) $((& $curseur 'Taille des icônes à côté de l''horloge').Value)" '--regler 22 36 20 1 20'
    (& $curseur 'Taille des icônes à côté de l''horloge').Value = 24; Wait-Fenetre -Secondes 0.6
    Test-Egal '... réglée à part' "$(& $lireJournal) $($script:TailleBarre.Icones) $($script:TailleBarre.IconesEgales)" '--regler 22 36 24 1 20 24'
    Save-Image '3-reglages'
    (& $menu).SelectedIndex = 0; Wait-Fenetre -Secondes 0.4
    Test-Egal 'Windows d''origine' "$(& $lireJournal) / $($UI.Statut.Text)" '--profil 0 / Barre d''origine de Windows : barre de 48 pixels, icônes de 16, écart de 32.'
    (& $droite ListeTaille 'Garder ces tailles au démarrage de Windows')[0].IsChecked = $false
    Test-Egal 'plus au démarrage' "[$((Get-ItemProperty $CleDemarrage).TrayCompact)] $($UI.Statut.Text)" '[] La barre reprendra sa taille d''origine au prochain démarrage.'
    Set-DemarrageBarre $true; Set-ItemProperty $CleAutorisations TrayCompact ([byte[]](3, 0, 0, 0)) -Type Binary
    Test-Egal 'coupé dans le Gestionnaire des tâches' (Read-ReglageBarre).Demarrage 'False'
    Test-Egal 'il tourne : c''est dit' (& $ligne ListeTaille 'TrayCompact').FindName('Detail').Text 'C''est lui, fourni avec Opti Monor, qui tient la barre à cette taille, même quand Opti Monor est fermé. Ouvre-le pour créer ou renommer tes profils de barre. Version 1.2.2.'
    $script:Tourne = $false; Show-BarreTaches; $script:Tourne = $true; Test-Egal 'il est fermé : c''est dit aussi' (& $ligne ListeTaille 'TrayCompact').FindName('Detail').Text 'Il est fermé : la barre a sa taille d''origine. Change un réglage, ou ouvre-le, pour qu''il reprenne.'
    & $cliquer ListeTaille 'TrayCompact' 'Ouvrir'; Wait-Fenetre { Test-Path $journal } 3; Wait-Fenetre -Secondes 0.2; Test-Egal 'ouvrir sa fenêtre' "[$(& $lireJournal)]" '[]'

    Write-Host "`nRemplacer un TrayCompact plus ancien"
    New-FauxBarre $DossierBarre '1.2.1' 0; $avant = [IO.File]::ReadAllText((Join-Path $DossierBarre 'TrayCompact.ini')); Show-BarreTaches
    Test-Egal 'il se règle pareil, sans bouton de mise à jour' "$(& $boutons ListeTaille 'TrayCompact') $((Read-ReglageBarre).Version)" 'Ouvrir, Enlever 1.2.1'
    (& $curseur 'Taille de la barre').Value = 52; Wait-Fenetre { $script:TravailBarre } 3; $pendant = $UI.Statut.Text
    Wait-Fenetre { -not $script:TravailBarre } 10; Wait-Fenetre { @(Get-Content $journal -ErrorAction SilentlyContinue).Count -ge 3 } 3; Wait-Fenetre -Secondes 0.2
    Test-Egal 'remplacé au premier réglage, qui passe juste après' "$pendant / $($UI.Statut.Text) $(& $lireJournal) $([IO.File]::ReadAllText((Join-Path $DossierBarre 'TrayCompact.ini')) -eq $avant) $((Read-ReglageBarre).Version) $((Get-ChildItem $DossierBarre -Filter *.dll).Name)" 'TrayCompact se met à jour, ça prend une seconde ou deux... / Barre de 52 pixels, icônes de 16, écart de 32. --leave | --background | --regler 32 52 16 0 True 1.2.2 TrayCompact-1.2.2.dll'
    New-FauxBarre $DossierBarre '1.2.1' 1; Show-BarreTaches; (& $menu).SelectedIndex = 1; Test-Egal 'un profil choisi : la liste attend' "$($UI.ListeTaille.IsEnabled) $($script:TravailBarre)" 'False MettreAJour'
    Wait-Fenetre { -not $script:TravailBarre } 10
    Test-Egal 'il refuse de se fermer : rien n''est changé' "$($UI.Statut.Text) $((Read-ReglageBarre).Version) $($UI.ListeTaille.IsEnabled) [$($script:SuiteBarre)] $((& $menu).SelectedItem.Content)" 'TrayCompact : TrayCompact ne s''est pas fermé. Ferme sa fenêtre puis réessaie. 1.2.1 True [] Sans profil'

    Write-Host "`nEnlever"
    New-FauxBarre $DossierBarre '1.2.2' 0; Show-BarreTaches; [void](& $lireJournal); & $cliquer ListeTaille 'TrayCompact' 'Enlever'
    Test-Egal 'demandé d''abord' "$($UI.TitreFiche.Text) $(& $lireJournal)" 'Enlever TrayCompact ? '
    Invoke-Clic $UI.ValiderFiche; Wait-Fenetre { -not $script:TravailBarre } 10
    Test-Egal 'enlevé, les profils restent' "$($UI.Statut.Text) $(& $lireJournal) $((Get-ChildItem $DossierBarre).Name) $(Test-Path $RaccourciBarre) [$((Get-ItemProperty $CleDemarrage).TrayCompact)] $(& $valeurs)" 'TrayCompact est enlevé. La barre a repris sa taille d''origine. --quit TrayCompact.ini False [] 48 16 32'

    Write-Host "`nLes éléments de la barre, dans un coin à part du registre"
    $CleElements = "HKCU:\$CleEssai\Explorer"; $CleElementRecherche = "HKCU:\$CleEssai\Recherche"; [void](New-Item $CleElements)
    $script:Version = 26200; function Get-NumeroWindows { $script:Version }; $script:Sans = $false; function Test-SansNotifications { $script:Sans }
    $ecrit = { param($nom) "[$((Get-ItemProperty $CleElements).$nom)]" }
    $controle = { param($titre) (& $droite ListeElements $titre)[0] }
    $etats = { ($UI.ListeElements.Children | ForEach-Object { $c = $_.FindName('Droite').Children[0]; if ($c -is [Windows.Controls.ComboBox]) { $c.SelectedItem.Content } elseif ($c -is [Windows.Controls.Primitives.ToggleButton]) { [int]$c.IsChecked } else { $c.Content } }) -join ' ' }
    Show-BarreTaches
    Test-Egal 'rien d''écrit : ce que Windows montre à l''origine' (& $etats) 'Zone de recherche 1 Masquer dans Windows 1 0 1 1 Au centre Toujours 1 1 1'
    Test-Egal 'regarder n''écrit rien' "$((Get-Item $CleElements).ValueCount) $(Test-Path $CleElementRecherche)" '0 False'
    (& $controle 'Vue des tâches').IsChecked = $false
    Test-Egal 'vue des tâches masquée' "$(& $ecrit ShowTaskViewButton) $((Get-Item $CleElements).GetValueKind('ShowTaskViewButton')) $($UI.Statut.Text)" '[0] DWord Vue des tâches : enregistré.'
    (& $controle 'Vue des tâches').IsChecked = $true; Test-Egal '... et remise' (& $ecrit ShowTaskViewButton) '[1]'
    (& $controle 'Recherche').SelectedIndex = 0
    Test-Egal 'recherche masquée, même si sa clé n''existait pas' "$((Get-ItemProperty $CleElementRecherche).SearchboxTaskbarMode) $((Get-Item $CleElements).ValueCount)" '0 1'
    (& $controle 'Place des icônes').SelectedIndex = 1; (& $controle 'Regrouper les fenêtres').SelectedIndex = 2; (& $controle 'Secondes de l''heure').IsChecked = $true
    Test-Egal 'place, regroupement et secondes' "$(& $ecrit TaskbarAl) $(& $ecrit TaskbarGlomLevel) $(& $ecrit ShowSecondsInSystemClock)" '[0] [2] [1]'
    (& $controle 'Sur tous les écrans').IsChecked = $false
    Test-Egal 'pas d''effet tout de suite : c''est dit' "$(& $ecrit MMTaskbarEnabled) $($UI.Statut.Text)" '[0] Sur tous les écrans : enregistré. Ça se verra à ta prochaine ouverture de session.'
    (& $controle 'Sur tous les écrans').IsChecked = $true
    $script:Sans = $true; Show-BarreTaches; Test-Egal 'notifications coupées sur ce PC : pas de cloche' "$($UI.ListeElements.Children.Count) $([bool](& $ligne ListeElements 'Cloche des notifications'))" '11 False'
    $script:Sans = $false
    Show-BarreTaches; Test-Egal 'relu en revenant' (& $etats) 'Masquée 1 Masquer dans Windows 1 1 1 1 À gauche Jamais 1 1 1'
    $script:PagesWindows = @(); & $cliquer ListeElements 'Widgets' 'Masquer dans Windows'; Test-Egal 'widgets : par Windows, rien d''écrit' "$($script:PagesWindows) $(& $ecrit TaskbarDa)" 'ms-settings:taskbar []'
    Save-Image '4-elements'; $UI.ListeElements.BringIntoView(); Save-Image '4b-elements'
    function Set-ItemProperty { throw 'accès refusé' }
    (& $controle 'Clignotement').IsChecked = $false
    Test-Egal 'Windows refuse : c''est dit, et l''interrupteur revient' "$($UI.Statut.Text -eq 'Windows a refusé ce réglage : accès refusé') $((& $controle 'Clignotement').IsChecked)" 'True True'
    Remove-Item Function:Set-ItemProperty; Set-ItemProperty $CleElements TaskbarGlomLevel 7; Set-ItemProperty $CleElements TaskbarSd 'abc'
    Show-BarreTaches; Test-Egal 'valeurs inconnues : la page s''ouvre quand même' "$($UI.ListeElements.Children.Count) $((& $controle 'Afficher le Bureau dans le coin').IsChecked)" '12 True'
    $script:Version = 22000; Show-BarreTaches
    Test-Egal 'Windows 11 d''origine : seulement ce qu''il connaît' (& $titres ListeElements) 'Recherche | Vue des tâches | Widgets | Afficher le Bureau dans le coin | Place des icônes | Sur tous les écrans | Badges sur les icônes | Clignotement'

    Write-Host "`nWindows 10"
    $script:Onze = $false; Show-BarreTaches
    Test-Egal 'éléments de la barre : Windows 11 seulement' "$(& $titres ListeElements) $((& $ligne ListeElements 'Éléments de la barre').FindName('Detail').Text)" 'Éléments de la barre Seulement sur Windows 11.'
    Test-Egal 'les icônes oui, les tailles non' "$(& $titres ListeTaille) $((& $ligne ListeTaille 'Taille de la barre et des icônes').FindName('Detail').Text)" 'Taille de la barre et des icônes Seulement sur Windows 11.'
    (& $bascule).IsChecked = $true; Test-Egal '... à la prochaine session' $UI.Statut.Text 'Toutes les icônes seront visibles à la prochaine ouverture de session.'

    # Windows marque ce qui vient d'Internet, et redemande s'il faut l'exécuter tant que la marque est là.
    Write-Host "`nMarque « vient d'Internet »"
    $copie = Join-Path $Temp 'Copie\Application'; $place = Join-Path $Temp 'Local'
    $marques = "$copie\Lanceur\Batteries.exe", "$copie\Lanceur\TrayCompact\TrayCompact.exe", "$copie\Lanceur\TrayCompact\TrayCompactHook.dll", "$place\Programs\TrayCompact\TrayCompact.exe", "$(Split-Path $copie)\Opti Monor.exe", "$(Split-Path $copie)\autre.exe"
    foreach ($f in $marques) { [void][IO.Directory]::CreateDirectory((Split-Path $f)); [IO.File]::WriteAllText($f, 'x'); Set-Content -LiteralPath $f -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3" }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'BarreTaches.ps1') -Destination $copie
    $vrai = $env:LOCALAPPDATA
    try { $env:LOCALAPPDATA = $place; & { . "$copie\BarreTaches.ps1"; Unlock-Programmes } } finally { $env:LOCALAPPDATA = $vrai }
    Test-Egal 'enlevée à l''ouverture des programmes d''Opti Monor, et d''eux seuls' (($marques | Where-Object { Get-Item -LiteralPath $_ -Stream Zone.Identifier -ErrorAction SilentlyContinue } | Split-Path -Leaf) -join ' ') 'autre.exe'

    Write-Host "`nLe vrai TrayCompact fourni"
    $fourni = Join-Path $PSScriptRoot 'Lanceur\TrayCompact'
    Test-Egal 'il se règle d''ici, avec son module' "$([version](Get-VersionExe "$fourni\TrayCompact.exe") -ge $VersionReglable) $([Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes("$fourni\TrayCompact.exe")).Contains((Get-ChildItem $fourni -Filter 'TrayCompact-*.dll').Name))" 'True True'

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue; if ($CleEssai -like 'Software\OptiMonorEssai-*') { Remove-Item "HKCU:\$CleEssai" -Recurse -ErrorAction SilentlyContinue } }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
