use crate::core::v2::EventEnvelope;

#[derive(Debug)]
pub enum AppEvent {
    /// Événements du domaine dans leur ordre de production. Les enveloppes
    /// portent époque, génération et révision pour refuser les événements périmés.
    DomainEvents(Vec<EventEnvelope>),
    CounterFailed(String),
    CaptureStopped(String),
    SaveFailed(String),
    SaveCompleted,
    SaveWarning(String),
    NetworkWarning(String),
    ResetFinished(Result<Vec<String>, String>),
    TotalSetFinished(Result<(), String>),
}

#[derive(Debug, Clone, Copy)]
pub enum SaveCommand {
    /// Le total vivant est revérifié dans la même section critique que le Reset.
    Reset {
        expected_virtual: u64,
    },
    SetTotal(u64),
    Shutdown,
}
