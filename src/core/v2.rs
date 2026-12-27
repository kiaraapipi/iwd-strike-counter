//! Domaine V2 autonome, sans conversion d'un état V1.
//!
//! Cette machine d'état ne fait aucune entrée/sortie. Le callback de capture
//! verrouille l'état, applique un clic et libère le verrou sans sérialisation,
//! chiffrement ou attente disque. `saver.rs` persiste les tickets hors de ce
//! verrou et `runtime.rs` publie une projection réseau sans compteur réel.
//!
//! `sequence` est le numéro du snapshot persisté. `revision` ordonne les
//! mutations visibles dans une époque/génération. Les tickets de sauvegarde et
//! de Reset portent ces deux valeurs pour refuser les achèvements périmés.

use super::{Badge, BadgeRarity, BADGES};
use crate::{
    inventory::{
        Inventory, InventoryError, InventorySection, InventorySnapshot, ItemCategory,
        ItemDefinition, ItemKind, ItemOrigin,
    },
    rate::{Rate, RateError, RateSnapshot, RateTime},
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DOMAIN_SCHEMA: u16 = 2;
pub const FIRST_SEQUENCE: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counters {
    pub real: u64,
    #[serde(rename = "virtual")]
    pub virtual_clicks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainSnapshot {
    pub schema: u16,
    pub epoch: String,
    pub generation: u64,
    pub sequence: u64,
    pub revision: u64,
    pub counters: Counters,
    pub inventory: InventorySnapshot,
    pub rate: RateSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomainMetadata {
    pub epoch: u128,
    pub generation: u64,
    #[allow(dead_code)] // Séquence vérifiée par les tests de tickets et de restauration.
    pub sequence: u64,
    pub revision: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    #[error("le compteur réel a atteint sa limite")]
    RealOverflow,
    #[error("le compteur virtuel a atteint sa limite")]
    VirtualOverflow,
    #[error("le compteur virtuel ne peut pas devenir négatif")]
    VirtualUnderflow,
    #[error("la révision a atteint sa limite")]
    RevisionOverflow,
    #[error("la génération a atteint sa limite")]
    GenerationOverflow,
    #[error("la séquence de snapshot a atteint sa limite")]
    SequenceOverflow,
    #[error("instantané du domaine invalide : {0}")]
    InvalidSnapshot(&'static str),
    #[error("la nouvelle époque doit être différente de l'ancienne")]
    SameEpoch,
    #[error("l'événement ou le ticket appartient à un état périmé")]
    StaleEvent,
    #[error("une sauvegarde est déjà en cours")]
    SaveInFlight,
    #[error("un Reset est déjà en cours")]
    ResetInFlight,
    #[error("aucune sauvegarde n'est en cours")]
    NoSaveInFlight,
    #[error("aucun Reset n'est en cours")]
    NoResetInFlight,
    #[error("confirmation invalide : attendu {expected}, total vivant {actual}")]
    ConfirmationMismatch { expected: u64, actual: u64 },
    #[error(transparent)]
    Rate(#[from] RateError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainEvent {
    #[allow(dead_code)] // Compteurs de l'événement vérifiés par les tests du domaine.
    Click { real: u64, virtual_clicks: u64 },
    #[allow(dead_code)] // Trace complète conservée pour les recettes d'administration.
    AdminAdjusted {
        delta: i128,
        previous_virtual: u64,
        virtual_clicks: u64,
    },
    #[allow(dead_code)] // Identité complète conservée pour les recettes d'inventaire.
    BadgeAcquired {
        badge_index: usize,
        rank: u8,
        definition_id: String,
        instance_id: String,
        acquired_sequence: u64,
    },
    /// Seul le plus haut nouveau badge produit cet événement sonore.
    BadgeSound {
        badge_index: usize,
        #[allow(dead_code)] // Rang conservé dans l'événement de diagnostic.
        rank: u8,
        rarity: BadgeRarity,
    },
    #[allow(dead_code)] // Événement du socle générique sans commande IHM V3.
    ObjectAcquired {
        definition_id: String,
        instance_id: String,
        acquired_sequence: u64,
        quantity: u32,
    },
    #[allow(dead_code)] // Événement du socle générique sans commande IHM V3.
    ObjectQuantityChanged {
        instance_id: String,
        definition_id: String,
        previous_quantity: u32,
        quantity: u32,
    },
    #[allow(dead_code)] // Événement du socle générique sans commande IHM V3.
    ObjectRemoved {
        instance_id: String,
        definition_id: String,
        quantity: u32,
    },
    #[allow(dead_code)] // Nombre de cases vérifié par les tests d'expiration.
    RateExpired { expired_buckets: usize },
    #[allow(dead_code)] // Ancienne époque conservée pour les recettes de Reset.
    Reset {
        previous_epoch: u128,
        previous_generation: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    pub schema: u16,
    pub epoch: u128,
    pub generation: u64,
    pub revision: u64,
    pub event: DomainEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainOutcome {
    pub events: Vec<EventEnvelope>,
    #[allow(dead_code)] // Compteur réel vérifié par les tests de capture du domaine.
    pub real: u64,
    #[allow(dead_code)] // Total virtuel vérifié par les tests de mutation.
    pub virtual_clicks: u64,
    #[allow(dead_code)] // Taux complet conservé pour les tests des limites u64/i128.
    pub clicks_per_hour: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeAcquisition {
    pub badge_index: usize,
    pub rank: u8,
    pub definition_id: String,
    pub instance_id: String,
    pub acquired_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OperationMarker {
    epoch: u128,
    generation: u64,
    #[allow(dead_code)] // Comparée via PartialEq, dont l'usage ne compte pas pour ce lint.
    sequence: u64,
    revision: u64,
}

#[derive(Debug, Clone)]
pub struct SaveTicket {
    pub snapshot: DomainSnapshot,
    marker: OperationMarker,
}

#[derive(Debug, Clone)]
pub struct SavePreparation {
    pub ticket: SaveTicket,
    /// Événements produits par l'expiration éventuelle avant le snapshot.
    pub outcome: DomainOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetCompletion {
    Persisted,
    RolledBack,
    RetryRequired,
}

#[derive(Debug, Clone)]
pub struct ResetTicket {
    pub snapshot: DomainSnapshot,
    pub outcome: DomainOutcome,
    marker: OperationMarker,
    rollback: DomainState,
}

#[derive(Debug, Clone)]
pub struct DomainState {
    epoch: u128,
    generation: u64,
    sequence: u64,
    revision: u64,
    counters: Counters,
    inventory: Inventory,
    rate: Rate,
    dirty: bool,
    save_in_flight: Option<OperationMarker>,
    reset_in_flight: Option<OperationMarker>,
}

#[derive(Debug, Clone)]
pub struct DomainRestore {
    pub state: DomainState,
    pub expired_buckets: usize,
}

impl DomainState {
    /// Crée l'état V2 à zéro. L'état initial est `dirty` pour que le lot 2
    /// persiste un premier `state.v2` sans lire ni migrer `counter.v1`.
    pub fn new(epoch: u128) -> Self {
        Self {
            epoch,
            generation: 0,
            sequence: 0,
            revision: 0,
            counters: Counters {
                real: 0,
                virtual_clicks: 0,
            },
            inventory: Inventory::new(),
            rate: Rate::new(),
            dirty: true,
            save_in_flight: None,
            reset_in_flight: None,
        }
    }

    /// Restaure un instantané authentifié sans effectuer d'I/O. L'élagage du
    /// taux est une mutation visible : il incrémente la révision et laisse l'état
    /// `dirty` pour qu'un snapshot suivant conserve le nouvel historique.
    pub fn from_snapshot(
        snapshot: DomainSnapshot,
        at: RateTime,
    ) -> Result<DomainRestore, DomainError> {
        let DomainSnapshot {
            schema,
            epoch: epoch_text,
            generation,
            sequence,
            revision,
            counters,
            inventory,
            rate,
        } = snapshot;
        if schema != DOMAIN_SCHEMA {
            return Err(DomainError::InvalidSnapshot(
                "le schéma n'est pas la version 2",
            ));
        }
        if sequence == 0 {
            return Err(DomainError::InvalidSnapshot(
                "la séquence persistée doit commencer à 1",
            ));
        }
        if epoch_text.len() != 32 || !epoch_text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(DomainError::InvalidSnapshot(
                "l'époque doit contenir 32 chiffres hexadécimaux",
            ));
        }
        let epoch = u128::from_str_radix(&epoch_text, 16)
            .map_err(|_| DomainError::InvalidSnapshot("époque hexadécimale invalide"))?;
        if epoch == 0 {
            return Err(DomainError::InvalidSnapshot(
                "l'époque ne peut pas être nulle",
            ));
        }
        if epoch_text.bytes().any(|byte| byte.is_ascii_uppercase()) {
            return Err(DomainError::InvalidSnapshot(
                "l'époque hexadécimale n'est pas canonique",
            ));
        }

        let inventory = Inventory::from_snapshot(inventory)?;
        // Dans un snapshot produit par le domaine, le delta net d'une seconde et
        // la somme d'un suffixe chronologique restent dans la plage des compteurs
        // virtuels. Refuser toute autre charge évite une projection réseau
        // impossible sans tronquer silencieusement les ajustements admin.
        let max_delta = i128::from(u64::MAX);
        if rate
            .buckets
            .iter()
            .any(|bucket| bucket.1 < -max_delta || bucket.1 > max_delta)
        {
            return Err(DomainError::InvalidSnapshot(
                "un delta du taux dépasse la plage du compteur virtuel",
            ));
        }
        // Tous les suffixes chronologiques doivent rester dans la plage, pas
        // seulement la somme finale : après expiration des cases plus anciennes,
        // n'importe quel suffixe peut devenir la somme vivante du taux.
        let mut suffix_sum = 0_i128;
        for bucket in rate.buckets.iter().rev() {
            suffix_sum = suffix_sum
                .checked_add(bucket.1)
                .ok_or(DomainError::InvalidSnapshot(
                    "la somme d'un suffixe du taux déborde",
                ))?;
            if suffix_sum < -max_delta || suffix_sum > max_delta {
                return Err(DomainError::InvalidSnapshot(
                    "la somme d'un suffixe du taux dépasse la plage du compteur virtuel",
                ));
            }
        }
        let restored_rate = Rate::from_snapshot(rate, at)?;
        let expired_buckets = restored_rate.expired_buckets;
        let (revision, dirty) = if expired_buckets > 0 {
            (
                revision
                    .checked_add(1)
                    .ok_or(DomainError::RevisionOverflow)?,
                true,
            )
        } else {
            (revision, false)
        };

        Ok(DomainRestore {
            state: Self {
                epoch,
                generation,
                sequence,
                revision,
                counters,
                inventory,
                rate: restored_rate.rate,
                dirty,
                save_in_flight: None,
                reset_in_flight: None,
            },
            expired_buckets,
        })
    }

    pub fn metadata(&self) -> DomainMetadata {
        DomainMetadata {
            epoch: self.epoch,
            generation: self.generation,
            sequence: self.sequence,
            revision: self.revision,
        }
    }

    pub fn counters(&self) -> Counters {
        self.counters
    }

    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn rate(&self) -> &Rate {
        &self.rate
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn clicks_per_hour(&self) -> u128 {
        self.rate.clicks_per_hour()
    }

    /// Le badge courant est le plus haut badge possédé, pas celui du total
    /// virtuel actuel. Une diminution admin ne le fait donc pas reculer.
    pub fn current_badge_index(&self) -> Option<usize> {
        BADGES
            .iter()
            .enumerate()
            .rev()
            .find(|(_, badge)| {
                self.inventory
                    .contains_definition(&badge_definition_id(badge))
            })
            .map(|(index, _)| index)
    }

    pub fn snapshot(&self) -> DomainSnapshot {
        DomainSnapshot {
            schema: DOMAIN_SCHEMA,
            epoch: format!("{:032x}", self.epoch),
            generation: self.generation,
            sequence: self.sequence,
            revision: self.revision,
            counters: self.counters,
            inventory: self.inventory.snapshot(),
            rate: self.rate.snapshot(),
        }
    }

    /// Accepte une notification différée de l'époque et de la génération
    /// courantes si sa révision n'est pas future. Les événements d'avant Reset
    /// restent refusés. Cette validation ne réapplique aucun ancien état : les
    /// événements sont des notifications, et l'IHM déduplique les sons par clé.
    pub fn validate_event(&self, envelope: &EventEnvelope) -> Result<(), DomainError> {
        if envelope.schema != DOMAIN_SCHEMA
            || envelope.epoch != self.epoch
            || envelope.generation != self.generation
            || envelope.revision > self.revision
        {
            return Err(DomainError::StaleEvent);
        }
        Ok(())
    }

    /// Clic atomique : les deux compteurs, le taux, la révision et les badges
    /// sont validés avant toute mutation visible.
    pub fn click(&mut self, at: RateTime) -> Result<DomainOutcome, DomainError> {
        let new_real = self
            .counters
            .real
            .checked_add(1)
            .ok_or(DomainError::RealOverflow)?;
        let new_virtual = self
            .counters
            .virtual_clicks
            .checked_add(1)
            .ok_or(DomainError::VirtualOverflow)?;
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;

        // Seule la petite collection d'objets est clonée pour prévalider les
        // acquisitions. Le buffer de 3 600 cases n'est jamais cloné par clic.
        let mut next_inventory = self.inventory.clone();
        let acquisitions = self.acquire_badges(&mut next_inventory, new_virtual)?;
        let rate_change = self.rate.record(at, 1)?;

        self.counters = Counters {
            real: new_real,
            virtual_clicks: new_virtual,
        };
        self.inventory = next_inventory;
        self.revision = new_revision;
        self.dirty = true;

        let mut events = Vec::new();
        self.push_expiration_event(&mut events, rate_change.expired_buckets);
        events.push(self.envelope(DomainEvent::Click {
            real: new_real,
            virtual_clicks: new_virtual,
        }));
        self.push_acquisition_events(&mut events, &acquisitions);
        Ok(self.outcome(events))
    }

    /// Ajustement admin signé du seul compteur virtuel. Une diminution ne
    /// révoque aucun badge et ne modifie jamais le compteur réel.
    pub fn adjust_virtual(
        &mut self,
        delta: i128,
        at: RateTime,
    ) -> Result<DomainOutcome, DomainError> {
        if self.reset_in_flight.is_some() {
            return Err(DomainError::ResetInFlight);
        }
        if delta == 0 {
            return self.advance_time(at);
        }
        let previous_virtual = self.counters.virtual_clicks;
        let adjusted = i128::from(previous_virtual)
            .checked_add(delta)
            .ok_or(DomainError::VirtualOverflow)?;
        if adjusted < 0 {
            return Err(DomainError::VirtualUnderflow);
        }
        if adjusted > i128::from(u64::MAX) {
            return Err(DomainError::VirtualOverflow);
        }
        let new_virtual = adjusted as u64;
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;
        let mut next_inventory = self.inventory.clone();
        let acquisitions = self.acquire_badges(&mut next_inventory, new_virtual)?;
        let rate_change = self.rate.record(at, delta)?;

        self.counters.virtual_clicks = new_virtual;
        self.inventory = next_inventory;
        self.revision = new_revision;
        self.dirty = true;

        let mut events = Vec::new();
        self.push_expiration_event(&mut events, rate_change.expired_buckets);
        events.push(self.envelope(DomainEvent::AdminAdjusted {
            delta,
            previous_virtual,
            virtual_clicks: new_virtual,
        }));
        self.push_acquisition_events(&mut events, &acquisitions);
        Ok(self.outcome(events))
    }

    /// Ajoute un objet générique au socle, sans logique d'achat ni effet V3.
    /// L'origine et la section sont imposées par le domaine.
    #[allow(dead_code)] // Socle générique exercé par les tests, sans commande IHM V3.
    pub fn acquire_object(
        &mut self,
        definition: ItemDefinition,
        instance_id: String,
        quantity: u32,
    ) -> Result<DomainOutcome, DomainError> {
        self.ensure_object_operation_allowed()?;
        let mut next_inventory = self.inventory.clone();
        let acquisition = next_inventory.acquire(
            definition,
            instance_id,
            ItemOrigin::Generic,
            InventorySection::Objects,
            quantity,
        )?;
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;

        self.inventory = next_inventory;
        self.revision = new_revision;
        self.dirty = true;
        let event = self.envelope(DomainEvent::ObjectAcquired {
            definition_id: acquisition.definition_id,
            instance_id: acquisition.instance_id,
            acquired_sequence: acquisition.acquired_sequence,
            quantity,
        });
        Ok(self.outcome(vec![event]))
    }

    /// Modifie la quantité d'un objet générique. Une valeur identique ne
    /// change ni la révision, ni le drapeau de sauvegarde, ni les événements.
    #[allow(dead_code)] // Socle générique exercé par les tests, sans commande IHM V3.
    pub fn set_object_quantity(
        &mut self,
        instance_id: &str,
        quantity: u32,
    ) -> Result<DomainOutcome, DomainError> {
        self.ensure_object_operation_allowed()?;
        let mut next_inventory = self.inventory.clone();
        let previous = next_inventory
            .get(instance_id)
            .ok_or(InventoryError::UnknownInstance)?
            .clone();
        next_inventory.set_quantity(instance_id, quantity)?;
        if previous.quantity == quantity {
            return Ok(self.outcome(Vec::new()));
        }
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;

        self.inventory = next_inventory;
        self.revision = new_revision;
        self.dirty = true;
        let previous_quantity = previous.quantity;
        let event = self.envelope(DomainEvent::ObjectQuantityChanged {
            instance_id: previous.instance_id,
            definition_id: previous.definition_id,
            previous_quantity,
            quantity,
        });
        Ok(self.outcome(vec![event]))
    }

    /// Retire un objet générique. Les badges restent refusés par l'inventaire
    /// jusqu'au Reset global, qui demeure la seule opération d'effacement.
    #[allow(dead_code)] // Socle générique exercé par les tests, sans commande IHM V3.
    pub fn remove_object(&mut self, instance_id: &str) -> Result<DomainOutcome, DomainError> {
        self.ensure_object_operation_allowed()?;
        let mut next_inventory = self.inventory.clone();
        let removed = next_inventory.remove_item(instance_id)?;
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;

        self.inventory = next_inventory;
        self.revision = new_revision;
        self.dirty = true;
        let removed_quantity = removed.quantity;
        let event = self.envelope(DomainEvent::ObjectRemoved {
            instance_id: removed.instance_id,
            definition_id: removed.definition_id,
            quantity: removed_quantity,
        });
        Ok(self.outcome(vec![event]))
    }

    /// Fait expirer l'historique à une horloge donnée. Une expiration visible
    /// incrémente la révision et rend l'état à sauvegarder.
    pub fn advance_time(&mut self, at: RateTime) -> Result<DomainOutcome, DomainError> {
        let inspection = self.rate.inspect(at)?;
        let events = self.commit_expiration(at, inspection.expired_buckets)?;
        Ok(self.outcome(events))
    }

    /// Prépare un snapshot sans effectuer d'I/O. La séquence est réservée à ce
    /// ticket ; `dirty` n'est effacé qu'après un achèvement valide. Les clics
    /// pendant l'écriture incrémentent la révision et conservent `dirty`.
    pub fn begin_save(&mut self, at: RateTime) -> Result<Option<SavePreparation>, DomainError> {
        if self.reset_in_flight.is_some() {
            return Err(DomainError::ResetInFlight);
        }
        if self.save_in_flight.is_some() {
            return Err(DomainError::SaveInFlight);
        }

        let inspection = self.rate.inspect(at)?;
        let needs_save = self.dirty || inspection.expired_buckets > 0;
        let prepared_sequence = if needs_save {
            Some(
                self.sequence
                    .checked_add(1)
                    .ok_or(DomainError::SequenceOverflow)?,
            )
        } else {
            None
        };
        let events = self.commit_expiration(at, inspection.expired_buckets)?;
        if !self.dirty {
            return Ok(None);
        }

        let sequence = prepared_sequence.expect("un état dirty a préparé sa séquence");
        self.sequence = sequence;
        let marker = OperationMarker {
            epoch: self.epoch,
            generation: self.generation,
            sequence,
            revision: self.revision,
        };
        let snapshot = self.snapshot();
        self.save_in_flight = Some(marker);
        Ok(Some(SavePreparation {
            ticket: SaveTicket { snapshot, marker },
            outcome: self.outcome(events),
        }))
    }

    /// `persisted = false` représente un échec d'écriture. Un ticket ancien ne
    /// peut jamais effacer le drapeau d'un clic plus récent.
    pub fn complete_save(
        &mut self,
        ticket: &SaveTicket,
        persisted: bool,
    ) -> Result<(), DomainError> {
        if ticket.marker.epoch != self.epoch || ticket.marker.generation != self.generation {
            return Err(DomainError::StaleEvent);
        }
        let marker = self.save_in_flight.ok_or(DomainError::NoSaveInFlight)?;
        if marker != ticket.marker {
            return Err(DomainError::StaleEvent);
        }
        self.save_in_flight = None;
        self.dirty = !persisted || self.revision != marker.revision;
        Ok(())
    }

    /// Commence le Reset par une transition logique atomique. Le point de
    /// linéarisation est ici : les clics suivants sont déjà dans la nouvelle
    /// époque pendant que le repository travaille hors du verrou du domaine.
    pub fn begin_reset(
        &mut self,
        new_epoch: u128,
        at: RateTime,
    ) -> Result<ResetTicket, DomainError> {
        if self.reset_in_flight.is_some() {
            return Err(DomainError::ResetInFlight);
        }
        if new_epoch == self.epoch {
            return Err(DomainError::SameEpoch);
        }
        // Une nouvelle époque ne doit pas masquer un recul de l'horloge monotone.
        self.rate.inspect(at)?;
        let new_generation = self
            .generation
            .checked_add(1)
            .ok_or(DomainError::GenerationOverflow)?;
        let new_revision = self
            .revision
            .checked_add(1)
            .ok_or(DomainError::RevisionOverflow)?;
        let previous_epoch = self.epoch;
        let previous_generation = self.generation;
        let mut rollback = self.clone();
        // Une ancienne écriture est invalidée par le changement d'époque. En
        // cas de rollback, une nouvelle sauvegarde conservative est exigée.
        rollback.save_in_flight = None;
        rollback.reset_in_flight = None;
        rollback.dirty = true;

        self.epoch = new_epoch;
        self.generation = new_generation;
        self.revision = new_revision;
        self.sequence = FIRST_SEQUENCE;
        self.counters = Counters {
            real: 0,
            virtual_clicks: 0,
        };
        self.inventory.clear();
        self.rate.reset(at.monotonic_seconds);
        self.dirty = true;
        // Une ancienne écriture ne doit plus pouvoir achever sur cette époque.
        self.save_in_flight = None;

        let marker = OperationMarker {
            epoch: self.epoch,
            generation: self.generation,
            sequence: self.sequence,
            revision: self.revision,
        };
        self.reset_in_flight = Some(marker);
        let outcome = self.outcome(vec![self.envelope(DomainEvent::Reset {
            previous_epoch,
            previous_generation,
        })]);
        let snapshot = self.snapshot();
        Ok(ResetTicket {
            snapshot,
            outcome,
            marker,
            rollback,
        })
    }

    /// Compare le total visible vivant et enchaîne le Reset dans la même
    /// section critique. Un clic entre la lecture IHM et cet appel provoque une
    /// non-correspondance ; un clic après `begin_reset` appartient à la nouvelle
    /// époque. L'ordre physique du clic CONFIRMER reste à valider sur machine.
    pub fn reset_if_total_matches(
        &mut self,
        expected_virtual: u64,
        new_epoch: u128,
        at: RateTime,
    ) -> Result<ResetTicket, DomainError> {
        let actual = self.counters.virtual_clicks;
        if expected_virtual != actual {
            return Err(DomainError::ConfirmationMismatch {
                expected: expected_virtual,
                actual,
            });
        }
        self.begin_reset(new_epoch, at)
    }

    /// Achève la persistance du Reset. Sans clic pendant l'écriture, un échec
    /// certain avant renommage restaure l'ancienne époque avec une sauvegarde
    /// conservative à refaire. Après une erreur de synchronisation post-renommage,
    /// l'appelant laisse le ticket ouvert et réessaie au lieu de passer `false`.
    /// Si des clics sont déjà arrivés dans la nouvelle époque, le ticket reste
    /// ouvert pour une nouvelle tentative : les restaurer dans l'ancienne
    /// époque perdrait ces clics ou mélangerait deux époques.
    pub fn complete_reset(
        &mut self,
        ticket: &ResetTicket,
        persisted: bool,
    ) -> Result<ResetCompletion, DomainError> {
        if ticket.marker.epoch != self.epoch || ticket.marker.generation != self.generation {
            return Err(DomainError::StaleEvent);
        }
        let marker = self.reset_in_flight.ok_or(DomainError::NoResetInFlight)?;
        if marker != ticket.marker {
            return Err(DomainError::StaleEvent);
        }

        if persisted {
            self.reset_in_flight = None;
            self.dirty = self.revision != marker.revision;
            return Ok(ResetCompletion::Persisted);
        }

        self.dirty = true;
        if self.revision != marker.revision {
            return Ok(ResetCompletion::RetryRequired);
        }

        *self = ticket.rollback.clone();
        self.save_in_flight = None;
        self.reset_in_flight = None;
        self.dirty = true;
        Ok(ResetCompletion::RolledBack)
    }

    #[allow(dead_code)] // Partagé par le socle générique ci-dessus.
    fn ensure_object_operation_allowed(&self) -> Result<(), DomainError> {
        if self.reset_in_flight.is_some() {
            return Err(DomainError::ResetInFlight);
        }
        Ok(())
    }

    fn commit_expiration(
        &mut self,
        at: RateTime,
        expired_buckets: usize,
    ) -> Result<Vec<EventEnvelope>, DomainError> {
        let new_revision = if expired_buckets > 0 {
            Some(
                self.revision
                    .checked_add(1)
                    .ok_or(DomainError::RevisionOverflow)?,
            )
        } else {
            None
        };
        // `Rate::advance` refait son inspection avant de muter ; aucune erreur
        // n'est donc attendue après les prévalidations du domaine.
        self.rate.advance(at)?;
        let mut events = Vec::new();
        if let Some(revision) = new_revision {
            self.revision = revision;
            self.dirty = true;
            events.push(self.envelope(DomainEvent::RateExpired { expired_buckets }));
        }
        Ok(events)
    }

    fn acquire_badges(
        &self,
        inventory: &mut Inventory,
        new_virtual: u64,
    ) -> Result<Vec<BadgeAcquisition>, DomainError> {
        let highest_acquired = self.highest_acquired_threshold();
        let mut acquisitions = Vec::new();
        for (index, badge) in BADGES.iter().enumerate() {
            if badge.threshold <= highest_acquired || badge.threshold > new_virtual {
                continue;
            }
            let acquisition = inventory.acquire(
                badge_definition(badge),
                badge_instance_id(badge),
                ItemOrigin::BadgeThreshold,
                InventorySection::Badges,
                1,
            )?;
            acquisitions.push(BadgeAcquisition {
                badge_index: index,
                rank: badge.rank,
                definition_id: acquisition.definition_id,
                instance_id: acquisition.instance_id,
                acquired_sequence: acquisition.acquired_sequence,
            });
        }
        Ok(acquisitions)
    }

    fn highest_acquired_threshold(&self) -> u64 {
        let mut highest = 0;
        for badge in BADGES.iter() {
            if self
                .inventory
                .contains_definition(&badge_definition_id(badge))
            {
                highest = badge.threshold;
            }
        }
        highest
    }

    fn push_expiration_event(&self, events: &mut Vec<EventEnvelope>, expired_buckets: usize) {
        if expired_buckets > 0 {
            events.push(self.envelope(DomainEvent::RateExpired { expired_buckets }));
        }
    }

    fn push_acquisition_events(
        &self,
        events: &mut Vec<EventEnvelope>,
        acquisitions: &[BadgeAcquisition],
    ) {
        for acquisition in acquisitions {
            events.push(self.envelope(DomainEvent::BadgeAcquired {
                badge_index: acquisition.badge_index,
                rank: acquisition.rank,
                definition_id: acquisition.definition_id.clone(),
                instance_id: acquisition.instance_id.clone(),
                acquired_sequence: acquisition.acquired_sequence,
            }));
        }
        if let Some(latest) = acquisitions.last() {
            let badge = &BADGES[latest.badge_index];
            events.push(self.envelope(DomainEvent::BadgeSound {
                badge_index: latest.badge_index,
                rank: latest.rank,
                rarity: badge.rarity,
            }));
        }
    }

    fn envelope(&self, event: DomainEvent) -> EventEnvelope {
        EventEnvelope {
            schema: DOMAIN_SCHEMA,
            epoch: self.epoch,
            generation: self.generation,
            revision: self.revision,
            event,
        }
    }

    fn outcome(&self, events: Vec<EventEnvelope>) -> DomainOutcome {
        DomainOutcome {
            events,
            real: self.counters.real,
            virtual_clicks: self.counters.virtual_clicks,
            clicks_per_hour: self.rate.clicks_per_hour(),
        }
    }
}

fn badge_definition_id(badge: &Badge) -> String {
    // Le rang logique est stable ; ni le PNG ni le seuil ne forment l'identifiant.
    format!("badge.v2.{:02}", badge.rank)
}

fn badge_instance_id(badge: &Badge) -> String {
    format!("badge-instance.v2.{:02}", badge.rank)
}

fn badge_definition(badge: &Badge) -> ItemDefinition {
    ItemDefinition {
        definition_id: badge_definition_id(badge),
        category: ItemCategory::Badge,
        name: badge.name.to_string(),
        unique: true,
        kind: ItemKind::Badge {
            rank: badge.rank,
            threshold: badge.threshold,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rate::RateBucket;
    use std::sync::{Arc, Mutex};

    fn at(monotonic_seconds: u64) -> RateTime {
        RateTime::new(monotonic_seconds, monotonic_seconds as i64)
    }

    fn state_with_counters(real: u64, virtual_clicks: u64) -> DomainState {
        let mut state = DomainState::new(7);
        state.counters = Counters {
            real,
            virtual_clicks,
        };
        state.dirty = false;
        state
    }

    fn generic_definition(definition_id: &str, unique: bool) -> ItemDefinition {
        ItemDefinition {
            definition_id: definition_id.to_string(),
            category: ItemCategory::Object,
            name: "Objet générique de test".to_string(),
            unique,
            kind: ItemKind::Generic,
        }
    }

    fn sound_indices(outcome: &DomainOutcome) -> Vec<usize> {
        outcome
            .events
            .iter()
            .filter_map(|envelope| match &envelope.event {
                DomainEvent::BadgeSound { badge_index, .. } => Some(*badge_index),
                _ => None,
            })
            .collect()
    }

    fn acquired_ranks(outcome: &DomainOutcome) -> Vec<u8> {
        outcome
            .events
            .iter()
            .filter_map(|envelope| match &envelope.event {
                DomainEvent::BadgeAcquired { rank, .. } => Some(*rank),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn click_is_atomic_and_snapshot_uses_schema_two() {
        let mut state = DomainState::new(7);
        let outcome = state.click(at(0)).unwrap();
        assert_eq!(outcome.real, 1);
        assert_eq!(outcome.virtual_clicks, 1);
        assert_eq!(outcome.clicks_per_hour, 1);
        assert_eq!(state.metadata().revision, 1);
        assert!(state.is_dirty());

        let snapshot = state.snapshot();
        assert_eq!(snapshot.schema, DOMAIN_SCHEMA);
        assert_eq!(snapshot.epoch, format!("{:032x}", 7));
        assert_eq!(snapshot.counters.real, 1);
        assert_eq!(snapshot.counters.virtual_clicks, 1);
        let json = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(json["schema"].as_u64(), Some(2));
        assert_eq!(json["counters"]["virtual"].as_u64(), Some(1));
        assert!(json["counters"].get("real").is_some());
        assert!(json["rate"]["buckets"].is_array());
    }

    #[test]
    fn counter_overflow_never_partially_applies_a_click() {
        let mut real_overflow = state_with_counters(u64::MAX, 41);
        assert_eq!(
            real_overflow.click(at(0)).unwrap_err(),
            DomainError::RealOverflow
        );
        assert_eq!(real_overflow.counters().real, u64::MAX);
        assert_eq!(real_overflow.counters().virtual_clicks, 41);
        assert_eq!(real_overflow.metadata().revision, 0);
        assert!(!real_overflow.is_dirty());

        let mut virtual_overflow = state_with_counters(41, u64::MAX);
        assert_eq!(
            virtual_overflow.click(at(0)).unwrap_err(),
            DomainError::VirtualOverflow
        );
        assert_eq!(virtual_overflow.counters().real, 41);
        assert_eq!(virtual_overflow.counters().virtual_clicks, u64::MAX);
        assert_eq!(virtual_overflow.rate().signed_sum(), 0);
    }

    #[test]
    fn admin_adjustment_is_signed_and_preserves_real_and_badges() {
        let mut state = state_with_counters(12, 100);
        let positive = state.adjust_virtual(500, at(1)).unwrap();
        assert_eq!(positive.real, 12);
        assert_eq!(positive.virtual_clicks, 600);
        assert_eq!(positive.clicks_per_hour, 500);
        assert_eq!(acquired_ranks(&positive), vec![1]);

        let negative = state.adjust_virtual(-200, at(2)).unwrap();
        assert_eq!(negative.real, 12);
        assert_eq!(negative.virtual_clicks, 400);
        assert_eq!(negative.clicks_per_hour, 300);
        assert_eq!(state.current_badge_index(), Some(0));
        assert_eq!(state.inventory().len(), 1);
        assert!(sound_indices(&negative).is_empty());

        assert_eq!(
            state.adjust_virtual(-401, at(3)).unwrap_err(),
            DomainError::VirtualUnderflow
        );
        assert_eq!(state.counters().virtual_clicks, 400);
        assert_eq!(state.counters().real, 12);

        let mut overflow = state_with_counters(12, u64::MAX);
        assert_eq!(
            overflow.adjust_virtual(1, at(0)).unwrap_err(),
            DomainError::VirtualOverflow
        );
        assert_eq!(overflow.counters().real, 12);
        assert_eq!(overflow.counters().virtual_clicks, u64::MAX);
    }

    #[test]
    fn admin_full_u64_range_is_counted_and_survives_snapshot_restore() {
        let mut state = DomainState::new(7);
        let maximum = i128::from(u64::MAX);

        let increased = state.adjust_virtual(maximum, at(0)).unwrap();
        assert_eq!(increased.virtual_clicks, u64::MAX);
        assert_eq!(increased.clicks_per_hour, u128::from(u64::MAX));
        assert_eq!(increased.real, 0);
        assert!(increased.events.iter().any(|envelope| matches!(
            envelope.event,
            DomainEvent::AdminAdjusted { delta, .. } if delta == maximum
        )));

        let decreased = state.adjust_virtual(-maximum, at(1)).unwrap();
        assert_eq!(decreased.virtual_clicks, 0);
        assert_eq!(decreased.clicks_per_hour, 0);
        assert_eq!(decreased.real, 0);
        assert_eq!(state.current_badge_index(), Some(BADGES.len() - 1));

        let increased_again = state.adjust_virtual(maximum, at(2)).unwrap();
        assert_eq!(increased_again.virtual_clicks, u64::MAX);
        assert_eq!(increased_again.clicks_per_hour, u128::from(u64::MAX));
        assert!(sound_indices(&increased_again).is_empty());

        let save = state.begin_save(at(3)).unwrap().unwrap();
        assert_eq!(save.ticket.snapshot.sequence, FIRST_SEQUENCE);
        let encoded = serde_json::to_string(&save.ticket.snapshot).unwrap();
        assert!(encoded.contains(&format!("[{},{maximum}]", at(2).unix_seconds)));
        let snapshot = serde_json::from_str(&encoded).unwrap();
        let restored = DomainState::from_snapshot(snapshot, at(3)).unwrap();
        assert_eq!(restored.state.counters().virtual_clicks, u64::MAX);
        assert_eq!(restored.state.counters().real, 0);
        assert_eq!(restored.state.clicks_per_hour(), u128::from(u64::MAX));
        assert_eq!(
            u64::try_from(restored.state.clicks_per_hour()),
            Ok(u64::MAX)
        );
    }

    #[test]
    fn same_second_admin_oscillations_keep_a_transportable_net_rate() {
        let mut state = DomainState::new(7);
        let maximum = i128::from(u64::MAX);
        state.adjust_virtual(maximum, at(4)).unwrap();
        let decreased = state.adjust_virtual(-maximum, at(4)).unwrap();
        assert_eq!(decreased.virtual_clicks, 0);
        assert_eq!(decreased.clicks_per_hour, 0);
        assert_eq!(state.rate().snapshot().buckets.len(), 1);
        assert_eq!(state.rate().snapshot().buckets[0].1, 0);

        state.adjust_virtual(maximum, at(4)).unwrap();
        assert_eq!(state.clicks_per_hour(), u128::from(u64::MAX));
        assert_eq!(state.rate().snapshot().buckets[0].1, maximum);
        assert_eq!(u64::try_from(state.clicks_per_hour()), Ok(u64::MAX));
    }

    #[test]
    fn admin_i128_overflow_is_atomic() {
        let mut state = state_with_counters(0, 1);
        let before = state.snapshot();
        assert_eq!(
            state.adjust_virtual(i128::MAX, at(0)).unwrap_err(),
            DomainError::VirtualOverflow
        );
        assert_eq!(state.snapshot(), before);
        assert_eq!(state.clicks_per_hour(), 0);
    }

    #[test]
    fn a_jump_acquires_badges_in_order_with_only_one_sound() {
        let mut state = DomainState::new(7);
        let outcome = state.adjust_virtual(5_000, at(0)).unwrap();

        assert_eq!(acquired_ranks(&outcome), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(sound_indices(&outcome), vec![5]);
        assert_eq!(state.inventory().len(), 6);
        assert_eq!(state.current_badge_index(), Some(5));
        assert_eq!(state.counters().real, 0);
        let sequences: Vec<u64> = state
            .inventory()
            .items()
            .iter()
            .map(|item| item.acquired_sequence)
            .collect();
        assert_eq!(sequences, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn decrease_conserves_badges_and_increase_does_not_replay_sounds() {
        let mut state = DomainState::new(7);
        let first = state.adjust_virtual(1_000, at(0)).unwrap();
        assert_eq!(acquired_ranks(&first), vec![1, 2]);
        assert_eq!(sound_indices(&first), vec![1]);

        let decreased = state.adjust_virtual(-1_000, at(1)).unwrap();
        assert_eq!(decreased.virtual_clicks, 0);
        assert_eq!(state.inventory().len(), 2);
        assert_eq!(state.current_badge_index(), Some(1));
        assert!(sound_indices(&decreased).is_empty());

        let increased = state.adjust_virtual(500, at(2)).unwrap();
        assert_eq!(increased.virtual_clicks, 500);
        assert_eq!(state.inventory().len(), 2);
        assert_eq!(state.current_badge_index(), Some(1));
        assert!(acquired_ranks(&increased).is_empty());
        assert!(sound_indices(&increased).is_empty());

        let still_owned = state.adjust_virtual(1_000, at(3)).unwrap();
        assert!(acquired_ranks(&still_owned).is_empty());
        assert!(sound_indices(&still_owned).is_empty());

        let next_badge = state.adjust_virtual(500, at(4)).unwrap();
        assert_eq!(next_badge.virtual_clicks, 2_000);
        assert_eq!(acquired_ranks(&next_badge), vec![3]);
        assert_eq!(sound_indices(&next_badge), vec![2]);
    }

    #[test]
    fn reset_clears_global_state_and_rejects_old_tickets_and_events() {
        let mut state = DomainState::new(7);
        let old_outcome = state.adjust_virtual(1_000, at(0)).unwrap();
        let old_event = old_outcome.events[0].clone();
        let old_save = state.begin_save(at(1)).unwrap().unwrap();

        let reset = state.begin_reset(8, at(2)).unwrap();
        assert_eq!(state.metadata().epoch, 8);
        assert_eq!(state.metadata().generation, 1);
        assert_eq!(state.metadata().sequence, FIRST_SEQUENCE);
        assert_eq!(state.counters().real, 0);
        assert_eq!(state.counters().virtual_clicks, 0);
        assert!(state.inventory().is_empty());
        assert_eq!(state.current_badge_index(), None);
        assert_eq!(state.clicks_per_hour(), 0);
        assert_eq!(
            state.validate_event(&old_event),
            Err(DomainError::StaleEvent)
        );
        assert_eq!(
            state.complete_save(&old_save.ticket, true),
            Err(DomainError::StaleEvent)
        );

        // Ce clic arrive pendant la transaction de persistance du Reset.
        let during = state.click(at(3)).unwrap();
        assert_eq!(during.real, 1);
        assert_eq!(during.virtual_clicks, 1);
        state.complete_reset(&reset, true).unwrap();
        assert!(state.is_dirty());

        let next_save = state.begin_save(at(4)).unwrap().unwrap();
        assert_eq!(next_save.ticket.snapshot.sequence, 2);
        assert_eq!(next_save.ticket.snapshot.counters.real, 1);
        assert_eq!(next_save.ticket.snapshot.counters.virtual_clicks, 1);
        assert!(next_save.ticket.snapshot.inventory.items.is_empty());
        state.complete_save(&next_save.ticket, true).unwrap();
        assert!(!state.is_dirty());
    }

    #[test]
    fn reset_confirmation_uses_the_live_virtual_total() {
        let mut state = state_with_counters(99, 500);
        assert_eq!(
            state.reset_if_total_matches(499, 8, at(1)).unwrap_err(),
            DomainError::ConfirmationMismatch {
                expected: 499,
                actual: 500
            }
        );
        assert_eq!(state.metadata().epoch, 7);
        assert_eq!(state.counters().real, 99);
        assert_eq!(state.counters().virtual_clicks, 500);

        let reset = state.reset_if_total_matches(500, 8, at(1)).unwrap();
        assert_eq!(reset.snapshot.counters.real, 0);
        assert_eq!(reset.snapshot.counters.virtual_clicks, 0);
        assert_eq!(state.metadata().generation, 1);
    }

    #[test]
    fn admin_adjustment_is_refused_while_reset_is_in_flight() {
        let mut state = DomainState::new(7);
        let reset = state.begin_reset(8, at(0)).unwrap();
        assert_eq!(
            state.adjust_virtual(1, at(1)),
            Err(DomainError::ResetInFlight)
        );
        state.complete_reset(&reset, true).unwrap();
        assert!(!state.is_dirty());
    }

    #[test]
    fn clicks_during_save_keep_dirty_and_stale_completion_cannot_clear_it() {
        let mut state = DomainState::new(7);
        let first = state.begin_save(at(0)).unwrap().unwrap();
        state.click(at(1)).unwrap();
        state.complete_save(&first.ticket, true).unwrap();
        assert!(state.is_dirty());
        assert_eq!(state.counters().real, 1);

        let second = state.begin_save(at(2)).unwrap().unwrap();
        assert_eq!(second.ticket.snapshot.sequence, 2);
        state.click(at(3)).unwrap();
        assert_eq!(
            state.complete_save(&first.ticket, true),
            Err(DomainError::StaleEvent)
        );
        assert!(state.is_dirty());
        state.complete_save(&second.ticket, true).unwrap();
        assert!(state.is_dirty());
        assert_eq!(state.counters().real, 2);
    }

    #[test]
    fn concurrent_clicks_are_not_lost() {
        let shared = Arc::new(Mutex::new(DomainState::new(7)));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let thread_state = Arc::clone(&shared);
            threads.push(std::thread::spawn(move || {
                for _ in 0..250 {
                    thread_state.lock().unwrap().click(at(0)).unwrap();
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }

        let state = shared.lock().unwrap();
        assert_eq!(state.counters().real, 1_000);
        assert_eq!(state.counters().virtual_clicks, 1_000);
        assert_eq!(state.clicks_per_hour(), 1_000);
        assert_eq!(state.metadata().revision, 1_000);
        assert_eq!(state.inventory().len(), 2);
        assert_eq!(state.current_badge_index(), Some(1));
    }

    #[test]
    fn expiration_is_a_visible_revision_and_marks_state_dirty() {
        let mut state = DomainState::new(7);
        state.click(at(0)).unwrap();
        let outcome = state.advance_time(at(3_600)).unwrap();

        assert_eq!(state.clicks_per_hour(), 0);
        assert_eq!(state.metadata().revision, 2);
        assert!(state.is_dirty());
        assert!(outcome.events.iter().any(|envelope| matches!(
            &envelope.event,
            DomainEvent::RateExpired { expired_buckets } if *expired_buckets == 1
        )));
    }

    #[test]
    fn reset_rejects_monotonic_regression_without_mutation() {
        let mut state = DomainState::new(7);
        state.click(at(10)).unwrap();
        let before = state.snapshot();

        assert_eq!(
            state.begin_reset(8, at(9)).unwrap_err(),
            DomainError::Rate(RateError::ClockRegression)
        );
        assert_eq!(state.snapshot(), before);
        assert_eq!(state.metadata().epoch, 7);
        assert_eq!(state.metadata().generation, 0);
    }

    #[test]
    fn delayed_events_remain_valid_until_an_epoch_change() {
        let mut state = DomainState::new(7);
        let outcome = state.adjust_virtual(500, at(0)).unwrap();
        let sound = outcome
            .events
            .iter()
            .find(|envelope| matches!(&envelope.event, DomainEvent::BadgeSound { .. }))
            .cloned()
            .expect("le premier badge doit produire un événement sonore");

        state.click(at(1)).unwrap();
        assert_eq!(state.metadata().revision, 2);
        assert_eq!(sound.revision, 1);
        let before = state.snapshot();
        assert_eq!(state.validate_event(&sound), Ok(()));
        assert_eq!(state.snapshot(), before);

        state.begin_reset(8, at(2)).unwrap();
        assert_eq!(state.validate_event(&sound), Err(DomainError::StaleEvent));
    }

    #[test]
    fn future_events_are_rejected_without_mutation() {
        let mut state = DomainState::new(7);
        let outcome = state.click(at(0)).unwrap();
        let mut future = outcome.events[0].clone();
        future.revision += 1;
        let before = state.snapshot();

        assert_eq!(state.validate_event(&future), Err(DomainError::StaleEvent));
        assert_eq!(state.snapshot(), before);
    }

    #[test]
    fn generic_object_operations_are_typed_and_preserve_counters() {
        let mut state = state_with_counters(12, 400);
        let acquired = state
            .acquire_object(
                generic_definition("object:test", false),
                "instance:test".to_string(),
                2,
            )
            .unwrap();

        assert_eq!(acquired.real, 12);
        assert_eq!(acquired.virtual_clicks, 400);
        assert_eq!(acquired.clicks_per_hour, 0);
        assert_eq!(acquired.events.len(), 1);
        assert_eq!(acquired.events[0].revision, 1);
        assert_eq!(
            acquired.events[0].event,
            DomainEvent::ObjectAcquired {
                definition_id: "object:test".to_string(),
                instance_id: "instance:test".to_string(),
                acquired_sequence: 1,
                quantity: 2,
            }
        );
        let item = state.inventory().get("instance:test").unwrap();
        assert_eq!(item.quantity, 2);
        assert_eq!(item.origin, ItemOrigin::Generic);
        assert_eq!(item.section, InventorySection::Objects);
        assert!(state.is_dirty());

        state.dirty = false;
        let unchanged = state.set_object_quantity("instance:test", 2).unwrap();
        assert!(unchanged.events.is_empty());
        assert_eq!(state.metadata().revision, 1);
        assert!(!state.is_dirty());

        let changed = state.set_object_quantity("instance:test", 5).unwrap();
        assert_eq!(state.metadata().revision, 2);
        assert_eq!(
            changed.events[0].event,
            DomainEvent::ObjectQuantityChanged {
                instance_id: "instance:test".to_string(),
                definition_id: "object:test".to_string(),
                previous_quantity: 2,
                quantity: 5,
            }
        );

        let removed = state.remove_object("instance:test").unwrap();
        assert_eq!(state.metadata().revision, 3);
        assert_eq!(
            removed.events[0].event,
            DomainEvent::ObjectRemoved {
                instance_id: "instance:test".to_string(),
                definition_id: "object:test".to_string(),
                quantity: 5,
            }
        );
        assert!(state.inventory().is_empty());
        assert_eq!(state.inventory().definitions().len(), 1);
        assert_eq!(state.counters().real, 12);
        assert_eq!(state.counters().virtual_clicks, 400);
        assert_eq!(state.clicks_per_hour(), 0);
        assert!(state.is_dirty());
    }

    #[test]
    fn generic_object_errors_are_atomic_and_badges_remain_protected() {
        let mut state = DomainState::new(7);
        state.adjust_virtual(1_000, at(0)).unwrap();
        state
            .acquire_object(
                generic_definition("object:test", false),
                "instance:test".to_string(),
                1,
            )
            .unwrap();
        let badge_instance = state.inventory().items()[0].instance_id.clone();
        let before = state.snapshot();
        let dirty = state.is_dirty();

        assert_eq!(
            state
                .acquire_object(
                    generic_definition("object:test", false),
                    "instance:test".to_string(),
                    1,
                )
                .unwrap_err(),
            DomainError::Inventory(InventoryError::DuplicateInstance)
        );
        assert_eq!(
            state.set_object_quantity("instance:test", 0).unwrap_err(),
            DomainError::Inventory(InventoryError::InvalidQuantity)
        );
        assert_eq!(
            state.set_object_quantity(&badge_instance, 2).unwrap_err(),
            DomainError::Inventory(InventoryError::BadgeModificationForbidden)
        );
        assert_eq!(
            state.remove_object(&badge_instance).unwrap_err(),
            DomainError::Inventory(InventoryError::BadgeRemovalForbidden)
        );
        assert_eq!(
            state.remove_object("instance:missing").unwrap_err(),
            DomainError::Inventory(InventoryError::UnknownInstance)
        );
        assert_eq!(state.snapshot(), before);
        assert_eq!(state.is_dirty(), dirty);
        assert_eq!(state.inventory().len(), 3);
    }

    #[test]
    fn generic_object_mutations_are_refused_during_reset() {
        let mut state = DomainState::new(7);
        state
            .acquire_object(
                generic_definition("object:test", false),
                "instance:test".to_string(),
                1,
            )
            .unwrap();
        let reset = state.begin_reset(8, at(1)).unwrap();
        let before = state.snapshot();

        assert_eq!(
            state.acquire_object(
                generic_definition("object:other", false),
                "instance:other".to_string(),
                1,
            ),
            Err(DomainError::ResetInFlight)
        );
        assert_eq!(
            state.set_object_quantity("instance:test", 2),
            Err(DomainError::ResetInFlight)
        );
        assert_eq!(
            state.remove_object("instance:test"),
            Err(DomainError::ResetInFlight)
        );
        assert_eq!(state.snapshot(), before);
        state.complete_reset(&reset, true).unwrap();
        assert!(!state.is_dirty());
    }

    #[test]
    fn generic_object_revision_overflow_is_atomic() {
        let mut state = DomainState::new(7);
        state
            .acquire_object(
                generic_definition("object:test", false),
                "instance:test".to_string(),
                1,
            )
            .unwrap();
        state.revision = u64::MAX;
        state.dirty = false;
        let before = state.snapshot();

        assert_eq!(
            state.set_object_quantity("instance:test", 2).unwrap_err(),
            DomainError::RevisionOverflow
        );
        assert_eq!(
            state.remove_object("instance:test").unwrap_err(),
            DomainError::RevisionOverflow
        );
        assert_eq!(
            state
                .acquire_object(
                    generic_definition("object:other", false),
                    "instance:other".to_string(),
                    1,
                )
                .unwrap_err(),
            DomainError::RevisionOverflow
        );
        assert_eq!(state.snapshot(), before);
        assert!(!state.is_dirty());
    }

    #[test]
    fn generic_object_mutation_during_save_keeps_dirty() {
        let mut state = DomainState::new(7);
        let first = state.begin_save(at(0)).unwrap().unwrap();
        state
            .acquire_object(
                generic_definition("object:test", false),
                "instance:test".to_string(),
                1,
            )
            .unwrap();
        state.complete_save(&first.ticket, true).unwrap();
        assert!(state.is_dirty());

        let second = state.begin_save(at(1)).unwrap().unwrap();
        assert_eq!(second.ticket.snapshot.sequence, 2);
        assert_eq!(second.ticket.snapshot.inventory.items.len(), 1);
        state.complete_save(&second.ticket, true).unwrap();
        assert!(!state.is_dirty());
    }

    #[test]
    fn snapshot_restore_rebuilds_state_and_marks_rate_pruning() {
        let mut state = DomainState::new(7);
        state.click(at(0)).unwrap();
        let save = state.begin_save(at(0)).unwrap().unwrap();
        state.complete_save(&save.ticket, true).unwrap();
        let snapshot = state.snapshot();

        let restored = DomainState::from_snapshot(snapshot.clone(), at(10)).unwrap();
        assert_eq!(restored.expired_buckets, 0);
        assert_eq!(restored.state.snapshot(), snapshot);
        assert!(!restored.state.is_dirty());

        let pruned = DomainState::from_snapshot(snapshot, at(3_600)).unwrap();
        assert_eq!(pruned.expired_buckets, 1);
        assert_eq!(pruned.state.metadata().revision, 2);
        assert_eq!(pruned.state.clicks_per_hour(), 0);
        assert!(pruned.state.is_dirty());
    }

    #[test]
    fn snapshot_restore_preserves_the_rate_suffix_after_a_unix_reversal() {
        let maximum = i128::from(u64::MAX);
        let mut state = state_with_counters(0, u64::MAX);
        state.sequence = 1;
        let mut snapshot = state.snapshot();
        snapshot.rate.buckets = vec![
            RateBucket(1_000, maximum),
            RateBucket(0, -maximum),
            RateBucket(1_000, maximum),
        ];

        let restored = DomainState::from_snapshot(snapshot, at(4_000)).unwrap();
        assert_eq!(restored.expired_buckets, 2);
        assert_eq!(restored.state.counters().virtual_clicks, u64::MAX);
        assert_eq!(restored.state.clicks_per_hour(), u128::from(u64::MAX));
        assert_eq!(restored.state.rate().snapshot().buckets.len(), 1);
        assert_eq!(
            u64::try_from(restored.state.clicks_per_hour()),
            Ok(u64::MAX)
        );
    }

    #[test]
    fn snapshot_restore_rejects_a_rate_outside_the_domain_invariant() {
        let maximum = i128::from(u64::MAX);
        let mut state = state_with_counters(0, u64::MAX);
        state.sequence = 1;
        let mut snapshot = state.snapshot();
        snapshot.rate.buckets = vec![RateBucket(1_000, maximum), RateBucket(1_000, maximum)];
        assert!(matches!(
            DomainState::from_snapshot(snapshot.clone(), at(1_000)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        snapshot.rate.buckets = vec![RateBucket(1_000, maximum * 2)];
        assert!(matches!(
            DomainState::from_snapshot(snapshot.clone(), at(1_000)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        // La somme totale vaut `maximum`, mais le suffixe des deux dernières
        // cases vaut `2 * maximum` et deviendrait vivant après expiration de la
        // première case. La restauration doit donc refuser ce snapshot aussi.
        snapshot.rate.buckets = vec![
            RateBucket(1_000, -maximum),
            RateBucket(1_001, maximum),
            RateBucket(1_002, maximum),
        ];
        assert!(matches!(
            DomainState::from_snapshot(snapshot, at(1_002)),
            Err(DomainError::InvalidSnapshot(_))
        ));
    }

    #[test]
    fn snapshot_restore_rejects_invalid_metadata_and_unknown_fields() {
        let mut state = DomainState::new(7);
        state.click(at(0)).unwrap();
        let save = state.begin_save(at(0)).unwrap().unwrap();
        state.complete_save(&save.ticket, true).unwrap();
        let snapshot = state.snapshot();

        let mut wrong_schema = snapshot.clone();
        wrong_schema.schema = 3;
        assert!(matches!(
            DomainState::from_snapshot(wrong_schema, at(1)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        let mut wrong_epoch = snapshot.clone();
        wrong_epoch.epoch = "invalide".to_string();
        assert!(matches!(
            DomainState::from_snapshot(wrong_epoch, at(1)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        let mut uppercase_epoch = snapshot.clone();
        uppercase_epoch.epoch = "A".repeat(32);
        assert!(matches!(
            DomainState::from_snapshot(uppercase_epoch, at(1)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        let mut wrong_sequence = snapshot.clone();
        wrong_sequence.sequence = 0;
        assert!(matches!(
            DomainState::from_snapshot(wrong_sequence, at(1)),
            Err(DomainError::InvalidSnapshot(_))
        ));

        let mut value = serde_json::to_value(&snapshot).unwrap();
        value["champ_inconnu"] = serde_json::json!(true);
        assert!(serde_json::from_value::<DomainSnapshot>(value).is_err());

        let mut badge_state = DomainState::new(7);
        badge_state.adjust_virtual(500, at(0)).unwrap();
        let mut nested = serde_json::to_value(badge_state.snapshot()).unwrap();
        nested["inventory"]["definitions"][0]["kind"]["Badge"]["champ_inconnu"] =
            serde_json::json!(true);
        assert!(serde_json::from_value::<DomainSnapshot>(nested).is_err());
    }

    #[test]
    fn failed_reset_rolls_back_when_no_click_arrived() {
        let mut state = DomainState::new(7);
        state.click(at(0)).unwrap();
        let save = state.begin_save(at(0)).unwrap().unwrap();
        state.complete_save(&save.ticket, true).unwrap();
        let before = state.snapshot();

        let reset = state.begin_reset(8, at(1)).unwrap();
        assert_eq!(
            state.complete_reset(&reset, false).unwrap(),
            ResetCompletion::RolledBack
        );
        assert_eq!(state.metadata().epoch, 7);
        assert_eq!(state.snapshot(), before);
        assert!(state.is_dirty());
    }

    #[test]
    fn failed_reset_with_a_click_keeps_the_new_epoch_for_retry() {
        let mut state = DomainState::new(7);
        let reset = state.begin_reset(8, at(0)).unwrap();
        state.click(at(1)).unwrap();

        assert_eq!(
            state.complete_reset(&reset, false).unwrap(),
            ResetCompletion::RetryRequired
        );
        assert_eq!(state.metadata().epoch, 8);
        assert_eq!(state.counters().real, 1);
        assert!(matches!(
            state.begin_save(at(2)),
            Err(DomainError::ResetInFlight)
        ));

        assert_eq!(
            state.complete_reset(&reset, true).unwrap(),
            ResetCompletion::Persisted
        );
        assert!(state.is_dirty());
        let next = state.begin_save(at(2)).unwrap().unwrap();
        assert_eq!(next.ticket.snapshot.sequence, 2);
        assert_eq!(next.ticket.snapshot.counters.real, 1);
        state.complete_save(&next.ticket, true).unwrap();
        assert!(!state.is_dirty());
    }

    #[test]
    fn metadata_overflows_are_rejected_before_mutation() {
        let mut sequence_overflow = DomainState::new(7);
        sequence_overflow.sequence = u64::MAX;
        assert_eq!(
            sequence_overflow.begin_save(at(0)).unwrap_err(),
            DomainError::SequenceOverflow
        );
        assert_eq!(sequence_overflow.metadata().sequence, u64::MAX);

        let mut generation_overflow = DomainState::new(7);
        generation_overflow.generation = u64::MAX;
        assert_eq!(
            generation_overflow.begin_reset(8, at(0)).unwrap_err(),
            DomainError::GenerationOverflow
        );
        assert_eq!(generation_overflow.metadata().epoch, 7);
        assert_eq!(generation_overflow.metadata().generation, u64::MAX);
        assert_eq!(generation_overflow.counters().real, 0);
    }
}
