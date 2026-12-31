//! État vivant V2 partagé par la capture, le saver, le réseau et l'IHM.
//!
//! `DomainState` est la seule source de vérité. `LocalState` est une projection
//! réseau sans compteur réel. Les erreurs de projection sont signalées sans
//! annuler une mutation locale déjà validée par le domaine.

use crate::{
    core::v2::{
        DomainError, DomainMetadata, DomainOutcome, DomainState, EventEnvelope, ResetCompletion,
        ResetTicket, SavePreparation, SaveTicket,
    },
    inventory::InventorySnapshot,
    net::{LocalIdentity, LocalState, NetError, RankedPeer, RegistrySnapshot, StateResponse},
    rate::RateTime,
};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone)]
pub struct Published<T> {
    pub value: T,
    pub projection_error: Option<String>,
}

impl<T> Published<T> {
    fn new(value: T, projection: Result<(), NetError>) -> Self {
        Self {
            value,
            projection_error: projection.err().map(|error| error.to_string()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DomainView {
    #[allow(dead_code)] // Métadonnée conservée pour les recettes de Reset.
    pub metadata: DomainMetadata,
    #[allow(dead_code)] // Compteur réel conservé pour les recettes de capture.
    pub real: u64,
    pub virtual_clicks: u64,
    #[allow(dead_code)] // Taux conservé pour les recettes de projection réseau.
    pub clicks_per_hour: u128,
    pub current_badge: Option<usize>,
    pub inventory: InventorySnapshot,
    #[allow(dead_code)] // Drapeau conservé pour les recettes de sauvegarde.
    pub dirty: bool,
}

#[derive(Debug, Clone)]
pub struct ResetPreparation {
    pub ticket: ResetTicket,
    pub previous_epoch: u128,
}

/// Horloge monotone adossée à `Instant`, avec l'horloge Unix conservée dans
/// chaque case du taux. La base monotone proche du temps Unix permet de restaurer
/// correctement l'âge des cases persistées au démarrage suivant.
#[derive(Debug, Clone)]
pub struct MonotonicClock {
    started: Instant,
    monotonic_base: u64,
}

impl MonotonicClock {
    pub fn new() -> Self {
        let unix = unix_seconds();
        Self {
            started: Instant::now(),
            monotonic_base: unix.max(0) as u64,
        }
    }

    pub fn now(&self) -> RateTime {
        RateTime::new(
            self.monotonic_base
                .saturating_add(self.started.elapsed().as_secs()),
            unix_seconds(),
        )
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

fn unix_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(error) => -i64::try_from(error.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

#[derive(Clone)]
pub struct SharedV2 {
    domain: Arc<Mutex<DomainState>>,
    local: Arc<Mutex<LocalState>>,
    clock: MonotonicClock,
}

impl SharedV2 {
    pub fn new(state: DomainState, clock: MonotonicClock) -> Result<Self, NetError> {
        let local = LocalState::from_domain(&state)?;
        Ok(Self {
            domain: Arc::new(Mutex::new(state)),
            local: Arc::new(Mutex::new(local)),
            clock,
        })
    }

    pub fn local(&self) -> Arc<Mutex<LocalState>> {
        Arc::clone(&self.local)
    }

    pub fn now(&self) -> RateTime {
        self.clock.now()
    }

    pub fn view(&self) -> DomainView {
        let state = lock_domain(&self.domain);
        let metadata = state.metadata();
        let counters = state.counters();
        DomainView {
            metadata,
            real: counters.real,
            virtual_clicks: counters.virtual_clicks,
            clicks_per_hour: state.clicks_per_hour(),
            current_badge: state.current_badge_index(),
            inventory: state.inventory().snapshot(),
            dirty: state.is_dirty(),
        }
    }

    /// Classement hors ligne recalculé depuis le domaine, jamais depuis un
    /// ancien état V1. Une seule ligne réelle est retournée.
    pub fn local_registry(&self, identity: &LocalIdentity) -> Result<RegistrySnapshot, NetError> {
        let state = lock_domain(&self.domain);
        let local = LocalState::from_domain(&state)?;
        let response = StateResponse::from_local(identity, &local)?;
        Ok(RegistrySnapshot {
            rows: vec![RankedPeer::local(&response)],
            pending: 0,
            incompatible: Vec::new(),
        })
    }

    pub fn validate_event(&self, envelope: &EventEnvelope) -> bool {
        lock_domain(&self.domain).validate_event(envelope).is_ok()
    }

    pub fn click(&self) -> Result<Published<DomainOutcome>, DomainError> {
        self.click_at(self.now())
    }

    fn click_at(&self, at: RateTime) -> Result<Published<DomainOutcome>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let outcome = state.click(at)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(outcome, projection))
    }

    pub fn advance_time(&self) -> Result<Published<DomainOutcome>, DomainError> {
        self.advance_time_at(self.now())
    }

    fn advance_time_at(&self, at: RateTime) -> Result<Published<DomainOutcome>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let outcome = state.advance_time(at)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(outcome, projection))
    }

    pub fn adjust_virtual_to(&self, total: u64) -> Result<Published<DomainOutcome>, DomainError> {
        self.adjust_virtual_to_at(total, self.now())
    }

    fn adjust_virtual_to_at(
        &self,
        total: u64,
        at: RateTime,
    ) -> Result<Published<DomainOutcome>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let current = state.counters().virtual_clicks;
        let delta = i128::from(total) - i128::from(current);
        let outcome = state.adjust_virtual(delta, at)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(outcome, projection))
    }

    pub fn begin_save(&self) -> Result<Published<Option<SavePreparation>>, DomainError> {
        self.begin_save_at(self.now())
    }

    fn begin_save_at(
        &self,
        at: RateTime,
    ) -> Result<Published<Option<SavePreparation>>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let preparation = state.begin_save(at)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(preparation, projection))
    }

    pub fn complete_save(
        &self,
        ticket: &SaveTicket,
        persisted: bool,
    ) -> Result<Published<()>, DomainError> {
        let mut state = lock_domain(&self.domain);
        state.complete_save(ticket, persisted)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new((), projection))
    }

    pub fn begin_reset(
        &self,
        expected_virtual: u64,
        new_epoch: u128,
    ) -> Result<Published<ResetPreparation>, DomainError> {
        self.begin_reset_at(expected_virtual, new_epoch, self.now())
    }

    fn begin_reset_at(
        &self,
        expected_virtual: u64,
        new_epoch: u128,
        at: RateTime,
    ) -> Result<Published<ResetPreparation>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let previous_epoch = state.metadata().epoch;
        let ticket = state.reset_if_total_matches(expected_virtual, new_epoch, at)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(
            ResetPreparation {
                ticket,
                previous_epoch,
            },
            projection,
        ))
    }

    pub fn complete_reset(
        &self,
        ticket: &ResetTicket,
        persisted: bool,
    ) -> Result<Published<ResetCompletion>, DomainError> {
        let mut state = lock_domain(&self.domain);
        let completion = state.complete_reset(ticket, persisted)?;
        let projection = publish_locked(&state, &self.local);
        Ok(Published::new(completion, projection))
    }
}

