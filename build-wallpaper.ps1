param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Video,

    [Parameter(Mandatory = $true, Position = 1)]
    [string]$Output
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$videoPath = (Resolve-Path -LiteralPath $Video).Path
$outputPath = [System.IO.Path]::GetFullPath($Output)

Push-Location $projectRoot
try {
    cargo build --release --bin wpmagic --bin builder
    if ($LASTEXITCODE -ne 0) {
        throw "Release build failed with exit code $LASTEXITCODE"
    }

    $builderPath = Join-Path $projectRoot 'target\release\builder.exe'
    & $builderPath $videoPath $outputPath mute
    if ($LASTEXITCODE -ne 0) {
        throw "Wallpaper packaging failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}
