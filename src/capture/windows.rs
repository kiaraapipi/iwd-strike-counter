// Tout le FFI Win32 est confiné dans ce module. Le reste du crate conserve
// le lint `unsafe_code = "deny"` défini dans Cargo.toml.
#![allow(unsafe_code)]

use super::{
    notify_click, shared_capture_status, update_capture_status, CaptureHandle, CaptureStatus,
    SharedCaptureStatus,
};
use crate::{message::AppEvent, runtime::SharedV2};
use egui::Context;
use std::{
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc, RwLock,
    },
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::GetLastError,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HC_ACTION, LLMHF_INJECTED,
        LLMHF_LOWER_IL_INJECTED, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_LBUTTONDOWN,
        WM_QUIT, WM_RBUTTONDOWN, WM_USER,
    },
};

struct HookContext {
    events: Sender<AppEvent>,
    ctx: Context,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
}

static HOOK_CONTEXT: RwLock<Option<Arc<HookContext>>> = RwLock::new(None);
const HC_ACTION_CODE: i32 = HC_ACTION as i32;

pub(super) fn with_pointer_presence(mut status: CaptureStatus) -> CaptureStatus {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_MOUSEPRESENT};

    // SAFETY: SM_MOUSEPRESENT ne prend aucun pointeur et ne modifie pas le hook.
    if status.active && unsafe { GetSystemMetrics(SM_MOUSEPRESENT) } == 0 {
        status.active = false;
        status.devices.clear();
    }
    status
}

pub fn spawn_capture(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let mut handle = start_hook(
        ctx.clone(),
        events.clone(),
        shared.clone(),
        ignore_clicks.clone(),
    );
    // Seul un échec initial sans thread vivant autorise un nouveau hook.
    let active = handle
        .status
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .active;
    if !active {
        update_capture_status(&handle.status, |status| status.can_retry = true);
        handle.restart = Some(Box::new(move || {
            spawn_capture(ctx, events, shared, ignore_clicks)
        }));
    }
    handle
}

fn start_hook(
    ctx: Context,
    events: Sender<AppEvent>,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
) -> CaptureHandle {
    let (startup_tx, startup_rx) = mpsc::channel();
    let status = shared_capture_status(CaptureStatus {
        backend: "WH_MOUSE_LL (Windows)".into(),
        ..CaptureStatus::default()
    });
    let thread_events = events.clone();
    let thread_ctx = ctx.clone();
    let thread_shared = shared.clone();
    let thread_ignore_clicks = Arc::clone(&ignore_clicks);
    let thread_status = status.clone();
    let spawned = thread::Builder::new()
        .name("capture-windows".into())
        .spawn(move || {
            run_hook(
                thread_events,
                thread_ctx,
                thread_shared,
                thread_ignore_clicks,
                thread_status,
                startup_tx,
            )
        });

    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            update_capture_status(&status, |current| {
                current
                    .errors
                    .push(format!("Capture Windows : démarrage impossible : {error}"));
            });
            return CaptureHandle::with_shared_status(status, None, || {});
        }
    };

    match startup_rx.recv() {
        Ok(Ok(thread_id)) => {
            update_capture_status(&status, |current| {
                current.active = true;
                current.devices.push("Souris Windows (WH_MOUSE_LL)".into());
            });
            let shutdown_ignore = Arc::clone(&ignore_clicks);
            CaptureHandle::with_shared_status(status, None, move || {
                shutdown_ignore.store(true, Ordering::SeqCst);
                stop_hook_thread(thread_id, thread);
            })
        }
        Ok(Err(error)) => {
            let _ = thread.join();
            update_capture_status(&status, |current| current.errors.push(error));
            CaptureHandle::with_shared_status(status, None, || {})
        }
        Err(error) => {
            let _ = thread.join();
            update_capture_status(&status, |current| {
                current.errors.push(format!(
                    "Capture Windows : initialisation interrompue : {error}"
                ));
            });
            CaptureHandle::with_shared_status(status, None, || {})
        }
    }
}

