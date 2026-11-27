# Draws the logo files from the same design as src\icon.rs: a magnifying glass
# on a blue tile. Run it again only if the design changes.
#   installer\quick-launch.ico      setup and Start menu
#   packaging\msix\Assets\*.png     Microsoft Store package
#   packaging\store\logo-300.png    Microsoft Store listing
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = Split-Path $PSScriptRoot -Parent

function New-Logo([int]$size) {
    $bitmap = New-Object System.Drawing.Bitmap($size, $size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    # Everything below is in the 32 x 32 design.
    $graphics.ScaleTransform($size / 32.0, $size / 32.0)

    $tile = New-Object System.Drawing.Drawing2D.GraphicsPath
    $tile.AddArc(0, 0, 14, 14, 180, 90)
    $tile.AddArc(18, 0, 14, 14, 270, 90)
    $tile.AddArc(18, 18, 14, 14, 0, 90)
    $tile.AddArc(0, 18, 14, 14, 90, 90)
    $tile.CloseFigure()
    $blue = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 0x1f, 0x6f, 0xeb))
    $graphics.FillPath($blue, $tile)

    $ring = New-Object System.Drawing.Pen([System.Drawing.Color]::White, 3.0)
    $graphics.DrawEllipse($ring, 6.5, 6.5, 14.0, 14.0)
    $handle = New-Object System.Drawing.Pen([System.Drawing.Color]::White, 3.2)
    $handle.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $graphics.DrawLine($handle, 19.0, 19.0, 25.0, 25.0)

    $graphics.Dispose()
    $stream = New-Object System.IO.MemoryStream
    $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    , $stream.ToArray()
}

function Save-Logo([int]$size, [string]$relative) {
    $target = Join-Path $root $relative
    New-Item -ItemType Directory -Force (Split-Path $target -Parent) | Out-Null
    [System.IO.File]::WriteAllBytes($target, (New-Logo $size))
    "Created $target"
}

Save-Logo 44 "packaging\msix\Assets\Square44x44Logo.png"
Save-Logo 150 "packaging\msix\Assets\Square150x150Logo.png"
Save-Logo 50 "packaging\msix\Assets\StoreLogo.png"
Save-Logo 300 "packaging\store\logo-300.png"

# An .ico file is a small table of contents followed by the PNG images.
$sizes = 16, 32, 48, 256
$images = foreach ($size in $sizes) { , (New-Logo $size) }
$target = Join-Path $root "installer\quick-launch.ico"
$file = [System.IO.File]::Create($target)
$writer = New-Object System.IO.BinaryWriter($file)
$writer.Write([uint16]0)
$writer.Write([uint16]1)
$writer.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $side = [byte]($sizes[$i] % 256)   # 256 is written as 0
    $writer.Write($side)
    $writer.Write($side)
    $writer.Write([byte]0)
    $writer.Write([byte]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$images[$i].Length)
    $writer.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($image in $images) { $writer.Write([byte[]]$image) }
$writer.Close()
"Created $target"
