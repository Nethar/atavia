//! Bezpečné ukládání a zálohy. Žádný zápis nesmí zničit poslední funkční
//! stav rodokmenu: kopie se zapisují do dočasného souboru, ověří se a teprve
//! potom atomicky nahradí cíl. Zálohy se průběžně otáčejí.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use rusqlite::{Connection, OpenFlags};

use crate::store::{APPLICATION_ID, Store, StoreError};

/// Podsložka záloh se společným obsahem fotek a dokumentů.
const MEDIA_DIR: &str = "media";

/// Zálohy jednoho rodokmenu smí zabrat nejvýš tolikrát víc místa než rodokmen …
const CAP_FACTOR: u64 = 3;
/// … ale malé rodokmeny si vždy smí nechat zálohy do této velikosti (100 MB).
const CAP_MIN: u64 = 100 * 1024 * 1024;
/// Tolik nejnovějších záloh zůstane vždy, i nad stropem.
const CAP_KEEP: usize = 3;

/// Velikost složky včetně podsložek.
fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Otisk SHA-256 jako šestnáctkový text.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Hlavička nezašifrovaného souboru SQLite.
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// Je soubor zašifrovaný heslem? Zašifrovaný soubor SQLCipher nemá čitelnou
/// hlavičku SQLite. Prázdný nebo neexistující soubor zašifrovaný není.
pub fn is_encrypted(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 16];
    let read = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head));
    if read.is_err() || &head == SQLITE_HEADER {
        return false;
    }
    // Šifrovaný soubor (SQLCipher) začíná náhodnou solí a má velikost v celých stránkách.
    // Soubor s nulami nebo jedním opakovaným bajtem na začátku (přerušený zápis, nedostažený
    // soubor z cloudu) nebo s useknutou stránkou je poškozený: heslo by se k němu hledalo marně.
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let repeated = head.iter().all(|b| *b == head[0]);
    !repeated && size.is_multiple_of(512)
}

/// Jde do souboru rodokmenu zapisovat? SQLite potřebuje zapsat do souboru i založit žurnál
/// vedle něj, proto se zkouší soubor i složka (příloha z pošty, flashka, složka bez práv).
pub fn is_writable(path: &Path) -> bool {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Soubor může na chvíli držet antivir nebo synchronizace složky; to ještě neznamená,
    // že do něj zapisovat nejde, proto se jiné chyby než chybějící právo zkusí znovu.
    let allowed = |attempt: &dyn Fn() -> std::io::Result<()>| {
        for _ in 0..4 {
            match attempt() {
                Ok(()) => return true,
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::PermissionDenied
                            | ErrorKind::ReadOnlyFilesystem
                            | ErrorKind::NotFound
                    ) =>
                {
                    return false;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        false
    };
    // každá zkouška má vlastní soubor, souběžné si ho navzájem nesmažou
    static PROBE: AtomicU64 = AtomicU64::new(0);
    allowed(&|| {
        std::fs::OpenOptions::new()
            .append(true)
            .open(path)
            .map(drop)
    }) && allowed(&|| {
        let n = PROBE.fetch_add(1, Ordering::Relaxed);
        let probe = dir.join(format!(".atavia-zapis-{}-{n}", std::process::id()));
        std::fs::File::create(&probe)?;
        std::fs::remove_file(&probe)
    })
}

/// Nastaví heslo spojení se zašifrovaným souborem (musí být první příkaz).
pub(crate) fn apply_key(conn: &Connection, password: &str) -> Result<(), StoreError> {
    // špatné heslo je běžná situace, SQLCipher ho nemá vypisovat jako chybu
    let _ = conn.execute_batch("PRAGMA cipher_log_level = NONE;");
    conn.pragma_update(None, "key", password)?;
    Ok(())
}

/// Heslo v jednotné podobě znaků (NFC). Písmeno s čárkou jde zapsat jedním znakem
/// i písmenem a samostatnou čárkou; podle systému a způsobu zadání (klávesnice, vložení
/// odjinud) přijde jedno nebo druhé, a soubor se zašifruje přesně zadanými bajty.
pub(crate) fn normalized_password(password: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    password.nfc().collect()
}

/// Podoby hesla, kterými se zkusí otevřít zašifrovaný soubor: jak bylo zadané, jednotná
/// podoba (nová hesla se tak ukládají) a rozložená podoba (soubory zašifrované dřív
/// heslem zadaným rozloženě, třeba vloženým z jiného programu).
fn password_forms(password: &str) -> Vec<String> {
    use unicode_normalization::UnicodeNormalization;
    let mut forms = vec![password.to_string()];
    for form in [password.nfc().collect::<String>(), password.nfd().collect()] {
        if !forms.contains(&form) {
            forms.push(form);
        }
    }
    forms
}

/// Otevře zašifrovaný soubor heslem: `open` založí nové spojení. Vrátí spojení a podobu
/// hesla, která soubor otevřela. Každý pokus stojí odvození klíče (asi 0,2 s), proto se
/// zkouší jen podoby, které se od zadaného hesla opravdu liší (u hesla bez diakritiky žádná).
pub(crate) fn unlock(
    open: &dyn Fn() -> rusqlite::Result<Connection>,
    password: &str,
) -> Result<(Connection, String), StoreError> {
    for form in password_forms(password) {
        let conn = open()?;
        apply_key(&conn, &form)?;
        match conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        }) {
            Ok(_) => return Ok((conn, form)),
            Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::NotADatabase) => {}
            Err(e) => return Err(StoreError::Sqlite(e)),
        }
    }
    Err(StoreError::WrongPassword)
}

/// Ověří, že soubor je nepoškozený rodokmen Atavia 2 bez hesla.
pub fn verify_file(path: &Path) -> Result<(), StoreError> {
    verify_file_with(path, None)
}

/// Ověří, že soubor je nepoškozený rodokmen Atavia 2; zašifrovaný se otevře heslem.
pub fn verify_file_with(path: &Path, password: Option<&str>) -> Result<(), StoreError> {
    let encrypted = is_encrypted(path);
    let open = || crate::sqlite::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
    let conn = if encrypted {
        unlock(&open, password.ok_or(StoreError::PasswordRequired)?)?.0
    } else {
        open()?
    };
    let app_id: i32 = conn
        .pragma_query_value(None, "application_id", |r| r.get(0))
        .map_err(|e| match e.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) if encrypted => StoreError::WrongPassword,
            _ => StoreError::Sqlite(e),
        })?;
    if app_id != APPLICATION_ID {
        return Err(StoreError::NotAtavia);
    }
    check_integrity(&conn)
}

