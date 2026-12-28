//! Uložit kopii: celý rodokmen i s fotkami do dalšího souboru `.atavia`. Na rozdíl od
//! Uložit jako zůstává otevřený původní soubor a pracuje se dál v něm.

use std::path::{Path, PathBuf};

use atavia_core::folder_export::clean_name;
use tauri::Manager;

use crate::{AppState, UiError, free_path, read_tree, save_target, trees_folder, ui_error};

/// Navržený soubor kopie: `name date` (název rodokmenu a dnešní den) ve složce `dir` (kam šla minulá kopie), a když tam složka
/// není (odpojený disk), v Dokumentech. Existující soubor nenabídne, dostane číslo „(2)“.
#[tauri::command]
pub async fn suggest_copy_path(
    dir: Option<String>,
    name: String,
    date: String,
    app: tauri::AppHandle,
) -> String {
    let dir = dir
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| trees_folder(&app));
    free_path(&dir, &format!("{} {date}", clean_name(&name)))
        .to_string_lossy()
        .into_owned()
}

/// Uloží kopii otevřeného rodokmenu a vrátí, kam. Heslo i zámek má kopie stejné. Zapisuje se
/// vedle a hotová ověřená kopie teprve nahradí soubor stejného jména (`Store::save_as`).
#[tauri::command]
pub async fn save_tree_copy(path: String, app: tauri::AppHandle) -> Result<String, UiError> {
    // Běží mimo hlavní vlákno, velký rodokmen s fotkami se kopíruje i několik sekund.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let target = save_target(with_extension(path), &state)?;
        read_tree(&state, |store| store.save_as(&target))?;
        Ok(target.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Doplní příponu, i když je v názvu tečka („Rodina 24.12.2026“). Na soubor, který vznikne
/// až doplněním, se okno uložení nezeptalo, proto se existující nepřepíše.
pub(crate) fn with_extension(path: String) -> String {
    let p = Path::new(&path);
    let known = p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["atavia", "ancestry"]
            .iter()
            .any(|x| x.eq_ignore_ascii_case(e))
    });
    match (known, p.parent(), p.file_name()) {
        (false, Some(dir), Some(name)) => free_path(dir, &name.to_string_lossy())
            .to_string_lossy()
            .into_owned(),
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_is_added_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("atavia-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str| dir.join(name).to_string_lossy().into_owned();
        assert_eq!(with_extension(file("a.atavia")), file("a.atavia"));
        assert_eq!(with_extension(file("a.ATAVIA")), file("a.ATAVIA"));
        assert_eq!(
            with_extension(file("Rodina 24.12.2026")),
            file("Rodina 24.12.2026.atavia")
        );
        std::fs::write(dir.join("Rodina 24.12.2026.atavia"), b"x").unwrap();
        assert_eq!(
            with_extension(file("Rodina 24.12.2026")),
            file("Rodina 24.12.2026 (2).atavia")
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
