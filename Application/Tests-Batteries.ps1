# Vérifie Lanceur\Batteries.exe : réponses des casques et des manettes, fusion des mesures, mémoire, couleurs et dessin.
# Les réponses sont fabriquées ici. Seule la dernière étape lit les vrais appareils, sans rien leur changer.
#   powershell -File Tests-Batteries.ps1
param([string]$Exe = (Join-Path $PSScriptRoot 'Lanceur\Batteries.exe'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, System.Web.Extensions
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorBatteries-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

$programme = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($Exe))
$partout = [Reflection.BindingFlags]'Static, Instance, Public, NonPublic'
$T = @{}; foreach ($n in 'Batterie', 'Sources', 'Appareils', 'Hid', 'Casque', 'Logos', 'Programme', 'Allure', 'Gabarit', 'EtatSouris', 'SourisGHub', 'Raccourcis', 'Manette', 'Manettes', 'MenuManette', 'Cachees') { $T[$n] = $programme.GetType($n) }
function Invoke-Methode([string]$Type, [string]$Nom, [object[]]$Arguments) {
    $m = $T[$Type].GetMethods($partout) | Where-Object { $_.Name -eq $Nom -and $_.GetParameters().Count -eq $Arguments.Count } | Select-Object -First 1
    for ($i = 0; $i -lt $Arguments.Count; $i++) { if ($Arguments[$i] -is [psobject]) { $Arguments[$i] = $Arguments[$i].psobject.BaseObject } }
    try { , $m.Invoke($null, $Arguments) } catch { throw $_.Exception.GetBaseException() }
}
function Get-Champ($Objet, [string]$Nom) { $Objet.GetType().GetField($Nom, $partout).GetValue($Objet) }
function New-Batterie([string]$Nom, [string]$Type, [int]$Pourcent, [hashtable]$Plus = @{}) {
    $b = [Activator]::CreateInstance($T.Batterie)
    $b.Nom = $Nom; $b.Type = $Type; $b.Pourcent = $Pourcent; $b.Source = 'Opti Monor'
    foreach ($c in $Plus.Keys) { if ($c -eq 'Age') { $b.Mesure = [datetime]::UtcNow.AddMinutes(-$Plus.Age).AddSeconds(-1) } else { $b.$c = $Plus[$c] } }
    $b
}
function New-Liste([object[]]$Batteries) { $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($T.Batterie)); foreach ($b in $Batteries) { if ($b) { $l.Add($b.psobject.BaseObject) } }; , $l }
function Format-Liste($Liste) { ($Liste | ForEach-Object { "$($_.Nom) $($_.Pourcent)$(if ($_.Charge) { '+' }) $($_.Source)" }) -join ', ' }
# Une lecture par argument, l'une après l'autre, comme dans Sources.Lire.
function Join-Lectures { $tout = New-Liste @(); foreach ($l in $args) { [void](Invoke-Methode Sources Fusionner @($tout, (New-Liste @($l)))) }; $tout }

