use crate::core::{Snapshot, FORMAT_VERSION};
use crate::keystore::{generate_epoch, generate_key, KeyStore, KeyStoreError};
use aes_gcm::{
    aead::{consts::U12, Aead, AeadCore, KeyInit, OsRng, Payload},
    Aes256Gcm, Key, Nonce,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use thiserror::Error;

const MAGIC: &[u8; 8] = b"IWDCCv1\0";
const HEADER_LEN: usize = 50;
const TAG_LEN: usize = 16;
const MAX_CIPHERTEXT_LEN: usize = 4096;
const MAIN_FILE: &str = "counter.v1";
const BACKUP_FILE: &str = "counter.v1.bak";

type AesNonce = Nonce<U12>;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("erreur de fichier : {0}")]
    Io(#[from] io::Error),
    #[error("format de sauvegarde invalide : {0}")]
    Format(String),
    #[error("authentification de la sauvegarde impossible")]
    Authentication,
    #[error("échec cryptographique")]
    Crypto,
    #[error("erreur du magasin de clés : {0}")]
    KeyStore(#[from] KeyStoreError),
    #[error("encodage de la sauvegarde impossible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("époque ou séquence de sauvegarde invalide")]
    Sequence,
}

impl StorageError {
    fn is_not_found(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == io::ErrorKind::NotFound)
    }
}

#[derive(Debug)]
pub struct LoadOutcome {
    pub snapshot: Snapshot,
    pub warning: Option<String>,
}

