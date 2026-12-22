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
