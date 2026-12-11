param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $projectRoot
try {
    python (Join-Path $PSScriptRoot 'generate_locales.py') --check
    if ($LASTEXITCODE -ne 0) { throw 'Locale resources are stale' }
    if (-not $SkipTests) {
        cargo test --locked -p vault-core -p hexa-i18n -p hexa --release
        if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    }
    cargo rustc --locked --release -p hexa -- -C target-feature=+crt-static
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
    $outputDir = Join-Path $projectRoot 'dist\windows'
    $targetDir = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $targetDir 'release\hexa.exe') -Destination (Join-Path $outputDir 'Hexa.exe')
    Write-Output "Windows executable: $outputDir\Hexa.exe"
} finally { Pop-Location }
