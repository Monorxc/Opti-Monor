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
