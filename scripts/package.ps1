# Builds the release program and zips it as dist\quick-launch-windows.zip.
# The word "windows" in the name is how the portfolio knows the platform.
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "The release build failed" }

    $dist = Join-Path $root "dist"
    $stage = Join-Path $dist "quick-launch"
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item "target\release\quick-launch.exe", "packaging\README.txt" $stage -Force

    $zip = Join-Path $dist "quick-launch-windows.zip"
    Compress-Archive -Path "$stage\quick-launch.exe", "$stage\README.txt" -DestinationPath $zip -Force

    $file = Get-Item $zip
    "Created {0} ({1:N1} MB)" -f $file.FullName, ($file.Length / 1MB)
    "SHA256  {0}" -f (Get-FileHash $zip -Algorithm SHA256).Hash
}
finally {
    Pop-Location
}
