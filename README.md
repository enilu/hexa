# hexa

<img src="apps/windows/resources/hexa.png" width="72" alt="Hexa icon">

**A small, fully offline password vault for Windows and Android.**

English · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[Website](https://hexa.microapp.store/) · [Download](https://hexa.microapp.store/download/) · [Changelog](https://hexa.microapp.store/changelog/)

Hexa keeps passwords on your own devices. No account, server, cloud sync, telemetry or online update checks. The Windows client uses Rust and GPUI Kit; Android uses Kotlin and Jetpack Compose. Both share the same Rust encryption and storage core. No JavaScript, WebView or Node.js is required to build or run the applications.

![Hexa Windows](docs/assets/windows-en.png)

Windows client with synthetic demonstration records.

## Design philosophy: secure, small, simple

- **Secure by staying offline.** Network features are deliberately excluded: no account registration or online sign-in, online updates or update checks, cloud sync, telemetry, or network transfer. Moving a vault between devices means exporting an encrypted `.pvault` file, copying it offline with USB or removable storage, and importing it on the other device. Import replaces the destination vault after confirmation; it does not merge records.
- **Small through native development.** Windows uses Rust / GPUI Kit; Android uses Kotlin / Jetpack Compose with a shared Rust core. The applications use no web UI, WebView, JavaScript engine or Node.js runtime. Low memory and CPU overhead and few runtime dependencies are design goals.
- **Simple in scope.** Hexa is for recording and maintaining passwords. Adding, editing, deleting, finding and copying records, locking the vault, and encrypted backups serve that purpose. Unrelated features and visual embellishments do not. A feature should make that everyday task easier or protect the vault, rather than expand Hexa into a general-purpose platform.

The offline boundary applies to the installed applications. The public website distributes information and downloads; obtaining source dependencies or a new installer is a separate, manual step outside the apps.

## Features

- Master-password unlock without registration or a recovery service.
- Add, edit, delete, search and favorite password records; store usernames, URLs and notes.
- Password masking, temporary reveal and clipboard copying with best-effort timed clearing.
- Manual and idle locking; Windows session-lock/suspend handling and Android background locking.
- Optional Android pattern unlock, protected by Android Keystore and a persistent attempt budget.
- Encrypted `.pvault` export/import in both directions between Windows and Android.
- English, Simplified Chinese and Japanese interfaces with a persistent language setting.

Hexa is intentionally a local vault. Cloud sync and network-based transfer are excluded by design. Browser integration and OS autofill services are outside the current scope.

## Platforms

| Client | Requirements | Native UI |
| --- | --- | --- |
| Windows | Windows 11 x64; Direct3D 11-capable GPU/driver | Rust / GPUI Kit |
| Android | Android 10+ (API 29); arm64 or x86_64 | Kotlin / Jetpack Compose |

The Rust core and locale tests also run independently of the Windows UI. Linux and macOS desktop clients are not included.

## Getting started

Install the Windows setup EXE or the signed Android APK from a maintainer-published release. Source checkouts do not include binaries or a signing key. CI artifacts are development builds; an unsigned APK is not an install-ready release.

1. Create a vault with a master password of at least 12 characters.
2. Add records. Everything is saved locally in encrypted form.
3. Export an encrypted backup before moving devices or uninstalling Android.
4. Select **Settings → Language** to choose English, 简体中文, 日本語 or the system default. The lock screen also offers this selector. Unsupported system languages fall back to English; system file pickers follow the OS language.

The unlock screen keeps the master-password field and unlock action in focus. Use the top-right language selector to change language, or **More → Restore from backup** to import a local encrypted file. Password-creation guidance appears only when creating a vault.

Windows shortcuts: `Ctrl+N` add, `Ctrl+S` save, `Ctrl+L` lock, `Esc` return. Idle lock defaults to five minutes; the timeout setting applies to the current session.

### Android pattern unlock

After unlocking, open **Settings → Enable pattern unlock**, enter the current master password, then draw the same pattern twice using at least six different dots. You can always switch back to the master password. Five failed attempts disable the shortcut; failed attempts survive process restarts. A successful master-password unlock resets attempts only while the shortcut remains enabled.

Pattern unlock is optional and device-local. Its encrypted token is wrapped by Android Keystore, never included in `.pvault` exports, and revoked on disable, master-password change or vault restoration. A pattern is easier to guess than a long master password; the attempt limit is app-enforced, not a hardware authentication guarantee.

### Transfer and backups

1. Export a `.pvault` file to local storage on the source device.
2. Copy it using USB or removable storage.
3. Import it on the target device using the master password **from the time of export**.
4. Confirm replacement after validation. Import replaces the local vault; it does not merge records.

Changing the current master password does not change old backups. Keep backups outside cloud-synced directories. There is no password-reset backdoor: losing the master password can make the data unrecoverable.

### Local data and upgrades

- Windows vault: `%LOCALAPPDATA%\Hexa\personal.pvault`.
- Windows language preference: `ui-language` beside the vault, separate from encrypted exports.
- Android: app-private storage. Uninstalling removes local data and device-bound gesture credentials.
- Windows installer: current-user install, Start Menu entry and optional desktop shortcut. Uninstall preserves the vault directory.

Windows uses installer ID `Hexa.PersonalVault`; Android uses package `cn.enilu.hexa`. A build installed under an earlier identity remains a separate app: export an encrypted `.pvault` backup from it, import the backup in Hexa, and check the records before removing the earlier installation. Re-enable pattern unlock in Hexa; device-bound credentials do not transfer. Existing data is never automatically moved or deleted. Language selection does not change record text or file encryption.

## Build from source

The scripts below are tested on a Windows build host with PowerShell 7. First-time dependency downloads need network access on the development machine; the built apps run offline. Keep `Cargo.lock` and the Gradle wrapper checked in.

Required tools:

- Rust 1.100.1 / MSVC, fixed by `rust-toolchain.toml`; Visual Studio C++ Build Tools and Windows SDK (`rc.exe`).
- Python 3.11+ for resource generation and packaging. Pillow is only needed to regenerate the checked-in icon.
- Android builds: JDK 17, Android SDK Platform 35, Build Tools 35.0.0 and NDK 27.1.12297006.
- Windows setup packaging: Inno Setup 6.

From the repository root:

```powershell
# Windows app, then installer
./scripts/Build-Windows.ps1
./scripts/Build-Installer.ps1 -SkipAppBuild

# Android debug APK, including JNI/binding generation and checks
./scripts/Build-Android.ps1

# Android release; unsigned unless signing environment variables are supplied
./scripts/Build-Android.ps1 -Release
```

Outputs are generated under `dist/` and ignored by Git. `CARGO_TARGET_DIR` is respected. Use `-SdkRoot` if the Android SDK is not in `ANDROID_HOME` or the default Windows SDK location.

See [releasing](docs/RELEASING.md) for signing and artifact checks. Personal signing keys, SDK paths, caches, historical prototypes, test reports and release binaries are not part of this repository.

## Development and tests

```powershell
python scripts/generate_locales.py --check
python scripts/check_project.py
cargo fmt --all -- --check
cargo test --locked -p vault-core -p hexa-i18n
# Windows only:
cargo test --locked -p hexa --release --features ui-review
# Android (after Build-Android.ps1 generates native libraries and bindings):
./apps/android/gradlew.bat -p ./apps/android :app:testDebugUnitTest :app:lintDebug :app:lintRelease
```

The shared catalogs live in `locales/`. Edit all three JSON files, then run `python scripts/generate_locales.py`. The generator validates keys/placeholders and produces checked-in Rust tables and Android resources. Use synthetic fixtures only; their test password is documented in [tests/fixtures](tests/fixtures/README.md).

GitHub Actions runs locale/project checks, Rust core tests, a Windows build, and an unsigned Android release build with lint. The workflow has no release-signing secrets or publishing permission. A green CI result does not establish a security audit or full physical-device acceptance.

## Repository layout

```text
apps/windows/        Rust / GPUI Kit client
apps/android/        Kotlin / Compose client
crates/vault-core/   Encryption, validation and transactional file storage
crates/vault-ffi/    UniFFI bridge for Android
crates/hexa-i18n/    Generated Rust locale tables and safe UI formatting
locales/             English, Simplified Chinese and Japanese catalogs
installer/windows/  Offline Windows setup definition
scripts/             Build, generation, packaging and verification
tests/fixtures/     Public synthetic interoperability fixtures
```

## Security and scope

The v1 format uses Argon2id and XChaCha20-Poly1305 with authenticated metadata and bounded parsing. See the [format specification](docs/format-v1.md), [architecture](docs/ARCHITECTURE.md) and [security policy](SECURITY.md).

Hexa has not received an independent security audit. A compromised device, malicious input method or privileged software can bypass app-level protections. Clipboard flags/clearing depend on the OS. Android blocks screenshots and sensitive previews through platform flags, which are not a guarantee against privileged capture. The app cannot control networking or cloud sync performed by the operating system or other software.

## Contributing and license

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Report vulnerabilities privately using [SECURITY.md](SECURITY.md).

Hexa's original code is available under the [MIT license](LICENSE). Dependencies retain their own licenses; see [third-party notices](THIRD_PARTY_NOTICES.md). Release packaging includes dependency notices.
