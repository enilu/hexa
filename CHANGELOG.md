# Changelog

## 0.4.0 — 2026-12-11 (Pre-release)

- Rename the source project and Windows Cargo package to `hexa`.
- Add English, Simplified Chinese and Japanese UI catalogs, persistent language selection and English fallback on both clients.
- Add English-default documentation with Chinese and Japanese translations.
- Add GitHub CI, contribution/security guidance, issue templates and release documentation.
- Separate historical prototypes, development evidence, caches and binary releases from the source repository.
- Preserve the v1 vault format, existing data paths, Android package ID/signing identity and device-local gesture credentials.

## 0.3.0

- Rename the application from Qimi / 栖密 to Hexa / 赫克萨.
- Update Windows and Android display names, installers and shortcuts.

## 0.2.0

- Introduce the Rust/GPUI Kit Windows interface and installer.
- Add optional device-local Android pattern unlock with Keystore wrapping and persistent attempt limits.

## 0.1.0

- Initial native Windows/Android clients with a shared Rust vault core.
- Master-password unlock, CRUD, search, favorites, locking, encrypted export/import and master-password changes.
