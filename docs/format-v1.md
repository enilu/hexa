# .pvault v1 file format

All integers are little-endian. The fixed 76-byte header is authenticated as AEAD associated data. The payload is ciphertext followed by a 16-byte authentication tag. Both clients use the same Rust implementation; portable files do not depend on Windows DPAPI or Android Keystore.

| Offset | Bytes | Meaning |
| --- | --- | --- |
| 0 | 8 | ASCII `PVAULT01` |
| 8 | 2 | Container version: 1 |
| 10 | 2 | Header length: 76 |
| 12 | 1 | KDF: 1 = Argon2id |
| 13 | 1 | AEAD: 1 = XChaCha20-Poly1305 |
| 14 | 1 | Argon2 version: 0x13 |
| 15 | 1 | Reserved: 0 |
| 16 | 4 | Memory in KiB: default 65536; accepted 65536–131072 |
| 20 | 4 | Iterations: default 3; accepted 3–6 |
| 24 | 4 | Lanes: default 4; accepted 1–4 |
| 28 | 16 | Random salt |
| 44 | 24 | Random nonce, regenerated on every save |
| 68 | 8 | Length of following ciphertext plus tag |
| 76 | Variable | Ciphertext plus tag |

The master password is raw UTF-8: no trimming, case folding or Unicode normalization. Maximum length is 1024 bytes. Creating or changing a password requires at least 12 Unicode scalar values. Argon2 derives a 32-byte key. Rust clears master passwords, derived keys, plaintext serialization buffers and the Argon2 workspace where it controls their memory. Complete erasure of UI, FFI and platform copies cannot be guaranteed.

After successful authentication, plaintext is decoded as a CBOR map with `schema_version = 1` or `2`, a 16-byte UUID `vault_id`, and an `entries` array. Entries contain `id`, `title`, `username`, `password`, `url`, `notes`, `favorite`, `created_at`, `updated_at`, and in `schema_version = 2` an optional `tags` array of strings. Legacy `schema_version = 1` files without `tags` remain readable and upgrade to `schema_version = 2` on write. Timestamps are UTC milliseconds. Entry IDs must be unique. Unknown or duplicate fields, unsupported versions, trailing data, invalid lengths and excessive KDF parameters are rejected.

Limits: 16 MiB file, 10 MiB plaintext payload, 10,000 entries. A title has 1–200 Unicode scalar values and cannot be entirely whitespace. UTF-8 field limits are username 1024 bytes, password 4096 bytes (nonempty), URL 2048 bytes and notes 32768 bytes. Each record may have at most 8 unique (case-insensitive) non-empty trimmed tags, each 1–32 Unicode scalar values and at most 128 UTF-8 bytes.

Saving writes a private temporary ciphertext file in the same directory, synchronizes it and uses platform atomic replacement. In-memory changes are committed only after persistence succeeds. An OS exclusive lock prevents simultaneous local instances from overwriting the same vault. Export does not overwrite an existing destination. Import validates first, then requires confirmation before replacing the whole vault. Power-loss durability still requires validation on the target filesystem and device.

There is no server copy, recycle bin, password recovery or rollback-prevention service. Old backups retain their original password and records. Recovery depends on a valid encrypted backup and its master password.
