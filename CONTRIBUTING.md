# Contributing to Hexa

Thanks for helping keep Hexa small, understandable and offline.

## Product scope

Follow the [design philosophy](README.md#design-philosophy-secure-small-simple): secure, small, simple. Network features are intentionally excluded, including registration/sign-in services, online updates and synchronization. Device transfer stays with offline encrypted-file export/import. Keep native Rust/Kotlin clients focused on maintaining password records and protecting the vault, and consider memory, CPU and dependency costs before adding a feature. Unrelated tools and decorative effects are outside that purpose.

## Development

Read [README.md](README.md), [AGENTS.md](AGENTS.md) and the [file format](docs/format-v1.md) before changing storage or security behavior. Native Windows development requires Windows/MSVC; the Rust core and locale tests can also run on Linux.

1. Open an issue before proposing a major feature or breaking file-format change.
2. Use a focused branch and keep changes small enough to review.
3. Add meaningful tests for changed behavior. Use synthetic records only.
4. Run the checks relevant to your change and include actual results in the pull request.

```powershell
python scripts/generate_locales.py --check
python scripts/check_project.py
cargo fmt --all -- --check
cargo test --locked -p vault-core -p hexa-i18n
# On Windows:
cargo test --locked -p hexa --release
./scripts/Build-Android.ps1
```

`Build-Android.ps1` generates JNI libraries and UniFFI bindings before Gradle runs. Those generated files, local SDK paths and build outputs are ignored by Git.

## Translations

Edit `locales/en.json`, `locales/zh-CN.json` and `locales/ja.json`, then run:

```powershell
python scripts/generate_locales.py
```

Keep existing keys stable. Every language must contain the same keys and placeholders. Commit the generated Rust and Android resources with the catalogs. Never translate vault records, usernames, notes or passwords. Language settings must remain separate from encrypted exports.

## Scope and compatibility

- Do not add networking, telemetry, cloud sync, update checks, remote fonts, website icon downloads or WebViews.
- Preserve Windows data paths, Android application ID, release signing identity and gesture Keystore identifiers. These are documented compatibility identifiers.
- Keep `.pvault` exports interoperable between Windows and Android.
- Do not log secrets, attach a real vault or commit local signing material.
- Treat cryptography changes as security-sensitive. Describe the threat model, failure behavior and compatibility tests.

For security issues, follow [SECURITY.md](SECURITY.md), not a public issue.

Contributions are provided under the repository's [MIT license](LICENSE). Third-party components retain their own licenses.
