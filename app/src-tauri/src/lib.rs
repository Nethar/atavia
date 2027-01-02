mod features;
mod rename;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Handle aplikace pro zálohy z míst, kam se nepředává.
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

use atavia_core::legacy::LegacyError;
use atavia_core::render::{PdfOptions, RenderError, standalone_svg, svg_to_pdf, write_png};
use atavia_core::{
    ChildRelation, EventData, HistoryState, ImportError, ImportReport, LinkCheck, PersonCard,
    PersonData, PersonSummary, Relative, RelativeSource, StepDown, Store, Suggestions, TreeDepth,
    TreeGraph, TreeLine, TreeOptions, TreeStats, UnionKind, Warning,
};
use serde::{Deserialize, Serialize};
use tauri::http::{Response, StatusCode};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

/// Otevřený rodokmen. Převedený starý rodokmen je jen v paměti, dokud se neuloží.
#[derive(Default)]
pub(crate) struct AppState {
    pub(crate) tree: Mutex<Option<OpenTree>>,
}

pub(crate) struct OpenTree {
    pub(crate) store: Store,
    /// Soubor `.atavia` (nebo dřívější `.ancestry`), do kterého se ukládá.
    pub(crate) path: Option<PathBuf>,
    /// Kdy se naposledy pořídila záloha (zálohuje se při otevření a pak průběžně).
    pub(crate) last_backup: Option<std::time::Instant>,
    /// Počet úprav rodokmenu při poslední záloze (bez změn se znovu nezálohuje).
    pub(crate) backed_up_changes: Option<u64>,
    /// Naposledy zobrazená osoba, která ještě není zapsaná v souboru (features/last_person.rs).
    pub(crate) shown: Option<i64>,
}

/// Jak často se při práci pořizuje záloha a kolik jich zůstává.
const BACKUP_EVERY: std::time::Duration = std::time::Duration::from_secs(15 * 60);
const BACKUPS_RECENT: usize = 10;
const BACKUPS_DAILY: usize = 30;

/// Složka záloh; `None` = zálohy se nedělají (přenosná verze).
pub(crate) fn backups_root(app: &tauri::AppHandle) -> Option<PathBuf> {
    if features::portable::is_portable() {
        return None;
    }
    app.path().app_data_dir().ok().map(|d| d.join("Zálohy"))
}