/// Zkopíruje celou databázi spojení do nového souboru `target`, zašifrovaného
/// heslem `password` (nebo bez hesla). Soubor `target` nesmí existovat.
///
/// Na potvrzení disku se nečeká, protože by zdroj zůstal po tu dobu zamčený pro zápis.
/// Trvalé uložení cíle zajistí volající (`write_atomic`, `sync_file`).
fn export_conn(
    conn: &Connection,
    target: &Path,
    password: Option<&str>,
    source_encrypted: bool,
) -> Result<(), StoreError> {
    if password.is_none() && !source_encrypted {
        conn.execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
        crate::outside::forget(&crate::sqlite::open(target)?)?;
        return Ok(());
    }
    conn.execute(
        "ATTACH DATABASE ?1 AS export KEY ?2",
        rusqlite::params![target.to_string_lossy(), password.unwrap_or("")],
    )?;
    let result = (|| -> Result<(), StoreError> {
        conn.pragma_update(Some("export"), "synchronous", "OFF")?;
        conn.query_row("SELECT sqlcipher_export('export')", [], |_| Ok(()))?;
        // verzi a značku formátu sqlcipher_export nepřenáší vždy, proto výslovně
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let app_id: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        conn.pragma_update(Some("export"), "user_version", version)?;
        conn.pragma_update(Some("export"), "application_id", app_id)?;
        conn.execute(
            "DELETE FROM export.meta WHERE key = ?1",
            [crate::outside::STAMP_KEY],
        )?;
        Ok(())
    })();
    let detached = conn.execute("DETACH DATABASE export", []);
    result?;
    detached?;
    Ok(())
}

/// Kopie celé databáze v paměti (nezašifrovaná, nic se nezapisuje na disk).
/// SQLCipher nedovolí zálohovací rozhraní u zašifrovaného souboru, proto se
/// zašifrovaný soubor připojí k nové databázi a zkopíruje přes `sqlcipher_export`.
pub(crate) fn copy_to_memory(
    source: &Connection,
    password: Option<&str>,
) -> Result<Connection, StoreError> {
    let mut conn = crate::sqlite::open_in_memory()?;
    let file = source.path().filter(|p| !p.is_empty()).map(str::to_string);
    match (password, file) {
        (Some(password), Some(file)) => {
            conn.execute(
                "ATTACH DATABASE ?1 AS source KEY ?2",
                rusqlite::params![file, password],
            )?;
            let result = (|| -> Result<(), StoreError> {
                conn.query_row("SELECT sqlcipher_export('main', 'source')", [], |_| Ok(()))?;
                let version: i64 = source.pragma_query_value(None, "user_version", |r| r.get(0))?;
                let app_id: i32 =
                    source.pragma_query_value(None, "application_id", |r| r.get(0))?;
                conn.pragma_update(None, "user_version", version)?;
                conn.pragma_update(None, "application_id", app_id)?;
                Ok(())
            })();
            let detached = conn.execute("DETACH DATABASE source", []);
            result?;
            detached?;
        }
        _ => {
            let backup = rusqlite::backup::Backup::new(source, &mut conn)?;
            backup.run_to_completion(256, std::time::Duration::ZERO, None)?;
        }
    }
    Ok(conn)
}

pub(crate) fn check_integrity(conn: &Connection) -> Result<(), StoreError> {
    let result: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| StoreError::Damaged(e.to_string()))?;
    if result == "ok" {
        Ok(())
    } else {
        Err(StoreError::Damaged(result))
    }
}

fn sync_file(path: &Path) -> std::io::Result<()> {
    // Zápis na disk (FlushFileBuffers) chce na Windows právo zápisu; jen pro čtení
    // skončí „přístup odepřen“ a uložení by se nepovedlo. Obsah se tím nemění.
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)?
        .sync_all()
}

fn sync_dir(dir: &Path) {
    // Na Unixu zajistí, že přejmenování přežije výpadek proudu; na Windows nejde a není potřeba.
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Dočasný soubor ve stejné složce jako cíl (kvůli atomickému přejmenování).
fn temp_beside(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "rodokmen".into());
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    target.with_file_name(format!(".{name}.{}-{nanos}.tmp", std::process::id()))
}

/// Zapíše soubor atomicky: celý obsah do dočasného souboru, ten nahradí cíl.
/// Při chybě (plný disk, pád) zůstane cíl nedotčený.
pub fn write_atomic(
    target: &Path,
    write: impl FnOnce(&Path) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let tmp = temp_beside(target);
    let result = (|| {
        write(&tmp)?;
        sync_file(&tmp)?;
        std::fs::rename(&tmp, target)?;
        if let Some(dir) = target.parent() {
            sync_dir(dir);
        }
        Ok(())
    })();
    if result.is_err() {
        std::fs::remove_file(&tmp).ok();
    }
    result
}

/// Zapíše bajty atomicky (exporty, texty).
pub fn write_bytes_atomic(target: &Path, data: &[u8]) -> Result<(), StoreError> {
    write_atomic(target, |tmp| Ok(std::fs::write(tmp, data)?))
}

