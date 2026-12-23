# Genere app.ico : trois icones serrees sur une barre sombre
param([string]$Out = "$PSScriptRoot\app.ico")
Add-Type -AssemblyName System.Drawing
$sizes = 16,20,24,32,40,48,64,256
$images = foreach ($s in $sizes) {
  $b = New-Object Drawing.Bitmap $s,$s; $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode='AntiAlias'; $g.PixelOffsetMode='HighQuality'
  function Fill([double]$x,[double]$y,[double]$w,[double]$h,[double]$r,$c) { $p=New-Object Drawing.Drawing2D.GraphicsPath; $d=$r*2
    $p.AddArc($x,$y,$d,$d,180,90); $p.AddArc($x+$w-$d,$y,$d,$d,270,90); $p.AddArc($x+$w-$d,$y+$h-$d,$d,$d,0,90); $p.AddArc($x,$y+$h-$d,$d,$d,90,90); $p.CloseFigure()
    $br=New-Object Drawing.SolidBrush $c; $g.FillPath($br,$p); $br.Dispose(); $p.Dispose() }
  Fill 0 ($s*.17) $s ($s*.66) ($s*.17) ([Drawing.Color]::FromArgb(255,43,43,43))
  $w=$s*.2; $gap=$s*.06; $x0=($s-3*$w-2*$gap)/2; $i=0
  foreach ($c in ([Drawing.Color]::FromArgb(255,96,205,255)),([Drawing.Color]::White),([Drawing.Color]::White)) { Fill ($x0+$i*($w+$gap)) ($s*.4) $w $w ($s*.05) $c; $i++ }
  $g.Dispose(); $m=New-Object IO.MemoryStream; $b.Save($m,[Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); ,$m.ToArray() }
$f=[IO.File]::Create($Out); $w=New-Object IO.BinaryWriter $f; $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count); $o=6+16*$sizes.Count
for($i=0;$i -lt $sizes.Count;$i++){ $s=$sizes[$i]; $w.Write([byte]($s%256)); $w.Write([byte]($s%256)); $w.Write([byte]0); $w.Write([byte]0); $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$o); $o+=$images[$i].Length }
foreach($d in $images){ $w.Write($d) }; $w.Close()