/// Záloha otevřeného rodokmenu, pokud je čas. Chyba zálohy nesmí zastavit práci.
/// Běží záloha na pozadí? Zálohuje se vždy jen jedna najednou.
pub(crate) static BACKUP_RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Zálohy, které čekají ve frontě, až doběhne běžící (zálohy při otevření a změně hesla se
/// nevynechávají, ale program na ně nečeká).
static BACKUPS_QUEUED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Počká (nejvýš 30 s), až doběhne záloha na pozadí (i ty, které čekají ve frontě). Volá se před nahrazením
/// souboru rodokmenu: na Windows nejde přejmenovat soubor, který jiné spojení čte.
pub(crate) fn wait_for_backup() {
    let start = std::time::Instant::now();
    while (BACKUP_RUNNING.load(std::sync::atomic::Ordering::Acquire)
        || BACKUPS_QUEUED.load(std::sync::atomic::Ordering::Acquire) > 0)
        && start.elapsed() < std::time::Duration::from_secs(30)
    {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Zálohuje dnešní stav a počká na dokončení (před velkým zásahem do rodokmenu). Když se od
/// poslední zálohy nic nezměnilo, nová se nedělá.
pub(crate) fn backup_now(app: &tauri::AppHandle, state: &AppState) {
    if let Some(tree) = state.tree.lock().expect("zámek stavu").as_mut()
        && tree.backed_up_changes != Some(tree.store.change_count())
    {
        maybe_backup(app, tree, true);
    }
    wait_for_backup();
}

fn maybe_backup(app: &tauri::AppHandle, tree: &mut OpenTree, force: bool) {
    use std::sync::atomic::Ordering;
    const RUNNING: &std::sync::atomic::AtomicBool = &BACKUP_RUNNING;
    let (Some(path), Some(root)) = (tree.path.clone(), backups_root(app)) else {
        return;
    };
    let changes = tree.store.change_count();
    if !force
        && (tree.last_backup.is_some_and(|t| t.elapsed() < BACKUP_EVERY)
            || tree.backed_up_changes == Some(changes))
    {
        return;
    }
    if force {
        // Záloha při otevření nebo změně hesla se nevynechává, ale program na běžící zálohu
        // nečeká (dřív otevření rodokmenu stálo, dokud nedoběhla záloha předchozího stavu):
        // zařadí se do fronty a pustí se, až běžící doběhne.
        BACKUPS_QUEUED.fetch_add(1, Ordering::AcqRel);
    } else if BACKUPS_QUEUED.load(Ordering::Acquire) > 0 || RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    tree.last_backup = Some(std::time::Instant::now());
    tree.backed_up_changes = Some(changes);
    let password = tree.store.password().map(str::to_string);
    let app = app.clone();
    // záloha se čte ze souboru vlastním spojením, takže program mezitím dál pracuje
    std::thread::spawn(move || {
        if force {
            let queued = std::time::Instant::now();
            while RUNNING.swap(true, Ordering::AcqRel) {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            BACKUPS_QUEUED.fetch_sub(1, Ordering::AcqRel);
            // do výpisu (testy ovládání ho ukazují): proč se záloha zdržela
            if queued.elapsed() > std::time::Duration::from_secs(1) {
                eprintln!(
                    "Záloha čekala na předchozí {} ms",
                    queued.elapsed().as_millis()
                );
            }
        }
        let started = std::time::Instant::now();
        let result = atavia_core::safety::Backups::new(&root, &path).create_from_file(
            &path,
            password.as_deref(),
            BACKUPS_RECENT,
            BACKUPS_DAILY,
        );
        if started.elapsed() > std::time::Duration::from_secs(3) {
            eprintln!("Záloha trvala {} ms", started.elapsed().as_millis());
        }
        if let Err(e) = result {
            eprintln!("Zálohu se nepodařilo pořídit: {e}");
            // okno to oznámí: bez zálohy by uživatel o problému (plný disk, práva) nevěděl
            use tauri::Emitter;
            let _ = app.emit("backup-failed", e.to_string());
        }
        RUNNING.store(false, Ordering::Release);
    });
}

#[derive(Serialize)]
struct AppInfo {
    app_version: String,
    core_version: &'static str,
    file_extension: &'static str,
}

/// Jazyk textů, které vytváří jádro (hlášky, historie, shrnutí, PDF, export).
#[tauri::command]
fn set_language(lang: String) {
    atavia_core::i18n::set_language(atavia_core::i18n::Lang::from_code(&lang));
}

/// Jména žen ve všem, co skládá jádro (okna, PDF, web, tabulky): rodné příjmení,
/// nebo příjmení po sňatku.
#[tauri::command]
fn set_birth_surnames(on: bool) {
    atavia_core::names::set_birth_surnames(on);
}

/// Základní informace o programu pro okno „O programu“.
#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        // Verze z tauri.conf.json.
        app_version: app.package_info().version.to_string(),
        core_version: atavia_core::VERSION,
        file_extension: atavia_core::FILE_EXTENSION,
    }
}

/// Chyba pro uživatelské rozhraní: `code` umožní reagovat (např. vyžádat heslo).
#[derive(Serialize)]
pub(crate) struct UiError {
    pub(crate) code: &'static str,
    pub(crate) message: String,
}

impl From<ImportError> for UiError {
    fn from(e: ImportError) -> Self {
        let code = match &e {
            ImportError::Legacy(LegacyError::PasswordRequired) => "password_required",
            ImportError::Legacy(LegacyError::WrongPassword) => "wrong_password",
            ImportError::Store(atavia_core::StoreError::PasswordRequired) => "password_required",
            ImportError::Store(atavia_core::StoreError::WrongPassword) => "wrong_password",
            _ => "error",
        };
        UiError {
            code,
            message: e.to_string(),
        }
    }
}

impl From<atavia_core::StoreError> for UiError {
    fn from(e: atavia_core::StoreError) -> Self {
        UiError {
            code: match &e {
                atavia_core::StoreError::Damaged(_) => "damaged",
                atavia_core::StoreError::PasswordRequired => "password_required",
                atavia_core::StoreError::WrongPassword => "wrong_password",
                _ if e.is_busy() => "busy",
                _ => "error",
            },
            message: e.to_string(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct TreeOverview {
    name: String,
    path: Option<String>,
    stats: TreeStats,
    report: Option<ImportReport>,
    people: Vec<PersonSummary>,
    active_person: Option<i64>,
    /// Domovská osoba (features/home.rs), pokud v rodokmenu ještě je.
    home_person: Option<i64>,
    /// Připnuté osoby v pořadí připnutí (features/pins.rs).
    pinned: Vec<i64>,
    history: HistoryState,
    /// Názvy uživatelských polí custom1–custom5 (prázdné, pokud nejsou pojmenovaná).
    custom_labels: Vec<String>,
    /// Aspoň jedna osoba má vyplněné Matriky, pole se pak ukazuje u všech.
    uses_registry: bool,
    /// Místa pro nabídku při psaní.
    places: Vec<String>,
    suggestions: Suggestions,
    /// Do souboru nejde zapisovat (jen pro čtení, složka bez práva zápisu).
    read_only: bool,
    /// Zámek proti změnám (features/lock.rs).
    lock: atavia_core::lock::LockState,
}

pub(crate) fn overview(
    tree: &OpenTree,
    report: Option<ImportReport>,
) -> Result<TreeOverview, UiError> {
    let store = &tree.store;
    let file_name = tree
        .path
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned());
    Ok(TreeOverview {
        name: store
            .meta("name")?
            .or(file_name)
            .unwrap_or_else(|| atavia_core::tr!("app.untitled")),
        path: tree.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        stats: store.stats()?,
        report,
        people: store.person_summaries()?,
        active_person: match tree.shown {
            Some(id) => Some(id),
            None => store.meta("active_person")?.and_then(|s| s.parse().ok()),
        },
        home_person: store.meta("home_person")?.and_then(|s| s.parse().ok()),
        pinned: features::pins::pinned(store)?,
        history: store.history_state(),
        custom_labels: store.custom_labels()?,
        uses_registry: store.uses_registry_notes()?,
        places: store.place_names()?,
        suggestions: store.suggestions()?,
        read_only: tree.path.as_deref().is_some_and(|p| {
            (store.is_read_only() && !store.is_tree_locked())
                || !atavia_core::safety::is_writable(p)
        }),
        lock: store.lock_state()?,
    })
}

/// Otevře rodokmen: nový formát `.atavia` (dřív `.ancestry`) přímo, starý (`.rod`, `.rodz`, `.rodx`) převodem.
/// Běží mimo hlavní vlákno, aby se okno při otevírání velkého souboru nezaseklo.
#[tauri::command(async)]
fn open_tree(
    path: String,
    password: Option<String>,
    save_to: Option<String>,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let path = PathBuf::from(path);
    // týž rodokmen se může otevírat znovu
    features::last_person::write_open(&state);
    // Chybějící soubor (přesunutý nebo smazaný, třeba ze seznamu naposledy otevřených)
    // by SQLite tiše založil jako prázdný rodokmen.
    if !path.is_file() {
        return Err(UiError {
            code: "not_found",
            message: atavia_core::tr!("app.file_missing", path = path.display()),
        });
    }
    let is_new = path
        .extension()
        .is_some_and(|e| atavia_core::is_tree_extension(&e.to_string_lossy()));
    // soubor přímo ze složky záloh: okno nabídne obnovu; zkopírovanému jinam se vrátí obsah fotek
    if let Some(root) = backups_root(&app).filter(|_| is_new) {
        use atavia_core::safety::{Backups, is_encrypted, is_writable};
        if Backups::is_backup_file(&root, &path) {
            return Err(UiError {
                code: "backup_file",
                message: path.display().to_string(),
            });
        }
        if !is_encrypted(&path) && is_writable(&path) {
            Backups::complete_copy(&root, &path).ok();
        }
    }
    let opening = std::time::Instant::now();
    let (tree, report) = if is_new {
        (
            OpenTree {
                store: Store::open_with_password(&path, password.as_deref())?,
                path: Some(path),
                last_backup: None,
                backed_up_changes: None,
                shown: None,
            },
            None,
        )
    } else {
        // převedený rodokmen se hned uloží do nového souboru, aby se nic neztratilo
        let target = save_target(save_to.ok_or_else(|| ui_error("save_to"))?, &state)?;
        let (mut store, report) = atavia_core::import_legacy_file(&path, password.as_deref())?;
        // rodokmen chráněný heslem v Ancestry 1 zůstane chráněný i po uložení
        if let Some(pw) = password.as_deref().filter(|p| !p.is_empty()) {
            store.set_password(None, Some(pw))?;
        }
        (save_into(store, target)?, Some(report))
    };
    let mut tree = tree;
    // záloha hned při otevření, ještě před první úpravou
    maybe_backup(&app, &mut tree, true);
    // snímky vložené minule u pramene, jehož zápis se neuložil; když úklid selže, jen zůstanou
    if !tree.store.is_read_only() {
        tree.store.discard_pending_uploads().ok();
    }
    let result = overview(&tree, report)?;
    *state.tree.lock().expect("zámek stavu") = Some(tree);
    if opening.elapsed() > std::time::Duration::from_secs(2) {
        eprintln!(
            "Otevření rodokmenu trvalo {} ms",
            opening.elapsed().as_millis()
        );
    }
    Ok(result)
}

/// Zálohy rodokmenu (od nejnovější).
#[tauri::command]
fn list_backups(path: String, app: tauri::AppHandle) -> Vec<atavia_core::safety::BackupInfo> {
    features::backup_diff::forget();
    backups_root(&app)
        .map(|root| atavia_core::safety::Backups::new(&root, Path::new(&path)).list())
        .unwrap_or_default()
}

/// Zálohy všech rodokmenů, i těch, které už na svém místě nejsou. `known` = cesty, které si okno pamatuje.
#[tauri::command(async)]
fn list_all_backups(
    known: Vec<PathBuf>,
    app: tauri::AppHandle,
) -> Vec<atavia_core::safety::TreeBackups> {
    features::backup_diff::forget();
    backups_root(&app)
        .map(|root| atavia_core::safety::Backups::all(&root, &known))
        .unwrap_or_default()
}

/// Obnoví rodokmen ze zálohy (současný soubor se odloží mezi zálohy) a otevře ho.
#[tauri::command]
fn restore_backup(
    backup: String,
    path: String,
    password: Option<String>,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let root = backups_root(&app).ok_or_else(no_tree)?;
    let target = PathBuf::from(&path);
    let backup = PathBuf::from(backup);
    // záloha může patřit i jinému rodokmenu (přejmenovanému, smazanému), ale vždy je ve složce záloh
    let source = backup
        .parent()
        .filter(|dir| dir.parent() == Some(root.as_path()))
        .and_then(atavia_core::safety::Backups::from_dir)
        .ok_or_else(no_tree)?;
    // otevřený rodokmen se vymění, i když se obnovuje jiný
    features::last_person::write_open(&state);
    // do souboru jen pro čtení zálohu vrátit nejde; otevřený rodokmen přitom zůstane otevřený
    if target.exists() && !atavia_core::safety::is_writable(&target) {
        return Err(atavia_core::StoreError::ReadOnly.into());
    }
    // otevřený rodokmen se musí zavřít, jinak by soubor držel
    let mut guard = state.tree.lock().expect("zámek stavu");
    if let Some(open) = guard
        .as_ref()
        .filter(|t| t.path.as_deref().is_some_and(|p| same_file(p, &target)))
    {
        // zamčený rodokmen se nemění ani zálohou
        if open.store.is_tree_locked() {
            return Err(atavia_core::StoreError::Locked.into());
        }
        if let Some(open) = guard.as_mut() {
            features::last_person::write(open);
        }
        *guard = None;
    }
    let password = password.as_deref().filter(|p| !p.is_empty());
    wait_for_backup();
    source.restore_as(
        &atavia_core::safety::Backups::new(&root, &target),
        &backup,
        &target,
        password,
    )?;
    let tree = OpenTree {
        store: Store::open_with_password(&target, password)?,
        path: Some(target),
        last_backup: None,
        backed_up_changes: None,
        shown: None,
    };
    let result = overview(&tree, None)?;
    *guard = Some(tree);
    Ok(result)
}

/// Otevře ve správci souborů složku se zálohami rodokmenu, bez `dir` složku všech záloh.
#[tauri::command]
fn open_backups_folder(dir: Option<PathBuf>, app: tauri::AppHandle) -> Result<(), UiError> {
    let root = backups_root(&app).ok_or_else(no_tree)?;
    let dir = dir
        .filter(|d| d.parent() == Some(root.as_path()))
        .unwrap_or(root);
    std::fs::create_dir_all(&dir).map_err(|e| UiError {
        code: "error",
        message: e.to_string(),
    })?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| UiError {
            code: "error",
            message: e.to_string(),
        })
}

/// Jde o tentýž soubor (i při jiném zápisu cesty, na Windows bez ohledu na velikost písmen)?
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Cílový soubor nového rodokmenu (doplní příponu). Do právě otevřeného rodokmenu
/// jiný uložit nejde: na Windows otevřený soubor nejde nahradit a přepsal by se.
pub(crate) fn save_target(path: String, state: &State<AppState>) -> Result<PathBuf, UiError> {
    let mut path = PathBuf::from(path);
    if path.extension().is_none() {
        path.set_extension(atavia_core::FILE_EXTENSION);
    }
    let guard = state.tree.lock().expect("zámek stavu");
    if guard
        .as_ref()
        .and_then(|t| t.path.as_deref())
        .is_some_and(|p| same_file(p, &path))
    {
        return Err(ui_error(atavia_core::tr!("app.save_target_open")));
    }
    Ok(path)
}

/// Uloží rodokmen (třeba právě převedený) do souboru `path` a dál se pracuje s ním.
fn save_into(store: Store, path: PathBuf) -> Result<OpenTree, UiError> {
    store.save_as(&path)?;
    Ok(OpenTree {
        store: Store::open_with_password(&path, store.password())?,
        path: Some(path),
        last_backup: None,
        backed_up_changes: None,
        shown: None,
    })
}

/// Výchozí složka pro nové soubory: Dokumenty, u přenosné verze její složka s rodokmeny.
pub(crate) fn trees_folder(app: &tauri::AppHandle) -> PathBuf {
    // testy ovládání neukládají do Dokumentů
    if features::system::automated_test() {
        let dir = std::env::temp_dir().join("atavia-e2e");
        std::fs::create_dir_all(&dir).ok();
        return dir;
    }
    features::portable::trees_dir()
        .or_else(|| app.path().document_dir().ok())
        .unwrap_or_default()
}

/// Soubor `stem.atavia` ve složce `dir`; existující se nenabídne, dostane číslo „(2)“.
pub(crate) fn free_path(dir: &Path, stem: &str) -> PathBuf {
    let ext = atavia_core::FILE_EXTENSION;
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() && n < 1000 {
        path = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    path
}

/// Navržené místo pro uložení: vedle souboru `source` (bez `name` se stejným názvem),
/// jinak ve složce Dokumenty. Existující soubor se nepřepíše, dostane číslo „(2)“.
#[tauri::command]
fn suggest_tree_path(source: Option<String>, name: String, app: tauri::AppHandle) -> String {
    let (dir, stem) = match source.as_deref().map(Path::new) {
        Some(src) => (
            src.parent().map(Path::to_path_buf).unwrap_or_default(),
            match src.file_stem() {
                Some(stem) if name.is_empty() => stem.to_string_lossy().into_owned(),
                _ => name,
            },
        ),
        None => (trees_folder(&app), name),
    };
    free_path(&dir, &stem).to_string_lossy().into_owned()
}

/// Uloží otevřený rodokmen do nového souboru `.atavia` a dál pracuje s ním. Zámek proti
/// změnám kopie převezme, leda by měla být bez něj (`without_lock`, zapomenuté heslo).
#[tauri::command]
fn save_tree_as(
    path: String,
    without_lock: Option<bool>,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let without_lock = without_lock.unwrap_or(false);
    let mut path = PathBuf::from(path);
    if path.extension().is_none() {
        path.set_extension(atavia_core::FILE_EXTENSION);
    }
    let mut guard = state.tree.lock().expect("zámek stavu");
    let current = guard.as_mut().ok_or_else(no_tree)?;
    features::last_person::write(current);
    // Uložit jako do právě otevřeného souboru: změny už v něm jsou (ukládají se průběžně).
    // Přepsat ho nejde: na Windows otevřený soubor nejde nahradit.
    if current.path.as_deref().is_some_and(|p| same_file(p, &path)) {
        if without_lock {
            current.store.ensure_writable()?;
        }
        return overview(current, None);
    }
    current.store.save_as(&path)?;
    let mut store = Store::open_with_password(&path, current.store.password())?;
    if without_lock {
        store.drop_lock()?;
    } else {
        store.keep_unlocked_from(&current.store)?;
    }
    store.take_history_from(&mut current.store);
    let mut tree = OpenTree {
        store,
        path: Some(path),
        last_backup: None,
        backed_up_changes: None,
        shown: None,
    };
    maybe_backup(&app, &mut tree, true);
    let result = overview(&tree, None)?;
    *guard = Some(tree);
    Ok(result)
}

/// Karta osoby: údaje, události, rodiče, sourozenci, partneři, děti a média. S `shown` ji
/// ukazuje hlavní okno a rodokmen se příště otevře na ní.
#[tauri::command]
fn person_card(
    id: i64,
    shown: Option<bool>,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<Option<PersonCard>, UiError> {
    let mut guard = state.tree.lock().expect("zámek stavu");
    let Some(tree) = guard.as_mut() else {
        return Ok(None);
    };
    let card = tree.store.person_card(id)?;
    if card.is_some() && shown == Some(true) {
        features::last_person::remember(&app, tree, id);
    }
    Ok(card)
}

/// Textové shrnutí osoby, nebo svazku, je-li zadaný `family`.
#[tauri::command]
fn summary_text(
    person: i64,
    family: Option<i64>,
    state: State<AppState>,
) -> Result<Option<String>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let Some(tree) = guard.as_ref() else {
        return Ok(None);
    };
    Ok(match family {
        Some(f) => tree.store.union_summary_text(person, f)?,
        None => tree.store.person_summary_text(person)?,
    })
}

/// Uloží text do souboru (shrnutí, výpisy).
#[tauri::command]
fn save_text(path: String, text: String) -> Result<(), UiError> {
    atavia_core::safety::write_bytes_atomic(Path::new(&path), text.as_bytes()).map_err(|e| {
        UiError {
            code: "error",
            message: atavia_core::tr!("app.save_failed", detail = e),
        }
    })
}

fn mime_type(file_type: &str) -> &'static str {
    match file_type.to_ascii_lowercase().trim_start_matches('.') {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "tif" | "tiff" => "image/tiff",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/ogg; codecs=opus",
        "flac" => "audio/flac",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "txt" => "text/plain; charset=utf-8",
        "htm" | "html" => "text/html; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Obsah fotky, dokumentu nebo portrétu pro adresu `media://localhost/<id>`.
/// Obsah obrázku nebo dokumentu: vložený v rodokmenu, nebo propojený soubor na disku.
pub(crate) fn media_bytes(store: &Store, id: i64) -> Option<(String, Vec<u8>)> {
    match store.media_content(id) {
        Ok(Some(c)) => Some((c.file_type, c.data)),
        _ => {
            let linked = store.media_linked_path(id).ok()??;
            let data = std::fs::read(&linked).ok()?;
            let ext = std::path::Path::new(&linked)
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default();
            Some((ext, data))
        }
    }
}

fn media_response(app: &tauri::AppHandle, path: &str) -> Response<Vec<u8>> {
    let not_found = || {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new())
            .expect("odpověď")
    };
    let Ok(id) = path.trim_matches('/').parse::<i64>() else {
        return not_found();
    };
    let state = app.state::<AppState>();
    let guard = state.tree.lock().expect("zámek stavu");
    let Some(tree) = guard.as_ref() else {
        return not_found();
    };
    let Some((file_type, data)) = media_bytes(&tree.store, id) else {
        return not_found();
    };
    Response::builder()
        .header("Content-Type", mime_type(&file_type))
        .header("Cache-Control", "no-store")
        // obrázky smí kreslit i plátno videa (bez CORS by ho „zašpinily“)
        .header("Access-Control-Allow-Origin", "*")
        .body(data)
        .expect("odpověď")
}

/// Výsledek úpravy: nové údaje pro seznam osob a stav historie.
#[derive(Serialize)]
pub(crate) struct Edited<T> {
    value: T,
    /// Celý seznam osob, nebo `None`, když stačí změny v `people_delta`.
    people: Option<Vec<PersonSummary>>,
    /// Jen změněné a smazané osoby (u velkých rodokmenů řádově rychlejší).
    people_delta: Option<atavia_core::changes::PeopleDelta>,
    stats: TreeStats,
    history: HistoryState,
    /// `None` = seznam míst se nezměnil.
    places: Option<Vec<String>>,
    /// `None` = nabídky hodnot se nezměnily.
    suggestions: Option<Suggestions>,
    /// Názvy vlastních údajů custom1–custom5 (mění se i tlačítkem Zpět).
    custom_labels: Vec<String>,
    /// Aspoň jedna osoba má vyplněné Matriky, pole se pak ukazuje u všech.
    uses_registry: bool,
}

pub(crate) fn no_tree() -> UiError {
    ui_error(atavia_core::tr!("app.no_tree"))
}

/// Provede úpravu otevřeného rodokmenu.
pub(crate) fn mutate<T>(
    state: &State<AppState>,
    f: impl FnOnce(&mut Store) -> Result<T, atavia_core::StoreError>,
) -> Result<Edited<T>, UiError> {
    mutate_counting(state, true, f)
}

/// Jako `mutate`, ale přibylé osoby nejsou nově vytvořené (Zpět, Znovu, spojení
/// s jiným rodokmenem), takže je počítadlo okna Podpořte Atavii vynechá.
pub(crate) fn mutate_existing<T>(
    state: &State<AppState>,
    f: impl FnOnce(&mut Store) -> Result<T, atavia_core::StoreError>,
) -> Result<Edited<T>, UiError> {
    mutate_counting(state, false, f)
}

fn mutate_counting<T>(
    state: &State<AppState>,
    count_created: bool,
    f: impl FnOnce(&mut Store) -> Result<T, atavia_core::StoreError>,
) -> Result<Edited<T>, UiError> {
    let mut guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_mut().ok_or_else(no_tree)?;
    tree.store.track_changes();
    let people_before = count_created
        .then(|| tree.store.person_count().ok())
        .flatten();
    let value = f(&mut tree.store);
    if value.is_ok() {
        features::support::usage_edit(people_before, tree.store.person_count().ok());
    }
    // Co se změnilo, zjistí sady změn úprav; jinak (úprava mimo historii) se načte vše.
    let touched = tree.store.take_touched()?;
    let value = value?;
    if let Some(app) = APP.get() {
        maybe_backup(app, tree, false);
    }
    let store = &tree.store;
    let (people, people_delta, places, suggestions) = match touched {
        Some(t) => (
            None,
            Some(store.people_delta(&t.people)?),
            if t.places {
                Some(store.place_names()?)
            } else {
                None
            },
            if t.suggestions {
                Some(store.suggestions()?)
            } else {
                None
            },
        ),
        None => (
            Some(store.person_summaries()?),
            None,
            Some(store.place_names()?),
            Some(store.suggestions()?),
        ),
    };
    Ok(Edited {
        value,
        people,
        people_delta,
        stats: store.stats()?,
        history: store.history_state(),
        places,
        suggestions,
        custom_labels: store.custom_labels()?,
        uses_registry: store.uses_registry_notes()?,
    })
}

/// Přečte údaje z otevřeného rodokmenu (bez úprav).
pub(crate) fn read_tree<T>(
    state: &State<AppState>,
    f: impl FnOnce(&Store) -> Result<T, atavia_core::StoreError>,
) -> Result<T, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(f(&tree.store)?)
}

/// Jako `read_tree`, ale mimo hlavní vlákno: okno při dlouhém čtení (kontrola, duplicity,
/// export) nezamrzne a může ukázat, že pracuje.
pub(crate) async fn read_tree_bg<T: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&Store) -> Result<T, atavia_core::StoreError> + Send + 'static,
) -> Result<T, UiError> {
    tauri::async_runtime::spawn_blocking(move || read_tree(&app.state::<AppState>(), f))
        .await
        .map_err(|e| ui_error(e.to_string()))?
}

/// Nahradí otevřený rodokmen novým, ještě neuloženým (např. po importu GEDCOM).
/// Nahradí otevřený rodokmen novým (import, výběr osob) a hned ho uloží do `save_to`.
pub(crate) fn replace_tree(
    store: Store,
    report: Option<ImportReport>,
    save_to: PathBuf,
    app: &tauri::AppHandle,
    state: &State<AppState>,
) -> Result<TreeOverview, UiError> {
    let mut tree = save_into(store, save_to)?;
    features::last_person::write_open(state);
    maybe_backup(app, &mut tree, true);
    let result = overview(&tree, report)?;
    *state.tree.lock().expect("zámek stavu") = Some(tree);
    Ok(result)
}

/// Obecná chyba pro uživatele.
pub(crate) fn ui_error(message: impl Into<String>) -> UiError {
    UiError {
        code: "error",
        message: message.into(),
    }
}

/// Založí nový prázdný rodokmen v souboru `path`.
#[tauri::command]
fn new_tree(
    path: String,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let target = save_target(path, &state)?;
    replace_tree(Store::in_memory()?, None, target, &app, &state)
}

#[tauri::command]
fn create_person(data: PersonData, state: State<AppState>) -> Result<Edited<i64>, UiError> {
    mutate(&state, |s| s.create_person(&data))
}

#[tauri::command]
fn update_person(id: i64, data: PersonData, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.update_person(id, &data))
}

#[tauri::command]
fn set_locked(id: i64, locked: bool, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_locked(id, locked))
}

