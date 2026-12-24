# Vérifie les onglets Applis et Périphériques avec de faux programmes, de faux réglages et de faux appareils.
# Un petit programme de test est fabriqué dans un dossier temporaire, ouvert, fermé et rouvert : aucune vraie appli
# n'est touchée, et aucun périphérique n'est changé.
#   powershell -STA -File Tests-Applis.ps1
#   powershell -STA -File Tests-Applis.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorApplis-$PID"
$CleTest = "HKCU:\Software\OptiMonorTests-$PID"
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
function Wait-Libre { Wait-Fenetre { -not $script:Occupe } 30 }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
function Set-Interrupteur($Bouton, [bool]$Actif) { $Bouton.IsChecked = $Actif; Wait-Libre }
function Get-Fiche {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    @($UI.LignesFiche.Children | ForEach-Object {
            $t = $_.FindName('Nom').Text
            if ($_.FindName('Apres').Text) { $t += " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" }
            if ($_.FindName('Souci').Text) { $t += " ! $($_.FindName('Souci').Text)" }
            $t
        }) -join ' | '
}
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
# Écrit un fichier exactement comme donné, avec ou sans marque UTF-8.
function Set-Fichier([string]$Nom, [string]$Texte, [switch]$Marque) { $f = Join-Path $Temp $Nom; [IO.File]::WriteAllText($f, $Texte, [Text.UTF8Encoding]::new([bool]$Marque)); $f }
function Get-Fichier([string]$Fichier) { [IO.File]::ReadAllText($Fichier) }
# Change dans un sens puis dans l'autre : « texte coupé ; texte remis ».
function Test-AllerRetour([string]$Nom, $Reglage, [string]$Coupe, [string]$Remis) {
    Set-EtatAppli $Reglage $false; $a = Get-Fichier $Reglage.Fichier; $ea = Get-EtatAppli $Reglage
    Set-EtatAppli $Reglage $true; $b = Get-Fichier $Reglage.Fichier; $eb = Get-EtatAppli $Reglage
    Test-Egal $Nom ("$ea $a ; $eb $b" -replace "`r", '\r' -replace "`n", '\n' -replace "`t", '\t') ("Desactive $Coupe ; Active $Remis" -replace "`r", '\r' -replace "`n", '\n' -replace "`t", '\t')
}
function Get-Erreur([scriptblock]$Action) { try { & $Action; 'aucune' } catch { $_.Exception.GetBaseException().Message } }

