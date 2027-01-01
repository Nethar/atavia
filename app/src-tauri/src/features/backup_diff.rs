//! V čem se záloha liší od otevřeného rodokmenu (okno Historie a zálohy).
//!
//! Okno se ptá na jednu zálohu po druhé, takže se rozdíly objevují průběžně a po zavření
//! okna už se další záloha nečte.

use std::path::Path;
use std::sync::{Arc, Mutex};

use atavia_core::backup_diff::{BackupDiff, Snapshot};
use atavia_core::safety::Backups;
use tauri::Manager;

use crate::{AppState, UiError, backups_root, no_tree, ui_error};

/// Dnešní stav, aby se pro každou zálohu nečetl celý rodokmen znovu: počet zápisů
/// spojení, při kterém platil, a otisk.
static NOW: Mutex<Option<(u64, Arc<Snapshot>)>> = Mutex::new(None);

/// Okno záloh se otevírá znovu, mezitím mohl být otevřený jiný rodokmen.
pub(crate) fn forget() {
    *NOW.lock().expect("zámek otisku") = None;
}

#[tauri::command]
pub(crate) async fn backup_diff(
    backup: String,
    app: tauri::AppHandle,
) -> Result<BackupDiff, UiError> {
    tauri::async_runtime::spawn_blocking(move || compare(&backup, &app))
        .await
        .map_err(|e| ui_error(e.to_string()))?
}

fn compare(backup: &str, app: &tauri::AppHandle) -> Result<BackupDiff, UiError> {
    let root = backups_root(app).ok_or_else(no_tree)?;
    let state = app.state::<AppState>();
    let (now, password) = {
        let guard = state.tree.lock().expect("zámek stavu");
        let tree = guard.as_ref().ok_or_else(no_tree)?;
        let path = tree.path.as_deref().ok_or_else(no_tree)?;
        // jen zálohy otevřeného rodokmenu
        if Path::new(backup).parent() != Some(Backups::new(&root, path).dir()) {
            return Err(no_tree());
        }
        let writes = tree.store.write_count();
        let mut known = NOW.lock().expect("zámek otisku");
        let now = match &*known {
            Some((at, now)) if *at == writes => now.clone(),
            _ => {
                let now = Arc::new(Snapshot::of(&tree.store)?);
                *known = Some((writes, now.clone()));
                now
            }
        };
        (now, tree.store.password().map(str::to_string))
    };
    // záloha se čte až po uvolnění rodokmenu, v programu jde mezitím pracovat
    let old = Snapshot::of_backup(Path::new(backup), password.as_deref())?;
    Ok(now.compare(&old))
}