#[tauri::command]
fn delete_person(id: i64, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_person(id))
}

#[tauri::command]
fn add_relative(
    anchor: i64,
    relative: Relative,
    source: RelativeSource,
    alone: Option<bool>,
    state: State<AppState>,
) -> Result<Edited<i64>, UiError> {
    // `alone`: rodič jen této osobě, ne sourozencům
    mutate(&state, |s| {
        s.add_relative_scoped(anchor, relative, &source, alone.unwrap_or(false))
    })
}

/// Vztah dítěte k jednomu z rodičů: `birth`, `adopted`, `step`, nebo `foster`.
#[tauri::command]
fn set_child_relation(
    child: i64,
    family: i64,
    parent: i64,
    relation: String,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| {
        let relation = ChildRelation::from_code(&relation)
            .ok_or_else(|| atavia_core::StoreError::Invalid(relation.clone()))?;
        s.set_child_relation(child, family, parent, relation)
    })
}

/// Označí otce nebo matku dítěte jako neověřené, nebo značku zruší.
#[tauri::command]
fn set_parent_unverified(
    child: i64,
    parent: i64,
    unverified: bool,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| {
        s.set_parent_unverified(child, parent, unverified)
    })
}

#[tauri::command]
fn remove_child(family: i64, child: i64, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.remove_child(family, child))
}

