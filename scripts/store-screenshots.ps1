# Takes Microsoft Store screenshots (1366 x 768) into dist\screenshots. It runs
# the program once per search text and places a picture of its window on a plain
# background. Your own settings are not used or changed.
#
# The pictures show real names and paths, so search only a folder whose contents
# you are happy to publish:
#   .\scripts\store-screenshots.ps1 -Folder D:\Rust -Query ru, game
param(
    [Parameter(Mandatory)] [string]$Folder,
    [string[]]$Query = @("a"),
    [string]$Program
)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
if (-not $Program) { $Program = Join-Path $root "target\release\quick-launch.exe" }
if (-not (Test-Path $Program)) { throw "Build the program first: $Program is missing" }
if (Get-Process quick-launch -ErrorAction SilentlyContinue) {
    throw "Quit Quick Launch from its tray icon first. Only one copy can run."
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Capture {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr c, string cls, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[void][Capture]::SetProcessDPIAware()

$output = Join-Path $root "dist\screenshots"
$data = Join-Path $root "dist\screenshot-data"
New-Item -ItemType Directory -Force $output, $data | Out-Null
$realAppData = $env:APPDATA
$env:APPDATA = $data
try {
    $number = 0
    foreach ($text in $Query) {
        $number++
        $arguments = "--keep-open", "--query", "`"$text`"", "`"$Folder`""
        $app = Start-Process $Program -ArgumentList $arguments -PassThru
        try {
            Start-Sleep -Seconds 6
            $window = [IntPtr]::Zero
            while ($true) {
                $window = [Capture]::FindWindowEx([IntPtr]::Zero, $window, [NullString]::Value, "Quick Launch")
                if ($window -eq [IntPtr]::Zero) { throw "The window did not appear" }
                $owner = 0
                [void][Capture]::GetWindowThreadProcessId($window, [ref]$owner)
                if ($owner -eq $app.Id) { break }
            }

            $r = New-Object Capture+RECT
            [void][Capture]::GetWindowRect($window, [ref]$r)
            $shot = New-Object System.Drawing.Bitmap(($r.Right - $r.Left), ($r.Bottom - $r.Top))
            $g = [System.Drawing.Graphics]::FromImage($shot)
            $dc = $g.GetHdc()
            [void][Capture]::PrintWindow($window, $dc, 2)
            $g.ReleaseHdc($dc)
            $g.Dispose()

            $page = New-Object System.Drawing.Bitmap(1366, 768)
            $g = [System.Drawing.Graphics]::FromImage($page)
            $area = New-Object System.Drawing.Rectangle(0, 0, 1366, 768)
            $background = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
                $area,
                [System.Drawing.Color]::FromArgb(255, 13, 27, 52),
                [System.Drawing.Color]::FromArgb(255, 31, 111, 235),
                45.0)
            $g.FillRectangle($background, $area)
            # Shrinks only if a high resolution screen made the window too big.
            $scale = [Math]::Min(1.0, [Math]::Min(1200.0 / $shot.Width, 680.0 / $shot.Height))
            $width = [int]($shot.Width * $scale)
            $height = [int]($shot.Height * $scale)
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $g.DrawImage($shot, [int]((1366 - $width) / 2), [int]((768 - $height) / 2), $width, $height)
            $g.Dispose()

            $file = Join-Path $output "screenshot-$number.png"
            $page.Save($file)
            $page.Dispose()
            $shot.Dispose()
            "Created $file"
        }
        finally {
            Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
            Start-Sleep -Seconds 1
        }
    }
}
finally {
    $env:APPDATA = $realAppData
}
