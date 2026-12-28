use std::sync::{Arc, Mutex};
use vault_core::{Entry, Vault};
use zeroize::Zeroizing;
uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum VaultError {
    #[error("{details}")]
    Operation { details: String },
}
type Result<T> = std::result::Result<T, VaultError>;
fn err(e: impl std::fmt::Display) -> VaultError {
    VaultError::Operation {
        details: e.to_string(),
    }
}

#[derive(uniffi::Record)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}
#[derive(uniffi::Record)]
pub struct Record {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}
impl From<&Entry> for Record {
    fn from(e: &Entry) -> Self {
        Self {
            id: e.id.to_string(),
            title: e.title.clone(),
            username: e.username.clone(),
            password: e.password.clone(),
            url: e.url.clone(),
            notes: e.notes.clone(),
            tags: e.tags.clone(),
            favorite: e.favorite,
            created_at: e.created_at,
            updated_at: e.updated_at,
        }
    }
}

#[derive(uniffi::Object)]
pub struct VaultSession {
    inner: Mutex<Vault>,
}
#[uniffi::export]
impl VaultSession {
    #[uniffi::constructor]
    pub fn new(path: String) -> Result<Arc<Self>> {
        Ok(Arc::new(Self {
            inner: Mutex::new(Vault::open(path).map_err(err)?),
        }))
    }
    pub fn exists(&self) -> Result<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .exists())
    }
    pub fn create(&self, password: String) -> Result<()> {
        let p = Zeroizing::new(password);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .create(&p)
            .map_err(err)
    }
    pub fn unlock(&self, password: String) -> Result<()> {
        let p = Zeroizing::new(password);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .unlock(&p)
            .map_err(err)
    }
    pub fn lock(&self) -> Result<()> {
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .lock();
        Ok(())
    }
    pub fn create_gesture_token(&self, master: String, pattern: String) -> Result<Vec<u8>> {
        let master = Zeroizing::new(master);
        let pattern = Zeroizing::new(pattern);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .create_gesture_token(&master, &pattern)
            .map_err(err)
    }
    pub fn unlock_gesture(&self, token: Vec<u8>, pattern: String) -> Result<()> {
        let pattern = Zeroizing::new(pattern);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .unlock_gesture(&token, &pattern)
            .map_err(err)
    }
    pub fn summaries(&self) -> Result<Vec<Summary>> {
        let v = self
            .inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?;
        Ok(v.entries()
            .map_err(err)?
            .iter()
            .map(|e| Summary {
                id: e.id.to_string(),
                title: e.title.clone(),
                username: e.username.clone(),
                url: e.url.clone(),
                notes: e.notes.clone(),
                tags: e.tags.clone(),
                favorite: e.favorite,
                created_at: e.created_at,
                updated_at: e.updated_at,
            })
            .collect())
    }
    pub fn get(&self, id: String) -> Result<Record> {
        let v = self
            .inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?;
        Ok(Record::from(
            v.get(id.parse().map_err(|_| err("Record not found"))?)
                .map_err(err)?,
        ))
    }
    pub fn save(&self, record: Record) -> Result<()> {
        let mut e = Entry::new(
            record.title,
            record.username,
            record.password,
            record.url,
            record.notes,
        )
        .map_err(err)?;
        if !record.id.is_empty() {
            e.id = record.id.parse().map_err(|_| err("Record not found"))?;
        }
        e.tags = record.tags;
        e.favorite = record.favorite;
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .put(e)
            .map_err(err)
    }
    pub fn delete(&self, id: String) -> Result<()> {
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .delete(id.parse().map_err(|_| err("Record not found"))?)
            .map_err(err)
    }
    pub fn change_master(&self, old: String, new: String) -> Result<()> {
        let old = Zeroizing::new(old);
        let new = Zeroizing::new(new);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .change_master(&old, &new)
            .map_err(err)
    }
    pub fn export_bytes(&self) -> Result<Vec<u8>> {
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .export_bytes()
            .map_err(err)
    }
    pub fn verify_import(&self, bytes: Vec<u8>, password: String) -> Result<u64> {
        let p = Zeroizing::new(password);
        Ok(Vault::verify_import(&bytes, &p).map_err(err)? as u64)
    }
    pub fn restore(&self, bytes: Vec<u8>, password: String) -> Result<()> {
        let p = Zeroizing::new(password);
        self.inner
            .lock()
            .map_err(|_| err("Vault state is unavailable"))?
            .import_bytes(&bytes, &p)
            .map_err(err)
    }
}