#[tauri::command]
fn remove_partner(family: i64, person: i64, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.remove_partner(family, person))
}

/// Odebere osobě jednoho rodiče jen jí, sourozencům rodič zůstane.
#[tauri::command]
fn remove_parent_of(
    child: i64,
    family: i64,
    parent: i64,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.remove_parent_of(child, family, parent))
}

/// Doplní nebo vymění partnera ve svazku (sňatek a děti zůstanou).
#[tauri::command]
fn set_partner(
    family: i64,
    old: Option<i64>,
    source: RelativeSource,
    state: State<AppState>,
) -> Result<Edited<i64>, UiError> {
    mutate(&state, |s| s.set_partner(family, old, &source))
}

/// Zapíše nebo zruší „otec neznámý“.
#[tauri::command]
fn set_father_unknown(
    person: i64,
    unknown: bool,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_father_unknown(person, unknown))
}

/// Přeřadí do svazku děti partnera z jiného svazku.
#[tauri::command]
fn assign_children(
    family: i64,
    children: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.assign_children(family, &children))
}

#[tauri::command]
fn set_identifier(
    person: i64,
    ident: String,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_identifier(person, &ident))
}

#[tauri::command]
fn move_union(
    person: i64,
    family: i64,
    delta: i64,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.move_union(person, family, delta))
}