/// Kopie souboru rodokmenu `tree_path` do nového souboru `target` (zaheslovaný zůstane
/// zašifrovaný). Čte vlastním spojením, takže program mezitím s rodokmenem dál pracuje.
///
/// Na potvrzení disku se u kopie nečeká: rodokmen by po tu dobu zůstal zamčený a program by
/// do něj nemohl zapisovat. Má-li kopie přežít výpadek proudu, volá se uvnitř `write_atomic`.
pub fn copy_tree_file(
    tree_path: &Path,
    password: Option<&str>,
    target: &Path,
) -> Result<(), StoreError> {
    let wait = std::time::Duration::from_secs(10);
    if is_encrypted(tree_path) {
        let pw = password.ok_or(StoreError::PasswordRequired)?;
        // ATTACH převezme příznaky spojení, cílový soubor musí jít vytvořit
        let conn = crate::sqlite::open(tree_path)?;
        conn.busy_timeout(wait)?;
        apply_key(&conn, pw)?;
        return export_conn(&conn, target, Some(pw), true);
    }
    let src = crate::sqlite::open_with_flags(tree_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    src.busy_timeout(wait)?;
    let mut dst = crate::sqlite::open(target)?;
    dst.pragma_update(None, "synchronous", "OFF")?;
    // po krocích: mezi nimi může program dál zapisovat (kopírování pak začne znovu)
    let backup = rusqlite::backup::Backup::new(&src, &mut dst)?;
    backup.run_to_completion(512, std::time::Duration::from_millis(2), None)?;
    drop(backup);
    crate::outside::forget(&dst)
}

impl Store {
    /// Kopie celého rodokmenu do souboru: přes dočasný soubor, ověřená,
    /// teprve potom nahradí cíl. Původní soubor v cíli se při chybě nezmění.
    /// Je-li rodokmen chráněný heslem, je zašifrovaná i kopie.
    pub fn save_as(&self, path: impl AsRef<Path>) -> Result<(), StoreError> {
        let path = path.as_ref();
        let password = self.password.as_deref();
        write_atomic(path, |tmp| {
            self.export_to(tmp, password)?;
            verify_file_with(tmp, password)
        })
    }

    /// Kopie celé databáze v paměti (viz `copy_to_memory`).
    pub(crate) fn copy_to_memory(&self) -> Result<Connection, StoreError> {
        copy_to_memory(&self.conn, self.password.as_deref())
    }

    /// Celá databáze do nového souboru s daným heslem.
    pub(crate) fn export_to(
        &self,
        target: &Path,
        password: Option<&str>,
    ) -> Result<(), StoreError> {
        // s heslem se vždy kopíruje přes sqlcipher_export (VACUUM INTO by kopii
        // nezašifroval jinak); u neuloženého rodokmenu to funguje stejně
        if self.is_read_only() {
            // K souboru otevřenému jen pro čtení nejde připojit nový (ATTACH převezme jeho
            // příznaky), se zaheslovaným se proto pracuje přes kopii v paměti.
            if self.read_only
                && self.password.is_some()
                && self.conn.path().is_some_and(|p| !p.is_empty())
            {
                return export_conn(&self.copy_to_memory()?, target, password, true);
            }
            // `query_only` nedovolí zapsat ani do cílového souboru
            self.conn.pragma_update(None, "query_only", false)?;
            let result = export_conn(&self.conn, target, password, self.password.is_some());
            self.conn.pragma_update(None, "query_only", true)?;
            return result;
        }
        export_conn(&self.conn, target, password, self.password.is_some())
    }

    /// Nastaví, změní nebo zruší (`None`) heslo rodokmenu uloženého v `path`.
    ///
    /// Postup je bezpečný proti pádu: rodokmen se s novým heslem zapíše do
    /// dočasného souboru, ten se ověří a teprve potom atomicky nahradí původní.
    /// Do té chvíle zůstává původní soubor beze změny a čitelný starým heslem.
    /// Neuložený rodokmen (`path` = `None`) si heslo jen zapamatuje pro uložení.
    pub fn set_password(
        &mut self,
        path: Option<&Path>,
        password: Option<&str>,
    ) -> Result<(), StoreError> {
        if password.is_some_and(|p| p.is_empty()) {
            return Err(StoreError::Invalid("Heslo nesmí být prázdné.".into()));
        }
        self.ensure_writable()?;
        let password = password.map(normalized_password);
        let password = password.as_deref();
        let Some(path) = path else {
            self.password = password.map(str::to_string);
            return Ok(());
        };
        let tmp = self.prepare_password_change(path, password)?;
        self.commit_password_change(path, &tmp, password)
    }

    /// První krok změny hesla: ověřená kopie s novým heslem vedle souboru.
    pub(crate) fn prepare_password_change(
        &self,
        path: &Path,
        password: Option<&str>,
    ) -> Result<PathBuf, StoreError> {
        let tmp = temp_beside(path);
        let result = (|| {
            self.export_to(&tmp, password)?;
            sync_file(&tmp)?;
            verify_file_with(&tmp, password)
        })();
        match result {
            Ok(()) => Ok(tmp),
            Err(e) => {
                std::fs::remove_file(&tmp).ok();
                Err(e)
            }
        }
    }

    /// Druhý krok změny hesla: zavřít soubor, nahradit ho kopií a znovu otevřít.
    /// (Na Windows nejde nahradit soubor, který je otevřený.)
    pub(crate) fn commit_password_change(
        &mut self,
        path: &Path,
        tmp: &Path,
        password: Option<&str>,
    ) -> Result<(), StoreError> {
        let old_password = self.password.clone();
        let placeholder = crate::sqlite::open_in_memory()?;
        let conn = std::mem::replace(&mut self.conn, placeholder);
        if let Err((conn, e)) = conn.close() {
            self.conn = conn;
            std::fs::remove_file(tmp).ok();
            return Err(e.into());
        }
        if let Err(e) = std::fs::rename(tmp, path) {
            std::fs::remove_file(tmp).ok();
            // původní soubor zůstal, otevře se znovu se starým heslem
            let reopened = Store::open_with_password(path, old_password.as_deref())?;
            self.conn = reopened.conn;
            // odemčený rodokmen se zámkem se otevřel jen k prohlížení
            self.conn.pragma_update(None, "query_only", false)?;
            return Err(e.into());
        }
        if let Some(dir) = path.parent() {
            sync_dir(dir);
        }
        let reopened = Store::open_with_password(path, password)?;
        self.conn = reopened.conn;
        self.conn.pragma_update(None, "query_only", false)?;
        self.password = password.map(str::to_string);
        Ok(())
    }
}

/// Zálohy jednoho rodokmenu ve složce záloh.
pub struct Backups {
    dir: PathBuf,
    stem: String,
}

/// Záloha v seznamu.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BackupInfo {
    pub path: String,
    /// Čas pořízení `YYYY-MM-DD HH:MM:SS` (UTC).
    pub created: String,
    pub size: u64,
    /// Stav rodokmenu odložený těsně před zásahem (obnovení zálohy, zmenšení snímků);
    /// sám se nemaže.
    pub before_restore: bool,
    /// Proč byl stav odložený („před obnovením“); u běžné zálohy prázdné.
    pub label: String,
}

/// Zálohy jednoho rodokmenu v přehledu všech.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TreeBackups {
    pub dir: String,
    /// Jméno souboru rodokmenu bez přípony.
    pub name: String,
    /// Kde rodokmen byl, pokud si to program pamatuje.
    pub path: Option<String>,
    /// Soubor na známém místě opravdu je.
    pub exists: bool,
    /// Složka známého místa je dostupná, dá se do ní obnovit.
    pub folder: bool,
    /// Od nejnovější, vždy aspoň jedna.
    pub backups: Vec<BackupInfo>,
}

