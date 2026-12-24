# Vérifie les parties en C# (dossier Lanceur), prises dans Opti Monor.exe : lecture des catalogues, du registre et des profils, couleurs.
# Rien n'est changé sur le PC : les essais se font dans un dossier temporaire et une clé de registre à part, retirés à la fin.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
[void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path (Split-Path $PSScriptRoot) 'Opti Monor.exe')))
$script:Echecs = 0
function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" } else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" }
}
# Une écriture unique d'une table, quel que soit l'ordre de ses clés.
function Get-Ecrit($o) {
    if ($o -is [Collections.IDictionary]) { '{' + ((@($o.Keys) | Sort-Object | ForEach-Object { "$_=$(Get-Ecrit $o[$_])" }) -join ';') + '}' }
    elseif ($o -is [array]) { '[' + ((@($o) | ForEach-Object { Get-Ecrit $_ }) -join ',') + ']' }
    else { "$o" }
}
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorCSharp-$PID"
$Cle = "HKCU:\Software\OptiMonorTests-$PID"
try {
    [void](New-Item -ItemType Directory $Temp)

    Write-Host "`nCatalogues"
    $fichiers = @(Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.psd1') + (Get-Item (Join-Path (Split-Path $PSScriptRoot) 'Config.psd1'))
    $differents = @($fichiers | Where-Object { (Get-Ecrit ([Chargeur]::Donnees($_.FullName))) -cne (Get-Ecrit (Import-PowerShellDataFile -LiteralPath $_.FullName)) } | ForEach-Object { $_.Name })
    Test-Egal 'tous lus comme par PowerShell' "$($fichiers.Count -ge 10) $($differents -join ', ')" 'True '
    $f = Join-Path $Temp 'essai.psd1'
    [IO.File]::WriteAllText($f, "@{ Nom = 'un' }"); $un = [Chargeur]::Donnees($f).Nom
    [IO.File]::WriteAllText($f, "@{ Nom = 'deux' }"); [IO.File]::SetLastWriteTimeUtc($f, [datetime]::UtcNow.AddMinutes(1))
    Test-Egal 'modifié entre-temps : relu' "$un $([Chargeur]::Donnees($f).Nom)" 'un deux'
    $temoin = Join-Path $Temp 'temoin.txt'
    [IO.File]::WriteAllText($f, "@{ Nom = `$(Set-Content -LiteralPath '$temoin' 'x') }"); [IO.File]::SetLastWriteTimeUtc($f, [datetime]::UtcNow.AddMinutes(2))
    $refus = try { [void][Chargeur]::Donnees($f); 'lu' } catch { 'refusé' }
    Test-Egal 'du code glissé dedans : refusé, pas exécuté' "$refus $(Test-Path -LiteralPath $temoin)" 'refusé False'
    Test-Egal 'fichier absent : une erreur, pas une table vide' $(try { [void][Chargeur]::Donnees((Join-Path $Temp 'absent.psd1')); 'lu' } catch { 'erreur' }) 'erreur'

    Write-Host "`nRegistre"
    [void](New-Item $Cle); [void](New-ItemProperty $Cle -Name Nombre -Value 0 -PropertyType DWord); [void](New-ItemProperty $Cle -Name Texte -Value 'a' -PropertyType String)
    $lu = { param($nom) $v = [Lecteur]::Valeur($Cle, $nom); "$($v.Existe) $($v.Valeur) $($v.Type)" }
    Test-Egal 'un zéro existe' (& $lu Nombre) 'True 0 DWord'
    Test-Egal 'un texte' (& $lu Texte) 'True a String'
    Test-Egal 'une valeur absente' (& $lu Rien) 'False  '
    Test-Egal 'une clé absente' "$([Lecteur]::Valeur("$Cle\Rien", 'x').Existe)" 'False'
    Test-Egal 'un service absent' "[$([Lecteur]::Service('HKLM:\SYSTEM\CurrentControlSet\Services', 'NExistePas'))]" '[]'
    $moi = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    [Lecteur]::Compte = $moi; $parCompte = & $lu Nombre; [Lecteur]::Compte = $null
    Test-Egal 'en administrateur : le registre de la personne, pas celui de l''administrateur' $parCompte 'True 0 DWord'

    Write-Host "`nProfils"
    $p = [Profils]::Convertir(('{"Id":"a","Nom":"Vieux","Mode":"Jeu","Souris":{"Inclus":false,"Frequence":4000},"Ecrans":{"Inclus":false,"Liste":{"Id":"e1","Titre":"Un","Frequence":240,"Hdr":true}},"Reglages":{"Inclus":false,"Etats":{"Bluetooth":"Desactive"}}}' | ConvertFrom-Json))
    Test-Egal 'ancien format : une ligne coupée devient « Ne pas changer »' "$($p.Souris.Frequence) $(@($p.Ecrans.Liste).Count) $($p.Ecrans.Liste[0].Frequence) $($p.Ecrans.Liste[0].Hdr) $($p.Reglages.Inclus) $($p.Reglages.Etats.bluetooth)" '0 1 0 True False Desactive'
    $p = [Profils]::Convertir(('{"Id":"b","Nom":"Court","Mode":"Bureau"}' | ConvertFrom-Json))
    Test-Egal 'il manque tout le reste : rien ne casse' "$($p.Id) $($p.Nom) $($p.Mode) [$($p.Lanceur)] $($p.Reglages.Inclus) $(@($p.Ecrans.Liste).Count) $($p.Taches.Count)" 'b Court Bureau [] True 0 0'
    $n = [Profils]::Nouveau('Neuf', 'Jeu', 'Steam')
    Test-Egal 'un profil neuf se relit pareil' (Get-Ecrit ([Profils]::Convertir(($n | ConvertTo-Json -Depth 6 | ConvertFrom-Json)) | ConvertTo-Json -Depth 6 -Compress)) (Get-Ecrit ($n | ConvertTo-Json -Depth 6 -Compress))

    Write-Host "`nCouleurs"
    Test-Egal 'mélange' "$([Palette]::Alpha('#FF000000', 0.5)) $([Palette]::Ajouter('#FF000000', '#80FFFFFF'))" '#80000000 #FF808080'
    $cles = { param($p) (@($p.Keys) | Sort-Object) -join ',' }
    Test-Egal 'clair et sombre ont les mêmes couleurs' ((& $cles ([Palette]::Creer($true, 'Rouge', 0.5))) -ceq (& $cles ([Palette]::Creer($false, 'Aucun', 0)))) 'True'

    # Un vrai changement de résolution n'est pas fait ici : la zone libre de l'écran est remplacée, et la fenêtre reste loin des vrais écrans.
    Write-Host "`nTenir dans un écran devenu plus petit"
    $grande = [Windows.Size]::new(2560, 1392); $placer = { param($x, $y, $l, $h, $zone) $r = [Cadre]::Placer([Windows.Rect]::new($x, $y, $l, $h), $grande, $zone); "$($r.X),$($r.Y) $($r.Width)x$($r.Height)" }
    Test-Egal 'même zone : au même endroit, même un peu dehors' (& $placer -8 40 1180 900 ([Windows.Rect]::new(100, 0, 2560, 1392))) '92,40 1180x900'
    Test-Egal 'assez grand : seulement rapprochée' (& $placer 1300 400 1180 900 ([Windows.Rect]::new(0, 0, 1920, 1032))) '740,132 1180x900'
    Test-Egal 'trop petit : rétrécie' (& $placer 700 200 1180 900 ([Windows.Rect]::new(-800, 0, 800, 552))) '-800,0 800x552'
    $source = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Lanceur\Cadre.cs')) -replace '(static bool Libre\(ref string nom, out Rect zone\)\r?\n\s*\{)', 'public static Rect Fausse; $1 nom = "essai"; zone = Fausse; if (Fausse.Width > 0) return true;'
    $cadre = Add-Type -PassThru -TypeDefinition $source -ReferencedAssemblies ([Windows.Window], [Windows.Media.Visual], [Windows.Threading.Dispatcher], [Xaml.XamlReader] | ForEach-Object { $_.Assembly.Location }) | Where-Object { $_.Name -eq 'Cadre' }
    $bouton = [Windows.Controls.Button]::new()
    $f = [Windows.Window]@{ Width = 1180; Height = 900; MinWidth = 760; MinHeight = 560; WindowStartupLocation = 'Manual'; Left = -19000; Top = 60; ShowActivated = $false; ShowInTaskbar = $false; Content = $bouton }
    $f.Show(); $cadre::Poser($f, $bouton)
    $ou = { "$([int]$f.Left),$([int]$f.Top) $([int]$f.Width)x$([int]$f.Height), au moins $($f.MinWidth)x$($f.MinHeight)" }
    $change = { param($l, $h) $cadre::Retenir(); $cadre::Fausse = [Windows.Rect]::new(-20000, 0, $l, $h); $cadre::Ranger(); & $ou }
    $cadre::Fausse = [Windows.Rect]::new(-20000, 0, 2560, 1392)
    Test-Egal 'seulement la fréquence : rien ne bouge' (& $change 2560 1392) '-19000,60 1180x900, au moins 760x560'
    Test-Egal 'petite résolution : elle tient dedans' (& $change 800 552) '-20000,0 800x552, au moins 760x552'
    Test-Egal 'encore plus petite, sans repasser par la grande' (& $change 640 432) '-20000,0 640x432, au moins 640x432'
    Test-Egal 'retour : sa taille et sa place' (& $change 2560 1392) '-19000,60 1180x900, au moins 760x560'
    [void](& $change 1280 672); $f.Width = 900; $f.Height = 600
    Test-Egal 'retaillée à la main entre-temps : ce choix est gardé' (& $change 2560 1392) '-19900,0 900x600, au moins 760x560'
    $f.Close()

    # Opti Monor déjà ouvert en administrateur, puis un deuxième clic : le verrou du premier est interdit au second.
    Write-Host "`nDeuxième ouverture"
    Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Lanceur\Verrou.cs')) -replace 'static class Verrou', 'public static class Verrou')
    $nom = "OptiMonorEssai-$PID"; $premier = $false
    $interdit = [Security.AccessControl.MutexSecurity]::new()
    $interdit.AddAccessRule([Security.AccessControl.MutexAccessRule]::new([Security.Principal.SecurityIdentifier]::new('S-1-5-18'), 'FullControl', 'Allow'))
    $neuf = $false; $admin = [Threading.Mutex]::new($true, "$nom.Admin", [ref]$neuf, $interdit)
    Test-Egal 'avant, une erreur de Windows' $(try { [void][Threading.Mutex]::new($true, "$nom.Admin", [ref]$neuf); 'ouvert' } catch { $_.Exception.GetBaseException().GetType().Name }) 'UnauthorizedAccessException'
    $temps = [Diagnostics.Stopwatch]::StartNew()
    $v = [Verrou]::Prendre("$nom.Admin", [ref]$premier)
    Test-Egal 'maintenant : pas le premier, sans erreur ni attente' "$premier [$v] $($temps.ElapsedMilliseconds -lt 500)" 'False [] True'
    $p = [Verrou]::Partager("$nom.Admin"); Test-Egal 'attendre son tour : on s''en passe' $p.WaitOne(500) 'True'; $p.ReleaseMutex(); $p.Dispose()
    $admin.Dispose()
    $v = [Verrou]::Prendre("$nom.Normal", [ref]$premier); $un = $premier
    $autre = [Verrou]::Prendre("$nom.Normal", [ref]$premier)
    Test-Egal 'cas normal : le premier l''a, le deuxième non' "$un $premier" 'True False'
    $autre.Dispose(); $v.ReleaseMutex(); $v.Dispose()
    $s = [Verrou]::Signal("$nom.Montrer"); $demande = [Threading.EventWaitHandle]::OpenExisting("$nom.Montrer"); [void]$demande.Set()
    Test-Egal 'la fenêtre ouverte reçoit la demande' $s.WaitOne(1000) 'True'
    $demande.Dispose(); $s.Dispose()
}
catch { $script:Echecs++; Write-Host "arrêt : $($_ | Out-String) $($_.ScriptStackTrace)" }
finally {
    if (Test-Path $Cle) { Remove-Item -LiteralPath $Cle -Recurse -Force }
    if (Test-Path -LiteralPath $Temp) { Remove-Item -LiteralPath $Temp -Recurse -Force }
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)"; exit 1 }
Write-Host "`nTout est bon."