#[tauri::command]
fn update_family(
    family: i64,
    kind: String,
    events: Vec<EventData>,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| {
        s.update_family(family, UnionKind::from_code(&kind), &events)
    })
}

/// Smaže svazek s neznámým partnerem a bez dětí i s jeho událostmi.
#[tauri::command]
fn delete_union(family: i64, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_union(family))
}

#[tauri::command]
fn set_tree_name(name: String, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_tree_name(&name))
}

/// Výřez rodokmenu pro strom: předci a potomci osoby.
#[tauri::command]
fn tree_graph(
    root: i64,
    up: u32,
    down: u32,
    options: TreeOptions,
    state: State<AppState>,
) -> Result<Option<TreeGraph>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.tree_graph(
        root,
        up.min(atavia_core::tree::MAX_GENERATIONS),
        down.min(atavia_core::tree::MAX_GENERATIONS),
        &options,
    )?)
}

/// Kolik generací předků a potomků osoby je zapsaných (počítadlo generací nad stromem).
#[tauri::command]
fn tree_depth(
    root: i64,
    options: TreeOptions,
    state: State<AppState>,
) -> Result<TreeDepth, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.tree_depth(root, &options)?)
}

/// Skok o generaci dolů ve stromu předků: děti výchozí osoby a to, které se nabídne rovnou.
/// `trail` jsou osoby, od kterých byl strom předtím.
#[tauri::command]
fn tree_step_down(
    root: i64,
    trail: Vec<i64>,
    line: TreeLine,
    state: State<AppState>,
) -> Result<StepDown, UiError> {
    read_tree(&state, |s| s.tree_step_down(root, &trail, line))
}

/// Příbuzní osoby daného druhu (bratři, tety, bratranci…).
#[tauri::command]
fn kin(
    person: i64,
    kind: atavia_core::kin::Kin,
    state: State<AppState>,
) -> Result<Vec<atavia_core::PersonRef>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.kin(person, kind)?)
}

/// Čím je osoba `to` osobě `from`, s cestou přes rodokmen.
#[tauri::command]
fn relationship(
    from: i64,
    to: i64,
    state: State<AppState>,
) -> Result<Option<atavia_core::kin::Relationship>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.relationship(from, to)?)
}

/// Jsou-li si otec a matka příbuzní, čím a přes kterého společného předka.
#[tauri::command]
fn parents_kinship(
    father: i64,
    mother: i64,
    state: State<AppState>,
) -> Result<Option<atavia_core::kin::ParentsKinship>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.parents_kinship(father, mother)?)
}

/// Seznam uložených zobrazení stromů.
#[tauri::command]
fn list_views(state: State<AppState>) -> Result<Vec<atavia_core::views::ViewInfo>, UiError> {
    read_tree(&state, |s| s.views())
}

#[tauri::command]
fn get_view(
    id: i64,
    state: State<AppState>,
) -> Result<Option<atavia_core::views::SavedView>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.view(id)?)
}

#[tauri::command]
fn save_view(
    id: Option<i64>,
    name: String,
    data: serde_json::Value,
    state: State<AppState>,
) -> Result<Edited<i64>, UiError> {
    mutate(&state, |s| s.save_view(id, &name, &data))
}

#[tauri::command]
fn rename_view(id: i64, name: String, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.rename_view(id, &name))
}

#[tauri::command]
fn tree_info(state: State<AppState>) -> Result<atavia_core::TreeInfo, UiError> {
    read_tree(&state, |s| s.tree_info())
}

#[tauri::command]
fn set_tree_info(
    info: atavia_core::TreeInfo,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_tree_info(&info))
}

