# Builds the release program and puts two downloads in dist:
#   quick-launch-windows-setup.exe   the installer (needs Inno Setup 6 or 7)
#   quick-launch-windows.zip         the program alone, for people who prefer that
# The word "windows" in the names is how the portfolio knows the platform.
param([switch]$RequireInstaller)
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
    $built = @($zip)

    $compiler = @(
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        foreach ($version in 7, 6) {
            "$env:ProgramFiles\Inno Setup $version\ISCC.exe"
            "${env:ProgramFiles(x86)}\Inno Setup $version\ISCC.exe"
            "$env:LOCALAPPDATA\Programs\Inno Setup $version\ISCC.exe"
        }
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

    if ($compiler) {
        $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
        & $compiler /Qp "/DAppVersion=$version" "installer\quick-launch.iss"
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }
        $built += Join-Path $dist "quick-launch-windows-setup.exe"
    }
    elseif ($RequireInstaller) {
        throw "Inno Setup was not found"
    }
    else {
        Write-Warning "Inno Setup was not found, so only the zip was made."
    }

    foreach ($path in $built) {
        $file = Get-Item $path
        "Created {0} ({1:N1} MB)" -f $file.FullName, ($file.Length / 1MB)
        "SHA256  {0}" -f (Get-FileHash $path -Algorithm SHA256).Hash
    }
}
finally {
    Pop-Location
}
