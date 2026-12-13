param([switch]$SkipAppBuild, [string]$Compiler)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$version = [regex]::Match((Get-Content -LiteralPath (Join-Path $projectRoot 'Cargo.toml') -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
Push-Location $projectRoot
try {
    if (-not $SkipAppBuild) {
        & (Join-Path $PSScriptRoot 'Build-Windows.ps1')
        if ($LASTEXITCODE -ne 0) { throw 'Windows application build failed' }
    }
    python (Join-Path $PSScriptRoot 'verify_windows_resources.py')
    if ($LASTEXITCODE -ne 0) { throw 'Embedded Windows icon/resource verification failed' }
    # Refresh third-party notices using the current Cargo.lock and verified EXE.
    python (Join-Path $PSScriptRoot 'package_windows.py') --notices-only
    if ($LASTEXITCODE -ne 0) { throw 'Third-party notice packaging failed' }
    if (-not $Compiler) {
        $candidates = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe")
        $Compiler = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
    if (-not $Compiler -or -not (Test-Path -LiteralPath $Compiler)) { throw 'Install Inno Setup 6, or provide -Compiler with the path to ISCC.exe' }
    & $Compiler /Qp (Join-Path $projectRoot 'installer\windows\Hexa.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
    Get-Item (Join-Path $projectRoot "dist\installer\Hexa-Setup-$version-x64.exe") | Select-Object FullName, Length
} finally { Pop-Location }
