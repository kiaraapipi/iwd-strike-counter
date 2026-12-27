//! Sauvegarde V2 sérialisée. Le repository travaille hors du verrou du domaine ;
//! les clics capturés pendant les écritures restent vivants et conservent `dirty`.

use crate::{
    core::v2::ResetCompletion,
    keystore::generate_epoch,
    message::{AppEvent, SaveCommand},
    repository::{ResetOutcome, SizeStatus, StateRepository},
    runtime::{ResetPreparation, SharedV2},
};
use egui::Context;
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::Duration,
};

const RESET_RETRY_INTERVAL: Duration = Duration::from_secs(1);
const SHUTDOWN_RESET_ATTEMPTS: usize = 3;

pub struct SaverHandle {
    sender: Sender<SaveCommand>,
    join: Option<JoinHandle<()>>,
}

impl SaverHandle {
    pub fn sender(&self) -> Sender<SaveCommand> {
        self.sender.clone()
    }

    pub fn shutdown(&mut self) {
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

pub fn spawn_saver<R: StateRepository>(
    repository: R,
    shared: SharedV2,
    command_tx: Sender<SaveCommand>,
    command_rx: Receiver<SaveCommand>,
    events: Sender<AppEvent>,
    ctx: Context,
    interval: Duration,
) -> SaverHandle {
    let join = thread::Builder::new()
        .name("sauvegarde-groupee".into())
        .spawn(move || run(repository, shared, command_rx, events, ctx, interval))
        .expect("impossible de démarrer le thread de sauvegarde");
    SaverHandle {
        sender: command_tx,
        join: Some(join),
    }
}

fn run<R: StateRepository>(
    repository: R,
    shared: SharedV2,
    commands: Receiver<SaveCommand>,
    events: Sender<AppEvent>,
    ctx: Context,
    interval: Duration,
) {
    let mut pending_reset: Option<ResetPreparation> = None;
    loop {
        let timeout = if pending_reset.is_some() {
            RESET_RETRY_INTERVAL
        } else {
            interval
        };
        match commands.recv_timeout(timeout) {
            Ok(SaveCommand::Reset { expected_virtual }) => {
                if pending_reset.is_some() {
                    notify(
                        &events,
                        &ctx,
                        AppEvent::SaveFailed("Un Reset est déjà en cours de persistance.".into()),
                    );
                    continue;
                }
                match start_reset(&repository, &shared, &events, &ctx, expected_virtual) {
                    ResetAttempt::Retry(preparation) => pending_reset = Some(preparation),
                    ResetAttempt::Done => {}
                }
            }
            Ok(SaveCommand::SetTotal(total)) => {
                if pending_reset.is_some() {
                    notify(
                        &events,
                        &ctx,
                        AppEvent::TotalSetFinished(Err(
                            "Modification refusée pendant la persistance du Reset.".into(),
                        )),
                    );
                } else {
                    set_total(&repository, &shared, &events, &ctx, total);
                }
            }
            Ok(SaveCommand::Shutdown) => {
                shutdown(&repository, &shared, &events, &ctx, &mut pending_reset);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(preparation) = pending_reset.take() {
                    match attempt_reset(&repository, &shared, &events, &ctx, preparation) {
                        ResetAttempt::Retry(preparation) => pending_reset = Some(preparation),
                        ResetAttempt::Done => {}
                    }
                } else {
                    let _ = save_if_dirty(&repository, &shared, &events, &ctx);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                shutdown(&repository, &shared, &events, &ctx, &mut pending_reset);
                break;
            }
        }
    }
}

fn shutdown<R: StateRepository>(
    repository: &R,
    shared: &SharedV2,
    events: &Sender<AppEvent>,
    ctx: &Context,
    pending_reset: &mut Option<ResetPreparation>,
) {
    for attempt in 0..SHUTDOWN_RESET_ATTEMPTS {
        let Some(preparation) = pending_reset.take() else {
            break;
        };
        match attempt_reset(repository, shared, events, ctx, preparation) {
            ResetAttempt::Retry(preparation) => {
                *pending_reset = Some(preparation);
                if attempt + 1 < SHUTDOWN_RESET_ATTEMPTS {
                    thread::sleep(Duration::from_millis(50));
                }
            }
            ResetAttempt::Done => break,
        }
    }

    if pending_reset.is_some() {
        // Ne jamais faire de rollback aveugle ni lancer begin_save pendant le Reset.
        notify(
            events,
            ctx,
            AppEvent::SaveFailed(
                "Fermeture avec un Reset dont la persistance reste incertaine. "
                    .to_string()
                    + "Au prochain démarrage, le repository vérifiera le fichier principal et sa copie.",
            ),
        );
        return;
    }
    let _ = save_if_dirty(repository, shared, events, ctx);
}

enum ResetAttempt {
    Retry(ResetPreparation),
    Done,
}

fn start_reset<R: StateRepository>(
    repository: &R,
    shared: &SharedV2,
    events: &Sender<AppEvent>,
    ctx: &Context,
    expected_virtual: u64,
) -> ResetAttempt {
    let published = match shared.begin_reset(expected_virtual, generate_epoch()) {
        Ok(published) => published,
        Err(error) => {
            notify(
                events,
                ctx,
                AppEvent::ResetFinished(Err(error.to_string())),
            );
            return ResetAttempt::Done;
        }
    };
    notify_projection(events, ctx, published.projection_error);
    attempt_reset(repository, shared, events, ctx, published.value)
}

fn attempt_reset<R: StateRepository>(
    repository: &R,
    shared: &SharedV2,
    events: &Sender<AppEvent>,
    ctx: &Context,
    preparation: ResetPreparation,
) -> ResetAttempt {
    let ResetPreparation {
        ticket,
        previous_epoch,
    } = preparation;
    let new_epoch = u128::from_str_radix(&ticket.snapshot.epoch, 16).ok();
    match repository.reset(&ticket.snapshot, previous_epoch) {
        Ok(outcome) => {
            match shared.complete_reset(&ticket, true) {
                Ok(published) => {
                    notify_projection(events, ctx, published.projection_error);
                    if published.value != ResetCompletion::Persisted {
                        notify(
                            events,
                            ctx,
                            AppEvent::ResetFinished(Err(
                                "Achèvement du Reset inattendu après persistance".into(),
                            )),
                        );
                        return ResetAttempt::Done;
                    }
                }
                Err(error) => {
                    notify(
                        events,
                        ctx,
                        AppEvent::ResetFinished(Err(format!(
                            "Reset persisté, mais achèvement du domaine impossible : {error}"
                        ))),
                    );
                    return ResetAttempt::Done;
                }
            }
            notify_domain(events, ctx, ticket.outcome.events.clone());
            notify_reset_warnings(events, ctx, &outcome);
            notify(events, ctx, AppEvent::ResetFinished(Ok(outcome.warnings)));
            ResetAttempt::Done
        }
        Err(error) if error.reset_may_be_persisted() => {
            notify(
                events,
                ctx,
                AppEvent::SaveFailed(format!(
                    "Persistance du Reset incertaine ({error}) ; nouvelle tentative sans rollback."
                )),
            );
            ResetAttempt::Retry(ResetPreparation {
                ticket,
                previous_epoch,
            })
        }
        Err(error) => {
            match shared.complete_reset(&ticket, false) {
                Ok(published) => {
                    notify_projection(events, ctx, published.projection_error);
                    match published.value {
                        ResetCompletion::RolledBack => {
                            let mut message = error.to_string();
                            if let Some(new_epoch) = new_epoch {
                                if let Err(cleanup) = repository.discard_epoch(new_epoch) {
                                    message.push_str(&format!(
                                        " ; ancienne nouvelle clé non supprimée : {cleanup}"
                                    ));
                                }
                            }
                            notify(
                                events,
                                ctx,
                                AppEvent::ResetFinished(Err(message)),
                            );
                            // L'ancienne époque est de nouveau vivante et dirty :
                            // une sauvegarde conservative est tentée immédiatement.
                            let _ = save_if_dirty(repository, shared, events, ctx);
                            ResetAttempt::Done
                        }
                        ResetCompletion::RetryRequired => {
                            notify(
                                events,
                                ctx,
                                AppEvent::SaveFailed(format!(
                                    "Des clics sont arrivés pendant le Reset ({error}) ; "
                                        .to_string()
                                        + "ils sont conservés dans la nouvelle époque et la persistance sera réessayée."
                                )),
                            );
                            ResetAttempt::Retry(ResetPreparation {
                                ticket,
                                previous_epoch,
                            })
                        }
                        ResetCompletion::Persisted => ResetAttempt::Done,
                    }
                }
                Err(completion_error) => {
                    notify(
                        events,
                        ctx,
                        AppEvent::ResetFinished(Err(format!(
                            "Échec du Reset ({error}) et achèvement impossible ({completion_error})"
                        ))),
                    );
                    ResetAttempt::Done
                }
            }
        }
    }
}

fn set_total<R: StateRepository>(
    repository: &R,
    shared: &SharedV2,
    events: &Sender<AppEvent>,
    ctx: &Context,
    total: u64,
) {
    let published = match shared.adjust_virtual_to(total) {
        Ok(published) => published,
        Err(error) => {
            notify(
                events,
                ctx,
                AppEvent::TotalSetFinished(Err(error.to_string())),
            );
            return;
        }
    };
    notify_projection(events, ctx, published.projection_error);
    notify_domain(events, ctx, published.value.events);
    let result = match save_if_dirty(repository, shared, events, ctx) {
        Ok(_) => Ok(()),
        Err(error) => Err(format!(
            "Total virtuel appliqué localement, mais sauvegarde impossible : {error}"
        )),
    };
    notify(events, ctx, AppEvent::TotalSetFinished(result));
}

fn save_if_dirty<R: StateRepository>(
    repository: &R,
    shared: &SharedV2,
    events: &Sender<AppEvent>,
    ctx: &Context,
) -> Result<Option<crate::repository::SaveOutcome>, String> {
    let published = match shared.begin_save() {
        Ok(published) => published,
        Err(error) => {
            let message = format!("Préparation impossible : {error}");
            notify(events, ctx, AppEvent::SaveFailed(message.clone()));
            return Err(message);
        }
    };
    notify_projection(events, ctx, published.projection_error);
    if let Some(preparation) = published.value.as_ref() {
        notify_domain(events, ctx, preparation.outcome.events.clone());
    }
    let Some(preparation) = published.value else {
        return Ok(None);
    };

    let saved = repository.save(&preparation.ticket.snapshot);
    let persisted = saved.is_ok();
    if let Err(error) = shared.complete_save(&preparation.ticket, persisted) {
        let message = format!("Achèvement de sauvegarde impossible : {error}");
        notify(events, ctx, AppEvent::SaveFailed(message.clone()));
        return Err(message);
    }

    match saved {
        Ok(outcome) => {
            if outcome.size == SizeStatus::Warning {
                notify(
                    events,
                    ctx,
                    AppEvent::SaveWarning(format!(
                        "state.v2 approche de la limite de taille ({} octets chiffrés).",
                        outcome.ciphertext_len
                    )),
                );
            }
            notify(events, ctx, AppEvent::SaveCompleted);
            Ok(Some(outcome))
        }
        Err(error) => {
            let message = format!("Sauvegarde impossible : {error}");
            notify(events, ctx, AppEvent::SaveFailed(message.clone()));
            Err(message)
        }
    }
}

fn notify_reset_warnings(events: &Sender<AppEvent>, ctx: &Context, outcome: &ResetOutcome) {
    if outcome.size == SizeStatus::Warning {
        notify(
            events,
            ctx,
            AppEvent::SaveWarning(format!(
                "state.v2 approche de la limite de taille ({} octets chiffrés).",
                outcome.ciphertext_len
            )),
        );
    }
    for warning in &outcome.warnings {
        notify(events, ctx, AppEvent::SaveWarning(warning.clone()));
    }
}

fn notify_projection(events: &Sender<AppEvent>, ctx: &Context, error: Option<String>) {
    if let Some(error) = error {
        notify(
            events,
            ctx,
            AppEvent::NetworkWarning(format!("Projection réseau non actualisée : {error}")),
        );
    }
}

fn notify_domain(
    events: &Sender<AppEvent>,
    ctx: &Context,
    envelopes: Vec<crate::core::v2::EventEnvelope>,
) {
    if !envelopes.is_empty() {
        notify(events, ctx, AppEvent::DomainEvents(envelopes));
    }
}

fn notify(events: &Sender<AppEvent>, ctx: &Context, event: AppEvent) {
    if let Err(error) = events.send(event) {
        eprintln!("Événement interne non distribué : {error}");
        return;
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::v2::DomainEvent,
        keystore::memory::MemoryKeyStore,
        repository::FileStateRepository,
        runtime::MonotonicClock,
    };
    use std::{fs, path::PathBuf, sync::mpsc::channel};

    struct Fixture {
        _dir: PathBuf,
        repository: FileStateRepository<MemoryKeyStore>,
        shared: SharedV2,
        events: Sender<AppEvent>,
        receiver: Receiver<AppEvent>,
        ctx: Context,
    }

    fn fixture(tag: &str) -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "iwd-saver-v2-{tag}-{}-{:032x}",
            std::process::id(),
            generate_epoch()
        ));
        let _ = fs::remove_dir_all(&dir);
        let repository = FileStateRepository::new(dir.clone(), MemoryKeyStore::default());
        let clock = MonotonicClock::new();
        let loaded = repository.load_or_create(clock.now()).unwrap();
        let shared = SharedV2::new(loaded.state, clock).unwrap();
        let (events, receiver) = channel();
        Fixture {
            _dir: dir,
            repository,
            shared,
            events,
            receiver,
            ctx: Context::default(),
        }
    }