#[tauri::command]
fn delete_view(id: i64, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_view(id))
}

#[tauri::command]
fn copy_view(id: i64, name: String, state: State<AppState>) -> Result<Edited<i64>, UiError> {
    mutate(&state, |s| s.copy_view(id, &name))
}

/// Osoby a vazby mezi nimi pro uložené zobrazení.
#[tauri::command]
fn view_graph(ids: Vec<i64>, state: State<AppState>) -> Result<TreeGraph, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.view_graph(&ids)?)
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ExportFormat {
    Pdf,
    Png,
    Svg,
}

impl From<RenderError> for UiError {
    fn from(e: RenderError) -> Self {
        UiError {
            code: "error",
            message: e.to_string(),
        }
    }
}

/// Obrázky `media:ID` použité v SVG, načtené předem (převod běží bez zámku rodokmenu).
pub(crate) fn svg_images(svg: &str, state: &State<AppState>) -> HashMap<i64, Vec<u8>> {
    let guard = state.tree.lock().expect("zámek stavu");
    let mut out = HashMap::new();
    let Some(tree) = guard.as_ref() else {
        return out;
    };
    for part in svg.split("\"media:").skip(1) {
        if let Some(id) = part.split('"').next().and_then(|n| n.parse().ok())
            && !out.contains_key(&id)
            && let Some((_, data)) = media_bytes(&tree.store, id)
        {
            out.insert(id, data);
        }
    }
    out
}

fn render(
    svg: &str,
    format: ExportFormat,
    options: &PdfOptions,
    state: &State<AppState>,
) -> Result<Vec<u8>, UiError> {
    let images = svg_images(svg, state);
    let get = |id: i64| images.get(&id).cloned();
    Ok(match format {
        ExportFormat::Pdf => svg_to_pdf(svg, options, &get)?,
        // PNG se zapisuje rovnou do souboru (export_svg), tady jen pro úplnost
        ExportFormat::Png => {
            let mut out = Vec::new();
            write_png(svg, 1.0, 96.0, &get, &mut out)?;
            out
        }
        ExportFormat::Svg => standalone_svg(svg).into_bytes(),
    })
}

/// Uloží SVG (strom) jako PDF, PNG nebo SVG. U PNG je `png_scale` počet bodů obrázku
/// na bod obrazovky (velikost × DPI / 96) a `png_dpi` rozlišení zapsané do souboru.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn export_svg(
    svg: String,
    format: ExportFormat,
    options: PdfOptions,
    png_scale: f32,
    png_dpi: Option<f32>,
    path: String,
    state: State<'_, AppState>,
) -> Result<(), UiError> {
    let failed = |e: atavia_core::StoreError| UiError {
        code: "error",
        message: atavia_core::tr!("app.save_failed", detail = e),
    };
    if let ExportFormat::Png = format {
        // velký obrázek se kreslí po pásech a zapisuje proudově, celý se do paměti nevejde
        let images = svg_images(&svg, &state);
        let get = |id: i64| images.get(&id).cloned();
        let dpi = png_dpi.unwrap_or(96.0 * png_scale);
        let mut render_error = None;
        let written = atavia_core::safety::write_atomic(Path::new(&path), |tmp| {
            let file = std::io::BufWriter::new(std::fs::File::create(tmp)?);
            if let Err(e) = write_png(&svg, png_scale, dpi, &get, file) {
                let io = std::io::Error::other(e.to_string());
                render_error = Some(e);
                return Err(io.into());
            }
            Ok(())
        });
        if let Some(e) = render_error {
            return Err(e.into());
        }
        return written.map_err(failed);
    }
    let data = render(&svg, format, &options, &state)?;
    atavia_core::safety::write_bytes_atomic(Path::new(&path), &data).map_err(failed)
}

/// Obrázek PNG stromu nebo vějíře do schránky. `scale` je počet bodů obrázku na bod obrazovky;
/// velikost omezuje rozhraní (features/tree-image/size.ts).
#[tauri::command]
async fn svg_png(
    svg: String,
    scale: f32,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, UiError> {
    let images = svg_images(&svg, &state);
    let get = |id: i64| images.get(&id).cloned();
    let mut out = Vec::new();
    write_png(&svg, scale, 96.0 * scale, &get, &mut out)?;
    Ok(tauri::ipc::Response::new(out))
}

/// Vytvoří PDF do dočasné složky a otevře ho v prohlížeči PDF, odkud se vytiskne.
#[tauri::command]
async fn print_svg(
    svg: String,
    options: PdfOptions,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), UiError> {
    let data = render(&svg, ExportFormat::Pdf, &options, &state)?;
    let io = |e: std::io::Error| UiError {
        code: "error",
        message: atavia_core::tr!("app.print_failed", detail = e),
    };
    let dir = std::env::temp_dir().join("atavia-tisk");
    std::fs::create_dir_all(&dir).map_err(io)?;
    let name: String = options
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = if name.trim().is_empty() {
        "Atavia".to_owned()
    } else {
        name.trim().to_owned()
    };
    let path = dir.join(format!("{name}.pdf"));
    std::fs::write(&path, data).map_err(io)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| UiError {
            code: "error",
            message: atavia_core::tr!("app.pdf_open_failed", detail = e),
        })
}

/// Upozornění k údajům osoby ve formuláři (data a časové rozpory).
#[tauri::command]
fn check_person(
    id: Option<i64>,
    data: PersonData,
    anchor: Option<i64>,
    relative: Option<Relative>,
    state: State<AppState>,
) -> Result<Vec<Warning>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.check_person(id, &data, anchor.zip(relative))?)
}

/// Upozornění při připojení osoby z rodokmenu jako příbuzného (časové rozpory, zacyklení).
#[tauri::command]
fn check_link(
    anchor: i64,
    relative: Relative,
    other: i64,
    state: State<AppState>,
) -> Result<LinkCheck, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.check_link(anchor, relative, other)?)
}

#[tauri::command]
fn check_family(
    family: i64,
    events: Vec<EventData>,
    state: State<AppState>,
) -> Result<Vec<Warning>, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.check_family(family, &events)?)
}

/// Zpět. Vrací popis vráceného kroku.
#[tauri::command]
fn undo(state: State<AppState>) -> Result<Edited<Option<String>>, UiError> {
    mutate_existing(&state, |s| s.undo())
}

#[tauri::command]
fn redo(state: State<AppState>) -> Result<Edited<Option<String>>, UiError> {
    mutate_existing(&state, |s| s.redo())
}

/// Celá historie úprav (panel Historie změn).
#[tauri::command]
fn history_list(state: State<AppState>) -> Result<atavia_core::HistoryList, UiError> {
    let guard = state.tree.lock().expect("zámek stavu");
    let tree = guard.as_ref().ok_or_else(no_tree)?;
    Ok(tree.store.history_list())
}

/// Skok v historii o několik kroků (záporně zpět, kladně znovu).
/// Před návratem o víc kroků se současný stav odloží do záloh.
#[tauri::command]
async fn history_go(steps: i64, app: tauri::AppHandle) -> Result<Edited<Option<String>>, UiError> {
    features::shrink::background(move || {
        let state = app.state::<AppState>();
        if steps < -1 {
            set_aside_before_undo(&app, &state)?;
        }
        mutate_existing(&state, |s| s.history_go(steps))
    })
    .await
}

/// Kolik stavů odložených před návratem v historii se drží.
const BEFORE_UNDO_KEPT: usize = 5;

