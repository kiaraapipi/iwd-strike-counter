use crate::{
    core::{CounterError, SharedState, Snapshot},
    keystore::KeyStore,
    message::{AppEvent, SaveCommand},
    storage::Storage,
};
use egui::Context;
use std::{
    sync::{
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct SaverHandle {
    sender: Sender<SaveCommand>,
    join: Option<JoinHandle<()>>,
}

impl SaverHandle {
    pub fn sender(&self) -> Sender<SaveCommand> {
        self.sender.clone()
    }

    fn shutdown(&mut self) {
        let _ = self.sender.send(SaveCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for SaverHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn spawn_saver<K: KeyStore>(
    storage: Storage<K>,
    shared: Arc<Mutex<SharedState>>,
    command_tx: Sender<SaveCommand>,
    command_rx: Receiver<SaveCommand>,
    events: Sender<AppEvent>,
    ctx: Context,
    interval: Duration,
) -> SaverHandle {
    let join = thread::Builder::new()
        .name("sauvegarde-groupee".into())
        .spawn(move || run(storage, shared, command_rx, events, ctx, interval))
        .expect("impossible de démarrer le thread de sauvegarde");
    SaverHandle {
        sender: command_tx,
        join: Some(join),
    }
}

fn run<K: KeyStore>(
    storage: Storage<K>,
    shared: Arc<Mutex<SharedState>>,
    commands: Receiver<SaveCommand>,
    events: Sender<AppEvent>,
    ctx: Context,
    interval: Duration,
) {
    loop {
        match commands.recv_timeout(interval) {
            Ok(SaveCommand::Reset) => reset(&storage, &shared, &events, &ctx),
            Ok(SaveCommand::SetTotal(total)) => set_total(&storage, &shared, &events, &ctx, total),
            Ok(SaveCommand::Shutdown) => {
                save_if_dirty(&storage, &shared, &events, &ctx);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {
                save_if_dirty(&storage, &shared, &events, &ctx);
            }
            Err(RecvTimeoutError::Disconnected) => {
                save_if_dirty(&storage, &shared, &events, &ctx);
                break;
            }
        }
    }
}

fn save_if_dirty<K: KeyStore>(
    storage: &Storage<K>,
    shared: &Arc<Mutex<SharedState>>,
    events: &Sender<AppEvent>,
    ctx: &Context,
) {
    let next = {
        let mut state = lock_shared(shared);
        match state.next_snapshot() {
            Ok(next) => next,
            Err(error) => {
                state.mark_save_failed();
                drop(state);
                notify(
                    events,
                    ctx,
                    AppEvent::SaveFailed(format!("Préparation impossible : {error}")),
                );
                return;
            }
        }
    };

    let Some(snapshot) = next else {
        return;
    };
    if let Err(error) = storage.save(&snapshot) {
        lock_shared(shared).mark_save_failed();
        notify(
            events,
            ctx,
            AppEvent::SaveFailed(format!("Sauvegarde impossible : {error}")),
        );
    }
}

fn set_total<K: KeyStore>(
    storage: &Storage<K>,
    shared: &Arc<Mutex<SharedState>>,
    events: &Sender<AppEvent>,
    ctx: &Context,
    total: u64,
) {
    let result = {
        let mut state = lock_shared(shared);
        let sequence = match state.sequence.checked_add(1) {
            Some(sequence) => sequence,
            None => {
                drop(state);
                notify(
                    events,
                    ctx,
                    AppEvent::TotalSetFinished(Err(CounterError::SequenceOverflow.to_string())),
                );
                return;
            }
        };
        let snapshot = Snapshot {
            epoch: state.epoch,
            sequence,
            total,
        };
        match storage.save(&snapshot) {
            Ok(()) => {
                state.apply_total(snapshot);
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        }
    };
    notify(events, ctx, AppEvent::TotalSetFinished(result));
}

fn reset<K: KeyStore>(
    storage: &Storage<K>,
    shared: &Arc<Mutex<SharedState>>,
    events: &Sender<AppEvent>,
    ctx: &Context,
) {
    let old_epoch = lock_shared(shared).epoch;
    let result = match storage.reset(old_epoch) {
        Ok(outcome) => {
            lock_shared(shared).apply_reset(outcome.snapshot);
            Ok(outcome.warning)
        }
        Err(error) => Err(error.to_string()),
    };
    notify(events, ctx, AppEvent::ResetFinished(result));
}

fn notify(events: &Sender<AppEvent>, ctx: &Context, event: AppEvent) {
    if let Err(error) = events.send(event) {
        eprintln!("Événement interne non distribué : {error}");
        return;
    }
    ctx.request_repaint();
}

fn lock_shared(shared: &Arc<Mutex<SharedState>>) -> MutexGuard<'_, SharedState> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keystore::{generate_epoch, memory::MemoryKeyStore};
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::mpsc::channel,
    };

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "iwd-clicker-counter-saver-test-{}-{epoch:032x}",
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

    #[test]
    fn set_total_persists_replaces_dirty_clicks_and_notifies() {
        let dir = TestDir::new();
        let storage = Storage::new(dir.path().to_path_buf(), MemoryKeyStore::default());
        let initial = storage.load_or_create().unwrap().snapshot;
        let shared = Arc::new(Mutex::new(SharedState::new(initial)));
        {
            let mut state = lock_shared(&shared);
            state.counter.register_click().unwrap();
            state.dirty = true;
        }
        let (events, received) = channel();
        let ctx = Context::default();

        set_total(&storage, &shared, &events, &ctx, 499);

        match received.try_recv().unwrap() {
            AppEvent::TotalSetFinished(Ok(())) => {}
            other => panic!("événement inattendu : {other:?}"),
        }
        {
            let state = lock_shared(&shared);
            assert_eq!(state.counter.total(), 499);
            assert_eq!(state.sequence, initial.sequence + 1);
            assert!(!state.dirty);
        }
        let persisted = storage.load_or_create().unwrap().snapshot;
        assert_eq!(persisted.epoch, initial.epoch);
        assert_eq!(persisted.sequence, initial.sequence + 1);
        assert_eq!(persisted.total, 499);
    }

    struct BlockingDeleteKeyStore {
        inner: MemoryKeyStore,
        delete_started: std::sync::mpsc::Sender<()>,
        delete_release: Mutex<std::sync::mpsc::Receiver<()>>,
    }

    impl KeyStore for BlockingDeleteKeyStore {
        fn load(&self, epoch: u128) -> Result<[u8; 32], crate::keystore::KeyStoreError> {
            self.inner.load(epoch)
        }

        fn store_new(
            &self,
            epoch: u128,
            key: &[u8; 32],
        ) -> Result<(), crate::keystore::KeyStoreError> {
            self.inner.store_new(epoch, key)
        }

        fn delete(&self, epoch: u128) -> Result<(), crate::keystore::KeyStoreError> {
            self.delete_started.send(()).unwrap();
            self.delete_release
                .lock()
                .unwrap()
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("libération du Delete de test absente");
            self.inner.delete(epoch)
        }
    }

    /// Caractérisation du comportement actuel, pas une validation du Reset.
    /// Le clic capturé pendant `storage.reset` est actuellement écrasé par
    /// `apply_reset`. Le lot 1 devra le séquencer dans la nouvelle époque et
    /// modifier cette attente avec le correctif correspondant.
    #[test]
    fn lot0_characterization_click_during_reset_is_currently_overwritten() {
        let dir = TestDir::new();
        let (delete_started_tx, delete_started_rx) = channel();
        let (delete_release_tx, delete_release_rx) = channel();
        let keys = BlockingDeleteKeyStore {
            inner: MemoryKeyStore::default(),
            delete_started: delete_started_tx,
            delete_release: Mutex::new(delete_release_rx),
        };
        let storage = Storage::new(dir.path().to_path_buf(), keys);
        let initial = storage.load_or_create().unwrap().snapshot;
        let shared = Arc::new(Mutex::new(SharedState::new(initial)));
        let (events, received) = channel();
        let ctx = Context::default();
        let reset_shared = Arc::clone(&shared);

        let handle = std::thread::spawn(move || {
            reset(&storage, &reset_shared, &events, &ctx);
        });

        delete_started_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("le Reset de test n’a pas atteint Delete");
        let ignore = std::sync::atomic::AtomicBool::new(false);
        let recorded = crate::capture::record_click(&shared, &ignore)
            .unwrap()
            .unwrap();
        assert_eq!(recorded.epoch, initial.epoch);
        assert_eq!(recorded.outcome.total, initial.total + 1);

        delete_release_tx.send(()).unwrap();
        handle.join().unwrap();
        match received.try_recv().unwrap() {
            AppEvent::ResetFinished(Ok(_)) => {}
            other => panic!("événement inattendu : {other:?}"),
        }

        let state = lock_shared(&shared);
        assert_ne!(state.epoch, initial.epoch);
        assert_eq!(state.sequence, 1);
        assert_eq!(state.counter.total(), 0);
        assert!(!state.dirty);
    }
}
