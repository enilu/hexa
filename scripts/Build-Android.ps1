param([string]$SdkRoot = $(if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }), [switch]$Release, [switch]$SkipNative)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$oldArm = $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER
$oldX64 = $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER
$oldFlags = $env:RUSTFLAGS
Push-Location $projectRoot
try {
    python (Join-Path $PSScriptRoot 'generate_locales.py') --check
    if ($LASTEXITCODE -ne 0) { throw 'Locale resources are stale' }
    $targetDir = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    $ndkDir = Join-Path $SdkRoot 'ndk\27.1.12297006'
    if (-not (Test-Path -LiteralPath $ndkDir)) { throw 'Install Android NDK 27.1.12297006 first' }
    $toolchain = Join-Path $ndkDir 'toolchains\llvm\prebuilt\windows-x86_64\bin'
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = Join-Path $toolchain 'aarch64-linux-android29-clang.cmd'
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = Join-Path $toolchain 'x86_64-linux-android29-clang.cmd'
    if (-not $SkipNative) {
    rustup target add aarch64-linux-android x86_64-linux-android
    if ($LASTEXITCODE -ne 0) { throw 'Rust Android targets unavailable' }
    cargo build --locked --release -p vault-ffi -p vault-bindgen
    if ($LASTEXITCODE -ne 0) { throw 'Host FFI build failed' }
    & (Join-Path $targetDir 'release\vault-bindgen.exe') generate --library (Join-Path $targetDir 'release\vault_ffi.dll') --language kotlin --config .\crates\vault-ffi\uniffi.toml --out-dir .\apps\android\app\src\main\java --no-format
    if ($LASTEXITCODE -ne 0) { throw 'Kotlin binding generation failed' }
    $env:RUSTFLAGS = '-C link-arg=-Wl,-z,max-page-size=16384'
    cargo build --locked --release -p vault-ffi --target aarch64-linux-android --target x86_64-linux-android
    if ($LASTEXITCODE -ne 0) { throw 'Android native library build failed' }
    foreach ($abi in @(@('aarch64-linux-android','arm64-v8a'), @('x86_64-linux-android','x86_64'))) {
        $abiDir = Join-Path $projectRoot "apps\android\app\src\main\jniLibs\$($abi[1])"
        New-Item -ItemType Directory -Path $abiDir -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $targetDir "$($abi[0])\release\libvault_ffi.so") -Destination (Join-Path $abiDir 'libvault_ffi.so')
    }
    }
    $sdkValue = 'sdk.dir=' + $SdkRoot.Replace('\','/')
    Set-Content -LiteralPath .\apps\android\local.properties -Value $sdkValue -Encoding ascii
    python (Join-Path $PSScriptRoot 'prepare_android_notices.py')
    if ($LASTEXITCODE -ne 0) { throw 'Android dependency notices unavailable' }
    if (-not $Release) {
        & .\apps\android\gradlew.bat -p .\apps\android :app:assembleDebug :app:lintDebug :app:testDebugUnitTest --console plain
        $apk = 'apps\android\app\build\outputs\apk\debug\app-debug.apk'
    } else {
        & .\apps\android\gradlew.bat -p .\apps\android :app:assembleRelease :app:lintRelease --console plain
        $apk = if ($env:HEXA_KEYSTORE) { 'apps\android\app\build\outputs\apk\release\app-release.apk' } else { 'apps\android\app\build\outputs\apk\release\app-release-unsigned.apk' }
    }
    if ($LASTEXITCODE -ne 0) { throw 'Android APK build or lint failed' }
    $outputDir = Join-Path $projectRoot 'dist\android'
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
    Copy-Item -LiteralPath $apk -Destination (Join-Path $outputDir $(if (-not $Release) {'Hexa-debug.apk'} elseif (-not $env:HEXA_KEYSTORE) {'Hexa-unsigned.apk'} else {'Hexa.apk'}))
} finally {
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $oldArm
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = $oldX64
    $env:RUSTFLAGS = $oldFlags
    Pop-Location
}