fn run_hook(
    events: Sender<AppEvent>,
    ctx: Context,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
    status: SharedCaptureStatus,
    startup: Sender<Result<u32, String>>,
) {
    // SAFETY: GetCurrentThreadId ne prend aucun argument et ne peut pas
    // violer la mémoire. L'identifiant reste valable pendant ce thread.
    let thread_id = unsafe { GetCurrentThreadId() };
    let mut message = empty_message();

    // SAFETY: `message` est un MSG initialisé et les autres arguments sont
    // des valeurs nulles ou des constantes. Cet appel crée la file de messages
    // avant tout futur PostThreadMessageW.
    unsafe {
        PeekMessageW(&mut message, ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
    }

    if let Err(error) = install_context(events.clone(), ctx.clone(), shared, ignore_clicks) {
        let _ = startup.send(Err(error));
        return;
    }

    // SAFETY: un pointeur nul demande le handle du module exécutable courant.
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    if module.is_null() {
        let error = windows_error("Capture Windows : GetModuleHandleW a échoué");
        clear_context();
        let _ = startup.send(Err(error));
        return;
    }

    // SAFETY: le callback a la signature HOOKPROC, `module` est un handle
    // valide et un identifiant de thread nul installe un hook global.
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), module, 0) };
    if hook.is_null() {
        let error = windows_error("Capture Windows : SetWindowsHookExW a échoué");
        clear_context();
        let _ = startup.send(Err(error));
        return;
    }

    if startup.send(Ok(thread_id)).is_err() {
        // SAFETY: `hook` est le handle retourné par SetWindowsHookExW et il
        // n'a été désinstallé nulle part ailleurs.
        unsafe {
            UnhookWindowsHookEx(hook);
        }
        clear_context();
        return;
    }

    loop {
        // SAFETY: `message` reste valide et mutable pendant tout l'appel.
        let result = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
        if result == -1 {
            let error = windows_error("Capture Windows : GetMessageW a échoué");
            update_capture_status(&status, |current| {
                current.active = false;
                current.errors.push(error.clone());
            });
            let _ = events.send(AppEvent::CaptureStopped(error));
            ctx.request_repaint();
            break;
        }
        if result == 0 {
            break;
        }

        // SAFETY: GetMessageW a initialisé `message` pour ces deux appels.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    // SAFETY: `hook` est encore le handle retourné à l'installation. Ce thread
    // est le seul à le désinstaller.
    let unhook_result = unsafe { UnhookWindowsHookEx(hook) };
    if unhook_result == 0 {
        eprintln!(
            "{}",
            windows_error("Capture Windows : UnhookWindowsHookEx a échoué")
        );
    }
    clear_context();
    update_capture_status(&status, |current| current.active = false);
}

fn stop_hook_thread(thread_id: u32, thread: JoinHandle<()>) {
    // SAFETY: `thread_id` vient du thread de capture et WM_QUIT ne porte pas
    // de pointeur. La file a été créée avant l'annonce du démarrage.
    let posted = unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
    if posted == 0 {
        // La file est créée avant l'annonce du démarrage. Si le thread est déjà
        // terminé, sa jointure est immédiate. S'il est encore actif, une jointure
        // sans signal pourrait bloque indéfiniment la fermeture : on conserve le
        // verrou logique anti-clic et on journalise ce cas résiduel à recetter.
        eprintln!(
            "{}",
            windows_error("Capture Windows : PostThreadMessageW a échoué")
        );
        if !thread.is_finished() {
            eprintln!(
                "Capture Windows : thread encore actif après échec du signal, jointure non tentée"
            );
            return;
        }
    }

    if thread.join().is_err() {
        eprintln!("Capture Windows : le thread de capture s'est terminé sur une erreur");
    }
}

fn install_context(
    events: Sender<AppEvent>,
    ctx: Context,
    shared: SharedV2,
    ignore_clicks: Arc<AtomicBool>,
) -> Result<(), String> {
    let mut slot = HOOK_CONTEXT
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return Err("Capture Windows : une capture est déjà active".into());
    }
    *slot = Some(Arc::new(HookContext {
        events,
        ctx,
        shared,
        ignore_clicks,
    }));
    Ok(())
}

fn active_context() -> Option<Arc<HookContext>> {
    HOOK_CONTEXT
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn clear_context() {
    *HOOK_CONTEXT
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

unsafe extern "system" fn mouse_hook(code: i32, message: usize, data: isize) -> isize {
    // Une panique ne doit jamais traverser la frontière FFI. Surtout, le hook
    // suivant est toujours appelé, y compris si la notification échoue.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(context) = active_context() {
            let ignored = context.ignore_clicks.load(Ordering::SeqCst);
            let flags = mouse_flags(code, data);
            if should_count_click(code, message, ignored, flags) {
                notify_click(
                    &context.ctx,
                    &context.events,
                    &context.shared,
                    &context.ignore_clicks,
                );
            }
        }
    }));

    // SAFETY: les arguments sont retransmis sans modification. Le premier
    // paramètre est ignoré par CallNextHookEx pour cette utilisation.
    unsafe { CallNextHookEx(ptr::null_mut(), code, message, data) }
}

