#[derive(Debug)]
pub enum AppEvent {
    Click,
    CaptureStopped(String),
    SaveFailed(String),
    ResetFinished(Result<Option<String>, String>),
}

#[derive(Debug, Clone, Copy)]
pub enum SaveCommand {
    Reset,
    Shutdown,
}
