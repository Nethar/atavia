//! Soubor a systém: heslo k rodokmenu, otevírání souborů z průzkumníka,
//! jedno okno programu, nápověda a tipy.

use std::path::Path;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// Přípony, které program otevírá (nový formát i rodokmeny Ancestry 1).
const EXTENSIONS: [&str; 5] = ["atavia", "ancestry", "rodz", "rodx", "rod"];

/// Soubory, které má okno otevřít (z příkazové řádky, dvojklikem nebo z druhého spuštění).
#[derive(Default)]
pub struct PendingFiles(Mutex<Vec<String>>);

/// Rodokmeny mezi argumenty příkazové řádky (první argument je program).
pub fn files_from_args(args: &[String], cwd: Option<&Path>) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter_map(|a| {
            // macOS a některá prostředí Linuxu předávají adresu file://
            let raw = a
                .strip_prefix("file://")
                .map(percent_decode)
                .unwrap_or_else(|| a.clone());
            let path = Path::new(&raw);
            let path = match (path.is_relative(), cwd) {
                (true, Some(dir)) => dir.join(path),
                _ => path.to_path_buf(),
            };
            let known = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)));
            (known && path.is_file()).then(|| path.to_string_lossy().into_owned())
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Předá soubory oknu: uloží je k vyzvednutí a pošle událost běžícímu oknu.
pub fn open_files<R: Runtime>(app: &AppHandle<R>, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    if let Some(pending) = app.try_state::<PendingFiles>() {
        pending.0.lock().expect("zámek souborů").extend(files);
    }
    let _ = app.emit("open-files", ());
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Jen jedno okno programu: druhé spuštění předá soubory prvnímu a skončí.
pub fn single_instance<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app, args, cwd| {
        let files = files_from_args(&args, Some(Path::new(&cwd)));
        if files.is_empty() {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        } else {
            open_files(app, files);
        }
    })
}

/// Při startu: soubory z příkazové řádky (Windows a Linux při dvojkliku).
pub fn setup<R: Runtime>(app: &AppHandle<R>) {
    hide_system_edit_items();
    app.manage(PendingFiles::default());
    let args: Vec<String> = std::env::args().collect();
    open_files(
        app,
        files_from_args(&args, std::env::current_dir().ok().as_deref()),
    );
}

/// macOS sám přidává do nabídky Úpravy položky Vyplnit automaticky (AutoFill), Spustit
/// diktování a Emoji a symboly (anglicky, program je nepotřebuje). Diktování a Emoji se vypnou
/// hodnotami v nastavení programu, které systém čte při sestavení nabídky. AutoFill žádné
/// takové nastavení nemá: systém ho do nabídky vkládá sám (i znovu při jejím otevření), proto
/// se každá vložená položka AutoFill hned zase odebere.
#[cfg(target_os = "macos")]
fn hide_system_edit_items() {
    use objc2_foundation::{NSString, NSUserDefaults};
    let defaults = NSUserDefaults::standardUserDefaults();
    for key in [
        "NSDisabledDictationMenuItem",
        "NSDisabledCharacterPaletteMenuItem",
        "NSAutoFillHeuristicControllerEnabled",
    ] {
        // automatické vyplňování se vypíná hodnotou false, ostatní true
        let value = key != "NSAutoFillHeuristicControllerEnabled";
        defaults.setBool_forKey(value, &NSString::from_str(key));
    }
    remove_autofill_items();
}

