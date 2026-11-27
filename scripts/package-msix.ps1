# Builds dist\quick-launch.msix, the file that is uploaded to the Microsoft Store.
#
# For the Store, pass the three values from Partner Center, "Product identity":
#   .\scripts\package-msix.ps1 -Name "..." -Publisher "CN=..." -PublisherDisplayName "..."
# Without them the package carries test values and can only be tried on this PC.
param(
    [string]$Name = "QuickLaunch.LocalTest",
    [string]$Publisher = "CN=QuickLaunchLocalTest",
    [string]$PublisherDisplayName = "Local test",
    # The name you reserved in Partner Center.
    [string]$DisplayName = "Quick Launch",
    # Four numbers. The Store keeps the last one for itself, so leave it 0, and
    # raise one of the others for every new submission.
    [string]$Version = "1.0.0.0"
)
$ErrorActionPreference = "Stop"

if ($Version -notmatch '^[1-9]\d*\.\d+\.\d+\.0$') {
    throw "Version must look like 1.0.0.0: start above 0 and end in 0"
}

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw "makeappx.exe was not found. Install the Windows SDK." }

$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "The release build failed" }

    $stage = Join-Path $root "dist\msix"
    New-Item -ItemType Directory -Force "$stage\Assets" | Out-Null
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
    Copy-Item (Join-Path $target "release\quick-launch.exe") $stage -Force
    Copy-Item "packaging\msix\Assets\*.png" "$stage\Assets" -Force

    $manifest = Get-Content "packaging\msix\AppxManifest.xml" -Raw -Encoding UTF8
    $values = @{
        Name = $Name; Publisher = $Publisher; Version = $Version
        PublisherDisplayName = $PublisherDisplayName; DisplayName = $DisplayName
    }
    foreach ($key in $values.Keys) {
        # Escaped, so a name with & or quotes still gives a valid file.
        $manifest = $manifest.Replace("{$key}", [System.Security.SecurityElement]::Escape($values[$key]))
    }
    [System.IO.File]::WriteAllText("$stage\AppxManifest.xml", $manifest)

    $package = Join-Path $root "dist\quick-launch.msix"
    $output = & $makeappx.FullName pack /d $stage /p $package /o
    if ($LASTEXITCODE -ne 0) { $output; throw "makeappx rejected the package" }

    $file = Get-Item $package
    "Created {0} ({1:N1} MB)" -f $file.FullName, ($file.Length / 1MB)
    if ($Name -eq "QuickLaunch.LocalTest") {
        Write-Warning "This package has test values. Do not upload it to the Store."
    }
}
finally {
    Pop-Location
}