/// Bez zálohy se návrat neodmítne (kroky jdou provést znovu), okno jen oznámí, že se nepovedla.
fn set_aside_before_undo(app: &tauri::AppHandle, state: &State<AppState>) -> Result<(), UiError> {
    let (path, password) = {
        let guard = state.tree.lock().expect("zámek stavu");
        let tree = guard.as_ref().ok_or_else(no_tree)?;
        tree.store.ensure_writable()?;
        (tree.path.clone(), tree.store.password().map(str::to_string))
    };
    let (Some(path), Some(root)) = (path, backups_root(app)) else {
        return Ok(());
    };
    let result = features::shrink::alone(|| {
        atavia_core::safety::Backups::new(&root, &path).set_aside_before_undo(
            &path,
            password.as_deref(),
            BEFORE_UNDO_KEPT,
        )
    });
    if let Err(e) = result {
        use tauri::Emitter;
        let _ = app.emit("backup-failed", e.to_string());
    }
    Ok(())
}

/// Zavře otevřený rodokmen. Úpravy jsou v souboru uložené průběžně; pokud se od
/// poslední zálohy něco změnilo, pořídí se ještě záloha posledního stavu.
#[tauri::command]
fn close_tree(app: tauri::AppHandle, state: State<AppState>) {
    features::last_person::write_open(&state);
    let mut guard = state.tree.lock().expect("zámek stavu");
    if let Some(tree) = guard
        .as_mut()
        .filter(|t| t.backed_up_changes != Some(t.store.change_count()))
    {
        maybe_backup(&app, tree, true);
    }
    *guard = None;
}