impl Backups {
    /// `root` je složka záloh programu, `tree_path` cesta k rodokmenu.
    pub fn new(root: &Path, tree_path: &Path) -> Self {
        let name = tree_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "rodokmen".into());
        // stejnojmenné rodokmeny z různých složek se nesmí plést
        let full = tree_path.to_string_lossy();
        let hash = full.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
        });
        let stem: String = name
            .chars()
            .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
            .collect();
        Backups {
            dir: root.join(format!("{stem}-{:08x}", hash as u32)),
            stem,
        }
    }

    /// Zálohy uložené ve složce `dir` (`<název>-<otisk cesty>`), když se neví, kde rodokmen byl.
    pub fn from_dir(dir: &Path) -> Option<Self> {
        let name = dir.file_name()?.to_string_lossy().into_owned();
        let (stem, hash) = name.rsplit_once('-')?;
        if stem.is_empty() || hash.len() != 8 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(Backups {
            dir: dir.to_path_buf(),
            stem: stem.to_string(),
        })
    }

    /// Zálohy všech rodokmenů ve složce záloh programu, od naposledy zálohovaného.
    /// Patří sem i rodokmeny, které už na svém místě nejsou (smazané, přejmenované, přesunuté).
    /// `known` jsou cesty, které si program pamatuje: složka záloh má z cesty jen otisk.
    pub fn all(root: &Path, known: &[PathBuf]) -> Vec<TreeBackups> {
        let places: Vec<(PathBuf, &PathBuf)> = known
            .iter()
            .map(|p| (Backups::new(root, p).dir, p))
            .collect();
        let mut out: Vec<TreeBackups> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let found = Backups::from_dir(&e.path())?;
                let backups = found.list();
                if backups.is_empty() {
                    return None;
                }
                let path = places
                    .iter()
                    .find(|(dir, _)| *dir == found.dir)
                    .map(|(_, p)| *p);
                Some(TreeBackups {
                    dir: found.dir.to_string_lossy().into_owned(),
                    name: found.stem,
                    exists: path.is_some_and(|p| p.is_file()),
                    folder: path.and_then(|p| p.parent()).is_some_and(Path::is_dir),
                    path: path.map(|p| p.to_string_lossy().into_owned()),
                    backups,
                })
            })
            .collect();
        out.sort_by(|a, b| b.backups[0].created.cmp(&a.backups[0].created));
        out
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Seznam záloh od nejnovější.
    pub fn list(&self) -> Vec<BackupInfo> {
        let mut out: Vec<BackupInfo> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let rest = name.strip_prefix(&format!("{} ", self.stem))?;
                // zálohy z doby, kdy se program jmenoval Ancestry 2, mají příponu .ancestry
                let rest = rest
                    .strip_suffix(".atavia")
                    .or_else(|| rest.strip_suffix(".ancestry"))?;
                // Název končí časem pořízení; text před ním (v jazyce programu) mají
                // stavy odložené při obnovení. I ty jdou obnovit (vrátit obnovení zpět).
                let split = rest.len().checked_sub(19)?;
                if !rest.is_char_boundary(split) {
                    return None;
                }
                let (label, stamp) = rest.split_at(split);
                let before_restore = !label.is_empty();
                // 2026-12-17 13-40-05
                let ok = stamp.bytes().enumerate().all(|(i, b)| match i {
                    4 | 7 | 13 | 16 => b == b'-',
                    10 => b == b' ',
                    _ => b.is_ascii_digit(),
                });
                if !ok {
                    return None;
                }
                let created = format!("{} {}", &stamp[..10], stamp[11..].replace('-', ":"));
                Some(BackupInfo {
                    path: e.path().to_string_lossy().into_owned(),
                    created,
                    size: e.metadata().map(|m| m.len()).unwrap_or(0),
                    before_restore,
                    label: label.trim().to_string(),
                })
            })
            .collect();
        out.sort_by(|a, b| b.created.cmp(&a.created));
        out
    }

    /// Pořídí zálohu a smaže staré: ponechá posledních `recent` záloh a k tomu
    /// nejnovější zálohu z každého z posledních `daily` dnů.
    pub fn create(
        &self,
        store: &Store,
        recent: usize,
        daily: usize,
    ) -> Result<PathBuf, StoreError> {
        std::fs::create_dir_all(&self.dir)?;
        let now = crate::edit::now_iso();
        // 2026-12-17T13:40:05Z → 2026-12-17 13-40-05
        let stamp = format!("{} {}", &now[..10], now[11..19].replace(':', "-"));
        let path = self.dir.join(format!("{} {stamp}.atavia", self.stem));
        store.save_as(&path)?;
        self.rotate(recent, daily);
        Ok(path)
    }

    /// Pořídí zálohu přímo ze souboru rodokmenu vlastním spojením, takže může běžet
    /// na pozadí, zatímco se v programu dál pracuje. Fotky a dokumenty uložené
    /// v rodokmenu se do zálohy nekopírují pokaždé znovu: každý obsah se uloží jednou
    /// do společné složky podle otisku SHA-256 a záloha na něj jen odkazuje
    /// (tabulka `backup_media`). Obnovení ze zálohy obsah zase vloží zpět.
    ///
    /// Rodokmen chráněný heslem se zálohuje celý zašifrovaný (obsah médií by ve
    /// společné složce nebyl chráněný).
    pub fn create_from_file(
        &self,
        tree_path: &Path,
        password: Option<&str>,
        recent: usize,
        daily: usize,
    ) -> Result<PathBuf, StoreError> {
        let path = self.write_from_file(tree_path, password, "")?;
        self.rotate(recent, daily);
        let tree_size = std::fs::metadata(tree_path).map(|m| m.len()).unwrap_or(0);
        self.cap(tree_size);
        self.collect_media();
        Ok(path)
    }

    /// Odloží stav rodokmenu před zásahem, který jde později vrátit už jen ze zálohy.
    /// `label` („před zmenšením snímků“) se ukáže v seznamu; taková záloha se sama nemaže.
    pub fn set_aside(
        &self,
        tree_path: &Path,
        password: Option<&str>,
        label: &str,
    ) -> Result<PathBuf, StoreError> {
        self.write_from_file(tree_path, password, &format!("{label} "))
    }

    /// Odloží stav před návratem v historii změn. Takových stavů může vzniknout víc za den,
    /// proto se nechá jen posledních `keep`.
    pub fn set_aside_before_undo(
        &self,
        tree_path: &Path,
        password: Option<&str>,
        keep: usize,
    ) -> Result<PathBuf, StoreError> {
        let label = tr!("backup.before_undo");
        let path = self.set_aside(tree_path, password, &label)?;
        for old in self.list().iter().filter(|b| b.label == label).skip(keep) {
            std::fs::remove_file(&old.path).ok();
        }
        Ok(path)
    }

    fn write_from_file(
        &self,
        tree_path: &Path,
        password: Option<&str>,
        label: &str,
    ) -> Result<PathBuf, StoreError> {
        std::fs::create_dir_all(&self.dir)?;
        let now = crate::edit::now_iso();
        let stamp = format!("{} {}", &now[..10], now[11..19].replace(':', "-"));
        let path = self
            .dir
            .join(format!("{} {label}{stamp}.atavia", self.stem));
        let encrypted = is_encrypted(tree_path);
        if encrypted {
            let pw = password.ok_or(StoreError::PasswordRequired)?;
            write_atomic(&path, |tmp| {
                copy_tree_file(tree_path, Some(pw), tmp)?;
                verify_file_with(tmp, Some(pw))
            })?;
        } else {
            write_atomic(&path, |tmp| {
                self.snapshot_without_media(tree_path, tmp)?;
                verify_file(tmp)
            })?;
        }
        Ok(path)
    }

    /// Složka s obsahem médií záloh (podle otisku).
    pub fn media_dir(&self) -> PathBuf {
        self.dir.join(MEDIA_DIR)
    }

    fn media_file(&self, sha: &str) -> PathBuf {
        self.media_dir().join(&sha[..2]).join(sha)
    }

    /// Kopie rodokmenu `tree_path` do `target`, obsah médií jen jako odkazy.
    fn snapshot_without_media(&self, tree_path: &Path, target: &Path) -> Result<(), StoreError> {
        copy_tree_file(tree_path, None, target)?;
        let dst = crate::sqlite::open(target)?;
        // rozdělaná kopie: na disk ji uloží `write_atomic`, až bude hotová
        dst.pragma_update(None, "synchronous", "OFF")?;
        dst.execute_batch(
            "CREATE TABLE backup_media (
                 media_id INTEGER PRIMARY KEY,
                 sha256   TEXT NOT NULL,
                 size     INTEGER NOT NULL
             )",
        )?;
        let ids: Vec<i64> = {
            let mut stmt = dst.prepare("SELECT id FROM media WHERE data IS NOT NULL")?;
            stmt.query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        for id in ids {
            let data: Vec<u8> =
                dst.query_row("SELECT data FROM media WHERE id = ?1", [id], |r| r.get(0))?;
            let sha = sha256_hex(&data);
            let file = self.media_file(&sha);
            let stored = std::fs::metadata(&file).is_ok_and(|m| m.len() == data.len() as u64);
            if !stored {
                if let Some(parent) = file.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                write_bytes_atomic(&file, &data)?;
            }
            dst.execute(
                "INSERT INTO backup_media (media_id, sha256, size) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, sha, data.len() as i64],
            )?;
            dst.execute("UPDATE media SET data = NULL WHERE id = ?1", [id])?;
        }
        dst.execute_batch("VACUUM")?;
        Ok(())
    }

    /// Vloží do kopie zálohy `db` obsah médií ze společné složky (ověří otisky)
    /// a odstraní tabulku odkazů. Chybí-li obsah, skončí chybou a kopie se nepoužije.
    fn restore_media(&self, db: &Path) -> Result<(), StoreError> {
        Self::fill_media(db, |sha| Some(self.media_file(sha)))
    }

    /// Je `file` jedna ze záloh ve složce záloh programu `root`? Taková se přímo neotevírá:
    /// chybí v ní obsah fotek a program by ji časem smazal jako starou.
    pub fn is_backup_file(root: &Path, file: &Path) -> bool {
        let (Ok(root), Ok(file)) = (root.canonicalize(), file.canonicalize()) else {
            return false;
        };
        file.parent()
            .filter(|dir| dir.parent() == Some(root.as_path()))
            .and_then(Backups::from_dir)
            .is_some_and(|b| b.list().iter().any(|i| Path::new(&i.path) == file))
    }

    /// Soubor zálohy zkopírovaný ze složky záloh jinam dostane obsah fotek zpět a je z něj
    /// normální rodokmen. Když některý obsah v zálohách není, soubor se nezmění.
    pub fn complete_copy(root: &Path, file: &Path) -> Result<(), StoreError> {
        let stores: Vec<Backups> = std::fs::read_dir(root)?
            .flatten()
            .filter_map(|e| Backups::from_dir(&e.path()))
            .collect();
        Self::fill_media(file, |sha| {
            stores
                .iter()
                .map(|b| b.media_file(sha))
                .find(|p| p.is_file())
        })
    }

    fn fill_media(db: &Path, find: impl Fn(&str) -> Option<PathBuf>) -> Result<(), StoreError> {
        let conn = crate::sqlite::open(db)?;
        let has: bool = conn.query_row(
            "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'backup_media'",
            [],
            |r| r.get(0),
        )?;
        if !has {
            return Ok(());
        }
        let rows: Vec<(i64, String, i64)> = {
            let mut stmt = conn.prepare("SELECT media_id, sha256, size FROM backup_media")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?
        };
        conn.execute_batch("BEGIN")?;
        for (id, sha, size) in rows {
            let data = find(&sha)
                .and_then(|p| std::fs::read(p).ok())
                .ok_or_else(|| StoreError::Damaged(tr!("backup.media_missing")))?;
            if data.len() as i64 != size || sha256_hex(&data) != sha {
                return Err(StoreError::Damaged(tr!("backup.media_missing")));
            }
            conn.execute(
                "UPDATE media SET data = ?2 WHERE id = ?1",
                rusqlite::params![id, data],
            )?;
        }
        conn.execute_batch("DROP TABLE backup_media; COMMIT")?;
        Ok(())
    }

    /// Lze zálohu obnovit (je čitelná a má všechen obsah médií)?
    pub fn verify_backup(&self, backup: &Path, password: Option<&str>) -> Result<(), StoreError> {
        verify_file_with(backup, password)?;
        let tmp = temp_beside(backup);
        let result = (|| {
            std::fs::copy(backup, &tmp)?;
            if !is_encrypted(&tmp) {
                self.restore_media(&tmp)?;
            }
            Ok(())
        })();
        std::fs::remove_file(&tmp).ok();
        result
    }

    /// Smaže obsah médií, na který už žádná záloha neodkazuje. Nepodaří-li se
    /// přečíst kteroukoli zálohu, nemaže nic.
    fn collect_media(&self) {
        self.collect_media_older(std::time::Duration::from_secs(600));
    }

    /// Úklid obsahu médií; soubory mladší než `young` (právě zapisované) nechá být.
    fn collect_media_older(&self, young: std::time::Duration) {
        // dočasné soubory po zálohách přerušených ukončením programu
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > std::time::Duration::from_secs(3600));
            if name.starts_with('.') && name.ends_with(".tmp") && old {
                std::fs::remove_file(entry.path()).ok();
            }
        }
        let dir = self.media_dir();
        if !dir.is_dir() {
            return;
        }
        let mut used = std::collections::HashSet::new();
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|e| crate::is_tree_extension(&e.to_string_lossy()))
                || is_encrypted(&path)
            {
                continue;
            }
            let read = (|| -> Result<Vec<String>, StoreError> {
                let conn = crate::sqlite::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
                let has: bool = conn.query_row(
                    "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'backup_media'",
                    [],
                    |r| r.get(0),
                )?;
                if !has {
                    return Ok(Vec::new());
                }
                let mut stmt = conn.prepare("SELECT sha256 FROM backup_media")?;
                let list = stmt
                    .query_map([], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                Ok(list)
            })();
            match read {
                Ok(list) => used.extend(list),
                Err(_) => return,
            }
        }
        for sub in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            for file in std::fs::read_dir(sub.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = file.file_name().to_string_lossy().into_owned();
                // rozepsaný nebo právě zapsaný soubor nechat být
                let recent = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_none_or(|age| age < young);
                if !used.contains(&name) && !recent {
                    std::fs::remove_file(file.path()).ok();
                }
            }
        }
    }

    fn rotate(&self, recent: usize, daily: usize) {
        // stav odložený před obnovením se nemaže sám (může to být jediná kopie poškozeného souboru)
        let list: Vec<BackupInfo> = self
            .list()
            .into_iter()
            .filter(|b| !b.before_restore)
            .collect();
        let mut keep_days: Vec<&str> = Vec::new();
        for (i, b) in list.iter().enumerate() {
            let day = &b.created[..10];
            let keep = i < recent || (!keep_days.contains(&day) && keep_days.len() < daily);
            if !keep_days.contains(&day) {
                keep_days.push(day);
            }
            if !keep {
                std::fs::remove_file(&b.path).ok();
            }
        }
    }

    /// Strop místa na disku: zálohy jednoho rodokmenu (soubory i společné fotky) smí
    /// zabrat nejvýš `CAP_FACTOR`× velikost rodokmenu, aspoň však `CAP_MIN` bajtů.
    /// Nad stropem se mažou nejstarší zálohy; `CAP_KEEP` nejnovějších zůstane vždy.
    /// Týká se hlavně rodokmenů chráněných heslem, které se zálohují celé i s fotkami.
    fn cap(&self, tree_size: u64) {
        self.cap_to(tree_size.saturating_mul(CAP_FACTOR).max(CAP_MIN));
    }

    /// Velikost obsahu médií, na který odkazují odložené stavy.
    fn set_aside_media(&self) -> u64 {
        let mut sizes = std::collections::HashMap::new();
        for b in self.list().iter().filter(|b| b.before_restore) {
            let path = Path::new(&b.path);
            if is_encrypted(path) {
                continue;
            }
            // odložený stav před obnovením je úplná kopie bez tabulky odkazů
            let _ = (|| -> Result<(), rusqlite::Error> {
                let conn = crate::sqlite::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
                let mut stmt = conn.prepare("SELECT sha256, size FROM backup_media")?;
                let mut rows = stmt.query([])?;
                while let Some(r) = rows.next()? {
                    sizes.insert(r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64);
                }
                Ok(())
            })();
        }
        sizes.values().sum()
    }

    fn cap_to(&self, limit: u64) {
        // Obsah, který drží odložené stavy, by smazáním běžných záloh stejně nezmizel.
        let media = dir_size(&self.media_dir()).saturating_sub(self.set_aside_media());
        let list: Vec<BackupInfo> = self
            .list()
            .into_iter()
            .filter(|b| !b.before_restore)
            .collect();
        let mut total = media + list.iter().map(|b| b.size).sum::<u64>();
        // seznam je od nejnovější, mažou se od konce
        for b in list.iter().skip(CAP_KEEP).rev() {
            if total <= limit {
                break;
            }
            if std::fs::remove_file(&b.path).is_ok() {
                total = total.saturating_sub(b.size);
            }
        }
    }

    /// Obnoví rodokmen ze zálohy: současný soubor (i poškozený) se nejdřív
    /// odloží mezi zálohy, potom ho atomicky nahradí ověřená záloha.
    /// Zálohu chráněnou heslem lze obnovit jen s heslem, které platilo v době zálohy.
    pub fn restore(
        &self,
        backup: &Path,
        tree_path: &Path,
        password: Option<&str>,
    ) -> Result<(), StoreError> {
        self.restore_as(self, backup, tree_path, password)
    }

    /// Obnoví zálohu do souboru `tree_path`, jehož vlastní zálohy jsou `target`. Liší se od `self`,
    /// když se rodokmen vrací jinam, než byl; přepsaný soubor se odloží ke svým zálohám.
    pub fn restore_as(
        &self,
        target: &Backups,
        backup: &Path,
        tree_path: &Path,
        password: Option<&str>,
    ) -> Result<(), StoreError> {
        self.verify_backup(backup, password)?;
        if tree_path.exists() {
            std::fs::create_dir_all(&target.dir)?;
            let now = crate::edit::now_iso();
            let aside = target.dir.join(format!(
                "{} {} {} {}.atavia",
                target.stem,
                tr!("backup.before_restore"),
                &now[..10],
                now[11..19].replace(':', "-")
            ));
            std::fs::copy(tree_path, aside)?;
        }
        write_atomic(tree_path, |tmp| {
            std::fs::copy(backup, tmp)?;
            if !is_encrypted(tmp) {
                self.restore_media(tmp)?;
            }
            verify_file_with(tmp, password)
        })
    }

    /// Po změně hesla rodokmenu převede i jeho zálohy na nové heslo, aby
    /// v zálohách nezůstala nechráněná data. Každá záloha se přepíše atomicky;
    /// zálohu, kterou staré heslo neotevře (ještě starší heslo), nechá být.
    /// Vrací počet převedených záloh.
    pub fn change_password(
        &self,
        old: Option<&str>,
        new: Option<&str>,
    ) -> Result<usize, StoreError> {
        let mut changed = 0;
        let entries: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| crate::is_tree_extension(&e.to_string_lossy()))
            })
            .collect();
        for path in entries {
            let encrypted = is_encrypted(&path);
            let current = if encrypted { old } else { None };
            if encrypted == new.is_some() && current == new {
                continue;
            }
            if verify_file_with(&path, current).is_err() {
                continue;
            }
            // záloha s odkazy na společný obsah médií: před zašifrováním se obsah
            // vloží zpět, aby zašifrovaná záloha byla úplná (nechráněný obsah pak
            // smaže úklid, až na něj nebude nic odkazovat)
            let full = path.with_extension("full.tmp");
            let source = if encrypted {
                path.clone()
            } else {
                std::fs::copy(&path, &full)?;
                if self.restore_media(&full).is_ok() {
                    full.clone()
                } else {
                    // neúplná záloha (chybí obsah): zašifruje se, jak je
                    path.clone()
                }
            };
            let written = write_atomic(&path, |tmp| {
                // ATTACH převezme režim spojení, proto ne jen pro čtení
                let conn = crate::sqlite::open(&source)?;
                if let Some(pw) = current {
                    apply_key(&conn, pw)?;
                }
                export_conn(&conn, tmp, new, encrypted)?;
                drop(conn);
                verify_file_with(tmp, new)
            });
            if !encrypted {
                std::fs::remove_file(&full).ok();
            }
            written?;
            changed += 1;
        }
        self.collect_media();
        Ok(changed)
    }
}