New-Item -ItemType Directory -Path "$Temp\Lanceur" | Out-Null
try {
    Write-Host "`nReconnaître un appareil"
    $lu = { param($chemin) $a = [object[]]@($chemin, 0, 0); $m = $T.Hid.GetMethod('Identifier', $partout); $ok = $m.Invoke($null, $a); '{0} {1:X4}:{2:X4}' -f $ok, $a[1], $a[2] }
    Test-Egal 'USB' (& $lu '\\?\hid#vid_0951&pid_1718&mi_03&col02#8&1#{4d1e55b2}') 'True 0951:1718'
    Test-Egal 'Bluetooth' (& $lu '\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0df2#9&2#{4d1e55b2}') 'True 054C:0DF2'
    Test-Egal 'autre chose' (& $lu '\\?\hid#acpi0011#3&1') 'False 0000:0000'

    Write-Host "`nCasques HyperX"
    $modeles = $T.Appareils.GetField('Modeles', $partout).GetValue($null)
    function New-Reponse($Casque, [byte]$Numero, [string]$Octet, [byte]$Valeur) {
        $r = New-Object byte[] 62; $debut = [byte[]](Get-Champ $Casque Debut)
        $debut.CopyTo($r, 0); $r[(Get-Champ $Casque PlaceReponse)] = $Numero; $r[(Get-Champ $Casque $Octet)] = $Valeur
        , $r
    }
    foreach ($c in $modeles) {
        $nom = '{0} ({1:X4})' -f (Get-Champ $c Nom), (Get-Champ $c Vendeur)
        $niveaux = [byte[]](Get-Champ $c Niveau); $charges = [byte[]](Get-Champ $c Charge)
        $question = [byte[]](Invoke-Methode Appareils QuestionPour @($c, $niveaux[0]))
        $r = [byte[]](New-Reponse $c $niveaux[0] OctetNiveau 64); $k = [byte[]](New-Reponse $c $charges[0] OctetCharge 1); $n = [byte[]](New-Reponse $c $charges[0] OctetCharge 0)
        $reconnues = "$(Invoke-Methode Appareils EstReponse @($c, $niveaux, $r)) $(Invoke-Methode Appareils EstReponse @($c, $niveaux, $k)) $(Invoke-Methode Appareils EstReponse @($c, $charges, $k)) $(Invoke-Methode Appareils EstReponse @($c, $niveaux, (New-Object byte[] 62)))"
        $decode = { param($niveau, $charge) $b = Invoke-Methode Appareils DecoderCasque @($c, 'HyperX Test', $niveau, $charge); if ($b) { "$($b.Pourcent)$(if ($b.Charge) { '+' })" } else { 'éteint' } }
        $zero = [byte[]](New-Reponse $c $niveaux[0] OctetNiveau 0); $faux = [byte[]](New-Reponse $c $niveaux[0] OctetNiveau 200)
        Test-Egal $nom "$($question[(Get-Champ $c Place)] -eq $niveaux[0]) / $reconnues / $(& $decode $r $n) $(& $decode $r $k) $(& $decode $r $null) $(& $decode $zero $n) $(& $decode $zero $k) $(& $decode $faux $n) $(& $decode $null $null)" 'True / True False True False / 64 64+ 64 éteint 0+ éteint éteint'
    }
    $doublons = @($modeles | ForEach-Object { $c = $_; Get-Champ $c Produits | ForEach-Object { "$(Get-Champ $c Vendeur):$_" } } | Group-Object | Where-Object { $_.Count -gt 1 })
    Test-Egal 'un modèle par récepteur' $doublons.Count 0

    Write-Host "`nManettes"
    $manette = { param($produit, $taille, $premier, $place, $octet) $r = New-Object byte[] $taille; $r[0] = $premier; $r[$place] = $octet; $b = Invoke-Methode Appareils DecoderManette @([int]$produit, $r); if ($b) { "$($b.Nom) $($b.Pourcent)$(if ($b.Charge) { '+' })" } else { 'rien' } }
    Test-Egal 'DualSense en USB' "$(& $manette 0x0CE6 64 1 53 0x17), $(& $manette 0x0CE6 64 1 53 0x2A), $(& $manette 0x0CE6 64 1 53 0x00)" 'Manette DualSense 75+, Manette DualSense 100+, Manette DualSense 5'
    Test-Egal 'DualSense Edge en Bluetooth' (& $manette 0x0DF2 78 0x31 54 0x05) 'Manette DualSense Edge 55'
    Test-Egal 'DualSense en erreur, message court' "$(& $manette 0x0CE6 64 1 53 0xA5), $(& $manette 0x0CE6 78 1 53 0x17)" 'rien, rien'
    Test-Egal 'DualShock 4' "$(& $manette 0x09CC 64 1 30 0x1B), $(& $manette 0x05C4 78 0x11 32 0x05)" 'Manette DualShock 4 100+, Manette DualShock 4 55'

    Write-Host "`nBluetooth"
    Test-Egal 'même casque, plusieurs entrées' "$(Invoke-Methode Appareils AdresseDe @('BTHENUM\{0000110B}_VID&0001\7&2&0&AABBCCDDEEFF_C00000000')) $(Invoke-Methode Appareils AdresseDe @('BTHLE\DEV_AABBCCDDEEFF\8&1&0&aabbccddeeff'))" 'AABBCCDDEEFF AABBCCDDEEFF'
    Test-Egal 'nom sans le jargon' "$(Invoke-Methode Appareils NomBluetooth @('WH-1000XM4 Hands-Free AG')), $(Invoke-Methode Appareils NomBluetooth @('Galaxy Buds Avrcp Transport'))" 'WH-1000XM4, Galaxy Buds'
    Test-Egal 'type deviné' ((@('WH-1000XM4', 'Xbox Wireless Controller', 'MX Keys Keyboard', 'MX Master Mouse', 'Truc') | ForEach-Object { Invoke-Methode Sources GenreDe @($_) }) -join ' ') 'casque manette clavier souris autre'

    Write-Host "`nLe même appareil vu par plusieurs logiciels"
    $ghub = { New-Batterie 'PRO X2' 'souris' 80 @{ Logitech = $true; Source = 'G HUB' } }
    $ancien = { param($age = 40) New-Batterie 'Appareil Logitech' 'souris' 92 @{ Logitech = $true; Source = 'BatteryHub'; Age = $age } }
    Test-Egal 'souris : G HUB et BatteryHub' (Format-Liste (Join-Lectures (& $ghub) (& $ancien))) 'PRO X2 80 G HUB'
    Test-Egal 'le nom retenu remplace « Appareil Logitech »' (Format-Liste (Join-Lectures (& $ancien) (New-Batterie 'PRO X2' 'souris' 85 @{ Logitech = $true; Source = 'G HUB'; Age = 300 }))) 'PRO X2 92 BatteryHub'
    Test-Egal 'souris en veille : la mesure la plus récente gagne' (Format-Liste (Join-Lectures (New-Batterie 'PRO X2' 'souris' 85 @{ Logitech = $true; Source = 'G HUB'; Age = 300 }) (& $ancien))) 'PRO X2 92 BatteryHub'
    Test-Egal 'casque : Opti Monor et Battery Hub' (Format-Liste (Join-Lectures (New-Batterie 'HyperX Cloud II Wireless' 'casque' 98) (New-Batterie 'HyperX Cloud II' 'casque' 90 @{ Source = 'Battery Hub'; Age = 9 }))) 'HyperX Cloud II Wireless 98 Opti Monor'
    Test-Egal 'deux manettes identiques restent deux' @(Join-Lectures @((New-Batterie 'Manette DualSense' 'manette' 50), (New-Batterie 'Manette DualSense' 'manette' 70))).Count 2
    $hub = { param($nom, $niveau, $age) New-Batterie $nom 'souris' $niveau @{ Logitech = $true; Source = 'Battery Hub'; Age = $age } }
    Test-Egal 'deux souris Logitech dans Battery Hub : chacune sa mesure' (Format-Liste (Join-Lectures @((& $hub 'G502' 80 300), (& $hub 'PRO X2' 70 300)) @((& $hub 'G502' 60 0), (& $hub 'PRO X2' 50 0)))) 'G502 60 Battery Hub, PRO X2 50 Battery Hub'
    Test-Egal 'une nouvelle souris ne remplace pas l''autre' (Format-Liste (Join-Lectures (& $hub 'G502' 80 300) @((& $hub 'PRO X2' 50 0), (& $hub 'G502' 60 0)))) 'G502 60 Battery Hub, PRO X2 50 Battery Hub'
    $xbox = { param($nom, $niveau, $environ) New-Batterie $nom 'manette' $niveau @{ Source = 'Windows'; Environ = $environ } }
    Test-Egal 'manette Xbox en Bluetooth : une seule, au niveau exact' (Format-Liste (Join-Lectures (& $xbox 'Xbox Wireless Controller' 73 $false) (& $xbox 'Manette Xbox' 60 $true))) 'Xbox Wireless Controller 73 Windows'
    Test-Egal 'deux manettes Xbox, une seule en Bluetooth' (Format-Liste (Join-Lectures (& $xbox 'Xbox Wireless Controller' 73 $false) @((& $xbox 'Manette Xbox' 60 $true), (& $xbox 'Manette Xbox 2' 25 $true)))) 'Xbox Wireless Controller 73 Windows, Manette Xbox 2 25 Windows'
    Test-Egal 'appareil oublié depuis des mois' (Format-Liste (Join-Lectures (& $ghub) (New-Batterie 'Vieux casque' 'casque' 40 @{ Source = 'Battery Hub'; Age = 137000 }))) 'PRO X2 80 G HUB'
    Test-Egal 'deux casques différents restent deux' @(Join-Lectures (New-Batterie 'HyperX Cloud II Wireless' 'casque' 98) (New-Batterie 'WH-1000XM4' 'casque' 50 @{ Source = 'Windows' })).Count 2

    Write-Host "`nMémoire"
    $fichier = "$Temp\batteries.tsv"
    [void](Invoke-Methode Sources Retenir @($fichier, (New-Liste @((New-Batterie "Casque`té" 'casque' 98 @{ Charge = $true; Age = 20 }), (New-Batterie 'Souris' 'souris' 40 @{ Logitech = $true; Source = 'G HUB' }), (New-Batterie 'Xbox' 'manette' 60 @{ Environ = $true }), (New-Batterie 'Vieux' 'autre' 9 @{ Age = 12000 })))))
    $relus = @(Invoke-Methode Sources Rappeler @($fichier) | ForEach-Object { $_ })
    Test-Egal 'relue, sans ce qui a plus d''une semaine' (($relus | ForEach-Object { "$($_.Nom) $($_.Pourcent) $($_.Charge) $($_.Logitech) $($_.Environ) $($_.Age)" }) -join ' | ') 'Casque é 98 True False False 20 | Souris 40 False True False 0 | Xbox 60 False False True 0'
    Test-Egal 'un casque éteint n''est plus « en charge »' "$($relus[0].Veille) $($relus[0].EnCharge)" 'True False'
    Add-Content -LiteralPath $fichier -Value "abîmé`tx", '', "A`tcasque`tzut`t0`t0`tx`t"
    Test-Egal 'lignes abîmées ignorées' @(Invoke-Methode Sources Rappeler @($fichier) | ForEach-Object { $_ }).Count 3
    Test-Egal 'aucun fichier provisoire oublié' @(Get-ChildItem $Temp -File).Count 1

    Write-Host "`nCouleurs et dessin"
    $teinte = { param($b, $clair) $c = Invoke-Methode Logos Teinte @($b, $clair); if ($c.R -gt $c.G + 60 -and $c.G -lt 110 -and $c.B -lt 110) { if ($c.G -gt 90 -and $c.B -lt 10) { 'orange' } else { 'rouge' } } elseif ($c.R -gt $c.B + 80) { if ($c.R - $c.G -lt 40) { 'jaune' } else { 'orange' } } elseif ($c.G -gt $c.R + 60) { 'vert' } elseif ($c.R -gt 200) { 'blanc' } else { 'noir' } }
    foreach ($clair in $false, $true) {
        $neutre = if ($clair) { 'noir' } else { 'blanc' }
        $suite = foreach ($p in 0, 14, 15, 29, 30, 50, 51, 100) { & $teinte (New-Batterie 'x' 'souris' $p) $clair }
        Test-Egal "barre $(if ($clair) { 'claire' } else { 'sombre' }) : 0, 14, 15, 29, 30, 50, 51, 100 %" "$suite / $(& $teinte (New-Batterie 'x' 'souris' 10 @{ Charge = $true }) $clair) $(& $teinte (New-Batterie 'x' 'souris' 10 @{ Charge = $true; Age = 30 }) $clair)" "rouge rouge orange orange jaune jaune $neutre $neutre / vert rouge"
    }
    $bleu = { param($c) if ($c.B -gt $c.R + 90 -and $c.B -gt $c.G + 40) { 'bleu' } else { 'autre' } }
    $paire = { param($p, $charge = $false, $age = 0) $b = New-Batterie 'x' 'souris' $p @{ Charge = $charge; Age = $age }; "$(& $bleu (Invoke-Methode Logos TeinteDessin @($b, $false)))-$(& $bleu (Invoke-Methode Logos TeinteJauge @($b, $false)))-$(& $teinte $b $false)" }
    Test-Egal 'dessin, jauge, pourcentage : bleus au-dessus de 50 %' "$(& $paire 100) $(& $paire 51) $(& $paire 50) $(& $paire 20)" 'bleu-bleu-blanc bleu-bleu-blanc autre-autre-jaune autre-autre-orange'
    Test-Egal 'en charge : dessin bleu, le reste vert' "$(& $paire 98 $true) $(& $paire 8 $true) $(& $paire 8 $true 30)" 'bleu-autre-vert bleu-autre-vert autre-autre-rouge'
    $formes = $T.Logos.GetField('Formes', $partout).GetValue($null); $xaml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Interface.xaml'))
    Test-Egal 'mêmes dessins dans l''application' ((@($formes.Keys) | Sort-Object | Where-Object { $xaml.Contains('<Geometry x:Key="Trait-' + $_ + '">' + $formes[$_][0] + '</Geometry>') -and (-not $formes[$_][1] -or $xaml.Contains('<Geometry x:Key="Plein-' + $_ + '">' + $formes[$_][1] + '</Geometry>')) }) -join ' ') 'autre casque clavier manette souris'
    $allure = { param([int]$taille = 0, $titre = $null) Invoke-Methode Allure Calculer @(($null -ne $titre), "$titre", $taille) }
    $normale = & $allure -1
    $trois = New-Liste @((New-Batterie 'a' 'souris' 92), (New-Batterie 'b' 'casque' 98 @{ Charge = $true }), (New-Batterie 'c' 'manette' 9))
    foreach ($e in 1.0, 1.5, 2.0) {
        $h = [int](48 * $e); $image = Invoke-Methode Logos Dessiner @($trois, $h, [single]$e, $false, [Drawing.Color]::Empty, $normale)
        $l = $image.Width / 3
        $vus = foreach ($i in 0..2) { $c = @{ bleu = 0; vert = 0; rouge = 0; blanc = 0 }; for ($x = $i * $l; $x -lt ($i + 1) * $l; $x++) { for ($y = 0; $y -lt $h; $y++) { $p = $image.GetPixel($x, $y); if ($p.A -lt 200) { continue }; if ($p.B -gt $p.R + 90 -and $p.B -gt $p.G + 40) { $c.bleu++ } elseif ($p.G -gt $p.R + 60) { $c.vert++ } elseif ($p.R -gt $p.G + 60) { $c.rouge++ } elseif ($p.R -gt 200) { $c.blanc++ } } }; ('bleu', 'vert', 'rouge', 'blanc' | Where-Object { $c[$_] -gt 8 }) -join '+' }
        Test-Egal "côte à côte, échelle $([int]($e * 100)) %" "$($image.Width) x $($image.Height) : $vus" "$([int](44 * $e) * 3) x $h : bleu+blanc bleu+vert rouge"
        $image.Dispose()
    }
    Test-Egal 'petite barre : le pourcentage tient dedans' "$((Invoke-Methode Logos Dessiner @($trois, 30, [single]1, $false, [Drawing.Color]::Empty, $normale)).Height)" '30'
    foreach ($e in 1.0, 1.5, 2.0) {
        # Sur un bouton : un fond de la couleur de la barre, qui commence en fondu et laisse voir le trait du haut de la barre.
        $h = [int](48 * $e); $image = Invoke-Methode Logos Dessiner @($trois, $h, [single]$e, $false, [Drawing.Color]::FromArgb(28, 28, 28), $normale)
        $fondu = [int](14 * $e); $trait = [int][math]::Ceiling($e); $bas = $h - 1
        $haut = @(0..($image.Width - 1) | Where-Object { $image.GetPixel($_, 0).A -gt 0 }).Count   # rien ne dépasse sur le trait
        $montee = $true; for ($x = 1; $x -lt $fondu; $x++) { if ($image.GetPixel($x, $bas).A -le $image.GetPixel($x - 1, $bas).A) { $montee = $false } }
        Test-Egal "sur un bouton de la barre, échelle $([int]($e * 100)) %" "$($image.Width) / haut $haut / fondu $($image.GetPixel(0, $bas).A -lt 30) $montee / fond $([math]::Abs($image.GetPixel($fondu, $bas).R - 28) -le 1) $($image.GetPixel($image.Width - 1, $trait).A)" "$($fondu + 3 * [int](38 * $e)) / haut 0 / fondu True True / fond True 255"
        $image.Dispose()
    }
    # Le halo : autour du dessin, la même teinte en plus faible, qui s'éteint avant le bord du logo.
    $image = Invoke-Methode Logos Dessiner @((New-Liste @((New-Batterie 'a' 'souris' 92))), 48, [single]1, $false, [Drawing.Color]::Empty, $normale)
    $halo = 0; for ($x = 0; $x -lt 44; $x++) { for ($y = 1; $y -lt 26; $y++) { $p = $image.GetPixel($x, $y); if ($p.A -gt 15 -and $p.A -lt 130 -and $p.B -gt 180 -and $p.R -lt 40) { $halo++ } } }
    Test-Egal 'un halo bleu autour du dessin, pas jusqu''au bord' "$($halo -gt 80) $($image.GetPixel(2, 12).A -le 2) $($image.GetPixel(42, 12).A -le 2)" 'True True True'
    $image.Dispose()

    Write-Host "`nTaille des logos"
    $dit = { param($a) "$($a.Icone)/$($a.Vide)" }
    Test-Egal 'sans TrayCompact, ancien TrayCompact, réglé, illisible' "$(& $dit (& $allure)) $(& $dit (& $allure 0 '')) $(& $dit (& $allure 0 'TC2 24 48 20 1')) $(& $dit (& $allure 0 'TC2 x'))" '16/14 16/7 20/7 16/7'
    Test-Egal 'rien de choisi : 20 px comme avant, ou comme TrayCompact' "$(& $dit (& $allure -1)) $(& $dit (& $allure -1 '')) $(& $dit (& $allure -1 'TC2 24 48 18 0'))" '20/14 16/7 18/7'
    Test-Egal 'taille choisie, hors limites, icônes collées' "$(& $dit (& $allure 24)) $(& $dit (& $allure 24 'TC2 32 48 16 0')) $(& $dit (& $allure 5)) $(& $dit (& $allure 90)) $(& $dit (& $allure 0 'TC2 18 48 16 0'))" '24/14 24/14 14/14 32/14 16/4'
    $deborde = @(foreach ($e in 1.0, 1.25, 1.5, 2.0) { foreach ($h in 32..64) { foreach ($i in 14..32) {
                    $g = [Activator]::CreateInstance($T.Gabarit, @($i, [single]$h)); if (-not $g.Logo -or $g.Haut -gt $h - 1 -or $g.Chiffres -lt 10 -or $g.Icone -gt $i) { "$i dans $h" } } } })
    Test-Egal 'de 14 à 32 px, dans une barre de 32 à 64 : tout tient' "$($deborde | Select-Object -First 3)" ''
    $cote = { param($taille, $barre)   # la hauteur du dessin seul : du bleu franc au-dessus des chiffres
        $a = & $allure $taille; $image = Invoke-Methode Logos Dessiner @((New-Liste @((New-Batterie 'a' 'souris' 92))), $barre, [single]1, $false, [Drawing.Color]::Empty, $a)
        $lignes = @(for ($y = 0; $y -lt $barre; $y++) { for ($x = 0; $x -lt $image.Width; $x++) { $p = $image.GetPixel($x, $y); if ($p.A -gt 160 -and $p.B -gt 180 -and $p.R -lt 60) { $y; break } } })
        $saut = 0; while ($saut + 1 -lt $lignes.Count -and $lignes[$saut + 1] -le $lignes[$saut] + 2) { $saut++ }
        $image.Dispose(); $lignes[$saut] - $lignes[0] + 1 }
    $hauteurs = 14, 16, 20, 24, 32 | ForEach-Object { & $cote $_ 64 }
    Test-Egal "le dessin grandit avec la taille ($($hauteurs -join ', ') px)" "$(($hauteurs | Sort-Object -Unique) -join ' ')" "$($hauteurs -join ' ')"

    Write-Host "`nPlace dans la barre"
    function New-Reperes([object[][]]$Boutons) { $r = [Activator]::CreateInstance($programme.GetType('Reperes')); foreach ($b in $Boutons) { $r.Ajouter($b[0], $b[1], $b[2], $b[3], 960) }; $r }
    $bouton = 'Taskbar.TaskListButtonAutomationPeer'
    $cadre = @(@('Taskbar.TaskbarFrameAutomationPeer', 'TaskbarFrame', 0, 1920), @('SystemTray.OmniButton', '', 1830, 1908), @('SystemTray.NormalButton', '', 1442, 1500), @('ToggleButton', 'StartButton', 458, 503), @($bouton, 'a', 503, 547), @($bouton, 'b', 547, 1384))
    $libre = New-Reperes $cadre
    Test-Egal 'boutons repérés' "$($libre.Debut) $($libre.Fin) $($libre.Horloge)" '458 1384 1442'
    $ecran = [Activator]::CreateInstance($programme.GetType('Win').GetNestedType('Rect')); $ecran.D = 1920; $ecran.H = 1032; $ecran.B = 1080
    $place = { param($reperes, $gauche, $largeur = 132) Invoke-Methode Logos Position @($ecran, $reperes, 1442, $largeur, 4, $(if ($gauche) { 'debut' } else { 'horloge' }), 0) }
    $ou = { param($reperes, $place, $decalage = 0, $largeur = 132, $droite = 1442) Invoke-Methode Logos Position @($ecran, $reperes, $droite, $largeur, 4, $place, $decalage) }
    $bord = { param($zone, $premiere) Invoke-Methode Logos Bord @($ecran, $zone, $premiere, 100) }
    Test-Egal 'zone de l''horloge : des icônes qui dépassent, Windows et l''écran d''accord, une seule des deux, rien' "$(& $bord 1442 1380) $(& $bord 1442 1442) $(& $bord 1442 1500) $(& $bord 1442 ([int]::MaxValue)) $(& $bord 0 1380) $(& $bord 0 ([int]::MaxValue))" '1380 1442 1442 1442 1380 1820'
    # Menu Démarrer ouvert : Windows ne montre plus aucun bouton.
    $en = { param($r, $g = 0) $b = [Activator]::CreateInstance($programme.GetType('Win+Rect')); $b.GetType().GetField('G').SetValue($b, $g); $b.GetType().GetField('D').SetValue($b, 1920); $r.GetType().GetField('Barre').SetValue($r, $b); $r }
    $garder = { param($lu, $avant) $rendu = $programme.GetType('Reperes').GetMethod('Garder').Invoke($null, @($lu, $avant)); if ([object]::ReferenceEquals($rendu, $avant)) { 'avant' } elseif ([object]::ReferenceEquals($rendu, $lu)) { 'lu' } else { '?' } }
    $vus = & $en (New-Reperes $cadre)
    Test-Egal 'menu Démarrer ouvert : les boutons restent où on les a vus' "$(& $garder (& $en (New-Reperes @())) $vus) $(& $garder (& $en (New-Reperes $cadre)) $vus) $(& $garder (& $en (New-Reperes @()) 5) $vus) $(& $garder (& $en (New-Reperes @())) $null)" 'avant lu lu lu'
    Test-Egal 'le cadre de toute la zone n''est pas une icône' (New-Reperes ($cadre + , @('SystemTray.SystemTrayFrame', '', 10, 1908))).Horloge 1442
    $meteo = New-Reperes ($cadre + , @('ToggleButton', 'WidgetsButton', 0, 150)); $calee = New-Reperes @(@('ToggleButton', 'StartButton', 6, 50), @($bouton, 'a', 50, 700))
    Test-Egal 'près de l''horloge, à gauche, après la météo' "$(& $place $libre $false) $(& $place $libre $true) $(& $place $meteo $true)" '1306 8 158'
    Test-Egal 'pas de place à gauche : près de l''horloge' "$(& $place $calee $true) $(& $place $libre $true 460) $(& $place (New-Reperes @()) $true)" '1306 978 1306'

    # Une barre centrée avec n applications : Démarrer part vers la gauche à chaque nouvelle fenêtre.
    $centree = { param($n, $icones = 1442) $l = 45 + 44 * $n; $x = [int](960 - $l / 2); New-Reperes (@(@('SystemTray.OmniButton', '', $icones, 1908), @('ToggleButton', 'StartButton', $x, ($x + 45))) + @(for ($i = 0; $i -lt $n; $i++) { , @($bouton, "a$i", ($x + 45 + 44 * $i), ($x + 89 + 44 * $i)) })) }
    $ecarts = foreach ($n in 0..20) { $r = & $centree $n; $r.DemarrerG - (& $ou $r 'demarrer') - 132 }
    Test-Egal 'à côté de Démarrer : toujours collés à lui, de 0 à 20 applications' "$($ecarts | Sort-Object -Unique)" '4'
    Test-Egal 'barre pleine : après la dernière application, puis près de l''horloge' "$(& $ou (New-Reperes @(@('ToggleButton', 'StartButton', 60, 105), @($bouton, 'a', 105, 1250))) 'demarrer') $(& $ou (New-Reperes @(@('ToggleButton', 'StartButton', 60, 105), @($bouton, 'a', 105, 1400))) 'demarrer')" '1254 1306'
    Test-Egal 'Démarrer à gauche : juste après la dernière application, qui avance' "$(& $ou $calee 'demarrer') $(& $ou (New-Reperes @(@('ToggleButton', 'StartButton', 6, 50), @($bouton, 'a', 50, 744))) 'demarrer') $(& $ou (New-Reperes @(, @('ToggleButton', 'StartButton', 6, 50))) 'demarrer')" '704 748 54'
    $droitier = New-Reperes @(@('SystemTray.OmniButton', '', 12, 400), @($bouton, 'a', 1200, 1244), @($bouton, 'b', 1244, 1870), @('ToggleButton', 'StartButton', 1870, 1915))
    Test-Egal 'Démarrer à droite, horloge à gauche : avant la dernière application' "$(& $ou $droitier 'demarrer' 0 132 12) $(& $ou $droitier 'demarrer' 100 132 12)" '1064 964'
    Test-Egal 'Démarrer au milieu, des boutons des deux côtés' (& $ou (New-Reperes @(@($bouton, 'a', 700, 900), @('ToggleButton', 'StartButton', 900, 945), @($bouton, 'b', 945, 1000))) 'demarrer') '1004'
    Test-Egal 'Démarrer sans son nom : le premier bouton ; aucun bouton connu : près de l''horloge' "$(& $ou (New-Reperes @(@('ToggleButton', '', 458, 503), @($bouton, 'a', 503, 900))) 'demarrer') $(& $ou (New-Reperes @()) 'demarrer')" '322 1306'
    $aDroite = New-Reperes ($cadre + , @('ToggleButton', 'WidgetsButton', 1392, 1440))
    Test-Egal 'la météo près de l''horloge : les logos s''arrêtent avant elle' "$($aDroite.Meteo) $($aDroite.Widgets) $($aDroite.Fin)" "1392 $([int]::MinValue) 1384"
    Test-Egal 'déplacés depuis Démarrer, arrêtés avant la météo et au bord' "$(& $ou $libre 'demarrer' 50) $(& $ou $meteo 'demarrer' 5000) $(& $ou $libre 'demarrer' 5000)" '272 154 4'
    Test-Egal 'déplacés depuis le début, arrêtés avant Démarrer' "$(& $ou $libre 'debut' 60) $(& $ou $libre 'debut' 5000)" '68 322'
    $peu = & $centree 5
    Test-Egal 'déplacés depuis l''horloge, arrêtés après la dernière application' "$(& $ou $peu 'horloge' 40) $(& $ou $peu 'horloge' 5000) $(& $ou $libre 'horloge' 40)" "1266 $($peu.Fin + 4) 1306"
    Test-Egal 'pas la place demandée : le déplacement ne compte pas' "$(& $ou $calee 'debut' 90) $(& $ou (New-Reperes @()) 'demarrer' 90)" '1306 1306'
    $faux = @(foreach ($n in 0..24) { foreach ($p in 'debut', 'demarrer', 'horloge') { foreach ($d in 0, 7, 60, 333, 900) { foreach ($l in 44, 132, 300) {
                        $r = & $centree $n; $x = & $ou $r $p $d $l; $touche = @($r.Prises | Where-Object { $x -lt $_[1] -and $x + $l -gt $_[0] }).Count
                        if ($x -lt 0 -or $x + $l -gt 1442 -or ($touche -and $x -ne 1442 - $l - 4)) { "$n $p $d $l : $x" } } } } })
    Test-Egal '1125 cas : jamais sur un bouton, sauf près de l''horloge quand la barre est pleine' "$($faux | Select-Object -First 3)" ''
    Test-Egal 'mêmes boutons, un bouton qui bouge, un de plus' "$((& $centree 3).Pareil((& $centree 3))) $((& $centree 3).Pareil((& $centree 4))) $((& $centree 3).Pareil($null))" 'True False False'

    Write-Host "`nAu survol"
    Test-Egal 'textes au survol' ((@((New-Batterie 'Souris' 'souris' 92 @{ Heures = 81.6 }), (New-Batterie 'Casque' 'casque' 100 @{ Charge = $true }), (New-Batterie 'Casque' 'casque' 40 @{ Charge = $true }), (New-Batterie 'Xbox' 'manette' 60 @{ Environ = $true }), (New-Batterie 'Casque' 'casque' 40 @{ Age = 200 })) | ForEach-Object { (Invoke-Methode Logos Decrire @($_)) -replace "`n", ' : ' }) -join ' | ') 'Souris : 92 %, encore 82 h environ | Casque : 100 %, chargé | Casque : 40 %, en charge | Xbox : environ 60 % | Casque : 40 %, mesuré il y a 3 h'

    Write-Host "`nRéglages des logos"
    $reglages = "$Temp\batteries.json"; $T.Programme.GetField('reglages', $partout).SetValue($null, $reglages)
    $lire = { param($texte) if ($null -ne $texte) { [IO.File]::WriteAllText($reglages, $texte); (Get-Item $reglages).LastWriteTimeUtc = $script:Date = $script:Date.AddSeconds(5) }; Invoke-Methode Programme LireReglages @() }
    $script:Date = [datetime]::UtcNow.AddHours(-1)
    Test-Egal 'pas de fichier, coupés, activés, en cours d''écriture' "$(& $lire $null) $(& $lire '{"Actif":false}') $(& $lire '{"Actif":true,"Masques":["S"],"Prevenir":false,"Gauche":true,"Taille":22}') $(& $lire '{"Act')" 'False False True True'
    $sur = { param($ecran) "$(Invoke-Methode Programme PlaceSur @($ecran)) $(Invoke-Methode Programme DecalageSur @($ecran))" }
    Test-Egal 'ancien réglage : le même côté partout' "$(& $sur 'A') / $(& $sur 'B')" 'debut 0 / debut 0'
    Test-Egal 'écran masqué, sans message, à gauche, taille choisie' (('masques', 'prevenir', 'gauche', 'taille' | ForEach-Object { $T.Programme.GetField($_, $partout).GetValue($null) }) -join ' ') 'S False True 22'

    [void](& $lire '{"Actif":true,"Gauche":true,"Places":{"\\\\?\\A":"demarrer","B":"horloge","D":3},"Decalages":{"\\\\?\\a":40,"B":-5,"C":"x"}}')
    Test-Egal 'une place par écran, les autres suivent l''ancien réglage' "$(& $sur '\\?\A') / $(& $sur 'B') / $(& $sur 'C') / $(& $sur 'D')" 'demarrer 40 / horloge 0 / debut 0 / debut 0'
    [void](& $lire '{"Actif":true,"Places":[1],"Decalages":null}')
    Test-Egal 'places illisibles : près de l''horloge' (& $sur 'A') 'horloge 0'

    $icone = { param($texte) "$(& $lire $texte) $($T.Programme.GetField('raccourcis', $partout).GetValue($null))" }
    Test-Egal 'icône d''Opti Monor : avec le reste, coupée, toute seule, tout coupé' "$(& $icone '{"Actif":true}'), $(& $icone '{"Jeux":true,"Raccourcis":null}'), $(& $icone '{"Actif":true,"Raccourcis":false}'), $(& $icone '{"Raccourcis":true}'), $(& $lire '{"Actif":false,"Raccourcis":false}')" 'True True, True True, True False, True True, False'

    Write-Host "`nDéconnecter une manette"
    # Aucune vraie manette n'est touchée : tout ce qui parle à Windows est remplacé ici.
    $paire = [Collections.Generic.KeyValuePair[string, bool]]
    $racine = { param([object[]]$Lignee) $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($paire)); foreach ($x in $Lignee) { $l.Add($paire::new($x[0], $x[1])) }; $r = Invoke-Methode Manettes Racine @(, $l); if ($r) { "$($r.Key) $($r.Value)" } else { 'rien' } }
    Test-Egal 'par câble : la manette entière, pas sa prise' (& $racine @(@('HID\VID_054C&PID_0DF2&MI_03\9&1', $false), @('USB\VID_054C&PID_0DF2&MI_03\8&1', $false), @('USB\VID_054C&PID_0DF2\7&1', $true), @('USB\VID_05E3&PID_0610\6&1', $true))) 'usb USB\VID_054C&PID_0DF2\7&1'
    Test-Egal 'Bluetooth' (& $racine @(@('HID\{00001124}_VID&0002054C_PID&0CE6\8&1', $false), @('BTHENUM\{00001124}_VID&0002054C_PID&0CE6\8&1&0&A0AB51112233_C00000000', $false), @('BTH\MS_BTHBRB\7&1', $false), @('USB\VID_8087&PID_0032\5', $true))) 'bluetooth BTHENUM\{00001124}_VID&0002054C_PID&0CE6\8&1&0&A0AB51112233_C00000000'
    Test-Egal 'fausse manette créée par un programme, appareil fixe' "$(& $racine @(@('HID\VID_045E&PID_028E&IG_00\3&1', $false), @('USB\VID_045E&PID_028E\01', $true), @('ROOT\SYSTEM\0001', $false))) $(& $racine @(@('HID\VID_1234&PID_0001\1', $false), @('ACPI\X\1', $false)))" 'rien rien'
    Test-Egal 'une prise qui se dit fixe : jamais le concentrateur, avec tout ce qui y est branché' (& $racine @(@('HID\VID_1234&PID_0001&MI_00\1', $false), @('USB\VID_1234&PID_0001&MI_00\2', $true), @('USB\VID_1234&PID_0001\3', $false), @('USB\VID_05E3&PID_0610\6&1', $true), @('USB\ROOT_HUB30\5', $false))) 'rien'
    Test-Egal 'adaptateur sans fil Xbox : pas lui ; la même manette avec son câble' "$(& $racine @(@('HID\VID_045E&PID_02FF&IG_00\1', $false), @('USB\VID_045E&PID_02FF&IG_00\2', $true), @('USB\VID_045E&PID_02FE\3', $true), @('USB\ROOT_HUB30\5', $false))) $(& $racine @(@('HID\VID_045E&PID_02FF&IG_00\1', $false), @('USB\VID_045E&PID_02FF&IG_00\2', $true), @('USB\VID_045E&PID_0B12\3', $true), @('USB\ROOT_HUB30\5', $false)))" 'rien usb USB\VID_045E&PID_0B12\3'
    $identite = { param($chemin) $a = [object[]]@($chemin, 0, 0); $oui = $programme.GetType('Hid').GetMethod('Identifier').Invoke($null, $a); "$oui $('{0:X4} {1:X4}' -f $a[1], $a[2])" }
    Test-Egal 'câble, Bluetooth, Bluetooth basse consommation' "$(& $identite 'hid#vid_0951&pid_1718#1') / $(& $identite 'hid#{00001124}_vid&0002054c_pid&0df2#1') / $(& $identite 'hid#{00001812}_dev_vid&02045e_pid&0b13_rev&0509#1')" 'True 0951 1718 / True 054C 0DF2 / True 045E 0B13'
    $vue = { param($usage, $vendeur, $nom, $lien, $id) $v = [Activator]::CreateInstance($programme.GetType('Manettes+Vue')); $v.Usage = $usage; $v.Vendeur = $vendeur; $v.Nom = $nom; if ($lien) { $v.Racine = [Collections.Generic.KeyValuePair[string, string]]::new($lien, $id) }; $v }
    $choisir = { param([object[]]$Vues, [int[]]$Xbox = @()) $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($programme.GetType('Manettes+Vue'))); foreach ($v in $Vues) { $l.Add($v) }; $x = [Collections.Generic.List[int]]::new(); foreach ($n in $Xbox) { $x.Add($n) }; (Invoke-Methode Manettes Choisir @($l, $x) | ForEach-Object { $_ } | ForEach-Object { "$($_.Nom) [$($_.Lien) $($_.Id)]" }) -join ', ' }
    Test-Egal 'une souris ou un clavier qui se dit aussi manette n''est jamais proposé' (& $choisir @((& $vue 5 1 'Clavier' 'usb' 'USB\A'), (& $vue 6 1 'Clavier' 'usb' 'USB\a'), (& $vue 2 2 'Souris' 'usb' 'USB\B'), (& $vue 5 2 'Souris' 'usb' 'USB\B'), (& $vue 5 3 'Pad' 'usb' 'USB\C'), (& $vue 5 3 'Pad' 'usb' 'USB\C'))) 'Pad [usb USB\C]'
    Test-Egal 'deux pareilles, une sans nom, une fausse' (& $choisir @((& $vue 5 1 'Manette DualSense' 'usb' 'USB\A'), (& $vue 5 1 'Manette DualSense' 'usb' 'USB\B'), (& $vue 5 1 '' 'usb' 'USB\C'), (& $vue 5 1 'Fausse' $null))) 'Manette DualSense [usb USB\A], Manette DualSense 2 [usb USB\B], Manette [usb USB\C]'
    Test-Egal 'Xbox sans fil : par XInput, sans toucher à son adaptateur' "$(& $choisir @(, (& $vue 5 0x045E 'Manette Xbox' 'usb' 'USB\ADAPTATEUR')) @(0, 2)) / $(& $choisir @(, (& $vue 5 0x045E 'Manette Xbox' 'usb' 'USB\CABLE'))) / $(& $choisir @(, (& $vue 5 0x045E 'Manette Xbox' 'bluetooth' 'BTHENUM\{1}_VID&0002045E_PID&02E0\1&A0AB51112233_C0')) @(0))" 'Manette Xbox [xbox xinput:0], Manette Xbox 2 [xbox xinput:2] / Manette Xbox [usb USB\CABLE] / Manette Xbox [bluetooth BTHENUM\{1}_VID&0002045E_PID&02E0\1&A0AB51112233_C0]'

    $poser = { param($nom, $quoi, $type = 'Manettes') $c = $T[$type].GetField($nom, $partout); $c.SetValue($null, ($quoi -as $c.FieldType)) }
    function New-Manette([string]$Id, [string]$Nom, [string]$Lien) { $m = [Activator]::CreateInstance($T.Manette); $m.Id = $Id; $m.Nom = $Nom; $m.Lien = $Lien; $m }
    $script:La = @(); $script:Soucis = @{}; $script:Mot = 'fait'; $script:Admin = $false; $script:Gestes = @()
    & $poser Presentes { $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($T.Manette)); foreach ($m in $script:La) { $l.Add((New-Manette $m[0] $m[1] $m[2])) }; , $l }
    & $poser Perdues { , [Array]::CreateInstance($T.Manette, 0) }
    $script:Retenues = @(); & $poser Retenue { param($id) $script:Retenues -contains $id }
    & $poser SouciDe { param($id) if ($script:Soucis.ContainsKey($id)) { $script:Soucis[$id] } else { -1 } }
    $partir = { param($id) $script:La = @($script:La | Where-Object { $_[0] -ne $id }); $script:Soucis[$id] = 47 }
    & $poser Couper1 { param($m) $script:Gestes += "coupe $($m.Lien)"; if ($script:Mot -eq 'fait') { & $partir $m.Id }; $script:Mot }
    & $poser Couper2 { param($id) $script:Gestes += 'force'; & $partir $id; 'fait' }
    & $poser Remettre1 { param($id) $script:Gestes += 'rallume'; $script:Soucis[$id] = 0; 'fait' }
    & $poser Administrateur { $script:Admin }
    $dm = "$Temp\manettes"; [void](New-Item -ItemType Directory $dm)
    $demander = { param($quoi, $id) $script:Gestes = @(); $r = Invoke-Methode Manettes Demander @($dm, "$quoi", "$id"); "$r$(if ($script:Gestes) { " ($($script:Gestes -join ', '))" })" }
    $etat = { (Invoke-Methode Manettes Toutes @(, $dm) | ForEach-Object { $_ } | ForEach-Object { "$($_.Nom) $($_.Etat)$(if ($_.Garder) { ' gardée' })" }) -join ', ' }
    $passer = { $script:Gestes = @(); $r = Invoke-Methode Manettes Passer @(, $dm); "$r$($script:Gestes -join ', ')" }
    $coupee = { param($nom) Invoke-Methode Manettes EstCoupee @(, $nom) }
    $edge = @('USB\EDGE', 'Manette DualSense Edge', 'usb'); $ds = @('BTHENUM\DS', 'Manette DualSense', 'bluetooth')
    $script:La = @($edge, $ds)
    Test-Egal 'au départ' "$(& $etat) / $(Invoke-Methode Manettes Revient @(, $dm)) $(Invoke-Methode Manettes AGarder @(, $dm))" 'Manette DualSense Edge la, Manette DualSense la / True False'
    # Vu pour de vrai : notée en majuscules, retrouvée par Windows en minuscules, elle était deux fois dans le menu.
    [void](& $demander couper $edge[0]); & $poser Perdues { $a = [Array]::CreateInstance($T.Manette, 1); $a[0] = New-Manette 'USB\edge' 'Manette DualSense Edge' 'usb'; , $a }
    Test-Egal 'le même appareil, écrit autrement par Windows : une seule fois' "$(& $etat) / $($script:Admin = $true; & $demander remettre 'USB\edge') / $([IO.File]::ReadAllText("$dm\manettes.tsv").Trim())" "Manette DualSense la, Manette DualSense Edge coupee / fait (rallume) / revient`t1"
    & $poser Perdues { , [Array]::CreateInstance($T.Manette, 0) }; $script:Admin = $false; $script:Soucis = @{}; $script:La = @($edge, $ds)
    Test-Egal 'une inconnue, une demande inconnue : rien n''est fait' "$(& $demander couper 'USB\SOURIS') $(& $demander effacer 'USB\EDGE')" 'introuvable impossible'
    $script:Mot = 'occupee'
    Test-Egal 'un programme s''en sert : rien n''est noté' "$(& $demander couper $edge[0]) / $(& $etat)" 'occupee (coupe usb) / Manette DualSense Edge la, Manette DualSense la'
    Test-Egal 'forcer demande les droits, puis coupe sans la garder' "$(& $demander forcer $edge[0]) / $($script:Admin = $true; & $demander forcer $edge[0]) / $(& $etat)" 'droits / fait (force) / Manette DualSense la, Manette DualSense Edge coupee'
    [void](& $passer); $script:Admin = $false
    Test-Egal 'son logo pâlit, pas celui de l''autre' "$(& $coupee 'Manette DualSense Edge') $(& $coupee 'Manette DualSense')" 'True False'
    Test-Egal 'remettre : avec les droits' "$(& $demander remettre $edge[0]) / $($script:Admin = $true; & $demander remettre $edge[0])" 'droits / fait (rallume)'
    $script:La = @($edge, $ds); $script:Admin = $false; $script:Mot = 'fait'
    Test-Egal 'rebranchée : elle revient toute seule' "$(& $demander couper $edge[0]) / $($script:La = @($edge, $ds); $script:Soucis[$edge[0]] = 0; & $passer) / $(& $etat) $(& $passer) $(& $coupee 'Manette DualSense Edge')" 'fait (coupe usb) /  / Manette DualSense Edge la, Manette DualSense la  False'
    Test-Egal 'option coupée : revenue par son bouton, elle est recoupée' "$(& $demander revient 0) $(& $demander couper $ds[0]) / $(& $etat) / $($script:La = @($edge, $ds); & $passer) / $(& $etat)" 'fait fait (coupe bluetooth) / Manette DualSense Edge la, Manette DualSense coupee gardée / coupe bluetooth / Manette DualSense Edge la, Manette DualSense coupee gardée'
    Test-Egal 'remise dans l''application : son bouton marche de nouveau' "$(Invoke-Methode Manettes AGarder @(, $dm)) $(& $demander remettre $ds[0]) $(Invoke-Methode Manettes AGarder @(, $dm)) / $($script:La = @($edge, $ds); & $passer)" 'True fait False / '
    [void](& $demander couper $edge[0]); $script:La = @($edge, $ds); $script:Soucis[$edge[0]] = 0; $script:Mot = 'occupee'
    Test-Egal 'elle ne veut pas rester coupée : cinq essais, puis c''est dit' "$((1..5 | ForEach-Object { & $passer }) -join ' | ') / $(& $etat)" 'coupe usb | coupe usb | coupe usb | coupe usb | Manette DualSense Edgecoupe usb / Manette DualSense Edge la, Manette DualSense la'
    $script:Mot = 'fait'; [void](& $demander couper $edge[0]); $script:Soucis = @{}
    Test-Egal 'gardée et débranchée ; l''option change ce qui est déjà coupé' "$(& $etat) / $(& $demander revient 1) $(& $etat)" 'Manette DualSense la, Manette DualSense Edge debranchee gardée / fait Manette DualSense la'
    # Coupée, puis débranchée : plus rien à suivre, sauf si Windows la garde désactivée.
    $script:La = @($edge, $ds); [void](& $demander couper $edge[0]); $script:Soucis = @{}; $script:Retenues = @($edge[0])
    Test-Egal 'débranchée mais retenue par Windows : elle reste dans la liste, et se remet avec les droits' "$(& $passer)$(& $etat) / $($script:Admin = $false; & $demander remettre $edge[0]) $($script:Admin = $true; & $demander remettre $edge[0])" 'Manette DualSense la, Manette DualSense Edge debranchee / droits fait (rallume)'
    $script:La = @($edge, $ds); [void](& $demander couper $edge[0]); $script:Soucis = @{}; $script:Retenues = @(); [void](& $passer)
    Test-Egal 'débranchée et libre : oubliée' ([IO.File]::ReadAllText("$dm\manettes.tsv").Trim()) "revient`t1"
    $xb = @('xinput:0', 'Manette Xbox', 'xbox'); $script:La = @(, $xb); [void](& $demander revient 0)
    Test-Egal 'adaptateur Xbox : jamais gardée coupée, sa place peut servir à une autre' "$(& $demander couper $xb[0]) $(Invoke-Methode Manettes AGarder @(, $dm)) / $($script:La = @(, $xb); & $passer)" 'fait (coupe xbox) False / '
    [void](& $demander revient 1); $script:La = @($edge, $ds); [void](& $demander couper $edge[0]); $notes = [IO.File]::ReadAllText("$dm\manettes.tsv")
    $tenu = [IO.File]::Open("$dm\manettes.tsv", 'Open', 'Read', 'None')
    $erreur = try { & $demander couper $ds[0] } catch { 'erreur' }
    Test-Egal 'liste tenue par un autre programme : rien n''est coupé, rien n''est oublié' "$erreur $($script:Gestes.Count) $(Invoke-Methode Manettes AGarder @(, $dm)) $($tenu.Close(); [IO.File]::ReadAllText("$dm\manettes.tsv") -eq $notes) $(@(Get-ChildItem $dm).Count)" 'erreur 0 True True 1'
    $script:La = @(, $ds); $script:Soucis = @{}
    [IO.File]::WriteAllText("$dm\manettes.tsv", "revient`t0`nx`n`t`t`t`nUSB\Z`tPad`tdisque`t1`nUSB\Y`tPad`tusb`t1`n")
    Test-Egal 'notes abîmées' "$(& $etat) / $(@(Get-ChildItem $dm).Count) fichier" 'Manette DualSense la, Pad debranchee gardée / 1 fichier'
    Remove-Item "$dm\manettes.tsv"

    $mm = [Activator]::CreateInstance($T.MenuManette, @([string]$dm, [Action] { }, [Action[string, string]] { }))
    $lignesM = { param([object[]]$Liste, $revient) $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($T.Manette)); foreach ($m in $Liste) { $l.Add($m) }; $mm.Remplir('x', $l, $revient, $false); ($mm.Menu.Items | ForEach-Object { if ($_ -is [Windows.Forms.ToolStripSeparator]) { '-' } else { "$(if ($_.Checked) { '*' })$($_.Text)$(if (-not $_.Enabled) { ' (grisé)' })" } }) -join ' | ' }
    $m1 = New-Manette @edge; $m2 = New-Manette @ds; $m2.Etat = 'coupee'
    Test-Egal 'menu : par câble, sans fil coupée, aucune' "$(& $lignesM @($m1) $true) // $(& $lignesM @($m2) $true) // $(& $lignesM @() $true)" 'Manette DualSense Edge (grisé) | Déconnecter la manette | - | *Revient quand on rebranche son câble | - | Ouvrir Opti Monor // Manette DualSense (grisé) | Déconnectée : appuie sur son bouton pour la remettre (grisé) | - | *Revient quand on appuie sur son bouton | - | Ouvrir Opti Monor // Cette manette n''est pas connectée (grisé) | - | Ouvrir Opti Monor'
    $m1.Etat = 'coupee'; $m2.Garder = $true
    Test-Egal 'menu : les remettre' "$(& $lignesM @($m1) $true) // $(& $lignesM @($m2) $false)" 'Manette DualSense Edge (grisé) | Remettre la manette | - | *Revient quand on rebranche son câble | - | Ouvrir Opti Monor // Manette DualSense (grisé) | Remettre la manette | - | Revient quand on appuie sur son bouton | - | Ouvrir Opti Monor'
    if ($env:OPTIMONOR_CAPTURES) {
        $m1.Etat = 'la'
        foreach ($clair in $false, $true) {
            $l = [Activator]::CreateInstance([Collections.Generic.List`1].MakeGenericType($T.Manette)); $l.Add($m1); $mm.Remplir('x', $l, $true, $clair); $mm.Menu.Items[1].Select()
            $mm.Menu.PerformLayout(); $mm.Menu.Size = $mm.Menu.PreferredSize; $mm.Menu.PerformLayout()
            $image = [Drawing.Bitmap]::new($mm.Menu.Width, $mm.Menu.Height); $mm.Menu.DrawToBitmap($image, [Drawing.Rectangle]::new(0, 0, $image.Width, $image.Height)); $image.Save("$env:OPTIMONOR_CAPTURES\manette-$(if ($clair) { 'clair' } else { 'sombre' }).png"); $image.Dispose()
        }
    }
    $phrase = { (Invoke-Methode MenuManette Phrase $args) -join ' : ' }
    Test-Egal 'ce qui est dit' "$(& $phrase usb couper fait $true) / $(& $phrase usb couper refus $true) / $(& $phrase bluetooth remettre fait $false)" 'Manette déconnectée : Pour la remettre : rebranche son câble, ou fais un clic droit sur son logo. / La manette est restée connectée : Windows n''a pas eu ton autorisation. / Manette remise : Appuie sur son bouton pour la rallumer.'
    $b = New-Batterie 'Manette DualSense Edge' 'manette' 100 @{ Charge = $true; Coupee = $true }
    Test-Egal 'au survol de son logo' "$((Invoke-Methode Logos Decrire @(, $b)) -replace "`n", ' : ') $($b.EnCharge)" 'Manette DualSense Edge : 100 %, déconnectée False'

    Write-Host "`nLa barre des tâches cachée sur certains écrans"
    $rect = { param([int]$g, [int]$h, [int]$d, [int]$b) $r = [Activator]::CreateInstance($programme.GetType('Win+Rect')); foreach ($c in @{ G = $g; H = $h; D = $d; B = $b }.GetEnumerator()) { $r.GetType().GetField($c.Key).SetValue($r, $c.Value) }; $r }
    $dire = { param($r) "$($r.G),$($r.H),$($r.D),$($r.B)" }
    $place = { param($libre, $barre, $avec) & $dire (Invoke-Methode Cachees Place @((& $rect 0 0 2560 1440), (& $rect @libre), (& $rect @barre), $avec)) }
    Test-Egal 'en bas : sa place rendue, puis reprise' "$(& $place @(0, 0, 2560, 1392) @(0, 1392, 2560, 1440) $false) $(& $place @(0, 0, 2560, 1440) @(0, 1392, 2560, 1440) $true)" '0,0,2560,1440 0,0,2560,1392'
    Test-Egal 'en haut, à gauche, à droite' "$(& $place @(0, 48, 2560, 1440) @(0, 0, 2560, 48) $false) $(& $place @(60, 0, 2560, 1440) @(0, 0, 60, 1440) $false) $(& $place @(0, 0, 2500, 1440) @(2500, 0, 2560, 1440) $false)" '0,0,2560,1440 0,0,2560,1440 0,0,2560,1440'
    Test-Egal 'la place d''une autre barre n''est pas prise' "$(& $place @(0, 0, 2560, 1300) @(0, 1392, 2560, 1440) $false) $(& $place @(80, 0, 2560, 1392) @(0, 1392, 2560, 1440) $false)" '0,0,2560,1300 80,0,2560,1440'
    $script:Vues = @{ 1 = $true; 2 = $true }; $script:Travail = @{ 1 = (& $rect 0 0 2560 1392); 2 = (& $rect -1920 0 0 1032) }; $script:Faits = @()
    & $poser Visible { param($f) $script:Vues[[int]$f] } Cachees
    & $poser Montrer { param($f, $oui) $script:Vues[[int]$f] = $oui; $script:Faits += "$(if ($oui) { 'montre' } else { 'cache' }) $f" } Cachees
    & $poser Mesurer { param($f) $n = [int]$f; $tab = [Array]::CreateInstance($programme.GetType('Win+Rect'), 3); $tab[0] = if ($n -eq 1) { & $rect 0 0 2560 1440 } else { & $rect -1920 0 0 1080 }; $tab[1] = $script:Travail[$n]; $tab[2] = if ($n -eq 1) { & $rect 0 1392 2560 1440 } else { & $rect -1920 1032 0 1080 }; , $tab } Cachees
    & $poser Placer { param($f, $avant, $r) $script:Travail[$(if ($r.G -eq 0) { 1 } else { 2 })] = $r; $script:Faits += "place $(& $dire $r)" } Cachees
    & $poser Escamotable { $false } Cachees; $script:Garde = $true; & $poser Gardee { $script:Garde } Cachees; & $poser Garder { param($oui) $script:Faits += "gardien $oui" } Cachees
    $dico = { $d = [Collections.Generic.List[Collections.Generic.KeyValuePair[IntPtr, string]]]::new(); foreach ($n in $args) { $d.Add([Collections.Generic.KeyValuePair[IntPtr, string]]::new([IntPtr]([int]"$n".Split('=')[0]), "E$("$n".Split('=')[-1])")) }; , $d }
    $suivre = { param($barres, [string[]]$ecrans, $toutes = $false) $script:Faits = @(); $h = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase); foreach ($e in $ecrans) { [void]$h.Add($e) }; [void](Invoke-Methode Cachees Suivre @($barres, $h, $toutes, $dm)); $script:Faits -join ', ' }
    Test-Egal 'rien à cacher : rien n''est touché' (& $suivre (& $dico 1 2) @()) ''
    $suite = { param($f, $avant, $apres) & $dire (Invoke-Methode Cachees Suivante @((& $rect @f), (& $rect @avant), (& $rect @apres))) }
    Test-Egal 'une fenêtre agrandie prend la place rendue, puis la laisse' "$(& $suite @(-8, -8, 2568, 1400) @(0, 0, 2560, 1392) @(0, 0, 2560, 1440)) $(& $suite @(-8, -8, 2568, 1448) @(0, 0, 2560, 1440) @(0, 0, 2560, 1392))" '-8,-8,2568,1448 -8,-8,2568,1400'
    Test-Egal 'une fenêtre qui ne suivait pas la place ne bouge pas' (& $suite @(-8, -8, 2568, 1300) @(0, 0, 2560, 1392) @(0, 0, 2560, 1440)) '-8,-8,2568,1300'
    Test-Egal 'Windows reprend sa place : de moins en moins souvent' ((0..6 | ForEach-Object { Invoke-Methode Cachees Patience @($_) }) -join ' ') '0 10 60 360 600 600 600'
    Test-Egal 'cachée sur un seul écran, puis sa place rendue, puis plus rien' "$(& $suivre (& $dico 1 2) @('E2')) / $(& $suivre (& $dico 1 2) @('e2')) / $(& $suivre (& $dico 1 2) @('E2'))" 'cache 2 / place -1920,0,0,1080 / '
    Test-Egal 'notée pour le gardien' ([IO.File]::ReadAllText("$dm\barres.txt")) '2'
    # $repris : Windows a repris la place de la barre depuis la dernière fois.
    $encore = { param($repris) $etat = $T.Cachees.GetField('cachees', [Reflection.BindingFlags]'Static,NonPublic').GetValue($null)[[IntPtr]2]; $etat.GetType().GetField('Quand').SetValue($etat, [DateTime]::MinValue)
        if ($repris) { $script:Travail[2] = & $rect -1920 0 0 1032 }; "$(& $suivre (& $dico 1 2) @('E2')) $($etat.GetType().GetField('Prises').GetValue($etat))" }
    Test-Egal 'sa place reprise deux fois, puis elle tient' "$(& $encore $true) / $(& $encore $true) / $(& $encore $false)" 'place -1920,0,0,1080 2 / place -1920,0,0,1080 3 /  1'
    $script:Vues[2] = $true
    Test-Egal 'l''Explorateur la remontre : recachée' (& $suivre (& $dico 1 2) @('E2')) 'cache 2'
    Test-Egal 'remise sur cet écran, cachée sur l''autre' "$(& $suivre (& $dico 1 2) @('E1')) / $(Test-Path "$dm\barres.txt")" 'cache 1, montre 2, place -1920,0,0,1032 / True'
    $script:Vues[3] = $true; $script:Travail[3] = & $rect -1920 0 0 1032
    Test-Egal 'l''Explorateur a redémarré : la nouvelle barre est cachée' (& $suivre (& $dico 3 2) @('E3')) 'cache 3'
    $script:Garde = $false
    Test-Egal 'le gardien n''est plus là : un autre le remplace' (& $suivre (& $dico 3 2) @('E3')) 'place -1920,0,0,1080, gardien True'
    $script:Garde = $true
    # L'écran 1, avec la barre principale, est débranché : elle passe sur l'écran 2, où elle était cachée.
    $script:Vues[1] = $script:Vues[2] = $true; $script:Travail[2] = & $rect -1920 0 0 1032; $script:Travail[1] = & $rect 0 0 2560 1392
    [void](& $suivre (& $dico 1 2) @('E2'))
    Test-Egal 'un écran débranché : la dernière barre reste' "$(& $suivre (& $dico '1=2') @('E2')) / $($script:Vues[1])" 'gardien False / True'
    $script:Vues[2] = $true
    Test-Egal 'rebranché : comme avant' "$(& $suivre (& $dico 1 2) @('E2')) / $($script:Vues[1])" 'cache 2 / True'
    Test-Egal 'cachée partout, et c''est voulu ; sinon la principale reste' "$(& $suivre (& $dico 1 2) @('E1', 'E2') $true) / $(& $suivre (& $dico 1 2) @('E1', 'E2'))" 'cache 1, place -1920,0,0,1080 / montre 1'
    [void](& $suivre (& $dico 1 2) @()); $script:Vues[3] = $true; [void](& $suivre (& $dico 3 2) @('E3'))
    $ancre = { param([int[]]$r, $bord) $p = Invoke-Methode Cachees Ancre @((& $rect @r), $bord); "$($p.X),$($p.Y)" }
    Test-Egal 'réglée pour se cacher toute seule : son bord qui dépasse dit sur quel écran elle est' "$(& $ancre @(0, 1438, 2560, 1486) 3) $(& $ancre @(0, -46, 2560, 2) 1) $(& $ancre @(-58, 0, 2, 1440) 0) $(& $ancre @(2558, 0, 2618, 1440) 2)" '1280,1438 1280,1 1,720 2558,720'
    $script:Faits = @(); [void](Invoke-Methode Cachees RendreTout @(, $dm))
    Test-Egal 'le programme s''arrête : tout revient' "$($script:Faits -join ', ') $(Test-Path "$dm\barres.txt")" 'montre 3, gardien False False'
    [IO.File]::WriteAllText("$dm\barres.txt", "2`n77"); $script:Faits = @()
    [void](Invoke-Methode Cachees Reprendre @($dm, [IntPtr[]](1, 2)))
    Test-Egal 'arrêté de force : le gardien remet ce qui était noté, et seulement ça' "$($script:Faits -join ', ') $(Test-Path "$dm\barres.txt")" 'montre 2 False'
    [IO.File]::WriteAllText("$dm\barres.txt", '2'); $script:Vues[1] = $false; $script:Vues[2] = $true; $script:Faits = @()
    $tenu = [IO.File]::Open("$dm\barres.txt", 'Open', 'Read', 'None'); [void](Invoke-Methode Cachees Reprendre @($dm, [IntPtr[]](1, 2))); $tenu.Close()
    Test-Egal 'liste illisible : tout ce qui est caché revient' ($script:Faits -join ', ') 'montre 1'
    Remove-Item "$dm\barres.txt" -ErrorAction SilentlyContinue

    [void](& $lire '{"Actif":false,"BarresCachees":["S1"]}')
    Test-Egal 'une barre cachée suffit à garder le programme ouvert' "$(& $lire '{"Actif":false,"BarresCachees":["S1"]}') $(& $lire '{"Actif":false,"BarresCachees":[]}') $(& $lire '{"Actif":false,"BarresCachees":null}')" 'True False False'

    Remove-Item -LiteralPath $reglages
    Test-Egal 'fichier absent un instant : les logos restent' "$(& $lire $null) $(& $lire $null) $(& $lire $null)" 'True True False'

    Write-Host "`nPrévenir"
    $T.Programme.GetField('prevenir', $partout).SetValue($null, $true)
    $prevenir = { param($liste) @(Invoke-Methode Programme APrevenir @(, (New-Liste @($liste))) | ForEach-Object { $_ }).Count }
    $faible = New-Batterie 'Manette DualSense' 'manette' 9; $pleine = New-Batterie 'Manette DualSense' 'manette' 80
    Test-Egal 'une fois par décharge' "$(& $prevenir $faible) $(& $prevenir $faible) $(& $prevenir $pleine) $(& $prevenir $faible)" '1 0 0 1'
    Test-Egal 'deux manettes identiques : pas de message en boucle' "$(& $prevenir @($pleine)) $(& $prevenir @($pleine, $faible)) $(& $prevenir @($pleine, $faible)) $(& $prevenir @($faible, $pleine))" '0 1 0 0'
    Test-Egal 'en veille, en charge, 15 %' "$(& $prevenir (New-Batterie 'a' 'souris' 9 @{ Age = 60 })) $(& $prevenir (New-Batterie 'b' 'souris' 9 @{ Charge = $true })) $(& $prevenir (New-Batterie 'c' 'souris' 15))" '0 0 0'

    Write-Host "`nLes vrais appareils (lecture seule)"
    Copy-Item -LiteralPath $Exe "$Temp\Lanceur"
    $duree = Measure-Command { $script:lignes = @(& "$Temp\Lanceur\Batteries.exe" lire | ForEach-Object { $_ }) }   # le tuyau fait attendre la fin
    Test-Egal 'le programme répond' $LASTEXITCODE 0
    Test-Egal "9 colonnes, niveau entre 0 et 100 ($($lignes.Count) appareils, $([int]$duree.TotalMilliseconds) ms)" @($lignes | Where-Object { $v = $_ -split "`t"; $v.Count -ne 9 -or [int]$v[2] -lt 0 -or [int]$v[2] -gt 100 -or $v[1] -notin 'souris', 'clavier', 'casque', 'manette', 'autre' }).Count 0
    Write-Host "`nIcône d'Opti Monor"
    function New-EtatSouris([hashtable]$Champs) { $e = [Activator]::CreateInstance($T.EtatSouris); foreach ($c in $Champs.Keys) { $e.$c = $Champs[$c] }; $e }
    $zones = [Collections.Generic.List[int[]]]::new(); $zones.Add([int[]](100, 1000, 5)); $zones.Add([int[]](1000, 2000, 10))
    $souris = New-EtatSouris @{ Id = 'dev0'; SansFil = $true; Hz = 1000; Dpi = 1230; Frequences = [int[]](125, 1000, 4000, 8000); Zones = $zones }
    Test-Egal 'DPI proposés : ceux que la souris accepte, et le sien' "$($souris.ChoixDpi())" '400 800 1200 1230 1600'
    [IO.File]::WriteAllText("$Temp\profils.json", '{"Choix":{"Bureau":"b1","Jeu":"j2"},"Liste":[{"Id":"b1","Nom":"Bureautique","Mode":"Bureau"},{"Id":"j1","Nom":"Jeu","Mode":"Jeu"},{"Id":"j2","Nom":"Tir & Co","Mode":"Jeu"}]}')
    $script:Ouvertures = 0; $script:Departs = 0; $script:Annonces = @()
    $menu = [Activator]::CreateInstance($T.Raccourcis, @([string]$Temp, [Action] { $script:Ouvertures++ }, [Action[string, string]] { param($a, $b) $script:Annonces += $a }, [Action] { $script:Departs++ }))
    $T.Raccourcis.GetField('lue', $partout).SetValue($menu, [datetime]::UtcNow.AddHours(1))   # la vraie souris n'est pas lue
    $lignes = { ($menu.Menu.Items | ForEach-Object { if ($_ -is [Windows.Forms.ToolStripSeparator]) { '-' } else { "$(if ($_.Checked) { '*' })$($_.Text)$(if (-not $_.Available) { ' (caché)' } elseif (-not $_.Enabled) { ' (grisé)' })$(if ($_.DropDownItems.Count) { " [$(($_.DropDownItems | ForEach-Object { "$(if ($_.Checked) { '*' })$($_.Text)" }) -join ', ')]" })" } }) -join ' | ' }
    $menu.Preparer($false)
    Test-Egal 'avant la première lecture' (& $lignes) 'Ouvrir Opti Monor | - | *Mode Bureautique | Mode Jeu : Tir && Co | - | Souris : lecture... (grisé) | DPI (caché) | - | Rechercher les mises à jour | Régler cette icône | - | Quitter Opti Monor'
    $menu.Montrer($souris)
    Test-Egal 'la souris est là' (& $lignes) 'Ouvrir Opti Monor | - | *Mode Bureautique | Mode Jeu : Tir && Co | - | Souris : 1000 Hz [125 Hz, *1000 Hz, 4000 Hz, 8000 Hz] | DPI : 1230 [400 DPI, 800 DPI, 1200 DPI, *1230 DPI, 1600 DPI] | - | Rechercher les mises à jour | Régler cette icône | - | Quitter Opti Monor'
    if ($Captures = $env:OPTIMONOR_CAPTURES) {
        foreach ($clair in $false, $true) {
            $menu.Preparer($clair); $menu.Menu.Items[3].Select()
            foreach ($quoi in @{ Nom = 'menu'; M = $menu.Menu }, @{ Nom = 'dpi'; M = $menu.Menu.Items[6].DropDown }) {
                $quoi.M.PerformLayout(); $quoi.M.Size = $quoi.M.PreferredSize; $quoi.M.PerformLayout()
                $image = [Drawing.Bitmap]::new($quoi.M.Width, $quoi.M.Height); $quoi.M.DrawToBitmap($image, [Drawing.Rectangle]::new(0, 0, $image.Width, $image.Height))
                $image.Save("$Captures\$($quoi.Nom)-$(if ($clair) { 'clair' } else { 'sombre' }).png"); $image.Dispose()
            }
        }
    }
    $menu.Montrer((New-EtatSouris @{ Souci = 'G HUB est fermé' }))
    Test-Egal 'G HUB fermé : dit, et rien à cliquer' (((& $lignes) -split ' \| ')[5..6] -join ' | ') 'Souris : G HUB est fermé (grisé) | DPI (caché)'
    $menu.Menu.Items[3].PerformClick()
    Test-Egal 'mode Jeu : demandé à l''application' "$([IO.File]::ReadAllText("$Temp\raccourci.json")) $($script:Ouvertures)" '{"Action":"Jeu"} 1'
    $menu.Menu.Items[11].PerformClick(); Test-Egal 'quitter : rien n''est demandé à l''application, elle ne se rouvre pas' "$($script:Departs) $($script:Ouvertures)" '1 1'

    Write-Host "`nQuitter ferme la fenêtre, comme sa croix"
    # De faux programmes : l'un se ferme, l'autre pose d'abord une question, le dernier n'a pas de fenêtre.
    [IO.File]::WriteAllText("$Temp\faux.cs", 'using System; using System.IO; using System.Windows.Forms; class Discret : Form { protected override bool ShowWithoutActivation { get { return true; } } } static class P { [STAThread] static void Main(string[] a) { if (a.Length > 0 && a[0] == "sans") { System.Threading.Thread.Sleep(20000); return; } var f = new Discret { Text = "faux", Opacity = 0, StartPosition = FormStartPosition.Manual, Left = -20000 }; bool ouvert = false; f.FormClosing += (s, e) => { File.AppendAllText(Application.ExecutablePath + ".txt", "demande "); if (a.Length > 0 && !ouvert) { e.Cancel = true; int ms = int.Parse(a[0]); if (ms > 0) { var t = new Timer { Interval = ms }; t.Tick += delegate { ouvert = true; f.Close(); }; t.Start(); } } }; Application.Run(f); } }')
    foreach ($d in 'ici', 'ailleurs') { [void](New-Item -ItemType Directory "$Temp\$d") }
    & "$([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory())csc.exe" /nologo /target:winexe "/out:$Temp\ici\OmtFaux.exe" "$Temp\faux.cs"; Copy-Item "$Temp\ici\OmtFaux.exe" "$Temp\ailleurs\OmtFaux.exe"
    $lances = @(); $lancer = { param($ou, $avec) $p = if ($avec) { Start-Process "$Temp\$ou\OmtFaux.exe" $avec -PassThru } else { Start-Process "$Temp\$ou\OmtFaux.exe" -PassThru }; $script:lances += $p; if ($avec -ne 'sans') { $limite = [datetime]::Now.AddSeconds(8); while ($p.MainWindowHandle -eq [IntPtr]::Zero -and [datetime]::Now -lt $limite) { Start-Sleep -Milliseconds 50; $p.Refresh() } } else { Start-Sleep -Milliseconds 300 }; $p }
    $fermer = { $script:Montree = 0; $T.Programme.GetMethod('FermerApplication', $partout).Invoke($null, @("$Temp\ici\OmtFaux.exe", [Action] { $script:Montree++ }, 700, 1500)) }
    try {
        $autre = & $lancer 'ailleurs'; $sans = & $lancer 'ici' 'sans'
        Test-Egal 'aucune fenêtre ouverte : on peut quitter' "$(& $fermer) $script:Montree" 'True 0'
        $p = & $lancer 'ici'; Test-Egal 'ouverte : elle se ferme' "$(& $fermer) $script:Montree $($p.HasExited)" 'True 0 True'
        $p = & $lancer 'ici' '1200'; Test-Egal 'elle a une question : montrée, puis fermée' "$(& $fermer) $script:Montree $($p.HasExited)" 'True 1 True'
        $p = & $lancer 'ici' '0'; Test-Egal 'elle reste ouverte : l''icône aussi' "$(& $fermer) $script:Montree $($p.HasExited)" 'False 1 False'
        Test-Egal 'une copie d''un autre dossier, et un profil qui s''applique, ne sont pas touchés' "$($autre.HasExited) $($sans.HasExited) $(Test-Path "$Temp\ailleurs\OmtFaux.exe.txt")" 'False False False'
    }
    finally { $script:lances | Where-Object { -not $_.HasExited } | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) } }

    Write-Host "`nUn clic sur les logos ouvre l'application qui sert"
    $ouvre = { param($texte) if ($null -ne $texte) { [IO.File]::WriteAllText("$Temp\fenetre.txt", $texte) } else { Remove-Item "$Temp\fenetre.txt" -ErrorAction SilentlyContinue }; (Invoke-Methode Programme Fenetre @($Temp, 'C:\habituelle.exe')).Replace("$Temp\", '') }
    [IO.File]::WriteAllText("$Temp\OptiMonorRust.exe", 'faux'); [IO.File]::WriteAllText("$Temp\autre.exe", 'faux')
    Test-Egal 'la version en Rust, si elle s''est annoncée et si elle est toujours là' "$(& $ouvre $null) $(& $ouvre "$Temp\OptiMonorRust.exe`r`n") $(& $ouvre "$Temp\partie\OptiMonorRust.exe")" 'C:\habituelle.exe OptiMonorRust.exe C:\habituelle.exe'
    Test-Egal 'jamais un autre programme, ni un chemin abîmé' "$(& $ouvre "$Temp\autre.exe") $(& $ouvre '<|>') $(& $ouvre '')" 'C:\habituelle.exe C:\habituelle.exe C:\habituelle.exe'

    $etat = { param($date) [IO.File]::WriteAllText("$Temp\etat.json", "{`"Demarrage`":`"$($date.ToString('o'))`",`"Services`":[]}"); $T.Raccourcis.GetMethod('EnJeu', $partout).Invoke($null, @("$Temp\etat.json", [datetime]::UtcNow)) }
    Test-Egal 'mode actif : ce démarrage, un ancien, aucun' "$(& $etat ([datetime]::UtcNow.AddMinutes(1))) $(& $etat ([datetime]::UtcNow.AddDays(-1))) $($T.Raccourcis.GetMethod('EnJeu', $partout).Invoke($null, @("$Temp\rien.json", [datetime]::UtcNow)))" 'True False False'
    $serie = [Web.Script.Serialization.JavaScriptSerializer]::new()
    $recent = $serie.DeserializeObject('{"advancedDpiTable":{"defaultIndex":2,"entries":{"1":{"disabled":false,"dpi":800,"dpiX":800,"dpiY":800},"2":{"disabled":false,"dpi":1200,"dpiX":1200,"dpiY":1200},"3":{"disabled":true,"dpi":1200}}}}')
    $change = $T.SourisGHub.GetMethod('ChangerDpi', $partout).Invoke($null, @($recent, 1200, 2, 1600))
    Test-Egal 'G HUB récent : le niveau en cours, et lui seul' "$change $($serie.Serialize($recent))" 'True {"advancedDpiTable":{"defaultIndex":2,"entries":{"1":{"disabled":false,"dpi":800,"dpiX":800,"dpiY":800},"2":{"disabled":false,"dpi":1600,"dpiX":1600,"dpiY":1600},"3":{"disabled":true,"dpi":1200}}}}'
    $duree = Measure-Command { $script:vraie = $T.SourisGHub.GetMethods($partout).Where({ $_.Name -eq 'Lire' -and -not $_.GetParameters().Count })[0].Invoke($null, @()) }
    Test-Egal "la vraie souris, lue seulement ($([int]$duree.TotalMilliseconds) ms) : $(if ($vraie.Souci) { $vraie.Souci } else { "$($vraie.Hz) Hz, $($vraie.Dpi) DPI" })" ([bool]$vraie.Souci -xor ($vraie.Hz -in $vraie.Frequences)) 'True'
    $vieux = $serie.DeserializeObject('{"dpiTable":{"levels":[400,800,1600],"defaultDpi":800,"shiftDpi":400}}')
    Test-Egal 'souris plus ancienne' "$($T.SourisGHub.GetMethod('ChangerDpi', $partout).Invoke($null, @($vieux, 800, 1, 1000))) $($serie.Serialize($vieux)) $($T.SourisGHub.GetMethod('ChangerDpi', $partout).Invoke($null, @($vieux, 555, 1, 1000)))" 'True {"dpiTable":{"levels":[400,1000,1600],"defaultDpi":1000,"shiftDpi":400}} False'
    Test-Egal 'un niveau déjà dans la liste : aucun autre ne disparaît' "$($T.SourisGHub.GetMethod('ChangerDpi', $partout).Invoke($null, @($vieux, 1000, 1, 1600))) $($serie.Serialize($vieux))" 'True {"dpiTable":{"levels":[400,1000,1600],"defaultDpi":1600,"shiftDpi":400}}'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
