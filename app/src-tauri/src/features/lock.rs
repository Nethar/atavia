//! Zámek rodokmenu proti nechtěným změnám (viz `atavia_core::lock`).

use serde::Deserialize;
use tauri::State;

use crate::{AppState, TreeOverview, UiError, no_tree, overview};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LockAction {
    /// Zamknout, volitelně s heslem.
    Lock,
    /// Odemknout do zavření rodokmenu.
    Unlock,
    /// Znovu zamknout rodokmen odemčený do zavření.
    Relock,
    /// Vypnout zámek natrvalo.
    Remove,
}

/// Provede akci se zámkem a vrátí rodokmen znovu načtený: než ho uživatel odemkl, mohl
/// ho upravit někdo jiný.
#[tauri::command]
pub(crate) fn tree_lock(
    action: LockAction,
    password: Option<String>,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let mut guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_mut().ok_or_else(no_tree)?;
    let (store, password) = (&mut tree.store, password.as_deref());
    match action {
        LockAction::Lock => store.lock(password),
        LockAction::Unlock => store.unlock(password),
        LockAction::Relock => store.relock(),
        LockAction::Remove => store.remove_lock(password),
    }?;
    overview(tree, None)
}
