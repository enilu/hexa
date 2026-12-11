//! Optional device-local quick-unlock envelope. Never part of .pvault exports.
//! Android must additionally wrap this ciphertext with its non-exportable Keystore key.
use super::*;
const MAGIC: &[u8; 8] = b"PVGEST01";
const PREFIX: usize = 8 + 16 + 24 + 44;
const SIZE: usize = PREFIX + 32 + 16;

fn validate(pattern: &str) -> Result<()> {
    if !(6..=9).contains(&pattern.len()) {
        return Err(Error::Validation(
            "Pattern must connect at least 6 different dots",
        ));
    }
    let mut visited = [false; 9];
    let mut previous: Option<usize> = None;
    for point in pattern.bytes() {
        if !(b'0'..=b'8').contains(&point) || visited[(point - b'0') as usize] {
            return Err(Error::Validation(
                "Pattern contains invalid or repeated dots",
            ));
        }
        let point = (point - b'0') as usize;
        if let Some(last) = previous {
            let (x1, y1) = (last % 3, last / 3);
            let (x2, y2) = (point % 3, point / 3);
            if (x1 + x2) % 2 == 0 && (y1 + y2) % 2 == 0 {
                let middle = ((y1 + y2) / 2) * 3 + (x1 + x2) / 2;
                if middle != last && middle != point && !visited[middle] {
                    return Err(Error::Validation(
                        "Pattern cannot skip an unvisited middle dot",
                    ));
                }
            }
        }
        visited[point] = true;
        previous = Some(point);
    }
    Ok(())
}
fn pattern_key(pattern: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    validate(pattern)?;
    // Fixed costs; no untrusted parameter or allocation size is accepted here.
    let mut h = [0u8; HEADER];
    h[16..20].copy_from_slice(&65536u32.to_le_bytes());
    h[20..24].copy_from_slice(&3u32.to_le_bytes());
    h[24..28].copy_from_slice(&4u32.to_le_bytes());
    h[28..44].copy_from_slice(salt);
    derive(pattern, &h)
}
impl Vault {
    /// Requires an open session AND proof of the current master password.
    pub fn create_gesture_token(&self, master: &str, pattern: &str) -> Result<Vec<u8>> {
        let session = self.session.as_ref().ok_or(Error::Locked)?;
        validate(pattern)?;
        let verified = decode(&read_bounded(&self.path)?, master)?;
        if verified.data.vault_id != session.data.vault_id
            || verified.header[..44] != session.header[..44]
        {
            return Err(Error::Authentication);
        }
        let mut prefix = Vec::with_capacity(PREFIX);
        prefix.extend_from_slice(MAGIC);
        prefix.extend_from_slice(&random::<16>()?);
        prefix.extend_from_slice(&random::<24>()?);
        prefix.extend_from_slice(&verified.header[..44]);
        let key = pattern_key(pattern, &prefix[8..24])?;
        let encrypted = XChaCha20Poly1305::new((&*key).into())
            .encrypt(
                XNonce::from_slice(&prefix[24..48]),
                Payload {
                    msg: &*verified.key,
                    aad: &prefix,
                },
            )
            .map_err(|_| Error::Format)?;
        prefix.extend_from_slice(&encrypted);
        Ok(prefix)
    }
    /// Both the token and the vault must authenticate before any record is parsed.
    pub fn unlock_gesture(&mut self, token: &[u8], pattern: &str) -> Result<()> {
        if token.len() != SIZE || &token[..8] != MAGIC {
            return Err(Error::Format);
        }
        validate(pattern)?;
        let bytes = read_bounded(&self.path)?;
        let header = parse_header(&bytes)?;
        if token[48..PREFIX] != header[..44] {
            return Err(Error::Authentication);
        }
        let key = pattern_key(pattern, &token[8..24])?;
        let plain = Zeroizing::new(
            XChaCha20Poly1305::new((&*key).into())
                .decrypt(
                    XNonce::from_slice(&token[24..48]),
                    Payload {
                        msg: &token[PREFIX..],
                        aad: &token[..PREFIX],
                    },
                )
                .map_err(|_| Error::Authentication)?,
        );
        let mut vault_key = Zeroizing::new([0u8; 32]);
        vault_key.copy_from_slice(&plain);
        self.session = Some(decode_with_key(&bytes, header, vault_key)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gesture_requires_master_and_authenticates_vault_and_envelope() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path().join("test.pvault")).unwrap();
        let master = "synthetic gesture master 123456";
        let pattern = "012543678";
        vault.create(master).unwrap();
        assert!(vault.create_gesture_token("wrong master", pattern).is_err());
        for bad in ["012", "012543675", "028765", "abcdef", "999999"] {
            assert!(vault.create_gesture_token(master, bad).is_err());
        }
        let token = vault.create_gesture_token(master, pattern).unwrap();
        assert_ne!(token, vault.create_gesture_token(master, pattern).unwrap());
        vault
            .put(
                Entry::new(
                    "synthetic".into(),
                    "".into(),
                    "secret".into(),
                    "".into(),
                    "".into(),
                )
                .unwrap(),
            )
            .unwrap();
        let saved = fs::read(&vault.path).unwrap();
        vault.lock();
        assert!(vault.create_gesture_token(master, pattern).is_err());
        assert!(vault.unlock_gesture(&token, "036741258").is_err());
        assert!(!vault.is_unlocked());
        for position in [0, 8, 24, 48, SIZE - 1] {
            let mut bad = token.clone();
            bad[position] ^= 1;
            assert!(vault.unlock_gesture(&bad, pattern).is_err());
            assert!(!vault.is_unlocked());
        }
        assert_eq!(saved, fs::read(&vault.path).unwrap());
        vault.unlock_gesture(&token, pattern).unwrap();
        assert_eq!(vault.entries().unwrap().len(), 1);
        vault
            .change_master(master, "replacement synthetic master 123")
            .unwrap();
        assert!(vault.unlock_gesture(&token, pattern).is_err());
        vault.unlock("replacement synthetic master 123").unwrap();
        let mut other = Vault::open(dir.path().join("other.pvault")).unwrap();
        other.create(master).unwrap();
        other.lock();
        assert!(other.unlock_gesture(&token, pattern).is_err());
    }
}
