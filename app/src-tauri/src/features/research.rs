//! Pátrání po předcích: kde hledat osobu online (jádro: `atavia_core::research`).

use atavia_core::research::news::days_ago;
use atavia_core::research::{News, OnlineSearch, Snapshot};
use atavia_core::safety::Backups;
use tauri::{Manager, State};

use crate::{AppState, UiError, backups_root, no_tree, read_tree, ui_error};

/// Archiv s matrikami a odkazy s vyplněným hledáním pro osobu.
#[tauri::command]
pub(crate) fn online_search(
    person: i64,
    state: State<AppState>,
) -> Result<Option<OnlineSearch>, UiError> {
    read_tree(&state, |s| s.online_search(person))
}

/// Co chybí ve vývodu předků osoby.
#[tauri::command]
pub(crate) fn tree_gaps(
    person: i64,
    state: State<AppState>,
) -> Result<Option<atavia_core::research::TreeGaps>, UiError> {
    read_tree(&state, |s| s.tree_gaps(person))
}

/// Události, které čekají na ověření v prameni.
#[tauri::command]
pub(crate) fn unverified_events(
    state: State<AppState>,
) -> Result<Vec<atavia_core::research::UnverifiedEvent>, UiError> {
    read_tree(&state, |s| s.unverified_events())
}

/// Jak jsou doložené údaje osob a sňatky svazků (barvy ve stromu předků).
#[tauri::command]
pub(crate) fn evidence(
    people: Vec<i64>,
    unions: Vec<i64>,
    state: State<AppState>,
) -> Result<atavia_core::research::Evidence, UiError> {
    read_tree(&state, |s| s.evidence(&people, &unions))
}

/// Zápisy z pramenů u událostí.
#[tauri::command]
pub(crate) fn event_records(
    events: Vec<i64>,
    state: State<AppState>,
) -> Result<Vec<atavia_core::sources::Citation>, UiError> {
    read_tree(&state, |s| s.event_records(&events))
}

/// Co v rodokmenu přibylo a s čím se porovnávalo.
#[derive(serde::Serialize)]
pub(crate) struct NewsReport {
    /// Čas staršího stavu `YYYY-MM-DD HH:MM:SS` (UTC).
    since: String,
    /// Tak starý stav, jak se chtělo, už (nebo ještě) není; porovnalo se s nejstarším.
    shorter: bool,
    news: News,
}

/// Co přibylo u předků osoby za posledních `days` dnů proti záloze z té doby.
/// `None` = rodokmen nemá zálohu, se kterou by šel porovnat.
#[tauri::command]
pub(crate) async fn tree_news(
    person: i64,
    days: u32,
    app: tauri::AppHandle,
) -> Result<Option<NewsReport>, UiError> {
    let work = move || {
        let state = app.state::<AppState>();
        let (path, password) = {
            let guard = state.tree.lock().expect("zámek stavu");
            let tree = guard.as_ref().ok_or_else(no_tree)?;
            (tree.path.clone(), tree.store.password().map(str::to_string))
        };
        let (Some(path), Some(root)) = (path, backups_root(&app)) else {
            return Ok(None);
        };
        // záloha se čte mimo zámek rodokmenu, program mezitím dál pracuje
        let cutoff = days_ago(days.clamp(1, 7));
        let Some((backup, old)) = Backups::new(&root, &path).state_at(&cutoff, password.as_deref())
        else {
            return Ok(None);
        };
        let old = Snapshot::new(&old, person)?;
        let news = read_tree(&state, |s| s.news(&old, &Snapshot::new(s, person)?))?;
        Ok(Some(NewsReport {
            shorter: backup.created > cutoff,
            since: backup.created,
            news,
        }))
    };
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| ui_error(e.to_string()))?
}