/// Konfigurace aplikace. Ve vývojovém sestavení na Windows předá WebView2 argumenty
/// z `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`: Tauri nastavuje vlastní argumenty
/// prohlížeče, a WebView2 pak proměnnou prostředí nepoužije. Bez toho by msedgedriver
/// (testy ovládání) nedostal ladicí port.
fn context() -> tauri::Context<tauri::Wry> {
    let mut ctx = tauri::generate_context!();
    features::portable::configure(ctx.config_mut());
    #[cfg(all(windows, debug_assertions))]
    if let Ok(extra) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
        // výchozí argumenty Tauri (wry) zůstávají, přidají se ty z proměnné
        const DEFAULT: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
        for w in &mut ctx.config_mut().app.windows {
            let base = w.additional_browser_args.as_deref().unwrap_or(DEFAULT);
            w.additional_browser_args = Some(format!("{base} {extra}"));
        }
    }
    ctx
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    features::diagnostics::watch_crashes();
    // přenosná verze: složky vedle programu; bez nich nebo bez WebView2 spustit nejde
    if !features::portable::prepare() {
        return;
    }
    #[cfg(target_os = "linux")]
    features::graphics::prepare();
    tauri::Builder::default()
        // jedno okno programu: musí být první zapojený doplněk
        .plugin(features::system::single_instance())
        .plugin(features::portable::plugin())
        .manage(AppState::default())
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            // přenosná verze nesmí brát data nainstalovaného programu
            if !features::portable::is_portable() {
                rename::migrate_files(app.handle());
            }
            features::system::setup(app.handle());
            features::system::show_window_when_ready(app.handle());
            features::photos_drop::setup(app.handle());
            features::open_marker::start(app.handle());
            features::support::start();
            Ok(())
        })
        .on_page_load(features::system::page_loaded)
        .on_window_event(features::system::on_window_event)
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        // okno se zobrazí, až je obsah připravený (show_window_when_ready), proto se
        // viditelnost neukládá, jen velikost, poloha a maximalizace
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .build(),
        )
        .register_uri_scheme_protocol("media", |ctx, request| {
            media_response(ctx.app_handle(), request.uri().path())
        })
        .register_asynchronous_uri_scheme_protocol("maptile", features::places::tile_protocol)
        .invoke_handler(features::diagnostics::recorded(tauri::generate_handler![
            app_info,
            rename::rename_bridge_take,
            set_language,
            set_birth_surnames,
            open_tree,
            save_tree_as,
            suggest_tree_path,
            person_card,
            new_tree,
            create_person,
            update_person,
            set_locked,
            delete_person,
            add_relative,
            set_child_relation,
            set_parent_unverified,
            remove_child,
            remove_parent_of,
            remove_partner,
            set_partner,
            assign_children,
            set_father_unknown,
            update_family,
            delete_union,
            move_union,
            list_backups,
            list_all_backups,
            restore_backup,
            open_backups_folder,
            features::backup_diff::backup_diff,
            set_identifier,
            summary_text,
            save_text,
            set_tree_name,
            check_person,
            check_link,
            check_family,
            tree_graph,
            tree_depth,
            tree_step_down,
            kin,
            relationship,
            parents_kinship,
            list_views,
            get_view,
            save_view,
            rename_view,
            tree_info,
            set_tree_info,
            delete_view,
            copy_view,
            view_graph,
            export_svg,
            print_svg,
            svg_png,
            undo,
            redo,
            history_list,
            history_go,
            close_tree,
            // Samostatné funkce (src/features/*.rs). Každý blok má své vyhrazené místo,
            // aby se úpravy z paralelních větví nepotkaly. Přidávejte jen do svého bloku.
            // ── Kontrola nové verze během práce (features/updates.rs) ──
            features::updates::update_check,
            // ── Podpořte Atavii (features/support.rs) ──
            features::support::support_payment,
            features::support::support_usage,
            features::support::support_active,
            // ── GEDCOM (features/gedcom.rs) ──
            features::gedcom::gedcom_read,
            features::gedcom::gedcom_import,
            features::gedcom::gedcom_export,
            // ── Záloha do složky (features/folder_export.rs) ──
            features::folder_export::folder_export_target,
            features::folder_export::folder_export_save,
            features::folder_export::folder_export_open,
            // ── Uložit kopii (features/tree_copy.rs) ──
            features::tree_copy::suggest_copy_path,
            features::tree_copy::save_tree_copy,
            features::small_copy::small_copy_plan,
            features::small_copy::save_small_copy,
            features::small_copy::small_copy_date,
            // ── Webové stránky (features/web.rs) ──
            features::web::export_groups,
            features::web::table_export_columns,
            features::web::table_export_preview,
            features::web::table_export_save,
            features::web::web_export_choices,
            features::web::web_export_summary,
            features::web::web_export_size,
            features::web::web_export_home,
            features::web::web_export_target,
            features::web::web_export_save,
            features::web::web_export_preview,
            features::web::web_export_open,
            // ── Výročí, kalendář, statistika (features/calendar.rs) ──
            features::calendar::calendar_anniversaries,
            features::calendar::calendar_upcoming,
            features::calendar::calendar_save_ics,
            features::calendar::calendar_statistics,
            features::calendar::calendar_pedigree_fill,
            features::calendar::calendar_name_frequencies,
            features::calendar::calendar_person_list,
            features::calendar::calendar_save_pdf,
            features::calendar::calendar_print_pdf,
            features::calendar::calendar_pdf_pages,
            features::calendar::date_info,
            features::calendar::date_difference,
            features::calendar::date_add,
            // ── Hledání, skupiny, hromadné úpravy, kontrola (features/search.rs) ──
            features::search::detail_search,
            features::search::quick_search,
            features::search::list_extras,
            features::search::list_groups,
            features::search::group_members,
            features::search::create_group,
            features::search::create_group_with,
            features::search::copy_group,
            features::search::rename_group,
            features::search::delete_group,
            features::search::clear_group,
            features::search::set_group_member,
            features::search::fill_group,
            features::search::set_group_locked,
            features::search::fill_field,
            features::search::field_values,
            features::search::unconnected_persons,
            features::search::recently_edited,
            features::search::expand_selection,
            features::search::selection_cutoff,
            features::search::delete_persons,
            features::search::extract_tree,
            features::search::check_tree,
            features::search::check_file,
            features::search::mark_not_living,
            features::search::find_duplicates,
            features::search::person_merge_preview,
            features::search::merge_persons,
            features::search::mark_not_duplicate,
            // ── Fotky, dokumenty, soubory a spojování rodokmenů (features/media.rs) ──
            features::media::media_of_person,
            features::media::media_all,
            features::media::media_persons,
            features::shrink::media_shrink_plan,
            features::shrink::media_shrink_measure,
            features::shrink::media_shrink,
            features::shrink::file_savings,
            features::media_crops::media_crop_plan,
            features::media_crops::media_keep_crops,
            features::media_crops::record_crop_possible,
            features::media_crops::record_keep_crop,
            features::media_place::media_places,
            features::media_place::media_out_plan,
            features::media_place::media_folder_check,
            features::media_place::media_move_out,
            features::media_place::media_move_in,
            features::media_place::media_missing,
            features::media_place::media_locate,
            features::media::media_detail,
            features::media::media_add,
            features::media::media_check,
            features::media::media_update,
            features::media::media_assign,
            features::media::media_unassign,
            features::media::media_set_portrait,
            features::media::media_delete,
            features::media::media_reorder,
            features::media::media_relink,
            features::media::media_replace_paths,
            features::media::media_embed,
            features::media::media_save,
            features::media::media_open,
            features::media::file_preview,
            features::photos_drop::dropped_originals,
            features::media::merge_open,
            features::media::merge_proposal,
            features::media::merge_conflicts,
            features::media::merge_images,
            features::media::merge_media,
            features::media::merge_savings,
            features::media::merge_apply,
            features::media::merge_close,
            // ── Stromy a zobrazení (features/trees.rs) ──
            features::trees::family_tree,
            features::trees::box_details,
            features::trees::union_details,
            features::trees::person_forms_count,
            features::trees::person_forms_pdf,
            features::trees::person_forms_pages,
            // ── Soubor a systém: heslo, otevírání souborů, nápověda (features/system.rs) ──
            features::system::take_open_files,
            features::system::test_pending_file,
            features::system::password_state,
            features::system::set_tree_password,
            features::system::automated_test,
            features::system::system_languages,
            features::system::set_check_limits,
            features::system::close_ready,
            features::system::closing_save,
            features::system::opening_mark,
            features::system::opening_crashed,
            // ── Popis chyby pro autora (features/diagnostics.rs) ──
            features::diagnostics::system_info,
            features::diagnostics::take_crash,
            features::diagnostics::test_crash,
            features::portable::portable_path,
            features::portable::portable_copy,
            features::portable::portable_folder,
            // ── Karta osoby a ovládání (features/person.rs) ──
            features::person::set_custom_label,
            features::person::custom_labels,
            features::person::custom_move_preview,
            features::person::move_custom_field,
            features::person::given_name_sexes,
            features::person::relative_lived_long_ago,
            // ── Domovská osoba (features/home.rs) ──
            features::home::set_home_person,
            features::home::lineage_marks,
            // ── Připnuté osoby (features/pins.rs) ──
            features::pins::set_pinned_people,
            // ── Zámek rodokmenu (features/lock.rs) ──
            features::lock::tree_lock,
            // ── Postup a zrušení dlouhé práce (features/progress.rs) ──
            features::progress::cancel_work,
            // ── Životopis a kniha rodu (features/biography.rs) ──
            features::biography::biography,
            features::biography::family_book_estimate,
            features::biography::family_book_pages,
            features::biography::family_book_pdf,
            // ── Prameny a citace (features/sources.rs) ──
            features::sources::sources_list,
            features::sources::source_create,
            features::sources::source_update,
            features::sources::source_delete,
            features::sources::source_merge,
            features::sources::source_rename_repository,
            features::sources::source_uses,
            features::sources::source_searches,
            features::sources::registry_note_count,
            features::sources::registry_plan,
            features::sources::registry_apply,
            features::sources::record_targets,
            features::sources::record_save,
            features::sources::sources_suggest,
            features::sources::source_defaults,
            features::sources::citation_entries,
            features::sources::pick_context,
            features::sources::clipping_images,
            features::sources::source_guess_scope,
            features::sources::source_from_archive,
            features::sources::source_from_image_name,
            features::sources::citation_header,
            features::sources::source_known,
            features::sources::source_twins,
            features::sources::source_add_image,
            features::sources::source_add_image_file,
            features::sources::source_cite_event,
            // ── Místa a mapa (features/places.rs) ──
            features::places::places_overview,
            features::places::set_countries,
            features::places::place_uses,
            features::places::place_variants,
            features::places::place_update,
            features::places::place_add,
            features::places::place_merge,
            features::places::place_delete,
            features::places::map_data,
            features::places::place_lookup,
            features::places::place_coord_proposals,
            features::places::place_set_coords,
            features::places::place_lookup_address,
            features::places::place_towns,
            features::places::town_rename_preview,
            features::places::town_rename,
            // ── Časová osa (features/timeline.rs) ──
            features::timeline::timeline_data,
            features::timeline::timeline_events,
            features::timeline::set_timeline_events,
            // ── Video z rodokmenu (features/video.rs) ──
            features::video::video_data,
            features::video::video_save,
            features::video::video_ffmpeg_available,
            features::video::video_ffmpeg_start,
            features::video::video_ffmpeg_frame,
            features::video::video_ffmpeg_finish,
            features::video::video_ffmpeg_audio,
            // ── Pole data (features/date_input.rs) ──
            features::date_input::date_hint,
            features::date_input::date_sort_keys,
            // ── Pátrání po předcích (features/research.rs) ──
            features::research::online_search,
            features::research::tree_gaps,
            features::research::unverified_events,
            features::research::evidence,
            features::research::event_records,
            // ── Vějířový graf předků (features/fan.rs) ──
            features::fan::fan_chart,
            features::fan::ancestor_coverage,
            // ── Obličeje na fotkách (features/faces.rs) ──
            features::faces::media_faces,
            features::faces::media_set_face,
            features::faces::media_detect_faces,
            features::faces::portrait_focuses,
            features::faces::save_portrait_focuses,
            // ── Dotazník pro příbuzné (features/questionnaire.rs) ──
            features::questionnaire::questionnaire_data,
            features::questionnaire::questionnaire_save,
            features::questionnaire::answers_review,
            features::questionnaire::answers_apply,
            // ── Rodokmen otevřený jinde (features/open_marker.rs) ──
            features::open_marker::tree_open_elsewhere,
            // ── konec funkcí ──
        ]))
        .build(context())
        .expect("chyba při spuštění aplikace")
        .run(|app, event| {
            features::system::on_run_event(app, &event);
            features::open_marker::on_run_event(app, &event);
            features::last_person::on_run_event(app, &event);
            features::support::on_run_event(app, &event);
            features::portable::on_run_event(&event);
        });
}
