# Draws YOUlauncher's icon (the faceted "Y" on the violet-to-cyan gradient, same design as the
# window icon in crates/app/src/main.rs) into assets\icons: youlauncher-64.png, youlauncher-256.png
# and youlauncher.ico (16, 24, 32, 48, 64, 128, 256 px, PNG-compressed entries).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'assets\icons'
New-Item -ItemType Directory -Force $out | Out-Null

function Draw-Icon([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'; $g.Clear([System.Drawing.Color]::Transparent)
    $r = [single]($size * 0.22); $s = [single]$size
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc(0, 0, 2 * $r, 2 * $r, 180, 90); $path.AddArc($s - 2 * $r, 0, 2 * $r, 2 * $r, 270, 90)
    $path.AddArc($s - 2 * $r, $s - 2 * $r, 2 * $r, 2 * $r, 0, 90); $path.AddArc(0, $s - 2 * $r, 2 * $r, 2 * $r, 90, 90); $path.CloseFigure()
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF 0, 0), (New-Object System.Drawing.PointF $s, $s), ([System.Drawing.Color]::FromArgb(124, 92, 255)), ([System.Drawing.Color]::FromArgb(0, 200, 255))
    $g.FillPath($brush, $path)
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::White), ([single]([Math]::Max(1.5, $size * 0.13)))
    $pen.StartCap = 'Round'; $pen.EndCap = 'Round'; $pen.LineJoin = 'Round'
    $c = $s / 2
    $g.DrawLine($pen, $c - $s * 0.23, $c - $s * 0.27, $c, $c)
    $g.DrawLine($pen, $c + $s * 0.23, $c - $s * 0.27, $c, $c)
    $g.DrawLine($pen, $c, $c, $c, $c + $s * 0.28)
    $g.Dispose()
    $bmp
}

function Png-Bytes($bmp) { $ms = New-Object System.IO.MemoryStream; $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); $ms.ToArray() }

foreach ($n in 64, 256) { (Draw-Icon $n).Save((Join-Path $out "youlauncher-$n.png"), [System.Drawing.Imaging.ImageFormat]::Png) }

$sizes = 16, 24, 32, 48, 64, 128, 256
$images = New-Object System.Collections.Generic.List[byte[]]
foreach ($n in $sizes) { $images.Add([byte[]](Png-Bytes (Draw-Icon $n))) }
$ms = New-Object System.IO.MemoryStream; $w = New-Object System.IO.BinaryWriter $ms
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $d = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $w.Write([byte]$d); $w.Write([byte]$d); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($img in $images) { $w.Write($img) }
[System.IO.File]::WriteAllBytes((Join-Path $out 'youlauncher.ico'), $ms.ToArray())
Write-Host "Icônes écrites dans $out"
