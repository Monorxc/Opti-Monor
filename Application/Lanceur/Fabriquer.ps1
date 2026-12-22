# Dessine le logo (Logo.png, Logo.ico) et fabrique "Opti Monor.exe" à côté du dossier Application,
# puis ses petits programmes : Carte.exe (réglages AMD et NVIDIA), Energie.exe (alimentation), Lecture.exe (carte graphique en direct et
# périphériques, en lecture seule), Systeme.exe (ce que l'onglet Conseils vérifie) et Batteries.exe (batteries et logos de la barre des
# tâches : Batteries.cs + Appareils.cs).
# Rien à installer : tout est fourni avec Windows. À relancer après une modification du logo ou d'un fichier .cs.
#   powershell -ExecutionPolicy Bypass -File Fabriquer.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore, WindowsBase

$Bleu = '#6FB1EA'; $Orange = '#FF8A5B'   # les couleurs des modes Bureautique et Jeu
function Get-Couleur([string]$Code) { [Windows.Media.ColorConverter]::ConvertFromString($Code) }
function New-Plume([string]$Code, [double]$Epaisseur) {
    [Windows.Media.Pen]@{ Brush = [Windows.Media.SolidColorBrush]::new((Get-Couleur $Code)); Thickness = $Epaisseur; StartLineCap = 'Round'; EndLineCap = 'Round'; LineJoin = 'Round' }
}

# Un O fait de deux moitiés, une par mode, autour du M de Monor.
function New-Logo([int]$Taille) {
    $visuel = [Windows.Media.DrawingVisual]::new()
    $d = $visuel.RenderOpen()
    $d.PushTransform([Windows.Media.ScaleTransform]::new($Taille / 256, $Taille / 256))   # dessiné sur une grille de 256
    $petit = $Taille -le 32   # traits plus épais, pour rester lisible dans la barre des tâches

    $fond = [Windows.Media.LinearGradientBrush]::new((Get-Couleur '#2B2F38'), (Get-Couleur '#121317'), 90)
    $marge = if ($petit) { 0 } else { 8 }
    $d.DrawRoundedRectangle($fond, $null, [Windows.Rect]::new($marge, $marge, 256 - 2 * $marge, 256 - 2 * $marge), 58, 58)

    $rayon = if ($petit) { 92 } else { 82 }
    $trait = if ($petit) { 30 } else { 21 }
    $ouverture = if ($petit) { 17 } else { 13 }   # degrés, de chaque côté du haut et du bas
    foreach ($cote in @{ Signe = -1; Couleur = $Bleu }, @{ Signe = 1; Couleur = $Orange }) {
        $angle = $ouverture * [math]::PI / 180
        $x = 128 + $cote.Signe * $rayon * [math]::Sin($angle)
        $y = $rayon * [math]::Cos($angle)
        $sens = if ($cote.Signe -gt 0) { 'Clockwise' } else { 'Counterclockwise' }
        $arc = [Windows.Media.ArcSegment]::new([Windows.Point]::new($x, 128 + $y), [Windows.Size]::new($rayon, $rayon), 0, $false, $sens, $true)
        $figure = [Windows.Media.PathFigure]::new([Windows.Point]::new($x, 128 - $y), [Windows.Media.PathSegment[]]@($arc), $false)
        $d.DrawGeometry($null, (New-Plume $cote.Couleur $trait), [Windows.Media.PathGeometry]::new([Windows.Media.PathFigure[]]@($figure)))
    }

    $l = if ($petit) { 40 } else { 36 }; $h = if ($petit) { 36 } else { 32 }
    $points = @([Windows.Point]::new(128 - $l, 128 - $h), [Windows.Point]::new(128, 128 + $h * 0.3), [Windows.Point]::new(128 + $l, 128 - $h), [Windows.Point]::new(128 + $l, 128 + $h))
    $lettre = [Windows.Media.PathFigure]::new([Windows.Point]::new(128 - $l, 128 + $h), [Windows.Media.PathSegment[]]@([Windows.Media.PolyLineSegment]::new([Windows.Point[]]$points, $true)), $false)
    $d.DrawGeometry($null, (New-Plume '#F4F5F7' $(if ($petit) { 26 } else { 18 })), [Windows.Media.PathGeometry]::new([Windows.Media.PathFigure[]]@($lettre)))
    $d.Pop()
    $d.Close()
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new($Taille, $Taille, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $image.Render($visuel)
    $image
}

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
$images = foreach ($n in $tailles) { $logo = New-Logo $n; @{ Taille = $n; Octets = $(if ($n -eq 256) { Get-Png $logo } else { Get-Bmp $logo }) } }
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
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'Logo.png'), (Get-Png (New-Logo 256)))

$net = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()
$exe = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'Opti Monor.exe'
& (Join-Path $net 'csc.exe') /nologo /target:winexe /optimize+ /codepage:65001 "/out:$exe" `
    "/win32icon:$(Join-Path $PSScriptRoot 'Logo.ico')" "/win32manifest:$(Join-Path $PSScriptRoot 'OptiMonor.manifest')" `
    "/reference:$([psobject].Assembly.Location)" "/reference:$(Join-Path $net 'WPF\PresentationFramework.dll')" `
    "/reference:$(Join-Path $net 'WPF\PresentationCore.dll')" "/reference:$(Join-Path $net 'WPF\WindowsBase.dll')" "/reference:$(Join-Path $net 'System.Xaml.dll')" `
    (Join-Path $PSScriptRoot 'OptiMonor.cs')
if ($LASTEXITCODE) { throw 'La fabrication du .exe a échoué.' }

foreach ($nom in 'Carte', 'Lecture', 'Energie', 'Systeme') {
    & (Join-Path $net 'csc.exe') /nologo /target:exe /platform:x64 /optimize+ /codepage:65001 "/out:$(Join-Path $PSScriptRoot "$nom.exe")" (Join-Path $PSScriptRoot "$nom.cs")
    if ($LASTEXITCODE) { throw "La fabrication de $nom.exe a échoué." }
}

# Les logos sont peut-être affichés : on les ferme le temps de remplacer le programme, puis on les relance.
$batteries = Join-Path $PSScriptRoot 'Batteries.exe'
$ouvert = @(Get-Process -Name Batteries -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $batteries })
$ouvert | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) }
& (Join-Path $net 'csc.exe') /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 "/out:$batteries" `
    "/win32icon:$(Join-Path $PSScriptRoot 'Logo.ico')" "/win32manifest:$(Join-Path $PSScriptRoot 'Batteries.manifest')" `
    "/reference:$(Join-Path $net 'System.Web.Extensions.dll')" "/reference:$(Join-Path $net 'WPF\UIAutomationClient.dll')" `
    "/reference:$(Join-Path $net 'WPF\UIAutomationTypes.dll')" "/reference:$(Join-Path $net 'WPF\WindowsBase.dll')" (Join-Path $PSScriptRoot 'Batteries.cs') (Join-Path $PSScriptRoot 'Appareils.cs')
if ($LASTEXITCODE) { throw 'La fabrication de Batteries.exe a échoué.' }
if ($ouvert) { Start-Process -FilePath $batteries }
Write-Host "Fait : $exe, Carte.exe, Lecture.exe, Energie.exe, Systeme.exe et Batteries.exe" -ForegroundColor Green