#[derive(Debug)]
pub struct ResetOutcome {
    pub snapshot: Snapshot,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
struct Header {
    version: u16,
    epoch: u128,
    sequence: u64,
    nonce: [u8; 12],
    ciphertext_len: usize,
    aad: [u8; HEADER_LEN],
}

impl Header {
    fn encode(
        snapshot: &Snapshot,
        nonce: &AesNonce,
        ciphertext_len: usize,
    ) -> Result<[u8; HEADER_LEN], StorageError> {
        let ciphertext_len_u32 = u32::try_from(ciphertext_len)
            .map_err(|_| StorageError::Format("charge utile trop grande".into()))?;
        let mut bytes = [0_u8; HEADER_LEN];
        bytes[0..8].copy_from_slice(MAGIC);
        bytes[8..10].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes[10..26].copy_from_slice(&snapshot.epoch.to_le_bytes());
        bytes[26..34].copy_from_slice(&snapshot.sequence.to_le_bytes());
        bytes[34..46].copy_from_slice(nonce.as_slice());
        bytes[46..50].copy_from_slice(&ciphertext_len_u32.to_le_bytes());
        Ok(bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, StorageError> {
        if bytes.len() < HEADER_LEN {
            return Err(StorageError::Format("en-tête tronqué".into()));
        }
        if &bytes[0..8] != MAGIC {
            return Err(StorageError::Format("signature inconnue".into()));
        }
        let version = u16::from_le_bytes(bytes[8..10].try_into().unwrap());
        if version != FORMAT_VERSION {
            return Err(StorageError::Format(format!(
                "version {version} non prise en charge"
            )));
        }
        let epoch = u128::from_le_bytes(bytes[10..26].try_into().unwrap());
        let sequence = u64::from_le_bytes(bytes[26..34].try_into().unwrap());
        let mut nonce = [0_u8; 12];
        nonce.copy_from_slice(&bytes[34..46]);
        let ciphertext_len = u32::from_le_bytes(bytes[46..50].try_into().unwrap()) as usize;
        if !(TAG_LEN..=MAX_CIPHERTEXT_LEN).contains(&ciphertext_len) {
            return Err(StorageError::Format("longueur chiffrée invalide".into()));
        }
        if bytes.len() != HEADER_LEN + ciphertext_len {
            return Err(StorageError::Format(
                "longueur du fichier incohérente".into(),
            ));
        }
        let mut aad = [0_u8; HEADER_LEN];
        aad.copy_from_slice(&bytes[..HEADER_LEN]);
        Ok(Self {
            version,
            epoch,
            sequence,
            nonce,
            ciphertext_len,
            aad,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct CounterPayload {
    version: u16,
    epoch: String,
    sequence: u64,
    total: u64,
}

impl CounterPayload {
    fn from_snapshot(snapshot: &Snapshot) -> Self {
        Self {
            version: FORMAT_VERSION,
            epoch: format!("{:032x}", snapshot.epoch),
            sequence: snapshot.sequence,
            total: snapshot.total,
        }
    }

    fn into_snapshot(self, header: &Header) -> Result<Snapshot, StorageError> {
        if self.version != header.version
            || self.epoch != format!("{:032x}", header.epoch)
            || self.sequence != header.sequence
        {
            return Err(StorageError::Format(
                "en-tête et charge utile discordants".into(),
            ));
        }
        Ok(Snapshot {
            epoch: header.epoch,
            sequence: header.sequence,
            total: self.total,
        })
    }
}

pub struct Storage<K: KeyStore> {
    dir: PathBuf,
    keys: K,
}

impl<K: KeyStore> Storage<K> {
    pub fn new(dir: PathBuf, keys: K) -> Self {
        Self { dir, keys }
    }

    pub fn load_or_create(&self) -> Result<LoadOutcome, StorageError> {
        create_private_dir(&self.dir)?;
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);

        match self.read_snapshot(&main) {
            Ok(snapshot) => Ok(LoadOutcome {
                snapshot,
                warning: None,
            }),
            Err(error) if error.is_not_found() && backup.exists() => self.recover_backup(None),
            Err(error) if error.is_not_found() => self.create_initial(),
            Err(main_error) if backup.exists() => self.recover_backup(Some(main_error)),
            Err(error) => Err(error),
        }
    }

    pub fn read_snapshot(&self, path: &Path) -> Result<Snapshot, StorageError> {
        let bytes = fs::read(path)?;
        let header = Header::decode(&bytes)?;
        let key = self.keys.load(header.epoch)?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key));
        let ciphertext = &bytes[HEADER_LEN..HEADER_LEN + header.ciphertext_len];
        let plaintext = cipher
            .decrypt(
                AesNonce::from_slice(&header.nonce),
                Payload {
                    msg: ciphertext,
                    aad: &header.aad,
                },
            )
            .map_err(|_| StorageError::Authentication)?;
        let payload: CounterPayload = serde_json::from_slice(&plaintext)?;
        payload.into_snapshot(&header)
    }

    pub fn save(&self, next: &Snapshot) -> Result<(), StorageError> {
        if next.sequence == 0 {
            return Err(StorageError::Sequence);
        }
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);

        if main.exists() {
            let current = self.read_snapshot(&main)?;
            if current.epoch != next.epoch || current.sequence >= next.sequence {
                return Err(StorageError::Sequence);
            }
            let previous_bytes = fs::read(&main)?;
            self.atomic_write(&backup, &previous_bytes, &current)?;
        }

        let bytes = self.encode_snapshot(next)?;
        self.atomic_write(&main, &bytes, next)
    }

    pub fn reset(&self, old_epoch: u128) -> Result<ResetOutcome, StorageError> {
        let new_epoch = loop {
            let candidate = generate_epoch();
            if candidate != old_epoch {
                break candidate;
            }
        };
        let new_key = generate_key();
        self.keys.store_new(new_epoch, &new_key)?;
        let snapshot = Snapshot {
            epoch: new_epoch,
            sequence: 1,
            total: 0,
        };

        let write_result = self
            .encode_snapshot(&snapshot)
            .and_then(|bytes| self.atomic_write(&self.dir.join(MAIN_FILE), &bytes, &snapshot));
        if let Err(error) = write_result {
            let main_is_old = self
                .read_snapshot(&self.dir.join(MAIN_FILE))
                .map(|current| current.epoch == old_epoch)
                .unwrap_or(false);
            if main_is_old {
                let _ = self.keys.delete(new_epoch);
            }
            return Err(error);
        }

        let mut warnings = Vec::new();
        match fs::remove_file(self.dir.join(BACKUP_FILE)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => warnings.push(format!("ancienne copie non supprimée : {error}")),
        }
        if let Err(error) = self.keys.delete(old_epoch) {
            warnings.push(format!("ancienne clé non supprimée : {error}"));
        }

        Ok(ResetOutcome {
            snapshot,
            warning: if warnings.is_empty() {
                None
            } else {
                Some(warnings.join(" ; "))
            },
        })
    }

    fn create_initial(&self) -> Result<LoadOutcome, StorageError> {
        let epoch = generate_epoch();
        let key = generate_key();
        self.keys.store_new(epoch, &key)?;
        let snapshot = Snapshot {
            epoch,
            sequence: 1,
            total: 0,
        };
        let result = self
            .encode_snapshot(&snapshot)
            .and_then(|bytes| self.atomic_write(&self.dir.join(MAIN_FILE), &bytes, &snapshot));
        if let Err(error) = result {
            let _ = self.keys.delete(epoch);
            return Err(error);
        }
        Ok(LoadOutcome {
            snapshot,
            warning: None,
        })
    }

    fn recover_backup(
        &self,
        main_error: Option<StorageError>,
    ) -> Result<LoadOutcome, StorageError> {
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);
        let snapshot = self.read_snapshot(&backup)?;
        let backup_bytes = fs::read(&backup)?;
        let warning = match main_error {
            Some(error) => {
                let corrupt = self.dir.join(format!(
                    "counter.v1.corrupt-{epoch:032x}",
                    epoch = generate_epoch()
                ));
                fs::rename(&main, corrupt)?;
                format!("Fichier principal refusé ({error}) ; copie de secours restaurée.")
            }
            None => "Fichier principal absent ; copie de secours restaurée.".to_string(),
        };
        self.atomic_write(&main, &backup_bytes, &snapshot)?;
        Ok(LoadOutcome {
            snapshot,
            warning: Some(warning),
        })
    }

    fn encode_snapshot(&self, snapshot: &Snapshot) -> Result<Vec<u8>, StorageError> {
        let payload = CounterPayload::from_snapshot(snapshot);
        let plaintext = serde_json::to_vec(&payload)?;
        let ciphertext_len = plaintext.len() + TAG_LEN;
        if ciphertext_len > MAX_CIPHERTEXT_LEN {
            return Err(StorageError::Format("charge utile trop grande".into()));
        }
        let key = self.keys.load(snapshot.epoch)?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key));
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let header = Header::encode(snapshot, &nonce, ciphertext_len)?;
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: &plaintext,
                    aad: &header,
                },
            )
            .map_err(|_| StorageError::Crypto)?;
        let mut bytes = Vec::with_capacity(HEADER_LEN + ciphertext.len());
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(&ciphertext);
        Ok(bytes)
    }

    fn atomic_write(
        &self,
        path: &Path,
        bytes: &[u8],
        expected: &Snapshot,
    ) -> Result<(), StorageError> {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("counter");
        let temporary = self.dir.join(format!(
            ".{file_name}.{}.{epoch:032x}.tmp",
            std::process::id(),
            epoch = generate_epoch()
        ));

        let result = (|| {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);

            let verified = self.read_snapshot(&temporary)?;
            if verified != *expected {
                return Err(StorageError::Format(
                    "vérification après écriture discordante".into(),
                ));
            }
            fs::rename(&temporary, path)?;
            sync_directory(&self.dir)?;
            Ok(())
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    #[cfg(test)]
    fn key_store(&self) -> &K {
        &self.keys
    }
}

fn create_private_dir(path: &Path) -> Result<(), io::Error> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)
    }
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), io::Error> {
    use std::fs::File;

    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), io::Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keystore::memory::MemoryKeyStore;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "iwd-clicker-counter-test-{}-{epoch:032x}",
                std::process::id(),
                epoch = generate_epoch()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn storage(dir: &TestDir) -> Storage<MemoryKeyStore> {
        Storage::new(dir.path().to_path_buf(), MemoryKeyStore::default())
    }

    #[test]
    fn round_trip_and_previous_valid_backup() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        let initial = storage.load_or_create().unwrap().snapshot;
        let second = Snapshot {
            epoch: initial.epoch,
            sequence: 2,
            total: 42,
        };
        storage.save(&second).unwrap();
        let third = Snapshot {
            epoch: initial.epoch,
            sequence: 3,
            total: 43,
        };
        storage.save(&third).unwrap();

        assert_eq!(
            storage.read_snapshot(&dir.path().join(MAIN_FILE)).unwrap(),
            third
        );
        assert_eq!(
            storage
                .read_snapshot(&dir.path().join(BACKUP_FILE))
                .unwrap(),
            second
        );
    }

    #[test]
    fn tampering_is_authentication_failure_and_backup_recovers() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        let initial = storage.load_or_create().unwrap().snapshot;
        storage
            .save(&Snapshot {
                epoch: initial.epoch,
                sequence: 2,
                total: 50,
            })
            .unwrap();
        let main = dir.path().join(MAIN_FILE);
        let mut bytes = fs::read(&main).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x80;
        fs::write(&main, bytes).unwrap();

        assert!(matches!(
            storage.read_snapshot(&main),
            Err(StorageError::Authentication)
        ));
        let recovered = storage.load_or_create().unwrap();
        assert!(recovered.warning.is_some());
        assert_eq!(recovered.snapshot, initial);
        assert_eq!(storage.read_snapshot(&main).unwrap(), initial);
    }

    #[test]
    fn tampering_without_backup_blocks_startup() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        storage.load_or_create().unwrap();
        let main = dir.path().join(MAIN_FILE);
        let mut bytes = fs::read(&main).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x40;
        fs::write(&main, bytes).unwrap();

        assert!(storage.load_or_create().is_err());
    }

    #[test]
    fn reset_uses_a_new_epoch_and_deletes_the_old_key() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        let initial = storage.load_or_create().unwrap().snapshot;
        storage
            .save(&Snapshot {
                epoch: initial.epoch,
                sequence: 2,
                total: 99,
            })
            .unwrap();

        let reset = storage.reset(initial.epoch).unwrap();
        assert_eq!(reset.snapshot.total, 0);
        assert_eq!(reset.snapshot.sequence, 1);
        assert_ne!(reset.snapshot.epoch, initial.epoch);
        assert!(!storage.key_store().contains(initial.epoch));
        assert!(storage.key_store().contains(reset.snapshot.epoch));
        assert!(!dir.path().join(BACKUP_FILE).exists());
        assert_eq!(
            storage.read_snapshot(&dir.path().join(MAIN_FILE)).unwrap(),
            reset.snapshot
        );
    }

    #[test]
    fn sequence_regression_is_rejected() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        let initial = storage.load_or_create().unwrap().snapshot;
        let second = Snapshot {
            epoch: initial.epoch,
            sequence: 2,
            total: 10,
        };
        storage.save(&second).unwrap();
        assert!(matches!(storage.save(&second), Err(StorageError::Sequence)));
    }

    #[test]
    fn total_is_not_stored_as_plain_json() {
        let dir = TestDir::new();
        let storage = storage(&dir);
        let initial = storage.load_or_create().unwrap().snapshot;
        storage
            .save(&Snapshot {
                epoch: initial.epoch,
                sequence: 2,
                total: 123_456,
            })
            .unwrap();
        let bytes = fs::read(dir.path().join(MAIN_FILE)).unwrap();
        let plaintext_marker = b"\"total\":123456";
        assert!(!bytes
            .windows(plaintext_marker.len())
            .any(|window| window == plaintext_marker));
    }
}
