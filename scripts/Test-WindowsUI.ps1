param([ValidateSet('en','zh-CN','ja')][string]$Language = 'en', [switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$oldLanguage = $env:HEXA_REVIEW_LANGUAGE
$env:HEXA_REVIEW_LANGUAGE = $Language
$projectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $projectRoot
try {
    if (-not $SkipBuild) {
        cargo test --locked -p hexa --release --features ui-review
        if ($LASTEXITCODE -ne 0) { throw 'GPUI tests failed' }
        cargo build --locked -p hexa --release --features ui-review
        if ($LASTEXITCODE -ne 0) { throw 'GPUI review build failed' }
    }
    $targetDir = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    $reviewDir = Join-Path $projectRoot "artifacts\verification\gpui-$Language"
    New-Item -ItemType Directory -Path $reviewDir -Force | Out-Null
    $reviewExe = Join-Path $reviewDir 'gpui-review.exe'
    Copy-Item -LiteralPath (Join-Path $targetDir 'release\hexa.exe') -Destination $reviewExe
    $process = Start-Process -FilePath $reviewExe -ArgumentList @('--review-dir', $reviewDir) -WindowStyle Hidden -PassThru
    if (-not $process.WaitForExit(45000)) {
        $process.Kill()
        throw 'Synthetic review did not finish within 45 seconds'
    }
    if ($process.ExitCode -ne 0) { throw "Synthetic review failed: $($process.ExitCode)" }
    if (Test-Path (Join-Path $reviewDir 'review-error.txt')) { throw 'See review-error.txt' }
    foreach ($name in @('main', 'edit', 'settings', 'locked')) {
        if (-not (Test-Path (Join-Path $reviewDir "gpui-$name.png"))) { throw "Missing screenshot: $name" }
    }
    $hashes = @('main', 'edit', 'settings', 'locked') | ForEach-Object { (Get-FileHash -LiteralPath (Join-Path $reviewDir "gpui-$_.png")).Hash }
    if (@($hashes | Sort-Object -Unique).Count -ne 4) { throw 'Review captured a stale scene instead of distinct screens' }
    Write-Output "Synthetic GPUI screenshots: $reviewDir"
    Write-Output 'Review EXE contains development features. Build-Windows.ps1 builds the production EXE separately.'
} finally { $env:HEXA_REVIEW_LANGUAGE = $oldLanguage; Pop-Location }
