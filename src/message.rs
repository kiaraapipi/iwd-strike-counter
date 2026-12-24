use crate::core::ClickOutcome;

#[derive(Debug)]
pub enum AppEvent {
    ClickRecorded { epoch: u128, outcome: ClickOutcome },
    CounterFailed(String),
    CaptureStopped(String),
    SaveFailed(String),
    ResetFinished(Result<Option<String>, String>),
    TotalSetFinished(Result<(), String>),
}

#[derive(Debug, Clone, Copy)]
pub enum SaveCommand {
    Reset,
    SetTotal(u64),
    Shutdown,
}
