use crate::{
    core::v2::DomainOutcome,
    message::AppEvent,
    runtime::{Published, SharedV2},
};
use egui::Context;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
    RwLock,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::spawn_capture;
#[cfg(not(any(target_os = "linux", windows)))]
pub use unsupported::spawn_capture;
#[cfg(windows)]
pub use windows::spawn_capture;

/// Enregistre le clic dans le domaine avant toute notification graphique.
/// Aucun JSON, chiffrement, fichier ou attente disque n'est effectué ici.
pub(crate) fn record_click(
    shared: &SharedV2,
    ignore_clicks: &AtomicBool,
) -> Result<Option<Published<DomainOutcome>>, String> {
    if ignore_clicks.load(Ordering::SeqCst) {
        return Ok(None);
    }

    shared.click().map(Some).map_err(|error| error.to_string())
}

/// Notifie l'interface sans conditionner le comptage à sa boucle d'affichage.
/// Retourne `false` lorsque le destinataire est déconnecté.
pub(crate) fn notify_click(
    ctx: &Context,
    events: &Sender<AppEvent>,
    shared: &SharedV2,
    ignore_clicks: &AtomicBool,
) -> bool {
    match record_click(shared, ignore_clicks) {
        Ok(Some(published)) => {
            let Published {
                value,
                projection_error,
            } = published;
            if events.send(AppEvent::DomainEvents(value.events)).is_err() {
                return false;
            }
            if let Some(error) = projection_error {
                if events
                    .send(AppEvent::NetworkWarning(format!(
                        "Projection réseau non actualisée : {error}"
                    )))
                    .is_err()
                {
                    return false;
                }
            }
        }
        Ok(None) => return true,
        Err(error) => {
            if events.send(AppEvent::CounterFailed(error)).is_err() {
                return false;
            }
        }
    }

    ctx.request_repaint();
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptureStatus {
    /// Nom du seul backend autorisé à produire des clics physiques.
    pub backend: String,
    pub active: bool,
    pub scanning: bool,
    pub devices: Vec<String>,
    pub errors: Vec<String>,
    pub can_retry: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaptureCommand {
    Retry,
}

pub(crate) type SharedCaptureStatus = std::sync::Arc<RwLock<CaptureStatus>>;

pub(crate) fn shared_capture_status(status: CaptureStatus) -> SharedCaptureStatus {
    std::sync::Arc::new(RwLock::new(status))
}

pub(crate) fn update_capture_status(
    status: &SharedCaptureStatus,
    update: impl FnOnce(&mut CaptureStatus),
) {
    let mut guard = status
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    update(&mut guard);
}

/// Propriétaire du backend de capture. Sa destruction arrête la capture avant
/// que les canaux de l'application ne soient détruits.
pub struct CaptureHandle {
    status: SharedCaptureStatus,
    commands: Option<Sender<CaptureCommand>>,
    #[cfg(windows)]
    restart: Option<Box<dyn FnOnce() -> CaptureHandle + Send>>,
    shutdown: Option<Box<dyn FnOnce() + Send + 'static>>,
}

impl CaptureHandle {
    pub(crate) fn with_shared_status<F>(
        status: SharedCaptureStatus,
        commands: Option<Sender<CaptureCommand>>,
        shutdown: F,
    ) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        Self {
            status,
            commands,
            #[cfg(windows)]
            restart: None,
            shutdown: Some(Box::new(shutdown)),
        }
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub(crate) fn without_shutdown(status: CaptureStatus) -> Self {
        Self {
            status: shared_capture_status(status),
            commands: None,
            shutdown: None,
        }
    }

    pub fn status(&self) -> CaptureStatus {
        let status = self
            .status
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        #[cfg(windows)]
        let status = windows::with_pointer_presence(status);
        status
    }

    pub fn retry(&mut self) -> Result<(), String> {
        #[cfg(windows)]
        if let Some(restart) = self.restart.take() {
            *self = restart();
            return Ok(());
        }
        let commands = self
            .commands
            .as_ref()
            .ok_or_else(|| "Ce backend ne propose pas de réessai manuel".to_string())?;
        commands
            .send(CaptureCommand::Retry)
            .map_err(|_| "Le thread de capture est arrêté".to_string())
    }

    pub fn shutdown(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            shutdown();
        }
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::v2::{DomainEvent, DomainState, DOMAIN_SCHEMA},
        inventory::InventorySnapshot,
        rate::{RateSnapshot, RateTime},
        runtime::MonotonicClock,
    };
    use std::{
        sync::{mpsc::channel, Arc},
        thread,
    };

    fn clean_shared(total: u64) -> SharedV2 {
        let mut state = DomainState::new(7);
        if total > 0 {
            state
                .adjust_virtual(i128::from(total), RateTime::new(0, 0))
                .unwrap();
        }
        let preparation = state.begin_save(RateTime::new(1, 1)).unwrap().unwrap();
        state.complete_save(&preparation.ticket, true).unwrap();
        SharedV2::new(state, MonotonicClock::new()).unwrap()
    }

    #[test]
    fn one_physical_click_adds_exactly_one_real_and_one_virtual_click() {
        let shared = clean_shared(41);
        let ignore = AtomicBool::new(false);
        let recorded = record_click(&shared, &ignore).unwrap().unwrap();
        assert_eq!(recorded.value.real, 1);
        assert_eq!(recorded.value.virtual_clicks, 42);
        let view = shared.view();
        assert_eq!(view.real, 1);
        assert_eq!(view.virtual_clicks, 42);
        assert!(view.dirty);
    }

    #[test]
    fn notification_queue_is_not_required_for_counting() {
        let shared = clean_shared(0);
        let ignore = AtomicBool::new(false);
        let (events, _unread_receiver) = channel();
        let ctx = Context::default();
        assert!(notify_click(&ctx, &events, &shared, &ignore));
        assert_eq!(shared.view().real, 1);
        assert_eq!(shared.view().virtual_clicks, 1);
    }

    #[test]
    fn notification_preserves_domain_epoch_and_outcome() {
        let shared = clean_shared(999);
        let ignore = AtomicBool::new(false);
        let (events, receiver) = channel();
        let ctx = Context::default();
        assert!(notify_click(&ctx, &events, &shared, &ignore));
        match receiver.recv().unwrap() {
            AppEvent::DomainEvents(envelopes) => {
                assert!(envelopes.iter().all(|envelope| envelope.epoch == 7));
                assert!(envelopes.iter().any(|envelope| matches!(
                    envelope.event,
                    DomainEvent::Click {
                        real: 1,
                        virtual_clicks: 1_000
                    }
                )));
            }
            other => panic!("événement inattendu : {other:?}"),
        }
    }

    #[test]
    fn ignored_click_leaves_total_and_dirty_flag_unchanged() {
        let shared = clean_shared(41);
        let ignore = AtomicBool::new(true);
        assert!(record_click(&shared, &ignore).unwrap().is_none());
        let view = shared.view();
        assert_eq!(view.virtual_clicks, 41);
        assert!(!view.dirty);
    }

    #[test]
    fn concurrent_capture_threads_share_one_domain() {
        let shared = clean_shared(0);
        let ignore = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let thread_shared = shared.clone();
            let thread_ignore = Arc::clone(&ignore);
            threads.push(thread::spawn(move || {
                for _ in 0..250 {
                    assert!(record_click(&thread_shared, &thread_ignore)
                        .unwrap()
                        .is_some());
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(shared.view().real, 1_000);
        assert_eq!(shared.view().virtual_clicks, 1_000);
    }

    #[test]
    fn overflow_is_reported_without_marking_state_dirty() {
        let snapshot = crate::core::v2::DomainSnapshot {
            schema: DOMAIN_SCHEMA,
            epoch: format!("{:032x}", 7),
            generation: 0,
            sequence: 1,
            revision: 0,
            counters: crate::core::v2::Counters {
                real: u64::MAX,
                virtual_clicks: 0,
            },
            inventory: InventorySnapshot {
                definitions: Vec::new(),
                items: Vec::new(),
            },
            rate: RateSnapshot {
                bucket_seconds: 1,
                buckets: Vec::new(),
            },
        };
        let restored = DomainState::from_snapshot(snapshot, RateTime::new(10, 1_000))
            .unwrap()
            .state;
        let shared = SharedV2::new(restored, MonotonicClock::new()).unwrap();
        let ignore = AtomicBool::new(false);
        assert!(record_click(&shared, &ignore).is_err());
        let view = shared.view();
        assert_eq!(view.real, u64::MAX);
        assert_eq!(view.virtual_clicks, 0);
        assert!(!view.dirty);
    }
}
