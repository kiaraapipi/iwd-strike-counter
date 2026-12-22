use keyring::{Entry, Error as KeyringError};
use rand::{rngs::OsRng, RngCore};
use thiserror::Error;

const SERVICE_NAME: &str = "fr.iwd.clicker-counter";

#[derive(Debug, Error)]
pub enum KeyStoreError {
    #[error("magasin de secrets indisponible : {0}")]
    Unavailable(String),
    #[error("aucune clé pour l’époque {0:032x}")]
    NotFound(u128),
    #[error("longueur de clé invalide : {0} octets au lieu de 32")]
    InvalidKeyLength(usize),
}

pub trait KeyStore: Send + 'static {
    fn load(&self, epoch: u128) -> Result<[u8; 32], KeyStoreError>;
    fn store_new(&self, epoch: u128, key: &[u8; 32]) -> Result<(), KeyStoreError>;
    fn delete(&self, epoch: u128) -> Result<(), KeyStoreError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemKeyStore;

impl SystemKeyStore {
    fn entry(epoch: u128) -> Result<Entry, KeyStoreError> {
        Entry::new(SERVICE_NAME, &format!("epoch-{epoch:032x}"))
            .map_err(|error| KeyStoreError::Unavailable(error.to_string()))
    }

    fn map_error(epoch: u128, error: KeyringError) -> KeyStoreError {
        match error {
            KeyringError::NoEntry => KeyStoreError::NotFound(epoch),
            other => KeyStoreError::Unavailable(other.to_string()),
        }
    }
}

impl KeyStore for SystemKeyStore {
    fn load(&self, epoch: u128) -> Result<[u8; 32], KeyStoreError> {
        let secret = Self::entry(epoch)?
            .get_secret()
            .map_err(|error| Self::map_error(epoch, error))?;
        secret
            .try_into()
            .map_err(|vector: Vec<u8>| KeyStoreError::InvalidKeyLength(vector.len()))
    }

    fn store_new(&self, epoch: u128, key: &[u8; 32]) -> Result<(), KeyStoreError> {
        Self::entry(epoch)?
            .set_secret(key)
            .map_err(|error| Self::map_error(epoch, error))
    }

    fn delete(&self, epoch: u128) -> Result<(), KeyStoreError> {
        Self::entry(epoch)?
            .delete_credential()
            .map_err(|error| Self::map_error(epoch, error))
    }
}

pub fn generate_key() -> [u8; 32] {
    let mut key = [0_u8; 32];
    OsRng.fill_bytes(&mut key);
    key
}

pub fn generate_epoch() -> u128 {
    loop {
        let mut bytes = [0_u8; 16];
        OsRng.fill_bytes(&mut bytes);
        let epoch = u128::from_le_bytes(bytes);
        if epoch != 0 {
            return epoch;
        }
    }
}

#[cfg(test)]
pub mod memory {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct MemoryKeyStore {
        keys: Mutex<HashMap<u128, [u8; 32]>>,
    }

    impl MemoryKeyStore {
        pub fn contains(&self, epoch: u128) -> bool {
            self.keys.lock().unwrap().contains_key(&epoch)
        }
    }

    impl KeyStore for MemoryKeyStore {
        fn load(&self, epoch: u128) -> Result<[u8; 32], KeyStoreError> {
            self.keys
                .lock()
                .unwrap()
                .get(&epoch)
                .copied()
                .ok_or(KeyStoreError::NotFound(epoch))
        }

        fn store_new(&self, epoch: u128, key: &[u8; 32]) -> Result<(), KeyStoreError> {
            self.keys.lock().unwrap().insert(epoch, *key);
            Ok(())
        }

        fn delete(&self, epoch: u128) -> Result<(), KeyStoreError> {
            self.keys
                .lock()
                .unwrap()
                .remove(&epoch)
                .map(|_| ())
                .ok_or(KeyStoreError::NotFound(epoch))
        }
    }
}
