//! Offline, platform-independent vault format and transactional repository.
//! No network dependencies or password logging. Never add Debug to secrets.
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
mod gesture;

pub const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_PLAIN: usize = 10 * 1024 * 1024;
const HEADER: usize = 76;
const MAGIC: &[u8; 8] = b"PVAULT01";
const SCHEMA_VERSION: u32 = 2;
pub const MAX_TAGS: usize = 8;
pub const MAX_TAG_CHARS: usize = 32;

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Master password is incorrect, or the vault is damaged")]
    Authentication,
    #[error("File format is unsupported or damaged")]
    Format,
    #[error("Vault is locked")]
    Locked,
    #[error("Vault already exists and cannot be overwritten by creation")]
    AlreadyExists,
    #[error("Vault is in use by another process")]
    InUse,
    #[error("Invalid input: {0}")]
    Validation(&'static str),
    #[error("File operation failed. Check the local path, permissions and free disk space.")]
    Io(#[from] std::io::Error),
    #[error("Secure system randomness is unavailable")]
    Random,
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    #[zeroize(skip)]
    pub id: Uuid,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[zeroize(skip)]
    pub favorite: bool,
    #[zeroize(skip)]
    pub created_at: i64,
    #[zeroize(skip)]
    pub updated_at: i64,
}

pub fn normalize_tags(tags: impl IntoIterator<Item = String>) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in tags {
        let tag = raw.trim();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > MAX_TAG_CHARS || tag.len() > 128 {
            return Err(Error::Validation("Tag must contain 1–32 characters"));
        }
        let key = tag.to_lowercase();
        if seen.insert(key) {
            if out.len() >= MAX_TAGS {
                return Err(Error::Validation("At most 8 tags are allowed per record"));
            }
            out.push(tag.to_string());
        }
    }
    Ok(out)
}