#[cfg(test)]
mod password_crash_tests {
    //! Pád uprostřed nastavení nebo změny hesla: původní soubor musí zůstat
    //! nezměněný a čitelný původním heslem.
    use super::*;
    use crate::model::{Name, NameKind, Sex};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("atavia-pwcrash-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample(path: &Path) -> Store {
        let mut s = Store::open(path).unwrap();
        let name = Name {
            given: "Jarmila".into(),
            surname: "Pádová".into(),
            kind: NameKind::Primary,
            ..Default::default()
        };
        s.add_person(Sex::Female, &[name], true).unwrap();
        s
    }

    fn count(path: &Path, pw: Option<&str>) -> usize {
        Store::open_with_password(path, pw)
            .unwrap()
            .person_ids()
            .unwrap()
            .len()
    }

    #[test]
    fn crash_after_copy_before_replace_keeps_original() {
        for (old, new) in [
            (None, Some("nové")),
            (Some("staré"), Some("nové")),
            (Some("staré"), None),
        ] {
            let d = dir("prepared");
            let path = d.join("r.atavia");
            let mut store = sample(&path);
            if old.is_some() {
                store.set_password(Some(&path), old).unwrap();
            }
            let before = std::fs::read(&path).unwrap();
            let tmp = store.prepare_password_change(&path, new).unwrap();
            // „pád“: program skončí před nahrazením souboru
            drop(store);
            assert_eq!(
                std::fs::read(&path).unwrap(),
                before,
                "původní soubor se nesmí změnit"
            );
            assert_eq!(count(&path, old), 1);
            verify_file_with(&path, old).unwrap();
            // připravená kopie je úplná s novým heslem, jen nebyla použita
            verify_file_with(&tmp, new).unwrap();
            std::fs::remove_dir_all(&d).ok();
        }
    }

