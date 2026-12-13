# Architecture

Hexa has two native clients and a shared Rust core. It deliberately has no network transport, account backend or synchronization protocol.

## Design boundaries

The product follows three principles: **secure, small, simple**. See the [README design philosophy](../README.md#design-philosophy-secure-small-simple).

- Network functionality is excluded by design, including registration/sign-in services, online upgrades, update checks and synchronization. Cross-device transfer is manual encrypted-file export/import over offline media, with confirmed replacement and no merge protocol.
- Native Rust on Windows and Kotlin on Android keep web UI stacks and runtimes out of the applications. Minimize memory/CPU overhead and runtime dependencies; resource claims need measurements on a stated device and workload.
- Keep the feature surface focused on maintaining password records and protecting the vault. A proposal must serve that scope; unrelated tools, visual effects or dependencies are not reasons to expand it.

## Components

| Component | Responsibility |
| --- | --- |
| `vault-core` | Versioned `.pvault` encoding, password-based encryption, validation, file locking and atomic replacement |
| `vault-ffi` | UniFFI-facing session API for Android; no Android UI or network code |
| `hexa-i18n` | Generated Rust UI translations and non-recursive placeholder substitution |
| Windows client | GPUI Kit views, background crypto jobs, clipboard/file dialogs and OS session notifications |
| Android client | Compose views, serialized native dispatcher, lifecycle locking, local file picker and Keystore wrapping |
| `locales/` | Shared English/Chinese/Japanese UI catalog source; generates Rust and Android resources |

The core owns cryptographic material and authentication. Clients own presentation, lifecycle and local platform integration. UI strings and language preferences never enter encrypted record payloads.

## Vault lifecycle

1. A session holds an exclusive OS lock on a sibling lock file.
2. Opening a vault validates the bounded header/KDF parameters before deriving a key.
3. AEAD authentication succeeds before CBOR records are parsed.
4. Mutations serialize and encrypt a new payload with a fresh nonce.
5. A same-directory temporary ciphertext file is synchronized and atomically replaces the vault.
6. The in-memory record state changes only after a successful write.

See [format-v1.md](format-v1.md) for byte layout, limits and durability boundaries. There is no cloud copy, rollback-protection service, password reset or record merge protocol.

## Android quick unlock

Pattern unlock is optional. Setup requires an unlocked vault and proof of the current master password. Rust derives a pattern key with fixed Argon2id costs and wraps the vault key with XChaCha20-Poly1305. The token is bound to the vault's stable header prefix and does not store the master password.

Android encrypts that token again using an app-scoped, non-exportable Android Keystore AES-GCM key. The device-local wrapper and attempt budget are stored in app-private storage, excluded from backup/export. An attempt is persisted before decryption starts. Five unsuccessful attempts revoke the shortcut. Rekeying changes the vault salt, invalidating an old token independently of UI cleanup.

A custom app pattern is not an Android system credential. Root, process compromise or storage rollback can bypass app-enforced limits. Hardware-backed keys are not guaranteed on every device/emulator.

## Language settings

Both clients support `system`, `en`, `zh-CN` and `ja`. Unsupported system languages resolve to English. Windows stores the selection in `ui-language` beside the vault; Android uses a separate preferences file. The selection persists without modifying the vault or exporting device preferences.

Only literal UI messages and known operation errors pass through translation. Record text is rendered directly. Placeholder values are substituted once and are never interpreted as another template. Switching languages updates labels and placeholders without clearing entered field values.

## Storage and installation identities

- Windows data directory `%LOCALAPPDATA%\Hexa` and installer ID `Hexa.PersonalVault`.
- Android application ID and Kotlin namespace `cn.enilu.hexa`; debug tests use `cn.enilu.hexa.testbed`.
- Android gesture key alias `hexa.gesture.v1` and wrapping AAD `Hexa device gesture v1`.
- Existing v1 `.pvault` magic, schema and cryptographic semantics remain unchanged.

An earlier application identity is a separate installation. Move records by exporting an encrypted `.pvault` file in the earlier app and importing it in Hexa after master-password verification and replacement confirmation. Keep the earlier installation and backups until the imported records have been checked. Device-bound gesture credentials and preferences are not migrated; enable pattern unlock again after import. No app data, installation or saved key is automatically moved or deleted.

A breaking file-format change needs a new version, migration path and cross-platform test vectors.

## Offline boundary

Windows uses the GPUI Rust component/assets layer with an explicit HTTP implementation that always refuses requests. Do not enable shell, JavaScript, WebView, native HTTP, speech or socket-driver features in releases. Toolkit executor imports can include Winsock without an active client; dependency/import checks and bounded process-endpoint smoke tests cover different aspects of the boundary.

Android does not request Internet/Wi-Fi/network-state permissions, disables automatic backup and removes downloadable-font initializers. Export/import accept local providers only. All fonts/icons are local. The OS, input method, clipboard or another application may still communicate independently.