New-Item -ItemType Directory -Path $Temp | Out-Null
$faux = @()
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    $FichierEcrans = Join-Path $Temp 'ecrans.json'; $FichierProfils = Join-Path $Temp 'profils.json'; $FichierResultat = Join-Path $Temp 'resultat.json'
    $FichierNettoyage = Join-Path $Temp 'nettoyage.txt'; $FichierMaj = Join-Path $Temp 'mises-a-jour.json'; $FichierOptions = Join-Path $Temp 'options.json'
    $FichierBarre = Join-Path $Temp 'batteries.json'; $FichierPeripheriques = Join-Path $Temp 'peripheriques.json'
    $script:Profils = Read-Profils
    $script:FauxEtats = @{}; foreach ($id in $Rangees.Keys) { $script:FauxEtats[$id] = 'Active' }
    function Get-EtatReglage($Reglage, $Suivi) { $script:FauxEtats[$Reglage.Id] }
    function Read-Suivi { @{ Origine = @{}; Redemarrage = @{}; Demarrage = @{} } }
    function Invoke-Changements($Actions) { foreach ($a in $Actions) { $script:FauxEtats[$a.Id] = $a.Voulu; [pscustomobject]@{ Id = $a.Id; Nom = $a.Id; Voulu = $a.Voulu; Ok = $true; Message = '' } } }
    function Read-Etat { }
    function Read-Souris { }
    function Read-Ecrans { }
    function Read-Accueil { }
    $script:Reponse = $true
    function Confirm-Choix([string]$Texte) { $script:Question = $Texte; $script:Reponse }
    Update-Etats

    Write-Host "`nLe catalogue"
    $lesApplis = (Import-PowerShellDataFile -LiteralPath $CatalogueApplis).Programmes   # pas « $catalogue » : c'est déjà un texte dans Moteur.ps1
    $soucis = @(foreach ($p in $lesApplis) {
            if (-not $p.Id -or -not $p.Nom -or -not ($p.Exe -or $p.Presence) -or -not ($p.Acceleration -or $p.Overlay -or $p.Confidentialite)) { "$($p.Id) incomplet" }
            foreach ($genre in $Genres.Keys) {
                $r = $p[$genre]
                if (-not $r) { continue }
                if ($r.Format -and -not $r.SansFermer -and -not $p.Processus) { "$($p.Id) : sans programme à fermer" }
                if ($r.Creer -and $r.Format -ne 'Json') { "$($p.Id) : fichier à créer" }
                if ($r.Format -and $r.Format -notin 'Json', 'Ligne', 'Yaml', 'Vdf', 'Registre', 'RegistreNom', 'Moteur') { "$($p.Id) : format $($r.Format)" }
                if ([bool]$r.Format -eq [bool]$r.Aide) { "$($p.Id) : un réglage ou une aide" }
                if ($r.Format -and -not $r.Cle -and -not $r.Avant) { "$($p.Id) : sans clé" }
                if ($r.Format -and -not $r.SansFermer -and $p.Fermer -notin 'Session', 'Fenetre', 'Arret') { "$($p.Id) : fermeture" }
                if ($r.Format -eq 'Moteur' -and -not $Rangees[$r.Cle]) { "$($p.Id) : réglage $($r.Cle) inconnu" }
            }
        })
    Test-Egal 'complet et cohérent' "$($lesApplis.Count -gt 20) $($soucis -join ', ')" 'True '
    Test-Egal 'identifiants uniques' @($lesApplis | ForEach-Object { $_.Id } | Group-Object | Where-Object { $_.Count -gt 1 }).Count 0

    Write-Host "`nChanger une seule valeur dans un fichier"
    $j = @{ Format = 'Json'; Cle = 'hardware_acceleration_mode/enabled' }
    $j.Fichier = Set-Fichier 'a.json' '{"a":{"enabled":true},"hardware_acceleration_mode":{"enabled":true},"os":{"cle":"\u00e9,}"},"z":[1.50,{"enabled":true}]}'
    Test-AllerRetour 'navigateur : valeur présente' $j '{"a":{"enabled":true},"hardware_acceleration_mode":{"enabled":false},"os":{"cle":"\u00e9,}"},"z":[1.50,{"enabled":true}]}' '{"a":{"enabled":true},"hardware_acceleration_mode":{"enabled":true},"os":{"cle":"\u00e9,}"},"z":[1.50,{"enabled":true}]}'
    $j.Fichier = Set-Fichier 'b.json' '{"a":{"enabled":true}}'
    Test-Egal 'navigateur : jamais touché = activé' (Get-EtatAppli $j) 'Active'
    Test-AllerRetour 'navigateur : valeur ajoutée' $j '{"hardware_acceleration_mode":{"enabled":false},"a":{"enabled":true}}' '{"hardware_acceleration_mode":{"enabled":true},"a":{"enabled":true}}'
    $j.Fichier = Set-Fichier 'c.json' '{}'
    Test-AllerRetour 'fichier vide' $j '{"hardware_acceleration_mode":{"enabled":false}}' '{"hardware_acceleration_mode":{"enabled":true}}'
    $v = @{ Format = 'Json'; Commentaires = $true; Cle = 'disable-hardware-acceleration'; Oui = 'false'; Non = 'true' }
    $v.Fichier = Set-Fichier 'argv.json' "// à lire`r`n{`r`n`t// `"disable-hardware-acceleration`": true,`r`n`t`"url`": `"http://x//y`", /* fin */`r`n}" -Marque
    Test-AllerRetour 'VS Code : commentaires, fins de ligne' $v "// à lire`r`n{`r`n`t`"disable-hardware-acceleration`": true,`r`n`t// `"disable-hardware-acceleration`": true,`r`n`t`"url`": `"http://x//y`", /* fin */`r`n}" "// à lire`r`n{`r`n`t`"disable-hardware-acceleration`": false,`r`n`t// `"disable-hardware-acceleration`": true,`r`n`t`"url`": `"http://x//y`", /* fin */`r`n}"
    Test-Egal 'marque UTF-8 gardée' ([IO.File]::ReadAllBytes($v.Fichier)[0..2] -join ' ') '239 187 191'
    $b = @{ Format = 'Json'; Cle = 'Client/HardwareAcceleration'; Oui = '"true"'; Non = '"false"' }
    $b.Fichier = Set-Fichier 'bnet.config' "{`r`n    `"Client`": {`r`n        `"Version`": {`r`n            `"Client`": `"1`"`r`n        }`r`n    }`r`n}"
    Test-AllerRetour 'Battle.net : ajouté dans le bon bloc' $b "{`r`n    `"Client`": {`r`n        `"HardwareAcceleration`": `"false`",`r`n        `"Version`": {`r`n            `"Client`": `"1`"`r`n        }`r`n    }`r`n}" "{`r`n    `"Client`": {`r`n        `"HardwareAcceleration`": `"true`",`r`n        `"Version`": {`r`n            `"Client`": `"1`"`r`n        }`r`n    }`r`n}"
    $t = @{ Format = 'Json'; Cle = 'featureOverlay'; Fichier = Set-Fichier 'gog.json' '{"x":{"featureOverlay":true},"featureOverlay":true}' }
    Test-AllerRetour 'même nom plus haut dans le fichier' $t '{"x":{"featureOverlay":true},"featureOverlay":false}' '{"x":{"featureOverlay":true},"featureOverlay":true}'
    $l = @{ Format = 'Ligne'; Avant = 'user_pref("layers.acceleration.disabled", '; Apres = ');'; Oui = 'false'; Non = 'true' }
    $l.Fichier = Set-Fichier 'prefs.js' "user_pref(`"a`", true);`r`n"
    Test-AllerRetour 'Firefox' $l "user_pref(`"a`", true);`r`nuser_pref(`"layers.acceleration.disabled`", true);`r`n" "user_pref(`"a`", true);`r`nuser_pref(`"layers.acceleration.disabled`", false);`r`n"
    $s = @{ Format = 'Ligne'; Avant = 'ui.hardware_acceleration='; Oui = 'true'; Non = 'false'; Fichier = Set-Fichier 'prefs' "a=1`nui.hardware_acceleration=true`nb=`"x`"`n" }
    Test-AllerRetour 'Spotify' $s "a=1`nui.hardware_acceleration=false`nb=`"x`"`n" "a=1`nui.hardware_acceleration=true`nb=`"x`"`n"
    $o = @{ Format = 'Ligne'; Section = 'General'; Avant = 'BrowserHWAccel='; Oui = 'true'; Non = 'false'; Fichier = Set-Fichier 'global.ini' "[Video]`r`na=1`r`n[General]`r`nb=2`r`n" }
    Test-AllerRetour 'OBS : dans la bonne partie' $o "[Video]`r`na=1`r`n[General]`r`nBrowserHWAccel=false`r`nb=2`r`n" "[Video]`r`na=1`r`n[General]`r`nBrowserHWAccel=true`r`nb=2`r`n"
    $y = @{ Format = 'Yaml'; Cle = 'overlay/enabled'; Fichier = Set-Fichier 'settings.yaml' "misc:`r`n  enabled: true`r`noverlay:`r`n  fps_enabled: true`r`n  enabled: true`r`n  x: 1`r`nz:`r`n  enabled: true`r`n" }
    Test-AllerRetour 'Ubisoft : seulement le bloc overlay' $y "misc:`r`n  enabled: true`r`noverlay:`r`n  fps_enabled: true`r`n  enabled: false`r`n  x: 1`r`nz:`r`n  enabled: true`r`n" "misc:`r`n  enabled: true`r`noverlay:`r`n  fps_enabled: true`r`n  enabled: true`r`n  x: 1`r`nz:`r`n  enabled: true`r`n"

    New-Item -ItemType Directory "$Temp\steam\1", "$Temp\steam\2" | Out-Null
    $debut = "`"U`"`n{`n`t`"apps`"`n`t{`n`t`t`"EnableGameOverlay`"`t`t`"9`"`n`t}`n`t`"system`"`n`t{`n`t`t`"x`"`n`t`t{`n`t`t`t`"y`"`t`t`"1`"`n`t`t}`n"
    [void](Set-Fichier 'steam\1\l.vdf' "$debut`t}`n}`n"); [void](Set-Fichier 'steam\2\l.vdf' "$debut`t`t`"EnableGameOverlay`"`t`t`"0`"`n`t}`n}`n")
    $d = @{ Format = 'Vdf'; Cle = 'system/EnableGameOverlay'; Oui = '1'; Non = '0'; Fichier = "$Temp\steam\*\l.vdf" }
    Test-Egal 'Steam : un compte sur deux' (Get-EtatAppli $d) 'Partiel'
    Set-EtatAppli $d $false
    $attendu = $debut.Replace("`t`"system`"`n`t{`n", "`t`"system`"`n`t{`n`t`t`"EnableGameOverlay`"`t`t`"0`"`n") + "`t}`n}`n"
    Test-Egal 'Steam : coupé pour tous les comptes' "$(Get-EtatAppli $d) $((Get-Fichier "$Temp\steam\1\l.vdf") -ceq $attendu)" 'Desactive True'
    Set-EtatAppli $d $true
    Test-Egal 'Steam : remis pour tous' "$(Get-EtatAppli $d) $(([regex]::Matches((Get-Fichier "$Temp\steam\1\l.vdf") + (Get-Fichier "$Temp\steam\2\l.vdf"), 'Overlay"\t\t"(\d)') | ForEach-Object { $_.Groups[1].Value }) -join ' ')" 'Active 9 1 9 1'
    [void][IO.Directory]::CreateDirectory("$Temp\Jeux [SSD]\1"); [IO.File]::WriteAllText("$Temp\Jeux [SSD]\1\l.vdf", 'x')
    Test-Egal 'Steam : dans un dossier avec des crochets' (@(Get-FichiersReglage @{ Fichier = "$Temp\Jeux [SSD]\*\l.vdf" }).Count) 1
    New-Item -ItemType Directory "$Temp\steam2\1", "$Temp\steam2\2", "$Temp\steam3\1", "$Temp\steam3\2" | Out-Null
    $jeune = "`"U`"`n{`n`t`"apps`"`n`t{`n`t}`n}`n"
    [void](Set-Fichier 'steam2\1\l.vdf' "$debut`t}`n}`n"); [void](Set-Fichier 'steam2\2\l.vdf' $jeune)
    $d2 = @{ Format = 'Vdf'; Cle = 'system/EnableGameOverlay'; Oui = '1'; Non = '0'; Fichier = "$Temp\steam2\*\l.vdf" }
    Set-EtatAppli $d2 $false
    $attendu = "`"U`"`n{`n`t`"apps`"`n`t{`n`t}`n`t`"system`"`n`t{`n`t`t`"EnableGameOverlay`"`t`t`"0`"`n`t}`n}`n"
    Test-Egal 'Steam : un compte sans ce groupe de réglages' "$(Get-EtatAppli $d2) $((Get-Fichier "$Temp\steam2\2\l.vdf") -ceq $attendu)" 'Desactive True'
    [void](Set-Fichier 'steam3\1\l.vdf' "$debut`t}`n}`n"); [void](Set-Fichier 'steam3\2\l.vdf' 'autre chose')
    $d3 = @{ Format = 'Vdf'; Cle = 'system/EnableGameOverlay'; Oui = '1'; Non = '0'; Fichier = "$Temp\steam3\*\l.vdf" }
    $dit = try { Set-EtatAppli $d3 $false; 'rien' } catch { $_.Exception.Message }
    $attendu = "$debut`t}`n}`n"
    Test-Egal 'Steam : un fichier inattendu, aucun compte n''est changé' "$dit / $((Get-Fichier "$Temp\steam3\1\l.vdf") -ceq $attendu)" 'son fichier de réglages n''a pas la forme attendue / True'

    New-Item -Path $CleTest -Force | Out-Null
    $g = @{ Format = 'Registre'; Chemin = $CleTest; Cle = @('A', 'B'); Oui = 1; Non = 0 }
    Set-EtatAppli $g $false
    Test-Egal 'registre' "$(Get-EtatAppli $g) $((Get-Valeur $CleTest 'A').Valeur) $((Get-Valeur $CleTest 'B').Type)" 'Desactive 0 DWord'
    $e = @{ Format = 'RegistreNom'; Chemin = $CleTest; Cle = 'OverlayPath' }
    Test-Egal 'Epic : overlay pas installé' (Get-EtatAppli $e) 'Absent'
    New-ItemProperty -LiteralPath $CleTest -Name OverlayPath -Value 'C:\é\Overlay' -PropertyType String | Out-Null
    Set-EtatAppli $e $false; $coupe = "$(Get-EtatAppli $e) $((Get-Item $CleTest).GetValueNames() -like 'Overlay*')"; Set-EtatAppli $e $true
    Test-Egal 'Epic : coupé puis remis à l''identique' "$coupe / $(Get-EtatAppli $e) $((Get-Item $CleTest).GetValueNames() -like 'Overlay*') $((Get-Valeur $CleTest 'OverlayPath').Valeur)" 'Desactive OverlayPath.OptiMonor / Active OverlayPath C:\é\Overlay'

    Write-Host "`nNe rien abîmer"
    $k = @{ Format = 'Json'; Cle = 'x'; Fichier = Set-Fichier 'casse.json' '{"x":tru' }
    Test-Egal 'fichier abîmé : pas touché' "$(Get-EtatAppli $k) / $([bool](Get-Erreur { Set-EtatAppli $k $false })) / $(Get-Fichier $k.Fichier)" 'Inconnu / True / {"x":tru'
    $k.Fichier = Set-Fichier 'liste.json' '[1]'
    Test-Egal 'forme inattendue : pas touché' "$((Get-Erreur { Set-EtatAppli $k $false }) -like '*forme attendue*') $(Get-Fichier $k.Fichier)" 'True [1]'
    $k.Fichier = Join-Path $Temp 'utf16.json'; [IO.File]::WriteAllText($k.Fichier, '{"x":true}', [Text.Encoding]::Unicode); $avant = (Get-FileHash $k.Fichier).Hash
    Test-Egal 'autre encodage : pas touché' "$(Get-EtatAppli $k) $([bool](Get-Erreur { Set-EtatAppli $k $false })) $((Get-FileHash $k.Fichier).Hash -eq $avant)" 'Inconnu True True'
    $k.Fichier = Join-Path $Temp 'absent.json'
    Test-Egal 'jamais ouvert' "$(Get-EtatAppli $k) / $(Get-Erreur { Set-EtatAppli $k $false })" 'Absent / ouvre-le une première fois, puis réessaie'
    $k.Fichier = Set-Fichier 'pris.json' '{"x":true}'; $pris = [IO.File]::Open($k.Fichier, 'Open', 'ReadWrite', 'Read')
    Test-Egal 'fichier bloqué' "$(Get-Erreur { Set-EtatAppli $k $false }) / $((Read-Texte $k.Fichier).Texte)" 'son fichier de réglages est bloqué / {"x":true}'
    $pris.Close()
    Test-Egal 'aucun fichier provisoire laissé' @(Get-ChildItem $Temp -Recurse -Filter '*.optimonor').Count 0

    # ---- Un faux navigateur : il garde ses réglages en mémoire et les réécrit en se fermant, comme les vrais ----
    $code = Set-Fichier 'faux.cs' @'
using System; using System.IO; using System.Windows.Forms;
class Faux : Form
{
    static string dossier = AppDomain.CurrentDomain.BaseDirectory, nom = Path.GetFileNameWithoutExtension(Application.ExecutablePath);
    readonly string contenu = File.ReadAllText(dossier + nom + ".json");
    Faux() { ShowInTaskbar = false; StartPosition = FormStartPosition.Manual; Left = -30000; Opacity = 0; }
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x11) { m.Result = new IntPtr(nom == "OptiMonorBute" ? 0 : 1); return; }
        if (m.Msg == 0x16 && m.WParam != IntPtr.Zero) { File.WriteAllText(dossier + nom + ".json", contenu); Environment.Exit(0); }
        base.WndProc(ref m);
    }
    [STAThread] static void Main(string[] a) { File.AppendAllText(dossier + nom + ".txt", string.Join(" ", a) + "\r\n"); Application.Run(new Faux()); }
}
'@
    & "$([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory())csc.exe" /nologo /target:winexe "/out:$Temp\OptiMonorFaux.exe" $code
    Copy-Item "$Temp\OptiMonorFaux.exe" "$Temp\OptiMonorBute.exe"
    foreach ($n in 'OptiMonorFaux', 'OptiMonorBute') { [void](Set-Fichier "$n.json" '{"hardware_acceleration_mode":{"enabled":true},"v":1}') }
    function Get-Faux([string]$Nom) { Get-Process -Name $Nom -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$Temp\$Nom.exe" } }
    function Start-Faux([string]$Nom) { $p = Start-Process "$Temp\$Nom.exe" -ArgumentList 'premier' -PassThru; [void]$p.WaitForInputIdle(5000); $p }

    [void](Set-Fichier 'prefs2' "a=1`n")
    $CatalogueApplis = Set-Fichier 'faux.psd1' -Marque @"
@{ Programmes = @(
    @{ Id = 'Faux'; Nom = 'Navigateur test'; Processus = @('OptiMonorFaux'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = `$true; Exe = @('$Temp\OptiMonorFaux.exe'); Avertir = 'Tes onglets reviendront.'
       Acceleration = @{ Format = 'Json'; Fichier = '$Temp\OptiMonorFaux.json'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Détail navigateur.' }
       Overlay = @{ Aide = 'Se règle ailleurs.'; Ouvrir = 'rien'; Bouton = 'Ouvrir ailleurs' } }
    @{ Id = 'Bute'; Nom = 'Studio test'; Processus = @('OptiMonorBute'); Fermer = 'Session'; Exe = @('$Temp\OptiMonorBute.exe')
       Acceleration = @{ Format = 'Json'; Fichier = '$Temp\OptiMonorBute.json'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Détail studio.' } }
    @{ Id = 'Musique'; Nom = 'Musique test'; Processus = @('OptiMonorRien'); Fermer = 'Session'; Presence = @('$Temp')
       Acceleration = @{ Format = 'Ligne'; Fichier = '$Temp\prefs2'; Avant = 'hw='; Oui = 'true'; Non = 'false'; Detail = 'Détail musique.' } }
    @{ Id = 'Jamais'; Nom = 'Jamais ouvert'; Processus = @('OptiMonorRien2'); Fermer = 'Session'; Presence = @('$Temp')
       Acceleration = @{ Format = 'Json'; Fichier = '$Temp\rien.json'; Cle = 'x'; Detail = 'Détail.' } }
    @{ Id = 'Aide'; Nom = 'Assistant test'; Processus = @('assistant'); Presence = @('$Temp'); Acceleration = @{ Aide = 'Menu Aide.' } }
    @{ Id = 'Absent'; Nom = 'Pas installé'; Processus = @('x'); Exe = @('$Temp\nulle-part.exe'); Acceleration = @{ Aide = 'non' } }
    @{ Id = 'Lanceur'; Nom = 'Lanceur test'; Processus = @('lanceur'); Fermer = 'Session'; Presence = @('$Temp')
       Overlay = @{ Processus = @('lanceuroverlay'); Format = 'Vdf'; Fichier = '$Temp\steam\*\l.vdf'; Cle = 'system/EnableGameOverlay'; Oui = '1'; Non = '0'; Detail = 'Maj + Tab.' } }
    @{ Id = 'Clips'; Nom = 'Clips test'; Processus = @('clips'); Presence = @('$Temp'); Overlay = @{ Format = 'Moteur'; Cle = 'XboxEnregistrement'; SansFermer = `$true; Detail = 'Captures.' } }
  )
  Noms = @( @{ Nom = 'Souris test'; Chemin = '*\SOURIS\*' } )
  Windows = @{ dwm = 'Affichage de Windows (dwm)'; SearchHost = 'Recherche Windows' } }
"@

    # ---- Fausse carte graphique : les relevés sont donnés par le test ----
    $script:Tuyau = [Collections.Queue]::new(); $script:Ouvertures = 0; $script:Fermetures = 0
    function Open-Lecture { $script:Ouvertures++; @{ Finie = $false } }
    function Close-Lecture($Lecture) { $script:Fermetures++ }
    function Read-Lecture($Lecture) { while ($script:Tuyau.Count) { $script:Tuyau.Dequeue() } }
    function Send-Releve([string[]]$Lignes) { foreach ($l in @($Lignes) + 'FIN') { $script:Tuyau.Enqueue($l) }; Receive-Direct }
    $mo = 1MB
    $exemple = @(
        "C`tCarte Test 9000`t$(2048 * $mo)`t$(16384 * $mo)`t37.4", "C`tPuce du processeur`t0`t$(512 * $mo)`t0.0"
        "P`t10`tOptiMonorFaux`t$Temp\OptiMonorFaux.exe`t`tCarte Test 9000`t$(200 * $mo)`t0`t3.2`t3D=3.2;VideoDecode=0.1`t0"
        "P`t11`tOptiMonorFaux`t$Temp\OptiMonorFaux.exe`t`tCarte Test 9000`t$(100 * $mo)`t0`t4.0`tVideoDecode=4.0`t0"
        "P`t12`tOptiMonorFaux`tC:\Ailleurs\OptiMonorFaux.exe`t`tCarte Test 9000`t$(5 * $mo)`t0`t0.0`t`t0"
        "P`t20`tdwm`t`t`tCarte Test 9000`t$(600 * $mo)`t0`t0.4`t3D=0.4`t1"
        "P`t21`tmsedgewebview2`tC:\W\msedgewebview2.exe`tSearchHost.exe`tCarte Test 9000`t$(30 * $mo)`t0`t0.0`t`t0"
        "P`t30`tlanceuroverlay`tC:\L\lanceuroverlay.exe`t`tCarte Test 9000`t$(40 * $mo)`t0`t1.0`t3D=1.0`t0"
        "P`t31`tmini`tC:\Program Files\SOURIS\mini.exe`t`tCarte Test 9000`t$(20 * $mo)`t0`t0.0`t`t1"
        "P`t40`tjeu`tC:\Jeux\jeu.exe`t`tCarte Test 9000`t$(1100 * $mo)`t0`t37.0`t3D=37.0;Copy=2.0`t0"
    )

    $Fenetre.WindowStartupLocation = 'Manual'; $Fenetre.Left = -20000; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false
    $Fenetre.Show()
    Wait-Fenetre -Secondes 0.3

    Write-Host "`nOnglet Applis"
    Test-Egal 'rien n''est lu tant que l''onglet est fermé' $script:Ouvertures 0
    $UI.OngletApplis.IsChecked = $true
    Test-Egal 'page affichée, sans bouton Appliquer' "$($UI.PageApplis.Visibility) $($UI.ChoixReglages.Visibility) $($UI.PanneauAcceleration.Visibility) $($UI.PanneauDirect.Visibility)" 'Visible Collapsed Visible Collapsed'
    $lignes = { param($t) ($t.Values | ForEach-Object { "$($_.Nom.Text)=$($_.Etat.Text)/$($_.Conseil.Text)$(if ($_.Bascule.Visibility -eq 'Visible') { "/$(if ($null -eq $_.Bascule.IsChecked) { 'milieu' } else { $_.Bascule.IsChecked })$(if (-not $_.Bascule.IsEnabled) { ' bloqué' })" })" }) -join ', ' }
    Test-Egal 'seulement les programmes installés' (& $lignes $LignesAcceleration) 'Navigateur test=Activée/Fermé/True, Studio test=Activée/Fermé/True, Musique test=Activée/Fermé/True, Jamais ouvert=Jamais ouvert/Fermé/milieu bloqué, Assistant test=/Fermé'
    Test-Egal 'lecture démarrée' $script:Ouvertures 1
    Set-Interrupteur $LignesAcceleration.Musique.Bascule $false
    Test-Egal 'programme fermé : changé tout de suite' "$(Get-Fichier "$Temp\prefs2") / $($UI.Statut.Text) / $($LignesAcceleration.Musique.Etat.Text) / $(Get-Fiche)" "a=1`nhw=false`n / Accélération matérielle de Musique test : activée → désactivée. / Désactivée / fermée"
    Set-Interrupteur $LignesAcceleration.Musique.Bascule $true
    Test-Egal 'et remis' "$(Get-Fichier "$Temp\prefs2") / $($UI.Statut.Text)" "a=1`nhw=true`n / Accélération matérielle de Musique test : désactivée → activée."

    Write-Host "`nUn programme ouvert"
    $p = Start-Faux 'OptiMonorFaux'; $faux += $p
    Show-Applis
    Set-Interrupteur $LignesAcceleration.Faux.Bascule $false
    Test-Egal 'demande avant de fermer' "$($UI.TitreFiche.Text) / $(Get-Fiche) / $($UI.TexteFiche.Text -like '*Tes onglets reviendront.') / $($UI.ValiderFiche.Content)" 'Fermer et rouvrir Navigateur test ? / Accélération matérielle : activée → désactivée / True / Fermer et changer'
    Test-Egal 'rien n''a bougé en attendant' "$($LignesAcceleration.Faux.Bascule.IsChecked) $($p.HasExited) $(Get-EtatAppli $LignesAcceleration.Faux.Programme.Acceleration)" 'True False Active'
    Save-Image 'a1-confirmation'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler' "$(Get-Fiche) $($p.HasExited) $($LignesAcceleration.Faux.Bascule.IsChecked)" 'fermée False True'
    Set-Interrupteur $LignesAcceleration.Faux.Bascule $false
    Invoke-Clic $UI.ValiderFiche
    $q = @(Get-Faux 'OptiMonorFaux'); $faux += $q
    Test-Egal 'fermé, changé, rouvert' "$($p.HasExited) $($q.Count) $(Get-Fichier "$Temp\OptiMonorFaux.json") $($LignesAcceleration.Faux.Bascule.IsChecked)" 'True 1 {"hardware_acceleration_mode":{"enabled":false},"v":1} False'
    Test-Egal 'rouvert avec sa session' ((Get-Fichier "$Temp\OptiMonorFaux.txt") -replace '\s+', ' ') 'premier --restore-last-session '
    Test-Egal 'bilan' $UI.Statut.Text 'Accélération matérielle de Navigateur test : activée → désactivée.'
    $r = Start-Faux 'OptiMonorBute'; $faux += $r
    Show-Applis
    Set-Interrupteur $LignesAcceleration.Bute.Bascule $false; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'refuse de se fermer : ni forcé, ni changé' "$($r.HasExited) $(Get-Fichier "$Temp\OptiMonorBute.json") $($LignesAcceleration.Bute.Bascule.IsChecked)" 'False {"hardware_acceleration_mode":{"enabled":true},"v":1} True'
    Test-Egal 'et c''est dit' $UI.Statut.Text 'Studio test n''a pas été changé : il ne s''est pas fermé. Ferme-le toi-même (son logo est peut-être près de l''horloge), puis réessaie.'

    $tenu = Join-Path $Temp 'tenu.txt'; $flux = [IO.File]::Open($tenu, 'Create', 'Write', 'ReadWrite')
    $mots = [Text.Encoding]::UTF8.GetBytes("Réglage changé`r`nRESULTAT OK"); $flux.Write($mots, 0, $mots.Length); $flux.Flush()
    Test-Egal 'réponse lue même si Windows tient encore le fichier' $(try { (Read-Sortie $tenu) -join '/' } catch { $_.Exception.Message } finally { $flux.Dispose() }) 'Réglage changé/RESULTAT OK'
    $p = Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\Applis.ps1`" -ProgrammeAppli Rien -GenreAppli Acceleration -EtatAppli Active -CatalogueApplis `"$CatalogueApplis`"" -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput $tenu
    Test-Egal 'le programme à part écrit pareil dans tous les pays' "$($p.ExitCode) $([BitConverter]::ToString([IO.File]::ReadAllBytes($tenu)[0..7])) $((Read-Sortie $tenu) -join '/')" '1 52-45-53-55-4C-54-41-54 RESULTAT programme inconnu'

    Write-Host "`nCarte graphique en direct"
    Send-Releve $exemple
    Test-Egal 'mémoire de chaque appli' "$($LignesAcceleration.Faux.Conseil.Text) / $($LignesAcceleration.Bute.Conseil.Text) / $($LignesAcceleration.Musique.Conseil.Text)" '300 Mo de mémoire vidéo / Ouvert / Fermé'
    Test-Egal 'les autres applis, sans interrupteur' (& $lignes $LignesSansReglage) 'jeu=1,1 Go/, Souris test=20 Mo/, OptiMonorFaux=5 Mo/'
    Save-Image 'a2-acceleration'
    $UI.VueDirect.IsChecked = $true
    $direct = { param($t) ($t.Values | ForEach-Object { "$($_.Nom.Text) [$($_.Detail.Text)] $($_.Charge.Text) $($_.Memoire.Text)$(if ($_.Bascule) { " $(if ($null -eq $_.Bascule.IsChecked) { 'milieu' } else { $_.Bascule.IsChecked })" })" }) -join ' | ' }
    Send-Releve $exemple
    Test-Egal 'cartes' $UI.TexteDirect.Text 'Carte Test 9000 : 37 % d''utilisation, 2,0 Go de mémoire sur 16,0 Go.'
    Test-Egal 'regroupé par appli' (& $direct $LignesDirect) 'jeu [3D 37 % · copie 2 %] 37 % 1,1 Go | Navigateur test [lecture vidéo 4 % · 3D 3 % · 2 processus] 4 % 300 Mo False | Overlay Lanceur test [Overlay en marche · 3D 1 %] 1 % 40 Mo True | Souris test [Affiché par-dessus tes fenêtres] 0 % 20 Mo | OptiMonorFaux [] 0 % 5 Mo'
    Test-Egal 'Windows à part' (& $direct $LignesWindows) 'Affichage de Windows (dwm) [] < 1 % 600 Mo | Recherche Windows [] 0 % 30 Mo'
    Save-Image 'a3-en-direct'
    $autre = $exemple -replace "`t$(200 * $mo)`t0`t3.2", "`t$(2000 * $mo)`t0`t50.0" -replace '3D=3.2', '3D=50.0'
    Send-Releve $autre
    Test-Egal 'les lignes ne sautent pas' (($LignesDirect.Values | ForEach-Object { $_.Nom.Text }) -join ', ') 'jeu, Navigateur test, Overlay Lanceur test, Souris test, OptiMonorFaux'
    Test-Egal 'mais les chiffres suivent' "$($LignesDirect['Navigateur test'].Charge.Text) $($LignesDirect['Navigateur test'].Memoire.Text)" '50 % 2,1 Go'
    Set-Interrupteur $LignesDirect['Overlay Lanceur test'].Bascule $false
    Test-Egal 'couper un overlay depuis la liste' "$(Get-EtatAppli $LignesOverlay.Lanceur.Programme.Overlay) $($LignesDirect['Overlay Lanceur test'].Bascule.IsChecked) $($UI.Statut.Text)" 'Desactive False Overlay de Lanceur test : activé → désactivé.'
    Send-Releve ($exemple | Where-Object { $_ -notlike '*lanceuroverlay*' })
    Test-Egal 'un programme fermé disparaît' $LignesDirect.Contains('Overlay Lanceur test') 'False'
    Invoke-Clic $UI.BoutonDirect
    Test-Egal 'pause' "$($UI.BoutonDirect.Content) $($script:Fermetures) $([bool]$script:GpuDirect)" 'Reprendre 1 False'
    Invoke-Clic $UI.BoutonDirect
    Test-Egal 'reprise' "$($UI.BoutonDirect.Content) $($script:Ouvertures)" 'Mettre en pause 2'

    Write-Host "`nOverlays"
    $UI.VueOverlays.IsChecked = $true
    Send-Releve ($exemple -replace "3D=1.0`t0", "3D=1.0`t0")
    Test-Egal 'liste' (& $lignes $LignesOverlay) 'Lanceur test=Désactivé/Affiché en ce moment/False, Clips test=Activé/Fermé/True, Navigateur test=/Ouvert'
    $ranges = { param($n) @($UI[$n].Children | ForEach-Object { $_.FindName('Nom').Text }) -join ', ' }
    Test-Egal 'en marche : affiché ou programme ouvert, avec les fenêtres inconnues ; le reste en dessous' "$(& $ranges OverlaysEnMarche) + $(& $ranges OverlaysInconnus) / $(& $ranges ListeOverlays) / $($UI.AucunEnMarche.Visibility) $($UI.TitreOverlays.Visibility)" 'Lanceur test, Navigateur test + Souris test / Clips test / Collapsed Visible'
    Test-Egal 'bouton quand il n''y a pas d''interrupteur' (@($LignesOverlay.Faux.Bloc.Child.Children | Where-Object { $_ -is [Windows.Controls.Button] })[0].Content) 'Ouvrir ailleurs'
    $avantPresences = $script:Ouverts, $script:Releve; $carte = "$($UI.CarteEnMarche.Visibility)"; $script:Ouverts = @(); $script:Releve = $null; Update-Presences
    Test-Egal 'rien en marche : pas de carte vide' "$carte / $($UI.CarteEnMarche.Visibility) $($UI.AucunEnMarche.Visibility)" 'Visible / Collapsed Visible'
    $script:Ouverts, $script:Releve = $avantPresences; Update-Presences
    Save-Image 'a4-overlays'
    Set-Interrupteur $LignesOverlay.Clips.Bascule $false
    Test-Egal 'réglage déjà connu de l''application' "$($script:FauxEtats.XboxEnregistrement) $($LignesOverlay.Clips.Etat.Text) $(Get-Fiche)" "Desactive Désactivé $($Rangees.XboxEnregistrement.Reglage.Nom) : activé → désactivé"
    Invoke-Clic $UI.FermerFiche
    $UI.OngletSouris.IsChecked = $true
    Test-Egal 'quitter l''onglet arrête la lecture' "$($script:Fermetures) $([bool]$script:GpuDirect)" '2 False'
    $UI.OngletApplis.IsChecked = $true
    $Fenetre.WindowState = 'Minimized'; Receive-Direct
    Test-Egal 'fenêtre réduite : lecture arrêtée' ([bool]$script:GpuDirect) 'False'
    $Fenetre.WindowState = 'Normal'

    # ---- Faux périphériques ----
    $casque = 'USB\VID_1&MI_00\8&2B&0&0000'
    $script:Appareils = @(
        "A`tSW\{1}\{2}`tProxy de service`t0`tMicrosoft`tMSKSSRV`t0`t`t"
        "A`tHDAUDIO\VEN_1002\7&1`tAudio AMD`t0`tAMD`tAti`t0`tBus`tCarte Test 9000"
        "A`tHDAUDIO\VEN_1002\5&2`tAudio AMD`t22`tAMD`tAti`t1`tBus`tPuce du processeur"
        "A`tHDAUDIO\VEN_10EC\5&3`tRealtek`t0`tRealtek`tHda`t0`tBus`t"
        "A`t$casque`tCasque USB`t0`t(USB Audio générique)`tusbaudio`t0`tCasque`t"
        "A`tROOT\MEDIA\0000`tCarte virtuelle`t10`tMarque ApS`tvirt`t0`t`t"
        "S`tROOT\VOLMGR\0000`tGestionnaire de volumes`t0`tMicrosoft`tvolmgr`t0"
        "S`tROOT\VID\0000`tVirtualisation Hyper-V`t0`tMicrosoft`tVid`t0"
        "S`tROOT\VDRVROOT\0000`tLecteur virtuel`t0`tMicrosoft`tvdrvroot`t0"
        "S`tROOT\RDPBUS\0000`tBureau à distance`t22`tMicrosoft`trdpbus`t1"
        "E`tSWD\MMDEVAPI\{0}.{AA}`tHaut-parleurs (Casque (USB))`t0`t$($casque.ToLower())"
        "E`tSWD\MMDEVAPI\{1}.{BB}`tMicrophone (Casque (USB))`t0`t$casque"
        "D`tsortie`tSWD\MMDEVAPI\{0}.{aa}", "D`tmicro`tSWD\MMDEVAPI\{1}.{bb}", 'FIN'
    )
    # La vraie commande, avec de faux outils Windows : le bon outil, le bon appareil, et une erreur n'arrête pas la suite.
    $script:Outils = @(); $script:Fache = ''
    function Enable-PnpDevice([string]$InstanceId, [switch]$Confirm) { $script:Outils += "active $InstanceId"; if ($InstanceId -eq $script:Fache) { throw 'refus' } }
    function Disable-PnpDevice([string]$InstanceId, [switch]$Confirm) { $script:Outils += "coupe $InstanceId"; if ($InstanceId -eq $script:Fache) { throw 'refus' } }
    function pnputil.exe { $script:Outils += "secours $args" }
    function Read-LignesPeripheriques { $script:Appareils }
    $script:Fache = 'ROOT\VDRVROOT\0000'; Invoke-Peripheriques 'ROOT\VDRVROOT\0000|ROOT\VID\0000' 'ROOT\RDPBUS\0000'
    $outils = $script:Outils -join ', '
    $script:Attendre = ''; $script:Bloquer = ''
    function Set-Peripherique([string]$Id, [bool]$Actif) {
        $script:Demandes += "$Id=$Actif"
        if ($Id -eq $script:Bloquer) { return }
        $script:Appareils = @($script:Appareils | ForEach-Object {
                $v = $_ -split "`t"
                if ($v[0] -in 'A', 'S' -and $v[1] -eq $Id) { if ($Id -ne $script:Attendre) { $v[3] = if ($Actif) { 0 } else { 22 } }; $v[6] = if ($Actif) { 0 } else { 1 } }
                $v -join "`t"
            })
    }
    # Remplace le passage en administrateur : même code, sans les droits.
    $script:Lancements = @(); $script:RefusUac = $false; $script:Demandes = @()
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
        $script:Lancements += $Arguments
        if ($script:RefusUac) { Set-Statut 'refus'; return $false }
        Invoke-Peripheriques ([regex]::Match($Arguments, '-PeripheriquesCoupes "([^"]+)"').Groups[1].Value) ([regex]::Match($Arguments, '-PeripheriquesRemis "([^"]+)"').Groups[1].Value)
        & $Ensuite $null; Update-Pied; $true
    }

    Write-Host "`nOnglet Périphériques"
    Test-Egal 'commandes de Windows, et pnputil en secours' $outils 'coupe ROOT\VDRVROOT\0000, secours /disable-device ROOT\VDRVROOT\0000, coupe ROOT\VID\0000, active ROOT\RDPBUS\0000'
    $UI.OngletPeripheriques.IsChecked = $true
    Test-Egal 'audio et jeux, sans les morceaux de Windows' (& $lignes $RangeesAudio) 'Audio AMD=Désactivé//False, Audio AMD=Activé//True, Carte virtuelle=Activé/En erreur (code 10)/True, Casque USB=Activé/Sortie son actuelle, Micro actuel/True, Realtek=Activé//True'
    Test-Egal 'système : seulement ceux prévus, dans l''ordre' (& $lignes $RangeesSysteme) 'Bureau à distance=Désactivé//False, Lecteur virtuel=Activé//True, Virtualisation Hyper-V=Activé//True'
    Test-Egal 'explications' (($RangeesAudio.Values | ForEach-Object { $_.Description.Text }) -join ' | ') 'Son envoyé à l''écran par le câble HDMI ou DisplayPort, depuis Puce du processeur. | Son envoyé à l''écran par le câble HDMI ou DisplayPort, depuis Carte Test 9000. | Appareil virtuel, ajouté par un logiciel (Marque ApS). | Appareil USB. Dans la liste des sons : Haut-parleurs, Microphone. | Prises casque, micro et enceintes de la carte mère.'
    Test-Egal 'manette : prévient pour les vibrations' (Get-Origine @{ Id = 'USB\VID_054C&PID_0DF2&MI_00\8&1'; Fabricant = 'x' }) 'Son de la manette, en USB. Certains jeux passent par lui pour les vibrations fines.'
    Test-Egal 'pied de page : rien tant que rien n''est changé' "$($UI.ChoixReglages.Visibility) $($UI.BoutonOriginePeripheriques.IsEnabled)" 'Collapsed False'
    Set-Interrupteur $LignesPeripheriques['ROOT\VDRVROOT\0000'].Bascule $false
    Set-Interrupteur $LignesPeripheriques['ROOT\RDPBUS\0000'].Bascule $true
    Test-Egal 'un interrupteur prépare seulement' "$($UI.BoutonAppliquer.Content) $($LignesPeripheriques['ROOT\VDRVROOT\0000'].Etat.Text) $($script:Demandes.Count)" 'Appliquer 2 changements Sera désactivé 0'
    $UI.OngletReglages.IsChecked = $true
    Test-Egal 'les deux onglets ne se mélangent pas' $UI.ChoixReglages.Visibility 'Collapsed'
    $UI.OngletPeripheriques.IsChecked = $true
    Test-Egal 'choix gardé en revenant' $UI.BoutonAppliquer.Content 'Appliquer 2 changements'
    Save-Image 'p1-prepare'
    $script:RefusUac = $true; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'autorisation refusée : rien de changé' "$($UI.Statut.Text) $($script:Demandes.Count) $($UI.BoutonAppliquer.Content)" 'refus 0 Appliquer 2 changements'
    $script:RefusUac = $false; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'appliqué' "$($script:Demandes -join ' ') / $(Get-Fiche) / $($UI.Statut.Text)" 'ROOT\VDRVROOT\0000=False ROOT\RDPBUS\0000=True / Bureau à distance : désactivé → activé | Lecteur virtuel : activé → désactivé / 2 périphériques changés.'
    Save-Image 'p2-avant-apres'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'une seule autorisation' $script:Lancements.Count 2
    Test-Egal 'retour possible' "$($UI.BoutonOriginePeripheriques.IsEnabled) $($UI.ChoixReglages.Visibility)" 'True Collapsed'
    Invoke-Clic $UI.BoutonOriginePeripheriques
    Test-Egal 'état d''origine préparé' "$($UI.BoutonAppliquer.Content) $($LignesPeripheriques['ROOT\RDPBUS\0000'].Voulu) $($LignesPeripheriques['ROOT\VDRVROOT\0000'].Voulu)" 'Appliquer 2 changements Desactive Active'
    Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'et rétabli' "$(& $lignes $RangeesSysteme) $($UI.BoutonOriginePeripheriques.IsEnabled)" 'Bureau à distance=Désactivé//False, Lecteur virtuel=Activé//True, Virtualisation Hyper-V=Activé//True False'

    $script:Reponse = $false; $n = $script:Lancements.Count
    Set-Interrupteur $LignesPeripheriques[$casque].Bascule $false; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'prévient pour la sortie son en cours' "$($script:Question -like '*Casque USB : sortie son actuelle et micro actuel*') $($script:Lancements.Count - $n)" 'True 0'
    $script:Reponse = $true; $script:Attendre = $casque; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'attend un redémarrage' "$(Get-Fiche) / $($UI.Statut.Text) / $($LignesPeripheriques[$casque].Etat.Text)" 'Casque USB : activé → désactivé ! Au prochain redémarrage. / 1 périphérique changé. Redémarre le PC pour finir. / Redémarre le PC pour finir'
    $script:Bloquer = 'HDAUDIO\VEN_10EC\5&3'
    Set-Interrupteur $LignesPeripheriques[$script:Bloquer].Bascule $false; Invoke-Clic $UI.BoutonAppliquer
    Test-Egal 'Windows refuse' "$(Get-Fiche) / $($UI.Statut.Text)" 'Realtek ! Windows n''a pas fait ce changement. Essaie dans le Gestionnaire de périphériques. / Aucun périphérique changé.'
    $script:Demandes = @(); Invoke-Peripheriques 'ROOT\VOLMGR\0000|SW\{1}\{2}|PCI\X' 'ROOT\BASICDISPLAY\0000'
    Test-Egal 'un appareil non proposé est toujours ignoré' $script:Demandes.Count 0
    $script:Appareils = @($script:Appareils | Where-Object { $_ -notlike "*$casque*" }); Show-Peripheriques
    Test-Egal 'appareil débranché : la ligne part' $LignesPeripheriques.Contains($casque) 'False'
    $UI.OngletApplis.IsChecked = $true

    Write-Host "`nPetite fenêtre"
    $Fenetre.Width = 760; $Fenetre.Height = 600
    $UI.VueDirect.IsChecked = $true; Send-Releve $exemple
    Save-Image 'a5-petite'
    $UI.OngletPeripheriques.IsChecked = $true; Save-Image 'p3-petite'
    Wait-Fenetre -Secondes 0.2
    $visibles = @($Pages.Keys | Where-Object { $UI[$_].TranslatePoint([Windows.Point]::new(0, $UI[$_].ActualHeight), $Fenetre.Content).Y -gt $Fenetre.Content.ActualHeight })
    Test-Egal 'tous les onglets restent visibles' "$visibles" ''
    $UI.OngletApplis.IsChecked = $true
    $Fenetre.Close()
    Test-Egal 'fermer la fenêtre arrête la lecture' ([bool]$script:GpuDirect) 'False'

    Write-Host "`nLe vrai lecteur (lecture seule)"
    . (Join-Path $PSScriptRoot 'Peripheriques.ps1')
    $reels = @(Read-Peripheriques)
    Test-Egal 'périphériques de ce PC' "$(@($reels | Where-Object { -not $_.Id -or -not $_.Nom -or -not $_.Detail }).Count) incomplet, système : $(@($reels | Where-Object { -not $_.Audio -and -not $UtiliteSysteme.Contains($_.Service) }).Count) en trop" '0 incomplet, système : 0 en trop'
    $brut = @(& (Join-Path $PSScriptRoot 'Lanceur\Lecture.exe') graphique)
    Test-Egal 'carte graphique de ce PC' "$($brut[-1]) $(@($brut | Where-Object { $_ -like "P`t*" -and ($_ -split "`t").Count -ne 11 }).Count) $(@($brut -like "ERREUR*").Count)" 'FIN 0 0'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    # Seulement les programmes de test ouverts ici.
    $faux | Where-Object { $_ -and -not $_.HasExited } | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $CleTest) { Remove-Item -LiteralPath $CleTest -Recurse }
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
