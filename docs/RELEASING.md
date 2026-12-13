# Releasing Hexa

This repository contains source and public test fixtures. It does not contain release binaries, local SDK configuration or private signing keys. Distributable packages belong in GitHub release assets rather than the source history. Publishing a GitHub release is a separate maintainer action.

## Version and validation

Update the workspace version in `Cargo.toml`, Android `versionName`/`versionCode`, the Inno Setup version and packaging/test references together. Update `CHANGELOG.md`; do not change the vault format merely for an app release.

```powershell
python scripts/generate_locales.py --check
python scripts/check_project.py
cargo fmt --all -- --check
cargo test --locked -p vault-core -p hexa-i18n
cargo test --locked -p hexa --release --features ui-review
./scripts/Build-Windows.ps1
./scripts/Build-Installer.ps1 -SkipAppBuild
```

The `ui-review` feature is development-only. Never copy its executable into `dist/`; `Build-Windows.ps1` builds the production variant without it. Inno Setup packages local files and license notices only. It downloads no prerequisites and preserves the separate vault data directory when uninstalling.

## Windows installer isolation

Use a disposable installer identity when testing installation, upgrade and uninstall. Never test against a user's existing installation. With Inno Setup's `ISCC.exe` on PATH:

```powershell
$tag = [guid]::NewGuid().ToString('N')
ISCC.exe /Qp "/DAppIdentity=Hexa.Verification.$tag" "/DAppName=Hexa-Verification-$tag" "/DOutputName=Hexa-Verify-$tag" installer/windows/Hexa.iss
./scripts/Test-Installer.ps1 -VerificationTag $tag
```

The script checks desktop/Start Menu icons, installed-app registration, upgrade, launch and preservation of a synthetic vault through uninstall. It refuses an existing verification identity. Reports remain in ignored `artifacts/verification/`.

## Android release signing

`Build-Android.ps1` defaults to a debug build with the independent package ID `cn.enilu.hexa.testbed`. A release without signing environment variables produces `dist/android/Hexa-unsigned.apk`, which must be signed before distribution.

For a signed release, supply these variables securely to the build process:

| Variable | Value |
| --- | --- |
| `HEXA_KEYSTORE` | Absolute path to a private keystore outside the repository |
| `HEXA_STORE_PASSWORD` | Keystore password |
| `HEXA_KEY_ALIAS` | Hexa release-key alias |
| `HEXA_KEY_PASSWORD` | Key password |

```powershell
# Set the variables using your local secret manager or protected CI environment.
./scripts/Build-Android.ps1 -Release
python scripts/verify_artifacts.py --platform android
```

Version 0.1.0 establishes a new Hexa release certificate for `cn.enilu.hexa`. Its public certificate SHA-256 fingerprint is `fb132f2426f2a0128280ea73489980723aa7805c6c0493a57736ee9b485309db` (`CN=Hexa`). Keep using that certificate for subsequent updates; changing it prevents an ordinary in-place upgrade. Back up signing material separately. Do not print secrets in build logs or attach a keystore, `.env`, DPAPI file or private certificate key to a release. Private signing helpers and their storage remain outside this source tree.

CI deliberately builds unsigned release APKs without secrets. Its `--allow-unsigned` audit checks offline/release invariants but reports that signature verification was not performed. This option is not a substitute for verifying a final signed APK.

## Artifact checks

```powershell
python scripts/verify_windows_resources.py
python scripts/verify_artifacts.py --platform windows
python scripts/verify_artifacts.py --platform android
# Optional development CI artifact, never label it signed:
python scripts/verify_artifacts.py --platform android --apk dist/android/Hexa-unsigned.apk --allow-unsigned
```

Reports are generated under `artifacts/verification/`, not committed. Inspect the final merged APK manifest, signature, ZIP/ELF 16 KiB alignment, embedded Windows icons and enabled production dependencies.

When changing core/bindings, run a real Android native-ABI roundtrip using the public Windows fixture, export it, and verify it back on Windows. The Android test suite covers this. Physical-device acceptance should also check file pickers, background/OS locking, clipboard behavior, pattern unlock after restart and all three languages.

## Release contents

- Windows installer EXE and optional portable ZIP.
- Android **signed** release APK; label any unsigned build clearly.
- SHA-256 checksums, changelog and third-party license notices.
- No personal vaults, synthetic test vaults, debug probes, private signing material or local diagnostic logs.

Keep the Windows code-signing status explicit; this project does not currently configure Authenticode signing. Before publishing, enable GitHub private vulnerability reporting, review branch protections and supply maintainer contact information. Do not publish a build as independently security-audited unless such an audit has actually taken place.
