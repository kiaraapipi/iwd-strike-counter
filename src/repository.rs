//! Repository V2 chiffré, sans lecture ni migration de la production V1.
//!
//! `state.v2` contient un JSON strict dans une enveloppe AES-256-GCM. Les
//! métadonnées de l'en-tête authentifié sont recoupées avec la charge. Le
//! saver sérialise les écritures hors du callback de capture et hors du verrou
//! du domaine ; l'IHM ne lit jamais directement les fichiers chiffrés.

use crate::{
    core::v2::{
        DomainError, DomainRestore, DomainSnapshot, DomainState, DOMAIN_SCHEMA, FIRST_SEQUENCE,
    },
    keystore::{generate_epoch, generate_key, KeyStore, KeyStoreError},
    rate::{RateTime, BUCKET_SECONDS},
};
use aes_gcm::{
    aead::{consts::U12, Aead, AeadCore, KeyInit, OsRng, Payload},
    Aes256Gcm, Key, Nonce,
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use thiserror::Error;

const MAGIC: &[u8; 8] = b"IWDCCv2\0";
const HEADER_LEN: usize = 66;
const TAG_LEN: usize = 16;
const MAIN_FILE: &str = "state.v2";
const BACKUP_FILE: &str = "state.v2.bak";

/// Limite du texte chiffré, balise GCM comprise, hors en-tête.
pub const MAX_CIPHERTEXT_LEN: usize = 256 * 1_024;
/// Premier octet appartenant à la zone d'alerte des 80 %, arrondi au supérieur.
pub const SIZE_WARNING_THRESHOLD: usize = (MAX_CIPHERTEXT_LEN * 80).div_ceil(100);

type AesNonce = Nonce<U12>;
type RecoveredBackup = (DomainSnapshot, DomainRestore, Vec<u8>);

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("erreur de fichier : {0}")]
    Io(#[from] io::Error),
    #[error("synchronisation du dossier impossible après remplacement : {0}")]
    DirectorySyncAfterRename(io::Error),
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
    #[error("état du domaine invalide : {0}")]
    Domain(#[from] DomainError),
    #[error("époque, génération, révision ou séquence de sauvegarde invalide")]
    Sequence,
    #[error("texte chiffré de {ciphertext_len} octets au-dessus de la limite {limit}")]
    SizeLimitExceeded { ciphertext_len: usize, limit: usize },
    #[error("récupération impossible : {0}")]
    Recovery(String),
}

impl RepositoryError {
    fn is_not_found(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == io::ErrorKind::NotFound)
    }

    /// Après cette erreur, le nouveau fichier de Reset peut déjà avoir remplacé
    /// l'ancien. L'appelant doit conserver le ticket et réessayer au lieu de
    /// demander un rollback qui remettrait le domaine dans une autre époque.
    pub fn reset_may_be_persisted(&self) -> bool {
        matches!(self, Self::DirectorySyncAfterRename(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeStatus {
    Normal,
    Warning,
    Exceeded,
}

pub const fn size_status(ciphertext_len: usize) -> SizeStatus {
    if ciphertext_len > MAX_CIPHERTEXT_LEN {
        SizeStatus::Exceeded
    } else if ciphertext_len >= SIZE_WARNING_THRESHOLD {
        SizeStatus::Warning
    } else {
        SizeStatus::Normal
    }
}

#[derive(Debug)]
pub struct LoadOutcome {
    pub state: DomainState,
    #[allow(dead_code)] // Mesure conservée pour les recettes de persistance LOT6.
    pub ciphertext_len: usize,
    #[allow(dead_code)] // État de taille vérifié par les tests du repository.
    pub size: SizeStatus,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveOutcome {
    pub ciphertext_len: usize,
    pub size: SizeStatus,
}

#[derive(Debug)]
pub struct ResetOutcome {
    pub ciphertext_len: usize,
    pub size: SizeStatus,
    pub warnings: Vec<String>,
}

/// Abstraction utilisée par le saver V2. Les tickets du domaine restent
/// hors du repository : celui-ci ne fait que valider et persister leurs
/// snapshots, puis le domaine confirme ou restaure sa transition.
pub trait StateRepository: Send + 'static {
    fn load_or_create(&self, at: RateTime) -> Result<LoadOutcome, RepositoryError>;
    fn save(&self, snapshot: &DomainSnapshot) -> Result<SaveOutcome, RepositoryError>;
    fn reset(
        &self,
        snapshot: &DomainSnapshot,
        previous_epoch: u128,
    ) -> Result<ResetOutcome, RepositoryError>;

    /// Supprime une clé nouvelle après un rollback, uniquement si le fichier
    /// principal vérifiable n'utilise pas déjà cette époque.
    fn discard_epoch(&self, epoch: u128) -> Result<(), RepositoryError>;
}

pub struct FileStateRepository<K: KeyStore> {
    dir: PathBuf,
    keys: K,
}

impl<K: KeyStore> FileStateRepository<K> {
    pub fn new(dir: PathBuf, keys: K) -> Self {
        Self { dir, keys }
    }

    fn read_snapshot(&self, path: &Path) -> Result<DomainSnapshot, RepositoryError> {
        self.read_snapshot_with_bytes(path)
            .map(|(snapshot, _)| snapshot)
    }

    fn read_snapshot_with_bytes(
        &self,
        path: &Path,
    ) -> Result<(DomainSnapshot, Vec<u8>), RepositoryError> {
        let bytes = read_bytes(path)?;
        let snapshot = self.decode_snapshot(&bytes)?;
        Ok((snapshot, bytes))
    }

    fn read_state(
        &self,
        path: &Path,
        at: RateTime,
    ) -> Result<(DomainRestore, usize), RepositoryError> {
        let (snapshot, bytes) = self.read_snapshot_with_bytes(path)?;
        let restored = DomainState::from_snapshot(snapshot, at)?;
        Ok((restored, bytes.len() - HEADER_LEN))
    }

    fn decode_snapshot(&self, bytes: &[u8]) -> Result<DomainSnapshot, RepositoryError> {
        let header = Header::decode(bytes)?;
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
            .map_err(|_| RepositoryError::Authentication)?;
        let snapshot: DomainSnapshot = serde_json::from_slice(&plaintext)?;
        let payload_epoch = validate_snapshot_metadata(&snapshot)?;
        if snapshot.schema != header.schema
            || payload_epoch != header.epoch
            || snapshot.generation != header.generation
            || snapshot.sequence != header.sequence
            || snapshot.revision != header.revision
        {
            return Err(RepositoryError::Format(
                "en-tête et charge utile discordants".into(),
            ));
        }
        Ok(snapshot)
    }

    fn encode_snapshot(
        &self,
        snapshot: &DomainSnapshot,
    ) -> Result<EncodedSnapshot, RepositoryError> {
        let epoch = validate_snapshot_metadata(snapshot)?;
        let plaintext = serde_json::to_vec(snapshot)?;
        let ciphertext_len = plaintext
            .len()
            .checked_add(TAG_LEN)
            .ok_or_else(|| RepositoryError::Format("charge utile trop grande".into()))?;
        let size = size_status(ciphertext_len);
        if size == SizeStatus::Exceeded {
            return Err(RepositoryError::SizeLimitExceeded {
                ciphertext_len,
                limit: MAX_CIPHERTEXT_LEN,
            });
        }

        let key = self.keys.load(epoch)?;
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
            .map_err(|_| RepositoryError::Crypto)?;
        debug_assert_eq!(ciphertext.len(), ciphertext_len);
        let mut bytes = Vec::with_capacity(HEADER_LEN + ciphertext.len());
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(&ciphertext);
        Ok(EncodedSnapshot {
            bytes,
            ciphertext_len,
            size,
        })
    }

    fn atomic_write(
        &self,
        path: &Path,
        bytes: &[u8],
        expected: &DomainSnapshot,
    ) -> Result<(), RepositoryError> {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("state");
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
                return Err(RepositoryError::Format(
                    "vérification après écriture discordante".into(),
                ));
            }
            fs::rename(&temporary, path)?;
            sync_directory(&self.dir).map_err(RepositoryError::DirectorySyncAfterRename)?;
            Ok(())
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    fn unused_epoch(&self) -> Result<u128, RepositoryError> {
        loop {
            let candidate = generate_epoch();
            match self.keys.load(candidate) {
                Ok(_) => continue,
                Err(KeyStoreError::NotFound(_)) => return Ok(candidate),
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn store_new_key(&self, epoch: u128) -> Result<(), RepositoryError> {
        match self.keys.load(epoch) {
            Ok(_) => {
                return Err(KeyStoreError::Unavailable(
                    "une clé existe déjà pour cette époque".into(),
                )
                .into())
            }
            Err(KeyStoreError::NotFound(_)) => {}
            Err(error) => return Err(error.into()),
        }
        let key = generate_key();
        self.keys.store_new(epoch, &key)?;
        Ok(())
    }

    fn ensure_reset_key(&self, epoch: u128) -> Result<(), RepositoryError> {
        match self.keys.load(epoch) {
            // Une tentative précédente a pu laisser cette clé après un échec.
            // La réutiliser est nécessaire au retry ; ne jamais la remplacer.
            Ok(_) => Ok(()),
            Err(KeyStoreError::NotFound(_)) => self.store_new_key(epoch),
            Err(error) => Err(error.into()),
        }
    }

    fn has_quarantine(&self) -> Result<bool, RepositoryError> {
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("state.v2.corrupt-")
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn create_initial(&self, at: RateTime) -> Result<LoadOutcome, RepositoryError> {
        let epoch = self.unused_epoch()?;
        self.store_new_key(epoch)?;
        let mut state = DomainState::new(epoch);
        let preparation = state.begin_save(at)?.ok_or_else(|| {
            RepositoryError::Format("le premier état doit être à sauvegarder".into())
        })?;
        let snapshot = &preparation.ticket.snapshot;
        let result = self.encode_snapshot(snapshot).and_then(|encoded| {
            self.atomic_write(&self.dir.join(MAIN_FILE), &encoded.bytes, snapshot)?;
            Ok(encoded)
        });

        match result {
            Ok(encoded) => {
                state.complete_save(&preparation.ticket, true)?;
                let mut warnings = Vec::new();
                if encoded.size == SizeStatus::Warning {
                    warnings.push(size_warning(encoded.ciphertext_len));
                }
                Ok(LoadOutcome {
                    state,
                    ciphertext_len: encoded.ciphertext_len,
                    size: encoded.size,
                    warnings,
                })
            }
            Err(error) => {
                // Si le renommage a peut-être abouti malgré une erreur de
                // synchronisation, on conserve la clé plutôt que de rendre le
                // nouveau fichier illisible.
                if !self.dir.join(MAIN_FILE).exists() {
                    let _ = self.keys.delete(epoch);
                }
                Err(error)
            }
        }
    }

    fn recover_backup(
        &self,
        main_error: Option<RepositoryError>,
        at: RateTime,
    ) -> Result<LoadOutcome, RepositoryError> {
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);
        let backup_result: Result<RecoveredBackup, RepositoryError> = (|| {
            let (snapshot, bytes) = self.read_snapshot_with_bytes(&backup)?;
            let restored = DomainState::from_snapshot(snapshot.clone(), at)?;
            Ok((snapshot, restored, bytes))
        })();

        let quarantine = if main_error.is_some() {
            let path = self.dir.join(format!(
                "state.v2.corrupt-{epoch:032x}",
                epoch = generate_epoch()
            ));
            if let Err(error) = fs::rename(&main, &path) {
                return Err(RepositoryError::Recovery(format!(
                    "fichier principal refusé et quarantaine impossible ({error})"
                )));
            }
            Some(path)
        } else {
            None
        };

        let (snapshot, restored, bytes) = match backup_result {
            Ok(recovered) => recovered,
            Err(backup_error) => {
                let main_description = main_error
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "fichier principal absent".into());
                let quarantine_description = quarantine
                    .as_ref()
                    .map(|path| format!(" ; quarantaine : {}", path.display()))
                    .unwrap_or_default();
                return Err(RepositoryError::Recovery(format!(
                    "{main_description} ; copie de secours refusée ({backup_error}){quarantine_description}"
                )));
            }
        };

        let ciphertext_len = bytes.len() - HEADER_LEN;
        let size = size_status(ciphertext_len);
        self.atomic_write(&main, &bytes, &snapshot)?;
        let mut warnings = Vec::new();
        match main_error {
            Some(error) => {
                let path = quarantine
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                warnings.push(format!(
                    "Fichier principal refusé ({error}) ; quarantaine : {path} ; copie de secours restaurée."
                ));
            }
            None => warnings.push("Fichier principal absent ; copie de secours restaurée.".into()),
        }
        trace_rate_pruning(&restored);
        if size == SizeStatus::Warning {
            warnings.push(size_warning(ciphertext_len));
        }
        Ok(LoadOutcome {
            state: restored.state,
            ciphertext_len,
            size,
            warnings,
        })
    }

    fn cleanup_reset(&self, previous_epoch: u128) -> Vec<String> {
        let mut warnings = Vec::new();
        match fs::remove_file(self.dir.join(BACKUP_FILE)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => warnings.push(format!("ancienne copie non supprimée : {error}")),
        }
        match self.keys.delete(previous_epoch) {
            Ok(()) | Err(KeyStoreError::NotFound(_)) => {}
            Err(error) => warnings.push(format!("ancienne clé non supprimée : {error}")),
        }
        warnings
    }

    #[cfg(test)]
    fn key_store(&self) -> &K {
        &self.keys
    }
}

impl<K: KeyStore> StateRepository for FileStateRepository<K> {
    fn load_or_create(&self, at: RateTime) -> Result<LoadOutcome, RepositoryError> {
        create_private_dir(&self.dir)?;
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);

        match self.read_state(&main, at) {
            Ok((restored, ciphertext_len)) => {
                let size = size_status(ciphertext_len);
                let mut warnings = Vec::new();
                trace_rate_pruning(&restored);
                if size == SizeStatus::Warning {
                    warnings.push(size_warning(ciphertext_len));
                }
                if backup.exists() {
                    if let Err(error) = self.read_state(&backup, at) {
                        warnings.push(format!(
                            "Copie de secours refusée ({error}) ; la prochaine sauvegarde la remplacera."
                        ));
                    }
                }
                Ok(LoadOutcome {
                    state: restored.state,
                    ciphertext_len,
                    size,
                    warnings,
                })
            }
            Err(error) if error.is_not_found() && backup.exists() => self.recover_backup(None, at),
            Err(error) if error.is_not_found() => {
                if self.has_quarantine()? {
                    Err(RepositoryError::Recovery(
                        "état zéro refusé : principal absent mais quarantaine présente".into(),
                    ))
                } else {
                    self.create_initial(at)
                }
            }
            Err(error) => self.recover_backup(Some(error), at),
        }
    }

    fn save(&self, snapshot: &DomainSnapshot) -> Result<SaveOutcome, RepositoryError> {
        create_private_dir(&self.dir)?;
        let main = self.dir.join(MAIN_FILE);
        let backup = self.dir.join(BACKUP_FILE);
        validate_snapshot_metadata(snapshot)?;

        let current = match self.read_snapshot_with_bytes(&main) {
            Ok(current) => Some(current),
            Err(error) if error.is_not_found() => None,
            Err(error) => return Err(error),
        };

        if let Some((current_snapshot, current_bytes)) = &current {
            validate_save_sequence(current_snapshot, snapshot)?;
            if current_snapshot == snapshot {
                let ciphertext_len = current_bytes.len() - HEADER_LEN;
                return Ok(SaveOutcome {
                    ciphertext_len,
                    size: size_status(ciphertext_len),
                });
            }
        } else {
            if backup.exists() {
                return Err(RepositoryError::Recovery(
                    "fichier principal absent alors qu'une copie de secours existe".into(),
                ));
            }
            if self.has_quarantine()? {
                return Err(RepositoryError::Recovery(
                    "écriture initiale refusée tant qu'une quarantaine est présente".into(),
                ));
            }
            if snapshot.sequence != FIRST_SEQUENCE {
                return Err(RepositoryError::Sequence);
            }
        }

        // Chiffrement et limite sont contrôlés avant toute écriture : un
        // dépassement préserve donc octet pour octet le principal et le backup.
        let encoded = self.encode_snapshot(snapshot)?;
        if let Some((current_snapshot, current_bytes)) = current {
            self.atomic_write(&backup, &current_bytes, &current_snapshot)?;
        }
        self.atomic_write(&main, &encoded.bytes, snapshot)?;
        Ok(SaveOutcome {
            ciphertext_len: encoded.ciphertext_len,
            size: encoded.size,
        })
    }

    fn reset(
        &self,
        snapshot: &DomainSnapshot,
        previous_epoch: u128,
    ) -> Result<ResetOutcome, RepositoryError> {
        create_private_dir(&self.dir)?;
        let main = self.dir.join(MAIN_FILE);
        let next_epoch = validate_snapshot_metadata(snapshot)?;
        if next_epoch == previous_epoch {
            return Err(RepositoryError::Sequence);
        }
        validate_reset_content(snapshot)?;
        let (current, current_bytes) = self.read_snapshot_with_bytes(&main)?;
        let current_epoch = validate_snapshot_metadata(&current)?;

        // Une nouvelle tentative après une erreur de synchronisation peut
        // découvrir que le Reset est déjà persisté. Ne jamais réécrire la clé.
        if current == *snapshot {
            // Un retry après une erreur de synchronisation doit d'abord rendre
            // le renommage durable avant de supprimer l'ancienne clé ou le backup.
            sync_directory(&self.dir).map_err(RepositoryError::DirectorySyncAfterRename)?;
            let ciphertext_len = current_bytes.len() - HEADER_LEN;
            let warnings = self.cleanup_reset(previous_epoch);
            return Ok(ResetOutcome {
                ciphertext_len,
                size: size_status(ciphertext_len),
                warnings,
            });
        }

        if current_epoch != previous_epoch
            || current.generation.checked_add(1) != Some(snapshot.generation)
            || snapshot.revision <= current.revision
        {
            return Err(RepositoryError::Sequence);
        }

        // En cas d'échec, la nouvelle clé est conservée pour permettre soit la
        // nouvelle tentative du domaine, soit son retrait explicite après
        // rollback via `discard_epoch`.
        self.ensure_reset_key(next_epoch)?;
        let encoded = self.encode_snapshot(snapshot)?;
        self.atomic_write(&main, &encoded.bytes, snapshot)?;
        let warnings = self.cleanup_reset(previous_epoch);
        Ok(ResetOutcome {
            ciphertext_len: encoded.ciphertext_len,
            size: encoded.size,
            warnings,
        })
    }

    fn discard_epoch(&self, epoch: u128) -> Result<(), RepositoryError> {
        let main = self.dir.join(MAIN_FILE);
        match self.read_snapshot(&main) {
            Ok(current) => {
                if validate_snapshot_metadata(&current)? == epoch {
                    return Err(RepositoryError::Recovery(
                        "refus de supprimer la clé de l'époque principale".into(),
                    ));
                }
            }
            Err(error) if error.is_not_found() => {}
            Err(error) => {
                return Err(RepositoryError::Recovery(format!(
                    "impossible de vérifier le fichier principal avant suppression de clé : {error}"
                )))
            }
        }
        self.keys.delete(epoch)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct Header {
    schema: u16,
    epoch: u128,
    generation: u64,
    sequence: u64,
    revision: u64,
    nonce: [u8; 12],
    ciphertext_len: usize,
    aad: [u8; HEADER_LEN],
}

impl Header {
    fn encode(
        snapshot: &DomainSnapshot,
        nonce: &AesNonce,
        ciphertext_len: usize,
    ) -> Result<[u8; HEADER_LEN], RepositoryError> {
        let epoch = validate_snapshot_metadata(snapshot)?;
        let ciphertext_len_u32 = u32::try_from(ciphertext_len)
            .map_err(|_| RepositoryError::Format("charge utile trop grande".into()))?;
        let mut bytes = [0_u8; HEADER_LEN];
        bytes[0..8].copy_from_slice(MAGIC);
        bytes[8..10].copy_from_slice(&snapshot.schema.to_le_bytes());
        bytes[10..26].copy_from_slice(&epoch.to_le_bytes());
        bytes[26..34].copy_from_slice(&snapshot.generation.to_le_bytes());
        bytes[34..42].copy_from_slice(&snapshot.sequence.to_le_bytes());
        bytes[42..50].copy_from_slice(&snapshot.revision.to_le_bytes());
        bytes[50..62].copy_from_slice(nonce.as_slice());
        bytes[62..66].copy_from_slice(&ciphertext_len_u32.to_le_bytes());
        Ok(bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, RepositoryError> {
        if bytes.len() < HEADER_LEN {
            return Err(RepositoryError::Format("en-tête tronqué".into()));
        }
        if &bytes[0..8] != MAGIC {
            return Err(RepositoryError::Format("signature inconnue".into()));
        }
        let schema = u16::from_le_bytes(bytes[8..10].try_into().unwrap());
        if schema != DOMAIN_SCHEMA {
            return Err(RepositoryError::Format(format!(
                "version {schema} non prise en charge"
            )));
        }
        let epoch = u128::from_le_bytes(bytes[10..26].try_into().unwrap());
        if epoch == 0 {
            return Err(RepositoryError::Format("époque nulle".into()));
        }
        let generation = u64::from_le_bytes(bytes[26..34].try_into().unwrap());
        let sequence = u64::from_le_bytes(bytes[34..42].try_into().unwrap());
        let revision = u64::from_le_bytes(bytes[42..50].try_into().unwrap());
        let mut nonce = [0_u8; 12];
        nonce.copy_from_slice(&bytes[50..62]);
        let ciphertext_len = u32::from_le_bytes(bytes[62..66].try_into().unwrap()) as usize;
        if !(TAG_LEN..=MAX_CIPHERTEXT_LEN).contains(&ciphertext_len) {
            return Err(RepositoryError::Format("longueur chiffrée invalide".into()));
        }
        if bytes.len() != HEADER_LEN + ciphertext_len {
            return Err(RepositoryError::Format(
                "longueur du fichier incohérente".into(),
            ));
        }
        let mut aad = [0_u8; HEADER_LEN];
        aad.copy_from_slice(&bytes[..HEADER_LEN]);
        Ok(Self {
            schema,
            epoch,
            generation,
            sequence,
            revision,
            nonce,
            ciphertext_len,
            aad,
        })
    }
}

#[derive(Debug)]
struct EncodedSnapshot {
    bytes: Vec<u8>,
    ciphertext_len: usize,
    size: SizeStatus,
}

fn validate_snapshot_metadata(snapshot: &DomainSnapshot) -> Result<u128, RepositoryError> {
    if snapshot.schema != DOMAIN_SCHEMA {
        return Err(RepositoryError::Format(format!(
            "schéma {} non pris en charge",
            snapshot.schema
        )));
    }
    if snapshot.sequence == 0 {
        return Err(RepositoryError::Format(
            "la séquence persistée doit commencer à 1".into(),
        ));
    }
    parse_epoch(&snapshot.epoch)
}

fn parse_epoch(epoch: &str) -> Result<u128, RepositoryError> {
    if epoch.len() != 32 || !epoch.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(RepositoryError::Format(
            "l'époque doit contenir 32 chiffres hexadécimaux".into(),
        ));
    }
    let parsed = u128::from_str_radix(epoch, 16)
        .map_err(|_| RepositoryError::Format("époque hexadécimale invalide".into()))?;
    if parsed == 0 {
        return Err(RepositoryError::Format("époque nulle".into()));
    }
    if epoch.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Err(RepositoryError::Format(
            "l'époque hexadécimale n'est pas canonique".into(),
        ));
    }
    Ok(parsed)
}

fn validate_save_sequence(
    current: &DomainSnapshot,
    next: &DomainSnapshot,
) -> Result<(), RepositoryError> {
    let current_epoch = parse_epoch(&current.epoch)?;
    let next_epoch = parse_epoch(&next.epoch)?;
    // Après un échec d'écriture, une nouvelle séquence peut porter la même
    // révision et le même contenu visible. Elle ne doit jamais en changer le
    // contenu sans incrémenter la révision.
    let same_revision_with_new_content = current.revision == next.revision
        && current.sequence != next.sequence
        && (current.counters != next.counters
            || current.inventory != next.inventory
            || current.rate != next.rate);
    if current_epoch != next_epoch
        || current.generation != next.generation
        || current.sequence > next.sequence
        || current.revision > next.revision
        || (current.sequence == next.sequence && current != next)
        || same_revision_with_new_content
    {
        return Err(RepositoryError::Sequence);
    }
    Ok(())
}

fn validate_reset_content(snapshot: &DomainSnapshot) -> Result<(), RepositoryError> {
    if snapshot.sequence != FIRST_SEQUENCE
        || snapshot.counters.real != 0
        || snapshot.counters.virtual_clicks != 0
        || !snapshot.inventory.definitions.is_empty()
        || !snapshot.inventory.items.is_empty()
        || snapshot.rate.bucket_seconds != BUCKET_SECONDS
        || !snapshot.rate.buckets.is_empty()
    {
        return Err(RepositoryError::Format(
            "le snapshot de Reset doit être vide et porter la séquence 1".into(),
        ));
    }
    Ok(())
}

fn trace_rate_pruning(restored: &DomainRestore) {
    if restored.expired_buckets > 0 {
        // Diagnostic console uniquement : ce fonctionnement normal ne doit pas
        // remplacer le compteur par une alerte dans l'interface.
        eprintln!(
            "iWD Strike Counter : {} case(s) du taux élaguée(s) au chargement.",
            restored.expired_buckets
        );
    }
}

fn size_warning(ciphertext_len: usize) -> String {
    format!(
        "Sauvegarde à {} octets : seuil d'alerte de {} octets atteint (limite {}).",
        ciphertext_len, SIZE_WARNING_THRESHOLD, MAX_CIPHERTEXT_LEN
    )
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, RepositoryError> {
    let length = fs::metadata(path)?.len();
    let minimum = (HEADER_LEN + TAG_LEN) as u64;
    let maximum = (HEADER_LEN + MAX_CIPHERTEXT_LEN) as u64;
    if !(minimum..=maximum).contains(&length) {
        return Err(RepositoryError::Format(format!(
            "taille de fichier invalide : {length} octets"
        )));
    }
    Ok(fs::read(path)?)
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
    use crate::{
        core::v2::ResetCompletion,
        inventory::{ItemCategory, ItemDefinition, ItemKind},
        keystore::memory::MemoryKeyStore,
    };
    use std::sync::{Arc, Mutex};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "iwd-clicker-counter-repository-test-{}-{epoch:032x}",
                std::process::id(),
                epoch = generate_epoch()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn main(&self) -> PathBuf {
            self.0.join(MAIN_FILE)
        }

        fn backup(&self) -> PathBuf {
            self.0.join(BACKUP_FILE)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(monotonic_seconds: u64) -> RateTime {
        RateTime::new(monotonic_seconds, monotonic_seconds as i64)
    }

    fn different_epoch(epoch: u128) -> u128 {
        epoch.wrapping_add(1).max(1)
    }

    fn repository(dir: &TestDir) -> FileStateRepository<MemoryKeyStore> {
        FileStateRepository::new(dir.path().to_path_buf(), MemoryKeyStore::default())
    }

    fn save_next<R: StateRepository>(
        repository: &R,
        state: &mut DomainState,
        at: RateTime,
    ) -> SaveOutcome {
        let preparation = state.begin_save(at).unwrap().unwrap();
        let outcome = repository.save(&preparation.ticket.snapshot).unwrap();
        state.complete_save(&preparation.ticket, true).unwrap();
        outcome
    }

    fn generic_definition(definition_id: &str, name_len: usize) -> ItemDefinition {
        ItemDefinition {
            definition_id: definition_id.to_string(),
            category: ItemCategory::Object,
            name: "x".repeat(name_len),
            unique: false,
            kind: ItemKind::Generic,
        }
    }

    struct FailingLoadKeyStore {
        inner: MemoryKeyStore,
        fail_load: Arc<Mutex<Option<u128>>>,
    }

    impl KeyStore for FailingLoadKeyStore {
        fn load(&self, epoch: u128) -> Result<[u8; 32], KeyStoreError> {
            if *self.fail_load.lock().unwrap() == Some(epoch) && self.inner.contains(epoch) {
                return Err(KeyStoreError::Unavailable(
                    "échec de lecture injecté".into(),
                ));
            }
            self.inner.load(epoch)
        }

        fn store_new(&self, epoch: u128, key: &[u8; 32]) -> Result<(), KeyStoreError> {
            self.inner.store_new(epoch, key)
        }

        fn delete(&self, epoch: u128) -> Result<(), KeyStoreError> {
            self.inner.delete(epoch)
        }
    }

    fn failing_repository(
        dir: &TestDir,
        fail_load: Arc<Mutex<Option<u128>>>,
    ) -> FileStateRepository<FailingLoadKeyStore> {
        FileStateRepository::new(
            dir.path().to_path_buf(),
            FailingLoadKeyStore {
                inner: MemoryKeyStore::default(),
                fail_load,
            },
        )
    }

    #[test]
    fn round_trip_uses_fresh_nonces_and_previous_valid_backup() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let loaded = repository.load_or_create(at(0)).unwrap();
        let mut state = loaded.state;
        assert_eq!(state.metadata().sequence, FIRST_SEQUENCE);

        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        let first_main = fs::read(dir.main()).unwrap();
        state.click(at(1)).unwrap();
        save_next(&repository, &mut state, at(1));
        let second_main = fs::read(dir.main()).unwrap();

        assert_ne!(&first_main[50..62], &second_main[50..62]);
        assert_eq!(repository.read_snapshot(&dir.backup()).unwrap().sequence, 2);
        let persisted = repository.read_snapshot(&dir.main()).unwrap();
        assert_eq!(persisted.sequence, 3);
        assert_eq!(persisted.counters.real, 2);
        let plaintext_marker = b"\"real\":2";
        assert!(!second_main
            .windows(plaintext_marker.len())
            .any(|window| window == plaintext_marker));

        let reloaded = repository.load_or_create(at(2)).unwrap();
        assert_eq!(reloaded.state.counters().real, 2);
        assert_eq!(reloaded.state.metadata().sequence, 3);
        assert!(!reloaded.state.is_dirty());
    }

    #[test]
    fn routine_rate_pruning_creates_no_load_warning() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));

        let reloaded = repository.load_or_create(at(3_600)).unwrap();
        assert_eq!(reloaded.state.counters().real, 1);
        assert_eq!(reloaded.state.clicks_per_hour(), 0);
        assert!(reloaded.state.is_dirty());
        assert!(
            reloaded.warnings.is_empty(),
            "alerte inattendue : {:?}",
            reloaded.warnings
        );
    }

    #[test]
    fn tampering_is_authenticated_and_backup_recovery_quarantines_main() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        state.click(at(1)).unwrap();
        save_next(&repository, &mut state, at(1));
        let backup_bytes = fs::read(dir.backup()).unwrap();

        let mut altered = fs::read(dir.main()).unwrap();
        let last = altered.len() - 1;
        altered[last] ^= 0x80;
        fs::write(dir.main(), altered).unwrap();
        assert!(matches!(
            repository.read_snapshot(&dir.main()),
            Err(RepositoryError::Authentication)
        ));

        let recovered = repository.load_or_create(at(3)).unwrap();
        assert_eq!(recovered.state.metadata().sequence, 2);
        assert_eq!(recovered.state.counters().real, 1);
        assert!(recovered
            .warnings
            .iter()
            .any(|warning| warning.contains("quarantaine")));
        assert_eq!(fs::read(dir.main()).unwrap(), backup_bytes);
        let quarantined = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("state.v2.corrupt-")
            });
        assert!(quarantined);
    }

    #[test]
    fn truncation_and_unknown_version_are_rejected_without_silent_reset() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let initial = repository.load_or_create(at(0)).unwrap().state.snapshot();
        let original = fs::read(dir.main()).unwrap();

        let mut truncated = original.clone();
        truncated.pop();
        fs::write(dir.main(), truncated).unwrap();
        assert!(matches!(
            repository.read_snapshot(&dir.main()),
            Err(RepositoryError::Format(_))
        ));
        assert!(matches!(
            repository.load_or_create(at(1)),
            Err(RepositoryError::Recovery(_))
        ));
        // La quarantaine empêche un second démarrage de créer silencieusement
        // un état à zéro lorsque aucune copie de secours valide n'existe.
        assert!(matches!(
            repository.load_or_create(at(2)),
            Err(RepositoryError::Recovery(_))
        ));
        assert!(matches!(
            repository.save(&initial),
            Err(RepositoryError::Recovery(_))
        ));
        assert!(!dir.main().exists());

        fs::write(dir.main(), &original).unwrap();
        let mut wrong_version = original;
        wrong_version[8..10].copy_from_slice(&3_u16.to_le_bytes());
        fs::write(dir.main(), wrong_version).unwrap();
        assert!(matches!(
            repository.read_snapshot(&dir.main()),
            Err(RepositoryError::Format(_))
        ));
    }

    #[test]
    fn a_wrong_key_cannot_decrypt_the_snapshot() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let epoch = repository
            .load_or_create(at(0))
            .unwrap()
            .state
            .metadata()
            .epoch;
        let wrong_keys = MemoryKeyStore::default();
        wrong_keys.store_new(epoch, &[0x55; 32]).unwrap();
        let wrong = FileStateRepository::new(dir.path().to_path_buf(), wrong_keys);

        assert!(matches!(
            wrong.read_snapshot(&dir.main()),
            Err(RepositoryError::Authentication)
        ));
    }

    #[test]
    fn size_thresholds_are_exact() {
        assert_eq!(size_status(SIZE_WARNING_THRESHOLD - 1), SizeStatus::Normal);
        assert_eq!(size_status(SIZE_WARNING_THRESHOLD), SizeStatus::Warning);
        assert_eq!(size_status(MAX_CIPHERTEXT_LEN), SizeStatus::Warning);
        assert_eq!(size_status(MAX_CIPHERTEXT_LEN + 1), SizeStatus::Exceeded);
    }

    #[test]
    fn size_limit_preserves_valid_files_and_never_blocks_counting() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));

        state
            .acquire_object(
                generic_definition("object:warning", SIZE_WARNING_THRESHOLD),
                "instance:warning".to_string(),
                1,
            )
            .unwrap();
        let warning = save_next(&repository, &mut state, at(1));
        assert_eq!(warning.size, SizeStatus::Warning);
        assert!(warning.ciphertext_len >= SIZE_WARNING_THRESHOLD);
        assert!(warning.ciphertext_len <= MAX_CIPHERTEXT_LEN);
        let loaded = repository.load_or_create(at(1)).unwrap();
        assert_eq!(loaded.size, SizeStatus::Warning);
        assert!(loaded
            .warnings
            .iter()
            .any(|warning| warning.contains("seuil")));

        let main_before = fs::read(dir.main()).unwrap();
        let backup_before = fs::read(dir.backup()).unwrap();
        state
            .acquire_object(
                generic_definition("object:limit", MAX_CIPHERTEXT_LEN),
                "instance:limit".to_string(),
                1,
            )
            .unwrap();
        let preparation = state.begin_save(at(2)).unwrap().unwrap();
        assert!(matches!(
            repository.save(&preparation.ticket.snapshot),
            Err(RepositoryError::SizeLimitExceeded { .. })
        ));
        state.complete_save(&preparation.ticket, false).unwrap();

        assert_eq!(fs::read(dir.main()).unwrap(), main_before);
        assert_eq!(fs::read(dir.backup()).unwrap(), backup_before);
        let click = state.click(at(3)).unwrap();
        assert_eq!(click.real, 2);
        assert_eq!(click.virtual_clicks, 2);
        assert!(state.is_dirty());
        assert_eq!(fs::read(dir.main()).unwrap(), main_before);
        assert_eq!(fs::read(dir.backup()).unwrap(), backup_before);
    }

    #[test]
    fn sequence_regression_is_rejected_and_identical_retry_is_idempotent() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        let initial = state.snapshot();
        state.click(at(0)).unwrap();
        let preparation = state.begin_save(at(0)).unwrap().unwrap();
        let second = preparation.ticket.snapshot.clone();
        repository.save(&second).unwrap();
        state.complete_save(&preparation.ticket, true).unwrap();
        let main_before = fs::read(dir.main()).unwrap();

        repository.save(&second).unwrap();
        assert_eq!(fs::read(dir.main()).unwrap(), main_before);

        let mut same_sequence = second.clone();
        same_sequence.counters.virtual_clicks += 1;
        assert!(matches!(
            repository.save(&same_sequence),
            Err(RepositoryError::Sequence)
        ));

        let mut same_revision = second.clone();
        same_revision.sequence += 1;
        same_revision.counters.virtual_clicks += 1;
        assert!(matches!(
            repository.save(&same_revision),
            Err(RepositoryError::Sequence)
        ));
        assert!(matches!(
            repository.save(&initial),
            Err(RepositoryError::Sequence)
        ));

        // Un retry après échec peut avancer la séquence sans nouvelle mutation.
        let mut sequence_only = second;
        sequence_only.sequence += 1;
        repository.save(&sequence_only).unwrap();
        let persisted = repository.read_snapshot(&dir.main()).unwrap();
        assert_eq!(persisted.sequence, 3);
        assert_eq!(persisted.counters, sequence_only.counters);
        assert_eq!(persisted.revision, sequence_only.revision);
        assert_eq!(repository.read_snapshot(&dir.backup()).unwrap().sequence, 2);
    }

    #[test]
    fn corrupt_backup_warns_and_the_next_save_repairs_it() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        state.click(at(1)).unwrap();
        save_next(&repository, &mut state, at(1));

        let mut altered = fs::read(dir.backup()).unwrap();
        let last = altered.len() - 1;
        altered[last] ^= 0x40;
        fs::write(dir.backup(), altered).unwrap();
        let loaded = repository.load_or_create(at(2)).unwrap();
        assert_eq!(loaded.state.metadata().sequence, 3);
        assert!(loaded
            .warnings
            .iter()
            .any(|warning| warning.contains("Copie de secours refusée")));

        let mut state = loaded.state;
        state.click(at(2)).unwrap();
        save_next(&repository, &mut state, at(2));
        assert_eq!(repository.read_snapshot(&dir.backup()).unwrap().sequence, 3);
    }

    #[test]
    fn corrupt_backup_without_main_never_creates_a_silent_zero_state() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        fs::remove_file(dir.main()).unwrap();
        let mut altered = fs::read(dir.backup()).unwrap();
        let last = altered.len() - 1;
        altered[last] ^= 0x20;
        fs::write(dir.backup(), altered).unwrap();

        assert!(matches!(
            repository.load_or_create(at(1)),
            Err(RepositoryError::Recovery(_))
        ));
        assert!(matches!(
            repository.load_or_create(at(2)),
            Err(RepositoryError::Recovery(_))
        ));
        assert!(!dir.main().exists());
        assert!(dir.backup().exists());
    }

    #[test]
    fn v1_files_are_ignored_and_preserved() {
        let dir = TestDir::new();
        let v1 = dir.path().join("counter.v1");
        let v1_backup = dir.path().join("counter.v1.bak");
        fs::write(&v1, b"sentinelle-v1").unwrap();
        fs::write(&v1_backup, b"sentinelle-backup-v1").unwrap();
        let repository = repository(&dir);

        let loaded = repository.load_or_create(at(0)).unwrap();
        assert_eq!(loaded.state.counters().real, 0);
        assert_eq!(loaded.state.counters().virtual_clicks, 0);
        assert_eq!(loaded.state.metadata().sequence, FIRST_SEQUENCE);
        assert_eq!(fs::read(&v1).unwrap(), b"sentinelle-v1".to_vec());
        assert_eq!(
            fs::read(&v1_backup).unwrap(),
            b"sentinelle-backup-v1".to_vec()
        );

        let mut state = loaded.state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        let reloaded = repository.load_or_create(at(1)).unwrap();
        assert_eq!(reloaded.state.counters().real, 1);
        assert_eq!(fs::read(&v1).unwrap(), b"sentinelle-v1".to_vec());
        assert_eq!(
            fs::read(&v1_backup).unwrap(),
            b"sentinelle-backup-v1".to_vec()
        );
    }

    #[test]
    fn post_rename_sync_error_requires_reset_retry() {
        let uncertain = RepositoryError::DirectorySyncAfterRename(io::Error::other("test"));
        assert!(uncertain.reset_may_be_persisted());
        assert!(!RepositoryError::Sequence.reset_may_be_persisted());
    }

    #[test]
    fn qualification_save_restart_reset_and_click_cycles() {
        let dir = TestDir::new();
        let repo = repository(&dir);
        let mut state = repo.load_or_create(at(0)).unwrap().state;
        for cycle in 1..=8 {
            let now = at(cycle);
            for _ in 0..32 {
                state.click(now).unwrap();
            }
            save_next(&repo, &mut state, now);
            let total = state.counters().real;
            state = repo.load_or_create(now).unwrap().state;
            assert_eq!(state.counters().real, total);
            let old = state.metadata().epoch;
            let next = different_epoch(old);
            let ticket = state.begin_reset(next, now).unwrap();
            state.click(now).unwrap();
            repo.reset(&ticket.snapshot, old).unwrap();
            let done = state.complete_reset(&ticket, true).unwrap();
            assert_eq!(done, ResetCompletion::Persisted);
            save_next(&repo, &mut state, now);
            state = repo.load_or_create(now).unwrap().state;
            assert_eq!(state.metadata().epoch, next);
            assert_eq!(state.counters().real, 1);
            assert!(!repo.key_store().contains(old));
        }
    }

    #[test]
    fn reset_persists_a_new_epoch_and_cleans_the_old_key() {
        let dir = TestDir::new();
        let repository = repository(&dir);
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        let previous_epoch = state.metadata().epoch;
        let previous_generation = state.metadata().generation;
        let new_epoch = different_epoch(previous_epoch);
        let ticket = state.begin_reset(new_epoch, at(1)).unwrap();

        repository.reset(&ticket.snapshot, previous_epoch).unwrap();
        assert_eq!(
            state.complete_reset(&ticket, true).unwrap(),
            ResetCompletion::Persisted
        );
        assert!(!repository.key_store().contains(previous_epoch));
        assert!(repository.key_store().contains(new_epoch));
        assert!(!dir.backup().exists());
        let persisted = repository.read_snapshot(&dir.main()).unwrap();
        assert_eq!(persisted.epoch, format!("{new_epoch:032x}"));
        assert_eq!(persisted.generation, previous_generation + 1);
        assert_eq!(persisted.sequence, FIRST_SEQUENCE);
        assert_eq!(persisted.counters.real, 0);
        assert!(persisted.inventory.items.is_empty());
        assert!(persisted.rate.buckets.is_empty());

        let main_before = fs::read(dir.main()).unwrap();
        repository.reset(&ticket.snapshot, previous_epoch).unwrap();
        assert_eq!(fs::read(dir.main()).unwrap(), main_before);
        assert!(matches!(
            repository.discard_epoch(new_epoch),
            Err(RepositoryError::Recovery(_))
        ));
        assert!(repository.key_store().contains(new_epoch));
    }

    #[test]
    fn failed_reset_rolls_back_and_can_discard_the_unused_new_key() {
        let dir = TestDir::new();
        let fail_load = Arc::new(Mutex::new(None));
        let repository = failing_repository(&dir, Arc::clone(&fail_load));
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        state.click(at(0)).unwrap();
        save_next(&repository, &mut state, at(0));
        let previous_epoch = state.metadata().epoch;
        let new_epoch = different_epoch(previous_epoch);
        let ticket = state.begin_reset(new_epoch, at(1)).unwrap();
        let main_before = fs::read(dir.main()).unwrap();
        let backup_before = fs::read(dir.backup()).unwrap();
        *fail_load.lock().unwrap() = Some(new_epoch);

        assert!(matches!(
            repository.reset(&ticket.snapshot, previous_epoch),
            Err(RepositoryError::KeyStore(_))
        ));
        assert_eq!(
            state.complete_reset(&ticket, false).unwrap(),
            ResetCompletion::RolledBack
        );
        assert_eq!(state.metadata().epoch, previous_epoch);
        assert_eq!(fs::read(dir.main()).unwrap(), main_before);
        assert_eq!(fs::read(dir.backup()).unwrap(), backup_before);
        assert!(repository.key_store().inner.contains(new_epoch));

        *fail_load.lock().unwrap() = None;
        repository.discard_epoch(new_epoch).unwrap();
        assert!(!repository.key_store().inner.contains(new_epoch));
        assert!(repository.key_store().inner.contains(previous_epoch));
    }

    #[test]
    fn failed_reset_with_a_click_retries_the_same_ticket() {
        let dir = TestDir::new();
        let fail_load = Arc::new(Mutex::new(None));
        let repository = failing_repository(&dir, Arc::clone(&fail_load));
        let mut state = repository.load_or_create(at(0)).unwrap().state;
        let previous_epoch = state.metadata().epoch;
        let new_epoch = different_epoch(previous_epoch);
        let ticket = state.begin_reset(new_epoch, at(0)).unwrap();
        state.click(at(1)).unwrap();
        *fail_load.lock().unwrap() = Some(new_epoch);

        assert!(repository.reset(&ticket.snapshot, previous_epoch).is_err());
        assert_eq!(
            state.complete_reset(&ticket, false).unwrap(),
            ResetCompletion::RetryRequired
        );
        assert_eq!(state.metadata().epoch, new_epoch);
        assert_eq!(state.counters().real, 1);

        *fail_load.lock().unwrap() = None;
        repository.reset(&ticket.snapshot, previous_epoch).unwrap();
        assert_eq!(
            state.complete_reset(&ticket, true).unwrap(),
            ResetCompletion::Persisted
        );
        assert!(state.is_dirty());
        save_next(&repository, &mut state, at(2));
        let persisted = repository.read_snapshot(&dir.main()).unwrap();
        assert_eq!(persisted.sequence, 2);
        assert_eq!(persisted.counters.real, 1);
        assert_eq!(persisted.generation, 1);
    }
}