    #[test]
    fn set_total_preserves_real_clicks_and_persists_domain_badges() {
        let fixture = fixture("set-total");
        fixture.shared.click().unwrap();
        set_total(
            &fixture.repository,
            &fixture.shared,
            &fixture.events,
            &fixture.ctx,
            1_000,
        );
        let view = fixture.shared.view();
        assert_eq!(view.real, 1);
        assert_eq!(view.virtual_clicks, 1_000);
        assert_eq!(view.current_badge, Some(1));
        let loaded = fixture
            .repository
            .load_or_create(MonotonicClock::new().now())
            .unwrap();
        assert_eq!(loaded.state.counters().real, 1);
        assert_eq!(loaded.state.counters().virtual_clicks, 1_000);
        assert_eq!(loaded.state.current_badge_index(), Some(1));
        let mut saw_total_result = false;
        let mut saw_badge_sound = false;
        while let Ok(event) = fixture.receiver.try_recv() {
            match event {
                AppEvent::TotalSetFinished(Ok(())) => saw_total_result = true,
                AppEvent::DomainEvents(envelopes) => {
                    saw_badge_sound |= envelopes.iter().any(|envelope| matches!(
                        envelope.event,
                        DomainEvent::BadgeSound { badge_index: 1, .. }
                    ));
                }
                _ => {}
            }
        }
        assert!(saw_total_result);
        assert!(saw_badge_sound);
        let _ = fs::remove_dir_all(&fixture._dir);
    }

