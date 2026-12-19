# Regenerates assets/WheelAI.ico, the Windows icon, from the 1024 px image in assets/WheelAI.icns
# (which scripts/make-icon.sh renders from assets/wheelai.svg). Run it on Windows after
# make-icon.sh and commit the .ico; builds embed the committed file.
#
# Windows icons fill their square, so the image is cropped to the logo's plate: the rounded
# square at x/y 70, 884 wide, on Apple's 1024 grid. Sizes up to 128 px are stored as bitmaps,
# which Windows loads without a PNG decoder; 256 px is a PNG, as Explorer expects.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $PSScriptRoot
$icns = [IO.File]::ReadAllBytes((Join-Path $root 'assets\WheelAI.icns'))

function Get-BigEndian([byte[]]$b, [int]$o) {
    ([int]$b[$o] * 16777216) + ([int]$b[$o + 1] * 65536) + ([int]$b[$o + 2] * 256) + [int]$b[$o + 3]
}
$png = $null
$o = 8
while ($o + 8 -le $icns.Length) {
    $type = [Text.Encoding]::ASCII.GetString($icns, $o, 4)
    $length = Get-BigEndian $icns ($o + 4)
    if ($length -lt 8) { throw 'assets/WheelAI.icns is malformed' }
    if ($type -eq 'ic10') { $png = $icns[($o + 8)..($o + $length - 1)]; break }
    $o += $length
}
if (-not $png) { throw 'assets/WheelAI.icns has no 1024 px image (ic10)' }
$source = [Drawing.Bitmap]::new([IO.MemoryStream]::new([byte[]]$png))
$plate = [Drawing.Rectangle]::new(70, 70, 884, 884)

function New-Size([int]$px) {
    $bitmap = [Drawing.Bitmap]::new($px, $px, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.CompositingMode = [Drawing.Drawing2D.CompositingMode]::SourceCopy
    $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::HighQuality
    $wrap = [Drawing.Imaging.ImageAttributes]::new()
    $wrap.SetWrapMode([Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $g.DrawImage($source, [Drawing.Rectangle]::new(0, 0, $px, $px), $plate.X, $plate.Y, $plate.Width, $plate.Height, [Drawing.GraphicsUnit]::Pixel, $wrap)
    $g.Dispose()
    $bitmap
}
# A 32-bit DIB as an icon stores it: bottom-up BGRA, then a 1-bit mask of the clear pixels.
function Get-Dib([Drawing.Bitmap]$bitmap) {
    $px = $bitmap.Width
    $data = $bitmap.LockBits([Drawing.Rectangle]::new(0, 0, $px, $px), [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $pixels = [byte[]]::new($px * $px * 4)
    [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $pixels, 0, $pixels.Length)
    $bitmap.UnlockBits($data)
    $maskRow = [int]([Math]::Ceiling($px / 32) * 4)
    $out = [IO.MemoryStream]::new()
    $w = [IO.BinaryWriter]::new($out)
    $w.Write([int]40); $w.Write([int]$px); $w.Write([int]($px * 2)); $w.Write([int16]1); $w.Write([int16]32)
    $w.Write([int]0); $w.Write([int]($pixels.Length + $maskRow * $px)); $w.Write([int]0); $w.Write([int]0); $w.Write([int]0); $w.Write([int]0)
    for ($y = $px - 1; $y -ge 0; $y--) { $w.Write($pixels, $y * $px * 4, $px * 4) }
    for ($y = $px - 1; $y -ge 0; $y--) {
        $row = [byte[]]::new($maskRow)
        for ($x = 0; $x -lt $px; $x++) {
            if ($pixels[($y * $px + $x) * 4 + 3] -eq 0) { $row[[int][Math]::Floor($x / 8)] = $row[[int][Math]::Floor($x / 8)] -bor (0x80 -shr ($x % 8)) }
        }
        $w.Write($row)
    }
    $w.Flush()
    $out.ToArray()
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($px in $sizes) {
    $bitmap = New-Size $px
    if ($px -eq 256) {
        $stream = [IO.MemoryStream]::new()
        $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
        , $stream.ToArray()
    } else {
        , (Get-Dib $bitmap)
    }
    $bitmap.Dispose()
}
$source.Dispose()

$out = [IO.MemoryStream]::new()
$w = [IO.BinaryWriter]::new($out)
$w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $side = [byte]($sizes[$i] % 256)
    $w.Write($side); $w.Write($side); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([int16]1); $w.Write([int16]32); $w.Write([int]$images[$i].Length); $w.Write([int]$offset)
    $offset += $images[$i].Length
}
foreach ($image in $images) { $w.Write([byte[]]$image) }
$w.Flush()
$ico = Join-Path $root 'assets\WheelAI.ico'
[IO.File]::WriteAllBytes($ico, $out.ToArray())
'assets/WheelAI.ico'
