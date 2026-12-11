param([string]$VerificationTag)
$ErrorActionPreference = 'Stop'
if (-not $VerificationTag) { throw 'Provide -VerificationTag for an isolated installer identity; production installations are never used for testing.' }
$root = Split-Path -Parent $PSScriptRoot
$setup = Join-Path $root 'dist\installer\Hexa-Setup-0.4.0-x64.exe'
$id = [Guid]::NewGuid().ToString('N')
$sandbox = Join-Path $root "artifacts\verification\installer-$id"
$app = Join-Path $sandbox 'app'
$data = Join-Path $sandbox 'data'
$group = 'Hexa'
$registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Qimi.PersonalVault_is1'
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Hexa.lnk'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) "$group\Hexa.lnk"
if ($VerificationTag) {
    if ($VerificationTag -notmatch '^[a-z0-9]{16,40}$') { throw 'Invalid verification tag' }
    $setup = Join-Path $root "dist\installer\Hexa-Verify-$VerificationTag.exe"
    $group = "Hexa-Verification-$VerificationTag"
    $registry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hexa.Verification.$($VerificationTag)_is1"
    $desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) "$group.lnk"
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) "$group\$group.lnk"
}
if ((Test-Path $registry) -or (Test-Path -LiteralPath $desktop) -or (Test-Path -LiteralPath $menu)) { throw 'Existing install or same-name shortcut: refusing to modify it for verification' }
New-Item -ItemType Directory -Path $data -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'tests\fixtures\windows.pvault') -Destination (Join-Path $data 'personal.pvault')
if ($VerificationTag) {
    $legacyName = "Qimi-Verification-$VerificationTag"
    $legacyDesktop = Join-Path ([Environment]::GetFolderPath('Desktop')) "$legacyName.lnk"
    $legacyFolder = Join-Path ([Environment]::GetFolderPath('Programs')) $legacyName
    if ((Test-Path -LiteralPath $legacyDesktop) -or (Test-Path -LiteralPath $legacyFolder)) { throw 'Legacy verification link already exists' }
    New-Item -ItemType Directory -Path $app,$legacyFolder -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'dist\windows\Hexa.exe') -Destination (Join-Path $app 'Qimi.exe')
    $legacyShell = New-Object -ComObject WScript.Shell
    foreach ($link in @($legacyDesktop, (Join-Path $legacyFolder "$legacyName.lnk"))) {
        $shortcut = $legacyShell.CreateShortcut($link); $shortcut.TargetPath = Join-Path $app 'Qimi.exe'; $shortcut.Save()
    }
}
$originalDataHash = (Get-FileHash -LiteralPath (Join-Path $data 'personal.pvault')).Hash
function Run-InstallerProcess([string]$Path, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    try {
        if (-not $process.WaitForExit(45000)) { throw 'Installer process exceeded 45 seconds' }
        if ($process.ExitCode -ne 0) { throw "Installer process failed: $($process.ExitCode)" }
    } finally { $process.Dispose() }
}
try {
    Run-InstallerProcess $setup @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-',"/DIR=`"$app`"", '/TASKS=desktopicon', "/LOG=`"$sandbox\install.log`"")
    $exe = Join-Path $app 'Hexa.exe'
    if ($VerificationTag -and ((Test-Path -LiteralPath (Join-Path $app 'Qimi.exe')) -or (Test-Path -LiteralPath $legacyDesktop) -or (Test-Path -LiteralPath $legacyFolder))) { throw 'Legacy branded files/links were not removed' }
    if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root 'dist\windows\Hexa.exe')).Hash) { throw 'Installed payload differs from verified executable' }
    if (-not (Test-Path -LiteralPath $menu) -or -not (Test-Path -LiteralPath $desktop)) { throw 'Missing Start Menu or desktop shortcut' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($link in @($menu, $desktop)) {
        $shortcut = $shell.CreateShortcut($link)
        if ($shortcut.TargetPath -ne $exe -or $shortcut.IconLocation -notlike "$exe,*") { throw 'Incorrect shortcut target or icon' }
    }
    $entry = Get-ItemProperty -LiteralPath $registry
    if ($entry.DisplayIcon -ne $exe -or $entry.DisplayVersion -ne '0.4.0') { throw 'Incorrect installed-app registration or icon' }
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractAssociatedIcon($exe)
    if ($null -eq $icon) { throw 'Executable has no icon' }
    try { $bitmap = $icon.ToBitmap(); try { $bitmap.Save((Join-Path $sandbox 'associated-icon.png')) } finally { $bitmap.Dispose() } } finally { $icon.Dispose() }
    if ((Get-Item -LiteralPath $exe).VersionInfo.FileVersion -ne '0.4.0') { throw 'Missing executable version information' }
    $sentinel = Join-Path $app 'untracked-user-file.txt'
    Set-Content -LiteralPath $sentinel -Value 'Synthetic uninstall retention marker'
    # A second run must reuse its registered path/group and keep data/untracked files.
    Run-InstallerProcess $setup @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-', "/LOG=`"$sandbox\upgrade.log`"")
    if (-not (Test-Path -LiteralPath $menu) -or -not (Test-Path -LiteralPath $sentinel)) { throw 'Upgrade failed to preserve expected files/shortcuts' }
    $process = Start-Process -FilePath $exe -ArgumentList @('--data-dir', "`"$data`"") -WindowStyle Hidden -PassThru
    try { Start-Sleep -Seconds 3; $process.Refresh(); if ($process.HasExited) { throw 'Installed application failed to start' } }
    finally { if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }; $process.Dispose() }
    Run-InstallerProcess (Join-Path $app 'unins000.exe') @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART', "/LOG=`"$sandbox\uninstall.log`"")
    if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $desktop) -or (Test-Path -LiteralPath $menu) -or (Test-Path $registry)) { throw 'Tracked application files, shortcuts or uninstall entry were not removed' }
    if (-not (Test-Path -LiteralPath $sentinel) -or (Get-FileHash -LiteralPath (Join-Path $data 'personal.pvault')).Hash -ne $originalDataHash) { throw 'Uninstall damaged untracked files or synthetic vault' }
    [PSCustomObject]@{
        InstallerSHA256 = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
        InstalledPayloadMatches = $true
        EmbeddedIconAndVersion = $true
        DesktopAndStartMenu = $true
        InstalledAppsEntry = $true
        ReinstallAndLaunch = $true
        UninstallRemovesTrackedFilesAndShortcuts = $true
        SyntheticVaultAndUntrackedFilePreserved = $true
        IsolatedInstallerIdentity = [bool]$VerificationTag
        LegacyBrandCleanup = [bool]$VerificationTag
        TestDirectory = $sandbox
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $root 'artifacts\verification\installer-test.json') -Encoding utf8
    Get-Content -LiteralPath (Join-Path $root 'artifacts\verification\installer-test.json')
} finally {
    if (Test-Path -LiteralPath (Join-Path $app 'unins000.exe')) {
        $entry = Get-ItemProperty -LiteralPath $registry -ErrorAction SilentlyContinue
        if ($entry -and $entry.InstallLocation -and $entry.InstallLocation.TrimEnd('\') -eq $app) {
            Run-InstallerProcess (Join-Path $app 'unins000.exe') @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART')
        }
    }
}