    #[test]
    fn reset_rechecks_the_live_total_before_changing_epoch() {
        let fixture = fixture("reset-mismatch");
        fixture.shared.click().unwrap();
        let before = fixture.shared.view();
        let attempt = start_reset(
            &fixture.repository,
            &fixture.shared,
            &fixture.events,
            &fixture.ctx,
            0,
        );
        assert!(matches!(attempt, ResetAttempt::Done));
        let after = fixture.shared.view();
        assert_eq!(after.metadata.epoch, before.metadata.epoch);
        assert_eq!(after.virtual_clicks, before.virtual_clicks);
        assert!(fixture.receiver.try_iter().any(|event| matches!(
            event,
            AppEvent::ResetFinished(Err(_))
        )));
        let _ = fs::remove_dir_all(&fixture._dir);
    }

    #[test]
    fn click_during_reset_survives_completion_and_next_save() {
        let fixture = fixture("reset-click");
        fixture.shared.click().unwrap();
        let published = fixture.shared.begin_reset(1, generate_epoch()).unwrap();
        let preparation = published.value;
        let new_epoch = preparation.ticket.snapshot.epoch.clone();
        fixture.repository
            .reset(&preparation.ticket.snapshot, preparation.previous_epoch)
            .unwrap();
        fixture.shared.click().unwrap();
        let completed = fixture
            .shared
            .complete_reset(&preparation.ticket, true)
            .unwrap();
        assert_eq!(completed.value, ResetCompletion::Persisted);
        assert!(fixture.shared.view().dirty);
        save_if_dirty(
            &fixture.repository,
            &fixture.shared,
            &fixture.events,
            &fixture.ctx,
        )
        .unwrap();
        let loaded = fixture
            .repository
            .load_or_create(MonotonicClock::new().now())
            .unwrap();
        assert_eq!(loaded.state.snapshot().epoch, new_epoch);
        assert_eq!(loaded.state.counters().real, 1);
        assert_eq!(loaded.state.counters().virtual_clicks, 1);
        let _ = fs::remove_dir_all(&fixture._dir);
    }
}