pub fn lock_domain(shared: &Arc<Mutex<DomainState>>) -> MutexGuard<'_, DomainState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn lock_local(shared: &Arc<Mutex<LocalState>>) -> MutexGuard<'_, LocalState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Le verrou du domaine reste maintenu pendant la projection afin que l'époque,
/// la génération, la révision, le total virtuel et le taux forment un instantané
/// cohérent.
fn publish_locked(state: &DomainState, local: &Arc<Mutex<LocalState>>) -> Result<(), NetError> {
    let next = LocalState::from_domain(state)?;
    *lock_local(local) = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::v2::DomainEvent;

    fn identity() -> LocalIdentity {
        LocalIdentity {
            instance_id: "0123456789abcdef0123456789abcdef".into(),
            pseudo: "Alice".into(),
        }
    }

    fn shared() -> SharedV2 {
        SharedV2::new(DomainState::new(7), MonotonicClock::new()).unwrap()
    }

    #[test]
    fn click_updates_domain_and_network_projection_without_real_total() {
        let shared = shared();
        let published = shared.click_at(RateTime::new(10, 1_000)).unwrap();
        assert!(published.projection_error.is_none());
        assert_eq!(published.value.real, 1);
        assert_eq!(published.value.virtual_clicks, 1);
        let view = shared.view();
        assert_eq!(view.real, 1);
        assert_eq!(view.virtual_clicks, 1);
        let local = lock_local(&shared.local()).clone();
        let encoded =
            serde_json::to_value(StateResponse::from_local(&identity(), &local).unwrap()).unwrap();
        assert_eq!(encoded["clicks"], 1);
        assert!(encoded.get("real").is_none());
        assert!(encoded.get("counters").is_none());
    }

    #[test]
    fn offline_registry_has_exactly_one_real_local_row() {
        let shared = shared();
        shared.click_at(RateTime::new(10, 1_000)).unwrap();
        let registry = shared.local_registry(&identity()).unwrap();
        assert_eq!(registry.rows.len(), 1);
        assert!(registry.rows[0].is_self);
        assert_eq!(registry.rows[0].rank, 1);
        assert_eq!(registry.rows[0].clicks, 1);
        assert_eq!(registry.pending, 0);
        assert!(registry.incompatible.is_empty());
    }

    #[test]
    fn admin_decrease_preserves_current_badge_and_does_not_replay_sound() {
        let shared = shared();
        shared
            .adjust_virtual_to_at(1_000, RateTime::new(10, 1_000))
            .unwrap();
        assert_eq!(shared.view().current_badge, Some(1));
        let decreased = shared
            .adjust_virtual_to_at(0, RateTime::new(11, 1_001))
            .unwrap();
        assert_eq!(shared.view().current_badge, Some(1));
        assert!(!decreased
            .value
            .events
            .iter()
            .any(|envelope| matches!(envelope.event, DomainEvent::BadgeSound { .. })));
        let increased = shared
            .adjust_virtual_to_at(1_000, RateTime::new(12, 1_002))
            .unwrap();
        assert!(!increased
            .value
            .events
            .iter()
            .any(|envelope| matches!(envelope.event, DomainEvent::BadgeSound { .. })));
    }

    #[test]
    fn admin_full_u64_range_remains_transportable_without_touching_real_clicks() {
        let shared = shared();
        let increased = shared
            .adjust_virtual_to_at(u64::MAX, RateTime::new(10, 1_000))
            .unwrap();
        assert!(increased.projection_error.is_none());
        assert_eq!(increased.value.real, 0);
        assert_eq!(increased.value.virtual_clicks, u64::MAX);
        assert_eq!(increased.value.clicks_per_hour, u128::from(u64::MAX));
        assert!(increased.value.events.iter().any(|envelope| matches!(
            envelope.event,
            DomainEvent::AdminAdjusted { delta, .. } if delta == i128::from(u64::MAX)
        )));
        assert_eq!(lock_local(&shared.local()).clicks_per_hour, u64::MAX);

        let decreased = shared
            .adjust_virtual_to_at(0, RateTime::new(11, 1_001))
            .unwrap();
        assert!(decreased.projection_error.is_none());
        assert_eq!(decreased.value.real, 0);
        assert_eq!(decreased.value.virtual_clicks, 0);
        assert_eq!(decreased.value.clicks_per_hour, 0);
        assert_eq!(lock_local(&shared.local()).clicks_per_hour, 0);

        let increased_again = shared
            .adjust_virtual_to_at(u64::MAX, RateTime::new(12, 1_002))
            .unwrap();
        assert!(increased_again.projection_error.is_none());
        assert_eq!(increased_again.value.real, 0);
        assert_eq!(increased_again.value.clicks_per_hour, u128::from(u64::MAX));
        assert_eq!(lock_local(&shared.local()).clicks, u64::MAX);
        assert_eq!(lock_local(&shared.local()).clicks_per_hour, u64::MAX);
        assert!(!increased_again
            .value
            .events
            .iter()
            .any(|envelope| matches!(envelope.event, DomainEvent::BadgeSound { .. })));
    }

    #[test]
    fn reset_projection_changes_epoch_and_clears_counters_and_rate() {
        let shared = shared();
        shared.click_at(RateTime::new(10, 1_000)).unwrap();
        let prepared = shared
            .begin_reset_at(1, 8, RateTime::new(11, 1_001))
            .unwrap()
            .value;
        let view = shared.view();
        assert_eq!(view.metadata.epoch, 8);
        assert_eq!(view.virtual_clicks, 0);
        assert_eq!(view.clicks_per_hour, 0);
        let local = lock_local(&shared.local()).clone();
        assert_eq!(local.epoch, format!("{:032x}", 8));
        assert_eq!(local.clicks, 0);
        assert_eq!(local.clicks_per_hour, 0);
        let completed = shared.complete_reset(&prepared.ticket, true).unwrap();
        assert_eq!(completed.value, ResetCompletion::Persisted);
    }

    #[test]
    fn click_during_save_keeps_domain_dirty_after_ticket_completion() {
        let shared = shared();
        shared.click_at(RateTime::new(10, 1_000)).unwrap();
        let preparation = shared
            .begin_save_at(RateTime::new(11, 1_001))
            .unwrap()
            .value
            .unwrap();
        shared.click_at(RateTime::new(12, 1_002)).unwrap();
        shared.complete_save(&preparation.ticket, true).unwrap();
        assert!(shared.view().dirty);
        assert_eq!(shared.view().virtual_clicks, 2);
    }

    #[test]
    fn stale_event_from_previous_epoch_is_rejected() {
        let shared = shared();
        let old = shared.click_at(RateTime::new(10, 1_000)).unwrap().value;
        let envelope = old.events[0].clone();
        let prepared = shared
            .begin_reset_at(1, 8, RateTime::new(11, 1_001))
            .unwrap()
            .value;
        shared.complete_reset(&prepared.ticket, true).unwrap();
        assert!(!shared.validate_event(&envelope));
    }
}
