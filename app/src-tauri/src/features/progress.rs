//! Dlouhá práce mimo hlavní vlákno s ukazatelem postupu a tlačítkem Zrušit (web, kniha rodu);
//! v rozhraní `$lib/work.svelte.ts` a `$lib/WorkWindow.svelte`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use atavia_core::progress::{Progress, Weighted};
use serde::Serialize;
use tauri::ipc::Channel;

use crate::{UiError, ui_error};

/// Postup práce pro ukazatel v okně.
#[derive(Clone, Serialize)]
pub struct WorkProgress<S> {
    step: S,
    /// Hotový díl celé práce (0 až 1).
    part: f64,
}

/// Číslo práce, která má skončit (tlačítko Zrušit).
static CANCELLED: AtomicU32 = AtomicU32::new(0);

/// Zruší práci s číslem `job`; skončí při nejbližším hlášení postupu.
#[tauri::command]
pub fn cancel_work(job: u32) {
    CANCELLED.store(job, Ordering::Relaxed);
}

/// Pustí `work` mimo hlavní vlákno s ukazatelem postupu; `None` = zrušeno.
pub async fn with_progress<S, T>(
    job: u32,
    steps: Vec<S>,
    channel: Channel<WorkProgress<S>>,
    work: impl FnOnce(&Progress<S>) -> Result<T, UiError> + Send + 'static,
) -> Result<Option<T>, UiError>
where
    S: Weighted + Serialize + Send + Sync + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let sent = Cell::new(None);
        let stopped = Cell::new(false);
        let report = |step: S, part: f64| {
            // oknu stačí celá procenta
            let now = (step, (part * 100.0) as u32);
            if sent.replace(Some(now)) != Some(now) {
                let _ = channel.send(WorkProgress { step, part });
            }
            if CANCELLED.load(Ordering::Relaxed) == job {
                stopped.set(true);
            }
            !stopped.get()
        };
        match work(&Progress::new(&steps, &report)) {
            Ok(done) => Ok(Some(done)),
            Err(_) if stopped.get() => Ok(None),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}
