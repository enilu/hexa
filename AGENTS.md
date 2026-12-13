# Hexa contributor and agent rules

- Work from the repository root. Build outputs and private configuration must remain outside the tracked source inventory.
- Applications are strictly offline in every release. Do not add network clients, servers, cloud sync, LAN transfer, telemetry, online update checks, downloadable fonts, website icon fetches, online recovery, or WebViews.
- Windows UI uses Rust/GPUI Kit (user-selected migration from Win32). Use only the Rust component layer; never enable gpui-shell, JavaScript extensions, webview, native-http, speech or driver/socket features in shipped builds. Android UI/platform code uses Kotlin/Compose. Rust core owns encryption, format validation, transactions, and secret keys. No JS/TS/Node in application or build dependencies.
- Keep Windows↔Android `.pvault` interoperability. Change the file version and provide migration/test vectors before breaking the existing format.
- Authenticate before parsing encrypted records. Bound lengths and KDF cost before deriving. Never overwrite an existing vault on failed authentication, validation, or save.
- Never add Debug/logging of passwords, record content, master passwords, keys, or plaintext serialization buffers. Test fixtures must be synthetic, explicitly documented, and never contain real accounts.
- Keep Android INTERNET permission absent and automatic app backups disabled. Audit merged manifest and final APK, not just source XML. Disable default downloadable-font initializers.
- New backup files remain encrypted and local. No automatic data merge. User confirmation is required in the product UI before replacing an existing vault or deleting a record.
- Keep signing material out of the repository, dist, runtime, and download packages. Release signing uses private HEXA_* environment variables; use the Hexa release signing identity established for 0.1.0 and keep it fixed for subsequent updates.
- Validation: `cargo test --locked -p vault-core -p hexa-i18n -p hexa --release`; Android debug/release lint; `scripts/verify_artifacts.py`; actual native ABI cross-file test when changing core or bindings.
- Report which checks actually ran. Emulator core/ABI tests do not establish physical-device lifecycle/file-picker acceptance or an independent security audit.
- Use Hexa naming throughout code, files, documentation and packages: Windows data path %LOCALAPPDATA%\Hexa, installer AppId Hexa.PersonalVault, Android applicationId cn.enilu.hexa, gesture alias hexa.gesture.v1. Keep signing material private and keep the encrypted vault format interoperable. Earlier app identities migrate only by user-initiated local encrypted export/import; never move/delete an existing user vault or copy device-bound gesture credentials automatically.