/// Sleduje vkládání položek do všech nabídek programu a položku AutoFill odebere.
#[cfg(target_os = "macos")]
fn remove_autofill_items() {
    use block2::RcBlock;
    use objc2_app_kit::{NSMenu, NSMenuDidAddItemNotification};
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSNumber, NSOperationQueue, NSString,
    };
    use std::ptr::NonNull;

    let block = RcBlock::new(|note: NonNull<NSNotification>| {
        // SAFETY: systém předává platné oznámení po dobu volání
        let note = unsafe { note.as_ref() };
        let Some(menu) = note.object().and_then(|o| o.downcast::<NSMenu>().ok()) else {
            return;
        };
        let Some(index) = note
            .userInfo()
            .and_then(|info| info.objectForKey(&NSString::from_str("NSMenuItemIndex")))
            .and_then(|i| i.downcast::<NSNumber>().ok())
        else {
            return;
        };
        let Some(item) = menu.itemAtIndex(index.integerValue()) else {
            return;
        };
        if !is_autofill(&item) {
            return;
        }
        // odebere se až po dokončení vkládání, ne uprostřed něj
        let remove = RcBlock::new(move || {
            if menu.indexOfItem(&item) >= 0 {
                menu.removeItem(&item);
            }
        });
        // SAFETY: blok běží na hlavní frontě, kde se s nabídkami pracuje
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&remove) };
    });
    // SAFETY: blok se volá na hlavním vlákně a pozorovatel zůstává po celý běh programu
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSMenuDidAddItemNotification),
            None,
            None,
            &block,
        )
    };
    std::mem::forget(observer);
}

/// Položka AutoFill: podle názvu, akce nebo akcí v její podnabídce (název může být přeložený).
#[cfg(target_os = "macos")]
fn is_autofill(item: &objc2_app_kit::NSMenuItem) -> bool {
    let named = |i: &objc2_app_kit::NSMenuItem| {
        let title = i.title().to_string().replace(' ', "").to_lowercase();
        let action = i
            .action()
            .map(|s| s.name().to_string_lossy().to_lowercase())
            .unwrap_or_default();
        title.contains("autofill") || action.contains("autofill")
    };
    named(item)
        || item.submenu().is_some_and(|sub| {
            (0..sub.numberOfItems())
                .filter_map(|i| sub.itemAtIndex(i))
                .any(|i| named(&i))
        })
}

#[cfg(not(target_os = "macos"))]
fn hide_system_edit_items() {}

/// Pozadí okna pod stránkou, stejné barvy jako `--bg` výchozího motivu.
const DARK_BACKGROUND: tauri::window::Color = tauri::window::Color(21, 23, 28, 255);
const LIGHT_BACKGROUND: tauri::window::Color = tauri::window::Color(242, 244, 248, 255);

/// Okno se vytváří skryté (`visible: false`), aby při spuštění neblikla bílá plocha
/// prázdného prohlížeče, než se načte stránka s barvou podle vzhledu systému.
/// Ukáže se, jakmile je stránka načtená, nejpozději ale po několika sekundách.
pub fn show_window_when_ready<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        // pozadí okna podle vzhledu systému i pro případ, že se ukáže dřív
        if w.theme().is_ok_and(|t| t == tauri::Theme::Dark) {
            let _ = w.set_background_color(Some(DARK_BACKGROUND));
        }
        // a podle volby Podoba v Nastavení nebo změny vzhledu systému za běhu
        let window = w.clone();
        w.on_window_event(move |event| {
            if let tauri::WindowEvent::ThemeChanged(theme) = event {
                let color = match theme {
                    tauri::Theme::Dark => DARK_BACKGROUND,
                    _ => LIGHT_BACKGROUND,
                };
                let _ = window.set_background_color(Some(color));
            }
        });
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        if let Some(w) = app.get_webview_window("main") {
            show(&w);
        }
    });
}

/// Stránka okna je načtená: okno se ukáže.
pub fn page_loaded<R: Runtime>(
    webview: &tauri::Webview<R>,
    payload: &tauri::webview::PageLoadPayload<'_>,
) {
    if payload.event() == tauri::webview::PageLoadEvent::Finished
        && let Some(w) = webview.app_handle().get_webview_window(webview.label())
    {
        show(&w);
    }
}

