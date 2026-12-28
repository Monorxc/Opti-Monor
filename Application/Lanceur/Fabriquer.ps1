# Dessine le logo (Logo.png, Logo.ico, d'après Logo.cs) et fabrique "Opti Monor.exe" à côté du dossier Application,
# puis ses petits programmes : Carte.exe (réglages AMD et NVIDIA, résolutions sur mesure : Carte.cs + Resolutions.cs), Energie.exe (alimentation), Fps.exe (images par seconde), Lecture.exe (carte graphique en direct et
# périphériques, en lecture seule), Systeme.exe (ce que l'onglet Conseils vérifie) et Batteries.exe (batteries et logos de la barre des
# tâches, jeux qui s'ouvrent, icônes toujours visibles, icône d'Opti Monor, manettes, barres cachées : Batteries.cs + Langue.cs + Verrou.cs + Appareils.cs + Rig.cs + Pilotes.cs + Jeux.cs + Icones.cs + Raccourcis.cs + Manettes.cs + Cachees.cs). TrayCompact se fabrique à part.
# Rien à installer : tout est fourni avec Windows. À relancer après une modification du logo ou d'un fichier .cs.
#   powershell -ExecutionPolicy Bypass -File Fabriquer.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore, WindowsBase

$net = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()
$wpf = foreach ($dll in 'WPF\PresentationFramework.dll', 'WPF\PresentationCore.dll', 'WPF\WindowsBase.dll', 'System.Xaml.dll') { Join-Path $net $dll }
Add-Type -Path (Join-Path $PSScriptRoot 'Logo.cs') -ReferencedAssemblies $wpf

function Get-Png($Image) {
    $png = [Windows.Media.Imaging.PngBitmapEncoder]::new()
    $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($Image))
    $flux = [IO.MemoryStream]::new(); $png.Save($flux)
    , $flux.ToArray()
}

# Image d'icône classique (BMP 32 bits), attendue par Windows pour les petites tailles.
function Get-Bmp($Image) {
    $n = $Image.PixelWidth
    $droite = [Windows.Media.Imaging.FormatConvertedBitmap]::new($Image, [Windows.Media.PixelFormats]::Bgra32, $null, 0)
    $pixels = New-Object byte[] ($n * $n * 4)
    $droite.CopyPixels($pixels, $n * 4, 0)
    $flux = [IO.MemoryStream]::new(); $b = [IO.BinaryWriter]::new($flux)
    $b.Write([int]40); $b.Write([int]$n); $b.Write([int]($n * 2)); $b.Write([int16]1); $b.Write([int16]32)
    foreach ($i in 1..6) { $b.Write([int]0) }
    for ($y = $n - 1; $y -ge 0; $y--) { $b.Write($pixels, $y * $n * 4, $n * 4) }   # de bas en haut
    $b.Write((New-Object byte[] ([math]::Ceiling($n / 32) * 4 * $n)))              # masque vide : la transparence est dans l'image
    , $flux.ToArray()
}

$tailles = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($n in $tailles) { $logo = [Logo]::Image($n); @{ Taille = $n; Octets = $(if ($n -eq 256) { Get-Png $logo } else { Get-Bmp $logo }) } }
$flux = [IO.MemoryStream]::new(); $b = [IO.BinaryWriter]::new($flux)
$b.Write([int16]0); $b.Write([int16]1); $b.Write([int16]$images.Count)
$position = 6 + 16 * $images.Count
foreach ($i in $images) {
    $cote = [byte]($i.Taille % 256)   # 256 s'écrit 0
    $b.Write($cote); $b.Write($cote); $b.Write([int16]0); $b.Write([int16]1); $b.Write([int16]32); $b.Write([int]$i.Octets.Length); $b.Write([int]$position)
    $position += $i.Octets.Length
}
foreach ($i in $images) { $b.Write([byte[]]$i.Octets) }
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'Logo.ico'), $flux.ToArray())
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'Logo.png'), (Get-Png ([Logo]::Image(256))))

$exe = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'Opti Monor.exe'
& (Join-Path $net 'csc.exe') /nologo /target:winexe /optimize+ /codepage:65001 "/out:$exe" `
    "/win32icon:$(Join-Path $PSScriptRoot 'Logo.ico')" "/win32manifest:$(Join-Path $PSScriptRoot 'OptiMonor.manifest')" `
    "/reference:$([psobject].Assembly.Location)" @($wpf | ForEach-Object { "/reference:$_" }) "/reference:$(Join-Path $net 'System.Management.dll')" @('OptiMonor', 'Verrou', 'Logo', 'Ouverture', 'Cadre', 'Langue', 'Chargeur', 'Lecteur', 'Elements', 'Palette', 'Profils', 'Affichage', 'Programmes' | ForEach-Object { Join-Path $PSScriptRoot "$_.cs" })
if ($LASTEXITCODE) { throw 'La fabrication du .exe a échoué.' }

# Lecture.exe est écrit en Rust (Rust/lecture) : cargo build --release, puis le copier ici.
foreach ($nom in 'Carte', 'Energie', 'Systeme', 'Fps') {
    & (Join-Path $net 'csc.exe') /nologo /target:exe /platform:x64 /optimize+ /codepage:65001 "/out:$(Join-Path $PSScriptRoot "$nom.exe")" @(@($nom) + @(if ($nom -eq 'Carte') { 'Resolutions' }) | ForEach-Object { Join-Path $PSScriptRoot "$_.cs" })
    if ($LASTEXITCODE) { throw "La fabrication de $nom.exe a échoué." }
}

# Les logos sont peut-être affichés : on les ferme le temps de remplacer le programme, puis on les relance.
$batteries = Join-Path $PSScriptRoot 'Batteries.exe'
$ouvert = @(Get-Process -Name Batteries -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $batteries })
$ouvert | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) }
& (Join-Path $net 'csc.exe') /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 "/out:$batteries" `
    "/win32icon:$(Join-Path $PSScriptRoot 'Logo.ico')" "/win32manifest:$(Join-Path $PSScriptRoot 'Batteries.manifest')" `
    "/reference:$(Join-Path $net 'System.Web.Extensions.dll')" "/reference:$(Join-Path $net 'WPF\UIAutomationClient.dll')" `
    "/reference:$(Join-Path $net 'WPF\UIAutomationTypes.dll')" "/reference:$(Join-Path $net 'WPF\WindowsBase.dll')" (Join-Path $PSScriptRoot 'Batteries.cs') (Join-Path $PSScriptRoot 'Langue.cs') (Join-Path $PSScriptRoot 'Verrou.cs') (Join-Path $PSScriptRoot 'Appareils.cs') (Join-Path $PSScriptRoot 'Rig.cs') (Join-Path $PSScriptRoot 'Pilotes.cs') (Join-Path $PSScriptRoot 'Jeux.cs') (Join-Path $PSScriptRoot 'Icones.cs') (Join-Path $PSScriptRoot 'Raccourcis.cs') (Join-Path $PSScriptRoot 'Manettes.cs') (Join-Path $PSScriptRoot 'Cachees.cs')
if ($LASTEXITCODE) { throw 'La fabrication de Batteries.exe a échoué.' }
if ($ouvert) { Start-Process -FilePath $batteries }
Write-Host "Fait : $exe, Carte.exe, Energie.exe, Fps.exe, Systeme.exe et Batteries.exe" -ForegroundColor Green
