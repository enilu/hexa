# Public synthetic fixtures

These files contain deliberately fake data for interoperability checks. They are not personal backups or release payloads.

- `windows.pvault`: v1 encrypted vault created by the Windows/Rust fixture generator.
- `android-roundtrip.pvault`: the same synthetic record edited and exported through Android's real native ABI.
- Fixture master password: `interop-test 主密码 123456`.

The example `cargo run -p vault-core --example cross_fixture -- verify <absolute-path-to-android-roundtrip.pvault>` verifies the Android result. Use an absolute local path. Fixtures may be copied into isolated test directories; never test against a user's vault.