fn show<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    if !w.is_visible().unwrap_or(true) {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ── Konec programu: nejdřív uložit rozepsané ──
//
// Karta ukládá až po opuštění políčka a okna úprav při zavření. Zavření okna (křížek,
// Alt+F4, ⌘W) i ukončení programu (⌘Q, Ukončit v Docku) se proto nejdřív odloží a okno
// dostane událost `before-close`: uloží rozepsané (`lib/leave.ts`) a ohlásí `close_ready`.
// Kdyby okno neodpovědělo (zaseknutý skript), program skončí po `CLOSE_TIMEOUT` i tak. Dokud
// okno ukládá, ozývá se přes `closing_save` a lhůta běží znovu; při otázce uživateli, co
// s neuloženou změnou, se zastaví.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

/// Rozepsané je uložené (nebo vypršel čas): zavření a konec už se neodkládají.
static CLOSE_READY: AtomicBool = AtomicBool::new(false);
/// Okno už ukládá; co se má stát potom (`FINISH_CLOSE` / `FINISH_EXIT`).
static CLOSE_PENDING: AtomicU8 = AtomicU8::new(0);
const FINISH_CLOSE: u8 = 1;
const FINISH_EXIT: u8 = 2;
const CLOSE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Kolikrát se okno při zavírání ozvalo.
static CLOSE_ALIVE: AtomicU64 = AtomicU64::new(0);
/// Okno se ptá uživatele, lhůta neběží.
static CLOSE_ASKING: AtomicBool = AtomicBool::new(false);

/// Jak dlouho čeká zápis na zamčený soubor: obvykle, a při zavírání, kdy to okno zkouší
/// opakovaně samo a mezitím ukazuje, co se děje.
const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const WRITE_WAIT_CLOSING: std::time::Duration = std::time::Duration::from_millis(200);

/// Průběh ukládání před zavřením okna nebo rodokmenu.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosingSave {
    /// Začíná ukládání rozepsaného.
    Start,
    /// Okno ještě ukládá.
    Alive,
    /// Okno se ptá uživatele.
    Asking,
    /// Ukládání skončilo, program může běžet dál.
    End,
}

#[tauri::command]
pub fn closing_save(step: ClosingSave, state: State<crate::AppState>) {
    CLOSE_ALIVE.fetch_add(1, Ordering::AcqRel);
    CLOSE_ASKING.store(matches!(step, ClosingSave::Asking), Ordering::Release);
    let wait = match step {
        ClosingSave::Start => WRITE_WAIT_CLOSING,
        ClosingSave::End => WRITE_WAIT,
        _ => return,
    };
    if let Some(tree) = state.tree.lock().expect("zámek stavu").as_ref() {
        let _ = tree.store.set_write_wait(wait);
    }
}

/// Odloží zavření nebo konec a požádá okno o uložení. Vrací `false`, když se nic odkládat nemá.
fn request_close<R: Runtime>(app: &AppHandle<R>, finish: u8) -> bool {
    if CLOSE_READY.load(Ordering::Acquire) {
        return false;
    }
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    // konec programu má přednost před zavřením okna
    let previous = CLOSE_PENDING.fetch_max(finish, Ordering::AcqRel);
    if previous == 0 {
        let _ = window.emit("before-close", ());
        let app = app.clone();
        std::thread::spawn(move || {
            loop {
                let seen = CLOSE_ALIVE.load(Ordering::Acquire);
                std::thread::sleep(CLOSE_TIMEOUT);
                if CLOSE_ALIVE.load(Ordering::Acquire) == seen
                    && !CLOSE_ASKING.load(Ordering::Acquire)
                {
                    break;
                }
            }
            finish_close(&app);
        });
    }
    true
}

/// Dokončí odložené zavření okna nebo konec programu (jen jednou).
fn finish_close<R: Runtime>(app: &AppHandle<R>) {
    if CLOSE_READY.swap(true, Ordering::AcqRel) {
        return;
    }
    // řádný konec: rodokmen otevíraný při spuštění se příště smí otevřít zase sám
    if let Some(file) = opening_file(app) {
        let _ = std::fs::remove_file(file);
    }
    match CLOSE_PENDING.load(Ordering::Acquire) {
        FINISH_EXIT => app.exit(0),
        _ => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.destroy();
            }
        }
    }
}

/// Okno uložilo rozepsané a smí se zavřít.
#[tauri::command]
pub fn close_ready<R: Runtime>(app: AppHandle<R>) {
    finish_close(&app);
}