    #[test]
    fn crash_while_writing_copy_keeps_original() {
        let d = dir("partial");
        let path = d.join("r.atavia");
        let mut store = sample(&path);
        store.set_password(Some(&path), Some("staré")).unwrap();
        let tmp = store.prepare_password_change(&path, Some("nové")).unwrap();
        // „pád“ uprostřed zápisu kopie: zbude jen její začátek
        let bytes = std::fs::read(&tmp).unwrap();
        std::fs::write(&tmp, &bytes[..bytes.len() / 2]).unwrap();
        drop(store);
        assert_eq!(count(&path, Some("staré")), 1);
        assert!(verify_file_with(&tmp, Some("nové")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn failed_copy_leaves_original_and_no_temp() {
        let d = dir("failed");
        let path = d.join("r.atavia");
        let mut store = sample(&path);
        store.set_password(Some(&path), Some("staré")).unwrap();
        // cíl ve složce, která neexistuje: zápis kopie selže
        let missing = d.join("neni").join("r.atavia");
        assert!(
            store
                .prepare_password_change(&missing, Some("nové"))
                .is_err()
        );
        // rodokmen dál funguje se starým heslem
        assert_eq!(store.person_ids().unwrap().len(), 1);
        drop(store);
        assert_eq!(count(&path, Some("staré")), 1);
        let leftovers = std::fs::read_dir(&d).unwrap().count();
        assert_eq!(leftovers, 1, "žádné dočasné soubory");
        std::fs::remove_dir_all(&d).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Atomický zápis nový soubor vytvoří a existující nahradí; dočasný soubor nezůstane.
    /// Běží i na Windows (testy ovládání), kde `sync_file` potřebuje právo zápisu.
    #[test]
    fn atomic_write_creates_and_replaces() {
        let dir = std::env::temp_dir().join(format!("atavia-atomic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("výstup.txt");
        write_bytes_atomic(&target, b"prvni").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"prvni");
        write_bytes_atomic(&target, b"druhy obsah").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"druhy obsah");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "zůstal dočasný soubor");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod backup_media_tests {
    //! Zálohy bez opakovaného kopírování fotek: obsah médií jednou podle otisku,
    //! úplné obnovení, chybějící obsah, úklid, heslo a zálohování za běhu.
    use super::*;
    use crate::model::{Name, NameKind, Sex};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("atavia-bkmedia-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn person(s: &mut Store, given: &str) {
        let name = Name {
            given: given.into(),
            surname: "Zálohová".into(),
            kind: NameKind::Primary,
            ..Default::default()
        };
        s.add_person(Sex::Female, &[name], true).unwrap();
    }

    fn media(s: &Store, data: &[u8]) -> i64 {
        s.conn
            .execute(
                "INSERT INTO media (kind, title, file_type, data) VALUES ('photo', 'foto', 'JPEG', ?1)",
                [data],
            )
            .unwrap();
        s.conn.last_insert_rowid()
    }

    fn media_files(b: &Backups) -> usize {
        std::fs::read_dir(b.media_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| std::fs::read_dir(d.path()).unwrap().count())
            .sum()
    }

    fn blob(path: &Path, id: i64) -> Option<Vec<u8>> {
        let s = Store::open(path).unwrap();
        s.conn
            .query_row("SELECT data FROM media WHERE id = ?1", [id], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn media_stored_once_and_restored() {
        let d = dir("once");
        let tree = d.join("rodokmen.atavia");
        let big = vec![7u8; 200_000];
        let (a, b) = {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Alena");
            (media(&s, &big), media(&s, b"jina fotka"))
        };
        let backups = Backups::new(&d.join("zalohy"), &tree);
        let first = backups.create_from_file(&tree, None, 10, 30).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let second = backups.create_from_file(&tree, None, 10, 30).unwrap();
        assert_ne!(first, second);
        assert_eq!(media_files(&backups), 2, "každý obsah jen jednou");
        // záloha sama obsah fotek nenese
        // záloha je o obsah fotky menší než rodokmen
        let len = std::fs::metadata(&second).unwrap().len();
        let full = std::fs::metadata(&tree).unwrap().len();
        assert!(len + 150_000 < full, "{len} / {full}");
        verify_file(&second).unwrap();
        backups.verify_backup(&second, None).unwrap();

        // obnovení vloží obsah zpět
        {
            let mut s = Store::open(&tree).unwrap();
            s.conn.execute("DELETE FROM media", []).unwrap();
            person(&mut s, "Bohdana");
        }
        backups.restore(&first, &tree, None).unwrap();
        assert_eq!(blob(&tree, a).unwrap(), big);
        assert_eq!(blob(&tree, b).unwrap(), b"jina fotka");
        let s = Store::open(&tree).unwrap();
        let has: bool = s
            .conn
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'backup_media'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            !has,
            "pomocná tabulka zálohy v obnoveném rodokmenu nezůstane"
        );
        drop(s);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn backup_file_is_recognised_and_its_copy_completed() {
        let d = dir("copy");
        let tree = d.join("rodokmen.atavia");
        let id = {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Alena");
            media(&s, b"obsah")
        };
        let root = d.join("zalohy");
        let backups = Backups::new(&root, &tree);
        let backup = backups.create_from_file(&tree, None, 10, 30).unwrap();
        assert!(Backups::is_backup_file(&root, &backup));
        assert!(!Backups::is_backup_file(&root, &tree));

        let copy = d.join("kopie.atavia");
        std::fs::copy(&backup, &copy).unwrap();
        assert!(!Backups::is_backup_file(&root, &copy));
        Backups::complete_copy(&root, &copy).unwrap();
        assert_eq!(blob(&copy, id).unwrap(), b"obsah");
        // z doplněné kopie jde zase pořídit záloha
        Backups::new(&root, &copy)
            .create_from_file(&copy, None, 10, 30)
            .unwrap();

        // bez obsahu fotek zůstane kopie, jak byla
        std::fs::copy(&backup, &copy).unwrap();
        for dir in std::fs::read_dir(&root).unwrap().flatten() {
            std::fs::remove_dir_all(dir.path().join(MEDIA_DIR)).unwrap();
        }
        let before = std::fs::read(&copy).unwrap();
        assert!(Backups::complete_copy(&root, &copy).is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), before);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn missing_media_refuses_restore_and_keeps_tree() {
        let d = dir("missing");
        let tree = d.join("rodokmen.atavia");
        {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Alena");
            media(&s, b"obsah");
        }
        let backups = Backups::new(&d.join("zalohy"), &tree);
        let backup = backups.create_from_file(&tree, None, 10, 30).unwrap();
        std::fs::remove_dir_all(backups.media_dir()).unwrap();
        {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Bohdana");
        }
        let before = std::fs::read(&tree).unwrap();
        assert!(backups.verify_backup(&backup, None).is_err());
        assert!(backups.restore(&backup, &tree, None).is_err());
        assert_eq!(
            std::fs::read(&tree).unwrap(),
            before,
            "rodokmen se nezměnil"
        );
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn unused_media_collected_after_rotation() {
        let d = dir("gc");
        let tree = d.join("rodokmen.atavia");
        let id = {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Alena");
            media(&s, b"stara fotka")
        };
        let backups = Backups::new(&d.join("zalohy"), &tree);
        backups.create_from_file(&tree, None, 1, 0).unwrap();
        {
            let s = Store::open(&tree).unwrap();
            s.conn
                .execute("UPDATE media SET data = x'0102' WHERE id = ?1", [id])
                .unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(1100));
        // jen jedna záloha zůstává: obsah staré fotky už nic nepotřebuje
        backups.create_from_file(&tree, None, 1, 0).unwrap();
        assert_eq!(backups.list().len(), 1);
        backups.collect_media_older(std::time::Duration::ZERO);
        assert_eq!(media_files(&backups), 1);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn password_change_makes_backups_complete_and_encrypted() {
        let d = dir("password");
        let tree = d.join("rodokmen.atavia");
        let id = {
            let mut s = Store::open(&tree).unwrap();
            person(&mut s, "Alena");
            media(&s, b"tajna fotka")
        };
        let backups = Backups::new(&d.join("zalohy"), &tree);
        let backup = backups.create_from_file(&tree, None, 10, 30).unwrap();
        assert_eq!(backups.change_password(None, Some("heslo")).unwrap(), 1);
        assert!(is_encrypted(&backup));
        backups.collect_media_older(std::time::Duration::ZERO);
        assert_eq!(media_files(&backups), 0, "nechráněný obsah smazán");
        let s = Store::open_with_password(&backup, Some("heslo")).unwrap();
        let data: Vec<u8> = s
            .conn
            .query_row("SELECT data FROM media WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(data, b"tajna fotka");
        drop(s);
        // zašifrovaný rodokmen se zálohuje celý zašifrovaný
        {
            let mut s = Store::open(&tree).unwrap();
            s.set_password(Some(&tree), Some("heslo")).unwrap();
        }
        let enc = {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            backups
                .create_from_file(&tree, Some("heslo"), 10, 30)
                .unwrap()
        };
        assert!(is_encrypted(&enc));
        assert_eq!(media_files(&backups), 0);
        backups.verify_backup(&enc, Some("heslo")).unwrap();
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn failed_backup_leaves_nothing_behind() {
        let d = dir("failed");
        let backups = Backups::new(&d.join("zalohy"), &d.join("neni.atavia"));
        assert!(
            backups
                .create_from_file(&d.join("neni.atavia"), None, 10, 30)
                .is_err()
        );
        assert!(backups.list().is_empty());
        let left: Vec<_> = std::fs::read_dir(backups.dir())
            .unwrap()
            .flatten()
            .collect();
        assert!(left.is_empty(), "žádné dočasné soubory: {left:?}");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Záloha na pozadí, zatímco se v rodokmenu dál upravuje: úpravy projdou
    /// a záloha je čitelný ucelený stav.
    #[test]
    fn backup_while_editing() {
        let d = dir("concurrent");
        let tree = d.join("rodokmen.atavia");
        let mut s = Store::open(&tree).unwrap();
        for i in 0..300 {
            person(&mut s, &format!("Osoba {i}"));
        }
        media(&s, &vec![3u8; 500_000]);
        let backups = Backups::new(&d.join("zalohy"), &tree);
        let t = tree.clone();
        let worker = std::thread::spawn(move || backups.create_from_file(&t, None, 10, 30));
        for i in 0..50 {
            person(&mut s, &format!("Nová {i}"));
        }
        let backup = worker.join().unwrap().unwrap();
        verify_file(&backup).unwrap();
        let n = Store::open(&backup).unwrap().person_ids().unwrap().len();
        assert!((300..=350).contains(&n), "{n}");
        assert_eq!(s.person_ids().unwrap().len(), 350);
        drop(s);
        std::fs::remove_dir_all(&d).ok();
    }
}

#[cfg(test)]
mod backup_cap_tests {
    //! Strop místa záloh: nad stropem se mažou nejstarší zálohy, nejnovější zůstanou.
    use super::*;

    #[test]
    fn cap_removes_oldest_and_keeps_newest() {
        let root = std::env::temp_dir().join(format!("atavia-bkcap-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let backups = Backups::new(&root, Path::new("/x/Rodina.atavia"));
        std::fs::create_dir_all(backups.dir()).unwrap();
        for h in 10..20 {
            let name = format!("Rodina 2026-12-20 {h}-00-00.atavia");
            std::fs::write(backups.dir().join(name), vec![0u8; 1000]).unwrap();
        }
        // stav před obnovením se nemaže nikdy
        let aside = backups
            .dir()
            .join("Rodina před obnovením 2026-12-01 08-00-00.atavia");
        std::fs::write(&aside, vec![0u8; 1000]).unwrap();
        // 10 záloh po 1000 B: strop 5500 B nechá 5 nejnovějších (+ odložený stav)
        backups.cap_to(5500);
        let left: Vec<String> = backups
            .list()
            .iter()
            .filter(|b| !b.before_restore)
            .map(|b| b.created.clone())
            .collect();
        assert_eq!(left.len(), 5, "{left:?}");
        assert_eq!(left[0], "2026-12-20 19:00:00");
        assert!(aside.exists());
        // i při nulovém stropu zůstanou 3 nejnovější
        backups.cap_to(0);
        assert_eq!(
            backups.list().iter().filter(|b| !b.before_restore).count(),
            CAP_KEEP
        );
        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod password_form_tests {
    //! Heslo s diakritikou zadané v jiné podobě znaků (jeden znak „é“, nebo „e“
    //! a samostatná čárka) otevře rodokmen stejně.
    use super::*;

    const COMPOSED: &str = "rodinn\u{e9} tajemstv\u{ed}";
    const DECOMPOSED: &str = "rodinne\u{301} tajemstvi\u{301}";

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("atavia-pwform-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn password_in_other_unicode_form_opens_tree() {
        let d = dir("nfc");
        let tree = d.join("rodokmen.atavia");
        {
            let mut s = Store::open(&tree).unwrap();
            s.set_password(Some(&tree), Some(DECOMPOSED)).unwrap();
            // nové heslo se ukládá v jednotné podobě
            assert_eq!(s.password(), Some(COMPOSED));
            assert!(s.password_matches(Some(DECOMPOSED)));
            assert!(s.password_matches(Some(COMPOSED)));
            assert!(!s.password_matches(Some("rodinne tajemstvi")));
        }
        for typed in [COMPOSED, DECOMPOSED] {
            let s = Store::open_with_password(&tree, Some(typed)).unwrap();
            assert_eq!(s.password(), Some(COMPOSED));
        }
        verify_file_with(&tree, Some(DECOMPOSED)).unwrap();
        assert!(matches!(
            Store::open_with_password(&tree, Some("rodinne tajemstvi")),
            Err(StoreError::WrongPassword)
        ));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn older_file_with_decomposed_password_still_opens() {
        // soubor zašifrovaný dřív přesně zadanými bajty rozložené podoby
        let d = dir("nfd");
        let tree = d.join("rodokmen.atavia");
        let old = d.join("stary.atavia");
        Store::open(&tree)
            .unwrap()
            .export_to(&old, Some(DECOMPOSED))
            .unwrap();
        assert!(is_encrypted(&old));
        let s = Store::open_with_password(&old, Some(COMPOSED)).unwrap();
        // pamatuje si podobu, která soubor otevřela (zálohy, Uložit jako)
        assert_eq!(s.password(), Some(DECOMPOSED));
        assert!(s.password_matches(Some(COMPOSED)));
        drop(s);
        verify_file_with(&old, Some(COMPOSED)).unwrap();
        std::fs::remove_dir_all(&d).ok();
    }
}
