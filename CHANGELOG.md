# Changelog

## 0.2.0 — 2026-12-28

- Fix Windows initial window sizing and vertical placement on high-DPI displays so the titlebar stays fully visible, and remember the last window size locally.
- Add multi-tag organization on both Windows and Android (up to 8 tags per record), with tag filtering, quick reuse and sidebar/header counts.
- Support switching list sort order (order added, recently updated, name A–Z) and expand search to match tags and notes.
- Upgrade the encrypted vault plaintext schema to v2 with tags while remaining backward-compatible with v1 `.pvault` files and backups.

## 0.1.1 — 2026-12-24

- Fix a Windows crash when opening the backup or restore file picker by using asynchronous native dialogs.
- Ignore repeated file-picker requests and discard pending selections when the vault locks.
- Add regression coverage for file-picker cancellation, encrypted export/import and locking during selection.
- Android is rebuilt with version 0.1.1 and the existing Hexa release signing certificate; application behavior is unchanged.

## 0.1.0 — 2026-12-13

- First stable release for Windows and Android, with a shared encrypted offline vault.
- Use Hexa installation and storage identities throughout, with Android package `cn.enilu.hexa`.
- Keep the unlock screen focused on a master password, one action and a short slogan.
- Provide English, Simplified Chinese and Japanese interfaces and website pages.
- Support local record management, vault locking and encrypted `.pvault` export/import without network features.
- Release Windows installer and signed Android APK with published SHA-256 checksums.