fn mouse_flags(code: i32, data: isize) -> Option<u32> {
    if code != HC_ACTION_CODE || data == 0 {
        return None;
    }

    // SAFETY: lorsque `code` vaut HC_ACTION, le hook Win32 fournit un pointeur
    // valide vers une MSLLHOOKSTRUCT. Seul le champ `flags` est copié, sans
    // conserver de référence ni lire les coordonnées ou le titre de fenêtre.
    Some(unsafe { (*(data as *const MSLLHOOKSTRUCT)).flags })
}

fn should_count_click(code: i32, message: usize, ignored: bool, flags: Option<u32>) -> bool {
    code == HC_ACTION_CODE
        && !ignored
        && is_click_message(message)
        && flags.is_some_and(|value| !is_injected(value))
}

fn is_injected(flags: u32) -> bool {
    flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED) != 0
}

fn is_click_message(message: usize) -> bool {
    // WH_MOUSE_LL notifie les appuis et relâchements. Les messages DBLCLK sont
    // générés pour les fenêtres concernées et ne doivent pas être ajoutés aux
    // deux appuis, sinon le second clic pourrait être compté deux fois.
    message == WM_LBUTTONDOWN as usize || message == WM_RBUTTONDOWN as usize
}

fn empty_message() -> MSG {
    // SAFETY: MSG est une structure C Plain Old Data pour laquelle zéro est une
    // représentation valide. GetMessageW/PeekMessageW l'initialisent ensuite.
    unsafe { std::mem::zeroed() }
}

fn windows_error(prefix: &str) -> String {
    // SAFETY: GetLastError ne prend aucun argument. Il est appelé avant tout
    // autre appel Win32 susceptible de remplacer le code d'erreur.
    let code = unsafe { GetLastError() };
    format!("{prefix} (code Windows {code})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDBLCLK,
        WM_RBUTTONUP,
    };

    fn count_messages(messages: &[u32]) -> usize {
        messages
            .iter()
            .filter(|&&message| {
                should_count_click(HC_ACTION_CODE, message as usize, false, Some(0))
            })
            .count()
    }

    #[test]
    fn left_and_right_presses_are_counted_once() {
        for message in [WM_LBUTTONDOWN, WM_RBUTTONDOWN] {
            assert!(should_count_click(
                HC_ACTION_CODE,
                message as usize,
                false,
                Some(0)
            ));
        }
    }

    #[test]
    fn double_click_hook_sequences_count_two_clicks() {
        for messages in [
            [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDOWN, WM_LBUTTONUP],
            [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP],
        ] {
            assert_eq!(count_messages(&messages), 2);
        }
    }

    #[test]
    fn releases_double_click_messages_motion_and_other_buttons_are_ignored() {
        for message in [
            WM_LBUTTONUP,
            WM_RBUTTONUP,
            WM_LBUTTONDBLCLK,
            WM_RBUTTONDBLCLK,
            WM_MBUTTONDOWN,
            WM_MOUSEMOVE,
        ] {
            assert!(!should_count_click(
                HC_ACTION_CODE,
                message as usize,
                false,
                Some(0)
            ));
        }
    }

    #[test]
    fn injected_clicks_and_missing_hook_data_are_ignored() {
        for flags in [
            LLMHF_INJECTED,
            LLMHF_LOWER_IL_INJECTED,
            LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED,
        ] {
            for message in [WM_LBUTTONDOWN, WM_RBUTTONDOWN] {
                assert!(!should_count_click(
                    HC_ACTION_CODE,
                    message as usize,
                    false,
                    Some(flags)
                ));
            }
        }

        assert!(!should_count_click(
            HC_ACTION_CODE,
            WM_LBUTTONDOWN as usize,
            false,
            None
        ));
    }

    #[test]
    fn non_action_codes_and_suspension_are_ignored() {
        assert!(!should_count_click(
            HC_ACTION_CODE + 1,
            WM_LBUTTONDOWN as usize,
            false,
            Some(0)
        ));
        assert!(!should_count_click(
            HC_ACTION_CODE,
            WM_LBUTTONDOWN as usize,
            true,
            Some(0)
        ));
    }

    #[test]
    fn unrelated_flags_do_not_block_physical_clicks() {
        assert!(should_count_click(
            HC_ACTION_CODE,
            WM_LBUTTONDOWN as usize,
            false,
            Some(0x8000_0000)
        ));
    }

    #[test]
    fn null_or_non_action_hook_data_returns_no_flags() {
        assert_eq!(mouse_flags(HC_ACTION_CODE, 0), None);
        assert_eq!(mouse_flags(HC_ACTION_CODE + 1, 1), None);
    }
}
