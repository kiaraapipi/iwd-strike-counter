use crate::{
    core::SharedState,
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
