use crate::{
    core::{ClickOutcome, SharedState},
    message::AppEvent,
};
use egui::Context;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
    Arc, Mutex, MutexGuard,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordedClick {
    pub epoch: u128,
    pub outcome: ClickOutcome,
}

/// Enregistre le clic dans l'état partagé avant toute notification graphique.
/// La seconde vérification sous le verrou conserve le drapeau d'arrêt utilisé
/// lors de la fermeture de l'application.
pub(crate) fn record_click(
    shared: &Arc<Mutex<SharedState>>,
    ignore_clicks: &AtomicBool,
) -> Result<Option<RecordedClick>, String> {
    if ignore_clicks.load(Ordering::SeqCst) {
        return Ok(None);
    }

    let mut state = lock_shared(shared);
    if ignore_clicks.load(Ordering::SeqCst) {
        return Ok(None);
    }

    let outcome = state
        .counter
        .register_click()
        .map_err(|error| error.to_string())?;
    state.dirty = true;
    Ok(Some(RecordedClick {
        epoch: state.epoch,
        outcome,
    }))
}

/// Notifie l'interface sans conditionner le comptage à sa boucle d'affichage.
/// Retourne `false` lorsque le destinataire est déconnecté.
pub(crate) fn notify_click(
    ctx: &Context,
    events: &Sender<AppEvent>,
    shared: &Arc<Mutex<SharedState>>,
    ignore_clicks: &AtomicBool,
) -> bool {
    let event = match record_click(shared, ignore_clicks) {
        Ok(Some(click)) => AppEvent::ClickRecorded {
            epoch: click.epoch,
            outcome: click.outcome,
        },
        Ok(None) => return true,
        Err(error) => AppEvent::CounterFailed(error),
    };

    if events.send(event).is_err() {
        return false;
    }
    ctx.request_repaint();
    true
}

#[derive(Debug, Default)]
pub struct CaptureStatus {
    pub devices: Vec<String>,
    pub errors: Vec<String>,
}

/// Propriétaire du backend de capture. Sa destruction arrête la capture avant
/// que les canaux de l'application ne soient détruits.
pub struct CaptureHandle {
    status: CaptureStatus,
    shutdown: Option<Box<dyn FnOnce() + Send + 'static>>,
}

impl CaptureHandle {
    pub(crate) fn new<F>(status: CaptureStatus, shutdown: F) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        Self {
            status,
            shutdown: Some(Box::new(shutdown)),
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn without_shutdown(status: CaptureStatus) -> Self {
        Self {
            status,
            shutdown: None,
        }
    }

    pub fn status(&self) -> &CaptureStatus {
        &self.status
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

fn lock_shared(shared: &Arc<Mutex<SharedState>>) -> MutexGuard<'_, SharedState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Snapshot;
    use std::{sync::mpsc::channel, thread};

    fn shared(total: u64) -> Arc<Mutex<SharedState>> {
        Arc::new(Mutex::new(SharedState::new(Snapshot {
            epoch: 7,
            sequence: 0,
            total,
        })))
    }

    #[test]
    fn click_updates_shared_state_without_any_ui() {
        let shared = shared(41);
        let ignore = AtomicBool::new(false);
        let recorded = record_click(&shared, &ignore).unwrap().unwrap();
        assert_eq!(recorded.epoch, 7);
        assert_eq!(recorded.outcome.total, 42);
        let state = lock_shared(&shared);
        assert_eq!(state.counter.total(), 42);
        assert!(state.dirty);
    }

    #[test]
    fn notification_queue_is_not_required_for_counting() {
        let shared = shared(0);
        let ignore = AtomicBool::new(false);
        let (events, _unread_receiver) = channel();
        let ctx = Context::default();
        assert!(notify_click(&ctx, &events, &shared, &ignore));
        assert_eq!(lock_shared(&shared).counter.total(), 1);
    }

    #[test]
    fn notification_preserves_epoch_and_outcome() {
        let shared = shared(999);
        let ignore = AtomicBool::new(false);
        let (events, receiver) = channel();
        let ctx = Context::default();
        assert!(notify_click(&ctx, &events, &shared, &ignore));
        match receiver.recv().unwrap() {
            AppEvent::ClickRecorded { epoch, outcome } => {
                assert_eq!(epoch, 7);
                assert_eq!(outcome.total, 1_000);
                assert_eq!(outcome.milestone, Some(crate::core::Milestone::Every1000));
            }
            other => panic!("événement inattendu : {other:?}"),
        }
    }

    #[test]
    fn ignored_click_leaves_total_and_dirty_flag_unchanged() {
        let shared = shared(41);
        let ignore = AtomicBool::new(true);
        assert_eq!(record_click(&shared, &ignore).unwrap(), None);
        let state = lock_shared(&shared);
        assert_eq!(state.counter.total(), 41);
        assert!(!state.dirty);
    }

    #[test]
    fn concurrent_capture_threads_share_one_total() {
        let shared = shared(0);
        let ignore = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let thread_shared = Arc::clone(&shared);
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
        assert_eq!(lock_shared(&shared).counter.total(), 1_000);
    }

    #[test]
    fn overflow_is_reported_without_marking_state_dirty() {
        let shared = shared(u64::MAX);
        let ignore = AtomicBool::new(false);
        assert!(record_click(&shared, &ignore).is_err());
        let state = lock_shared(&shared);
        assert_eq!(state.counter.total(), u64::MAX);
        assert!(!state.dirty);
    }
}