impl Entry {
    pub fn new(
        title: String,
        username: String,
        password: String,
        url: String,
        notes: String,
    ) -> Result<Self> {
        let now = now();
        let entry = Self {
            id: random_uuid()?,
            title,
            username,
            password,
            url,
            notes,
            tags: vec![],
            favorite: false,
            created_at: now,
            updated_at: now,
        };
        entry.validate()?;
        Ok(entry)
    }
    fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() || self.title.chars().count() > 200 {
            return Err(Error::Validation("Title must contain 1–200 characters"));
        }
        if self.password.is_empty() || self.password.len() > 4096 {
            return Err(Error::Validation(
                "Record password must not be empty or exceed 4 KiB",
            ));
        }
        if self.username.len() > 1024 || self.url.len() > 2048 || self.notes.len() > 32768 {
            return Err(Error::Validation("Field exceeds the length limit"));
        }
        if self.tags.len() > MAX_TAGS {
            return Err(Error::Validation("At most 8 tags are allowed per record"));
        }
        let mut seen = HashSet::new();
        for tag in &self.tags {
            let trimmed = tag.trim();
            if trimmed.is_empty()
                || trimmed != tag
                || tag.chars().count() > MAX_TAG_CHARS
                || tag.len() > 128
            {
                return Err(Error::Validation("Tag must contain 1–32 characters"));
            }
            if !seen.insert(tag.to_lowercase()) {
                return Err(Error::Validation("Duplicate tags are not allowed"));
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    schema_version: u32,
    vault_id: Uuid,
    entries: Vec<Entry>,
}
impl Data {
    fn validate(&self) -> Result<()> {
        if (self.schema_version != 1 && self.schema_version != SCHEMA_VERSION)
            || self.entries.len() > 10000
        {
            return Err(Error::Format);
        }
        let mut ids = HashSet::new();
        for entry in &self.entries {
            if self.schema_version == 1 && !entry.tags.is_empty() {
                return Err(Error::Format);
            }
            entry.validate().map_err(|_| Error::Format)?;
            if !ids.insert(entry.id) {
                return Err(Error::Format);
            }
        }
        Ok(())
    }
}
struct Session {
    data: Data,
    key: Zeroizing<[u8; 32]>,
    header: [u8; HEADER],
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::getrandom(&mut bytes).map_err(|_| Error::Random)?;
    Ok(bytes)
}
fn random_uuid() -> Result<Uuid> {
    let mut b = random::<16>()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    Ok(Uuid::from_bytes(b))
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn check_password(p: &str, creating: bool) -> Result<()> {
    if p.is_empty() || p.len() > 1024 || (creating && p.chars().count() < 12) {
        return Err(Error::Validation(
            "Master password must have at least 12 characters and at most 1024 UTF-8 bytes",
        ));
    }
    Ok(())
}
fn header() -> Result<[u8; HEADER]> {
    let mut h = [0; HEADER];
    h[..8].copy_from_slice(MAGIC);
    h[8..10].copy_from_slice(&1u16.to_le_bytes());
    h[10..12].copy_from_slice(&(HEADER as u16).to_le_bytes());
    h[12] = 1;
    h[13] = 1;
    h[14] = 0x13;
    h[16..20].copy_from_slice(&65536u32.to_le_bytes());
    h[20..24].copy_from_slice(&3u32.to_le_bytes());
    h[24..28].copy_from_slice(&4u32.to_le_bytes());
    h[28..44].copy_from_slice(&random::<16>()?);
    Ok(h)
}
fn u32_at(h: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(h[i..i + 4].try_into().unwrap())
}
fn parse_header(bytes: &[u8]) -> Result<[u8; HEADER]> {
    if bytes.len() < HEADER + 16 || bytes.len() > MAX_FILE {
        return Err(Error::Format);
    }
    let h: [u8; HEADER] = bytes[..HEADER].try_into().map_err(|_| Error::Format)?;
    if &h[..8] != MAGIC
        || h[8..10] != 1u16.to_le_bytes()
        || h[10..12] != (HEADER as u16).to_le_bytes()
        || h[12..16] != [1, 1, 0x13, 0]
    {
        return Err(Error::Format);
    }
    if !(65536..=131072).contains(&u32_at(&h, 16))
        || !(3..=6).contains(&u32_at(&h, 20))
        || !(1..=4).contains(&u32_at(&h, 24))
    {
        return Err(Error::Format);
    }
    let n = u64::from_le_bytes(h[68..76].try_into().unwrap());
    if n != (bytes.len() - HEADER) as u64 || n > (MAX_PLAIN + 16) as u64 {
        return Err(Error::Format);
    }
    Ok(h)
}
fn derive(password: &str, h: &[u8; HEADER]) -> Result<Zeroizing<[u8; 32]>> {
    check_password(password, false)?;
    let params = Params::new(u32_at(h, 16), u32_at(h, 20), u32_at(h, 24), Some(32))
        .map_err(|_| Error::Format)?;
    let mut key = Zeroizing::new([0; 32]);
    // The convenience API allocates blocks without clearing them. Own that
    // allocation so the entire memory-hard workspace is erased on every exit.
    let mut memory = Zeroizing::new(vec![argon2::Block::default(); params.block_count()]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(password.as_bytes(), &h[28..44], key.as_mut(), &mut *memory)
        .map_err(|_| Error::Format)?;
    Ok(key)
}
fn encode(data: &Data, key: &[u8; 32], base: &[u8; HEADER]) -> Result<(Vec<u8>, [u8; HEADER])> {
    data.validate()?;
    let mut plain = Zeroizing::new(Vec::new());
    ciborium::into_writer(data, &mut *plain).map_err(|_| Error::Format)?;
    if plain.len() > MAX_PLAIN {
        return Err(Error::Validation("Vault exceeds the 10 MiB limit"));
    }
    let mut h = *base;
    h[44..68].copy_from_slice(&random::<24>()?);
    h[68..76].copy_from_slice(&((plain.len() + 16) as u64).to_le_bytes());
    let ciphertext = XChaCha20Poly1305::new(key.into())
        .encrypt(
            XNonce::from_slice(&h[44..68]),
            Payload {
                msg: &plain,
                aad: &h,
            },
        )
        .map_err(|_| Error::Format)?;
    let mut bytes = h.to_vec();
    bytes.extend_from_slice(&ciphertext);
    Ok((bytes, h))
}
fn decode(bytes: &[u8], password: &str) -> Result<Session> {
    let h = parse_header(bytes)?;
    let key = derive(password, &h)?;
    decode_with_key(bytes, h, key)
}
fn decode_with_key(bytes: &[u8], h: [u8; HEADER], key: Zeroizing<[u8; 32]>) -> Result<Session> {
    let plain = Zeroizing::new(
        XChaCha20Poly1305::new((&*key).into())
            .decrypt(
                XNonce::from_slice(&h[44..68]),
                Payload {
                    msg: &bytes[HEADER..],
                    aad: &h,
                },
            )
            .map_err(|_| Error::Authentication)?,
    );
    if plain.len() > MAX_PLAIN {
        return Err(Error::Format);
    }
    let mut reader = &plain[..];
    let data: Data = ciborium::from_reader(&mut reader).map_err(|_| Error::Format)?;
    if !reader.is_empty() {
        return Err(Error::Format);
    }
    data.validate()?;
    Ok(Session {
        data,
        key,
        header: h,
    })
}

/// A repository holds an exclusive OS file lock even while the vault is locked.
/// Mutations commit ciphertext to disk before changing in-memory state.
pub struct Vault {
    path: PathBuf,
    _lock: File,
    session: Option<Session>,
}
impl Vault {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        require_local(&path)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let lock = private_file(&path.with_extension("lockfile"), false)?;
        lock.try_lock_exclusive().map_err(|_| Error::InUse)?;
        Ok(Self {
            path,
            _lock: lock,
            session: None,
        })
    }
    pub fn exists(&self) -> bool {
        self.path.exists()
    }
    pub fn is_unlocked(&self) -> bool {
        self.session.is_some()
    }
    pub fn create(&mut self, password: &str) -> Result<()> {
        if self.exists() {
            return Err(Error::AlreadyExists);
        }
        check_password(password, true)?;
        let h = header()?;
        let key = derive(password, &h)?;
        let data = Data {
            schema_version: SCHEMA_VERSION,
            vault_id: random_uuid()?,
            entries: vec![],
        };
        let (bytes, h) = encode(&data, &key, &h)?;
        atomic_write(&self.path, &bytes)?;
        self.session = Some(Session {
            data,
            key,
            header: h,
        });
        Ok(())
    }
    pub fn unlock(&mut self, password: &str) -> Result<()> {
        self.session = Some(decode(&read_bounded(&self.path)?, password)?);
        Ok(())
    }
    pub fn lock(&mut self) {
        self.session = None;
    }
    pub fn entries(&self) -> Result<&[Entry]> {
        Ok(&self.session.as_ref().ok_or(Error::Locked)?.data.entries)
    }
    pub fn get(&self, id: Uuid) -> Result<&Entry> {
        self.entries()?
            .iter()
            .find(|e| e.id == id)
            .ok_or(Error::Validation("Record not found"))
    }
    pub fn put(&mut self, mut entry: Entry) -> Result<()> {
        entry.tags = normalize_tags(std::mem::take(&mut entry.tags))?;
        entry.validate()?;
        entry.updated_at = now();
        let s = self.session.as_ref().ok_or(Error::Locked)?;
        let mut data = Data {
            schema_version: SCHEMA_VERSION,
            vault_id: s.data.vault_id,
            entries: s.data.entries.clone(),
        };
        if let Some(old) = data.entries.iter_mut().find(|e| e.id == entry.id) {
            entry.created_at = old.created_at;
            *old = entry;
        } else {
            data.entries.insert(0, entry);
        }
        self.commit(data)
    }
    pub fn delete(&mut self, id: Uuid) -> Result<()> {
        let s = self.session.as_ref().ok_or(Error::Locked)?;
        let mut data = Data {
            schema_version: SCHEMA_VERSION,
            vault_id: s.data.vault_id,
            entries: s.data.entries.clone(),
        };
        data.entries.retain(|e| e.id != id);
        self.commit(data)
    }
    fn commit(&mut self, data: Data) -> Result<()> {
        let s = self.session.as_ref().ok_or(Error::Locked)?;
        let (bytes, h) = encode(&data, &s.key, &s.header)?;
        atomic_write(&self.path, &bytes)?;
        let s = self.session.as_mut().unwrap();
        s.data = data;
        s.header = h;
        Ok(())
    }
    pub fn change_master(&mut self, old: &str, new: &str) -> Result<()> {
        if self.session.is_none() {
            return Err(Error::Locked);
        }
        check_password(new, true)?;
        let mut verified = decode(&read_bounded(&self.path)?, old)?;
        verified.data.schema_version = SCHEMA_VERSION;
        let h = header()?;
        let key = derive(new, &h)?;
        let (bytes, _) = encode(&verified.data, &key, &h)?;
        atomic_write(&self.path, &bytes)?;
        self.lock();
        Ok(())
    }
    pub fn export_bytes(&self) -> Result<Vec<u8>> {
        self.session.as_ref().ok_or(Error::Locked)?;
        read_bounded(&self.path)
    }
    /// Verification is separate from replacement so the UI can obtain confirmation.
    pub fn verify_import(bytes: &[u8], password: &str) -> Result<usize> {
        Ok(decode(bytes, password)?.data.entries.len())
    }
    pub fn import_bytes(&mut self, bytes: &[u8], password: &str) -> Result<()> {
        let new = decode(bytes, password)?;
        atomic_write(&self.path, bytes)?;
        self.session = Some(new);
        Ok(())
    }
}
pub fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    require_local(path)?;
    let f = File::open(path)?;
    if f.metadata()?.len() > MAX_FILE as u64 {
        return Err(Error::Format);
    }
    let mut bytes = Vec::new();
    f.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE {
        return Err(Error::Format);
    }
    Ok(bytes)
}
fn private_file(path: &Path, create_new: bool) -> std::io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(true);
    if create_new {
        opts.create_new(true);
    } else {
        opts.create(true).truncate(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}
pub fn require_local(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err(Error::Validation("Choose an absolute local path"));
    }
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(Error::Validation(
            "Parent-directory traversal is not allowed",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        const DRIVE_FIXED: u32 = 3;
        const DRIVE_REMOVABLE: u32 = 2;
        let s = path.to_string_lossy();
        if s.starts_with("\\\\") || s.len() < 3 || s.as_bytes()[1] != b':' {
            return Err(Error::Validation(
                "Only local disks and removable storage are allowed",
            ));
        }
        let root: Vec<u16> = format!("{}\\", &s[..2])
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            return Err(Error::Validation("Network drives are not supported"));
        }
        // Do not follow junctions, symlinks, or cloud placeholder reparse points.
        // Check ancestors from the root before querying any deeper component.
        use std::os::windows::fs::MetadataExt;
        let mut components: Vec<_> = path.ancestors().collect();
        components.reverse();
        for part in components {
            if let Ok(meta) = fs::symlink_metadata(part) {
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(Error::Validation(
                        "Symbolic links, reparse points and cloud placeholders are not supported",
                    ));
                }
            }
        }
        for name in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(cloud) = std::env::var_os(name) {
                let cloud = cloud.to_string_lossy().to_lowercase();
                let p = s.to_lowercase();
                if p == cloud || p.starts_with(&(cloud + "\\")) {
                    return Err(Error::Validation(
                        "Known cloud-synced directories are not supported",
                    ));
                }
            }
        }
        let _ = path.as_os_str().encode_wide();
    }
    Ok(())
}
pub fn export_file(path: &Path, bytes: &[u8]) -> Result<()> {
    require_local(path)?;
    // Export never silently overwrites an existing user backup.
    let mut f = private_file(path, true)?;
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(path);
        return Err(Error::Io(e));
    }
    Ok(())
}
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let suffix = hex(&random::<8>()?);
    let tmp = path.with_extension(format!("pvault.{suffix}.tmp"));
    let result = (|| -> Result<()> {
        let mut file = private_file(&tmp, true)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::{
                MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
            };
            let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
            let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            if unsafe {
                MoveFileExW(
                    from.as_ptr(),
                    to.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error().into());
            }
        }
        #[cfg(not(windows))]
        {
            fs::rename(&tmp, path)?;
            if let Some(parent) = path.parent() {
                File::open(parent)?.sync_all()?;
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASS: &str = " test 主密码🔑 123456 ";
    #[test]
    fn lifecycle_and_platform_neutral_transfer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("windows.pvault");
        let mut a = Vault::open(&path).unwrap();
        a.create(PASS).unwrap();
        let e = Entry::new(
            "邮箱 <工作>".into(),
            "我@example.com".into(),
            " 空格密码🗝️ ".into(),
            "https://example.com".into(),
            "多行\n备注".into(),
        )
        .unwrap();
        let id = e.id;
        a.put(e).unwrap();
        let before = a.export_bytes().unwrap();
        assert!(!before.windows(4).any(|s| s == b"http"));
        assert!(matches!(Vault::open(&path), Err(Error::InUse)));
        a.lock();
        assert!(a.entries().is_err());
        assert!(a.unlock("incorrect").is_err());
        a.unlock(PASS).unwrap();
        let mut b = Vault::open(dir.path().join("android.pvault")).unwrap();
        b.import_bytes(&before, PASS).unwrap();
        assert_eq!(b.get(id).unwrap().password, " 空格密码🗝️ ");
        let mut changed = b.get(id).unwrap().clone();
        changed.notes = "来自另一端".into();
        b.put(changed).unwrap();
        a.import_bytes(&b.export_bytes().unwrap(), PASS).unwrap();
        assert_eq!(a.get(id).unwrap().notes, "来自另一端");
        a.change_master(PASS, "新的主密码 new password").unwrap();
        assert!(!a.is_unlocked());
        assert!(a.unlock(PASS).is_err());
        a.unlock("新的主密码 new password").unwrap();
        // Older exported ciphertext intentionally retains its original password.
        assert_eq!(Vault::verify_import(&before, PASS).unwrap(), 1);
        a.delete(id).unwrap();
        a.lock();
        a.unlock("新的主密码 new password").unwrap();
        assert!(a.entries().unwrap().is_empty());
    }
    #[test]
    fn tampering_and_untrusted_parameters_do_not_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.pvault");
        let mut v = Vault::open(&path).unwrap();
        v.create(PASS).unwrap();
        let good = v.export_bytes().unwrap();
        for offset in [0, 8, 12, 15, 16, 20, 24, 28, 44, 68, 76, good.len() - 1] {
            let mut bad = good.clone();
            bad[offset] ^= 0x80;
            assert!(v.import_bytes(&bad, PASS).is_err());
            assert_eq!(fs::read(&path).unwrap(), good);
        }
        assert!(v.import_bytes(&good[..40], PASS).is_err());
        let mut trailing = good.clone();
        trailing.push(0);
        assert!(v.import_bytes(&trailing, PASS).is_err());
        assert!(matches!(v.create(PASS), Err(Error::AlreadyExists)));
    }
    #[test]
    fn saves_use_fresh_nonce_and_failure_keeps_memory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.pvault");
        let mut v = Vault::open(&path).unwrap();
        v.create(PASS).unwrap();
        let first = v.export_bytes().unwrap();
        let e = Entry::new("a".into(), "".into(), "secret".into(), "".into(), "".into()).unwrap();
        v.put(e).unwrap();
        let second = v.export_bytes().unwrap();
        assert_ne!(&first[44..68], &second[44..68]);
        let old = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let e = Entry::new("b".into(), "".into(), "secret".into(), "".into(), "".into()).unwrap();
        assert!(v.put(e).is_err());
        assert_eq!(v.entries().unwrap().len(), 1);
        fs::remove_dir(&path).unwrap();
        fs::write(&path, old).unwrap();
    }
    #[test]
    fn tags_roundtrip_validation_and_v1_fixture_compat() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tags.pvault");
        let mut v = Vault::open(&path).unwrap();
        v.create(PASS).unwrap();
        let mut e = Entry::new("Work".into(), "u".into(), "p".into(), "".into(), "".into()).unwrap();
        e.tags = vec![" 风鸟 ".into(), "测试".into(), "风鸟".into(), "".into(), "API".into(), "api".into()];
        let id = e.id;
        v.put(e).unwrap();
        assert_eq!(v.get(id).unwrap().tags, vec!["风鸟", "测试", "API"]);
        let exported = v.export_bytes().unwrap();
        let mut other = Vault::open(dir.path().join("other.pvault")).unwrap();
        other.import_bytes(&exported, PASS).unwrap();
        assert_eq!(other.get(id).unwrap().tags, vec!["风鸟", "测试", "API"]);

        let mut too_many = Entry::new("Many".into(), "".into(), "p".into(), "".into(), "".into()).unwrap();
        too_many.tags = (0..=MAX_TAGS).map(|i| format!("t{i}")).collect();
        assert!(v.put(too_many).is_err());

        let mut too_long = Entry::new("Long".into(), "".into(), "p".into(), "".into(), "".into()).unwrap();
        too_long.tags = vec!["a".repeat(MAX_TAG_CHARS + 1)];
        assert!(v.put(too_long).is_err());

        let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        for name in ["windows.pvault", "android-roundtrip.pvault"] {
            let bytes = fs::read(fixture_dir.join(name)).unwrap();
            let mut compat = Vault::open(dir.path().join(name)).unwrap();
            compat.import_bytes(&bytes, "interop-test 主密码 123456").unwrap();
            assert_eq!(compat.entries().unwrap().len(), 1);
            assert!(compat.entries().unwrap()[0].tags.is_empty());
        }
    }
}