/// Zavření hlavního okna se odloží, dokud se neuloží rozepsané.
pub fn on_window_event<R: Runtime>(window: &tauri::Window<R>, event: &tauri::WindowEvent) {
    if let tauri::WindowEvent::CloseRequested { api, .. } = event
        && window.label() == "main"
        && request_close(window.app_handle(), FINISH_CLOSE)
    {
        api.prevent_close();
    }
}

/// Události běžící aplikace: na macOS přichází otevření souboru zvlášť.
pub fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &tauri::RunEvent) {
    // ukončení uživatelem (⌘Q, Dock, odhlášení); `code` mají ukončení programem (restart po aktualizaci)
    if let tauri::RunEvent::ExitRequested {
        code: None, api, ..
    } = event
        && request_close(app, FINISH_EXIT)
    {
        api.prevent_exit();
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    if let tauri::RunEvent::Opened { urls } = event {
        let files = urls
            .iter()
            .filter_map(|u| u.to_file_path().ok())
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        open_files(app, files);
    }
}

/// Vyzvedne soubory čekající na otevření (okno se ptá po načtení a po události).
#[tauri::command]
pub fn take_open_files(state: State<PendingFiles>) -> Vec<String> {
    std::mem::take(&mut *state.0.lock().expect("zámek souborů"))
}

/// Jen pro testy ovládání: soubor čeká na otevření jako po dvojkliku, když program neběží
/// (bez události běžícímu oknu; vyzvedne ho až znovu načtené okno).
#[tauri::command]
pub fn test_pending_file(state: State<PendingFiles>, path: String) {
    if automated_test() {
        state.0.lock().expect("zámek souborů").push(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_to_files() {
        let dir = std::env::temp_dir().join(format!("atavia-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tree = dir.join("Rod Nováků.ancestry");
        let old = dir.join("stary.RODZ");
        let other = dir.join("poznamky.txt");
        for f in [&tree, &old, &other] {
            std::fs::write(f, b"x").unwrap();
        }
        let args = vec![
            "atavia".to_string(),
            "--flag".into(),
            tree.to_string_lossy().into_owned(),
            "stary.RODZ".into(),
            other.to_string_lossy().into_owned(),
            "neexistuje.ancestry".into(),
            format!(
                "file://{}",
                tree.to_string_lossy()
                    .replace(' ', "%20")
                    .replace('ů', "%C5%AF")
            ),
        ];
        let files = files_from_args(&args, Some(&dir));
        assert_eq!(
            files,
            [
                tree.to_string_lossy().into_owned(),
                old.to_string_lossy().into_owned(),
                tree.to_string_lossy().into_owned()
            ]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// ── Heslo k rodokmenu ──

/// Stav ochrany heslem otevřeného rodokmenu.
#[derive(serde::Serialize)]
pub struct PasswordState {
    /// Rodokmen je chráněný heslem (neuložený: bude po uložení).
    protected: bool,
    /// Rodokmen je uložený v souboru (jinak se heslo použije až při uložení).
    saved: bool,
}

#[tauri::command]
pub fn password_state(state: State<crate::AppState>) -> Result<PasswordState, crate::UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(crate::no_tree)?;
    Ok(PasswordState {
        protected: tree.store.has_password(),
        saved: tree.path.is_some(),
    })
}

/// Nastaví, změní nebo zruší (`password` = `None`) heslo otevřeného rodokmenu.
/// Má-li rodokmen heslo, musí se nejdřív zadat současné. Po změně se na nové
/// heslo převedou i zálohy rodokmenu.
#[tauri::command]
pub fn set_tree_password(
    current: Option<String>,
    password: Option<String>,
    app: AppHandle,
    state: State<crate::AppState>,
) -> Result<PasswordState, crate::UiError> {
    let mut guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_mut().ok_or_else(crate::no_tree)?;
    if !tree.store.password_matches(current.as_deref()) {
        return Err(crate::UiError {
            code: "wrong_password",
            message: atavia_core::tr!("app.current_password_wrong"),
        });
    }
    let old = tree.store.password().map(str::to_string);
    let new = password.as_deref().filter(|p| !p.is_empty());
    if password.is_some() && new.is_none() {
        return Err(crate::ui_error(atavia_core::tr!("app.password_empty")));
    }
    // soubor se nahradí: záloha na pozadí ho nesmí zrovna číst
    crate::wait_for_backup();
    tree.store.set_password(tree.path.as_deref(), new)?;
    if let (Some(path), Some(root)) = (tree.path.as_ref(), crate::backups_root(&app)) {
        use atavia_core::safety::Backups;
        // nové heslo v podobě, jakou dostal rodokmen (jednotná podoba znaků)
        let key = tree.store.password().map(str::to_string);
        // i zálohy z doby před přejmenováním, aby v nich nezůstala nechráněná data
        let mut all = Backups::former(&root, path);
        all.push(Backups::new(&root, path));
        for backups in all {
            if let Err(e) = backups.change_password(old.as_deref(), key.as_deref()) {
                eprintln!("Zálohy se nepodařilo převést na nové heslo: {e}");
            }
        }
        // čerstvá záloha už s novým heslem
        crate::maybe_backup(&app, tree, true);
    }
    Ok(PasswordState {
        protected: tree.store.has_password(),
        saved: tree.path.is_some(),
    })
}

// ── Nápověda a tipy ──

/// Běží program v testech ovládání (proměnná `ATAVIA_E2E`)? Pak se při
/// spuštění neukazuje Tip dne, aby nepřekážel.
#[tauri::command]
pub fn automated_test() -> bool {
    std::env::var_os("ATAVIA_E2E").is_some()
}

/// Jazyky z nastavení macOS, první nejdůležitější („de-AT“). Okno programu je na Macu hlásí podle
/// jazyků, které má program ve svém balíčku, proto se čtou přímo ze systému; jinde je výsledek
/// prázdný a platí to, co hlásí okno (`navigator.languages`).
#[tauri::command]
pub fn system_languages() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSUserDefaults, ns_string};
        NSUserDefaults::standardUserDefaults()
            .stringArrayForKey(ns_string!("AppleLanguages"))
            .map(|list| list.iter().map(|l| l.to_string()).collect())
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

/// Meze kontrol údajů z nastavení (platí pro celý program až do ukončení).
#[tauri::command]
pub fn set_check_limits(limits: atavia_core::CheckLimits) {
    atavia_core::set_check_limits(limits);
}

// ── Pojistka proti opakovanému pádu při startu ──
//
// Rodokmen, který se otevírá sám při spuštění, se zapíše do souboru (hned na disk, ne do
// localStorage, který se při pádu nemusí stihnout uložit). Když program při otevírání spadne,
// značka zůstane a příští spuštění rodokmen sám neotevře.

const OPENING_FILE: &str = "otevira-se.txt";

fn opening_file<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join(OPENING_FILE))
}

/// Zapíše (`Some`) nebo smaže (`None`) značku rodokmenu, který se právě sám otevírá.
/// Značka nese číslo procesu: znovu načtené okno téhož běžícího programu (to není pád)
/// ji pak nepovažuje za pád. `simulate_crash` (jen pro testy) zapíše cizí číslo procesu.
#[tauri::command]
pub fn opening_mark<R: Runtime>(
    app: AppHandle<R>,
    path: Option<String>,
    simulate_crash: Option<bool>,
) {
    let Some(file) = opening_file(&app) else {
        return;
    };
    match path {
        Some(p) => {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let pid = if simulate_crash.unwrap_or(false) {
                0
            } else {
                std::process::id()
            };
            if let Ok(mut f) = std::fs::File::create(&file) {
                use std::io::Write;
                let _ = f
                    .write_all(format!("{pid}\n{p}").as_bytes())
                    .and_then(|_| f.sync_all());
            }
        }
        None => {
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// Rodokmen, při jehož samočinném otevírání minulé spuštění skončilo (značku smaže).
#[tauri::command]
pub fn opening_crashed<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    let file = opening_file(&app)?;
    let content = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    let (pid, path) = content?
        .split_once('\n')
        .map(|(a, b)| (a.to_string(), b.to_string()))?;
    // značka z téhož běžícího programu (znovu načtené okno) pádem není
    if pid.trim() == std::process::id().to_string() || path.is_empty() {
        return None;
    }
    Some(path)
}
