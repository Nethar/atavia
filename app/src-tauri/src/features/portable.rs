//! Přenosná verze pro Windows (ZIP na flashku). Je to týž program jako v instalátoru;
//! pozná se podle souboru `portable.txt` vedle spustitelného souboru.
//!
//! Všechno, co program jinak ukládá do profilu uživatele (nastavení, naposledy otevřené
//! rodokmeny, poloha okna, mezipaměť mapy, data WebView2), je ve složce `Data` vedle programu
//! a dočasné soubory v `Data\Temp`, takže v počítači nic nezůstane. Automatické zálohy se
//! nedělají. Aktualizace se jen ohlásí a stahuje se ručně z webu (`features/portable`
//! v rozhraní). Instalovaná Atavia ve stejném počítači o přenosné neví a naopak.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tauri::Runtime;

/// Soubor vedle programu, který zapíná přenosný režim (je v ZIPu, ne v instalátoru).
const MARKER: &str = "portable.txt";
const DATA_DIR: &str = "Data";
const TEMP_DIR: &str = "Temp";
/// Složka vedle programu, kterou program navrhne pro nové rodokmeny.
const TREES_DIR: &str = "Rodokmeny";
/// Vlastní identifikátor, aby se spuštění nepředalo oknu nainstalované Atavie.
const IDENTIFIER: &str = "cz.nethar.atavia.portable";

/// Složka přenosné verze; `None` u nainstalovaného programu.
pub fn root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        // jinde než na Windows jen vývojové sestavení (testy ovládání)
        if !cfg!(any(windows, debug_assertions)) {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        portable_root(&exe)
    })
    .as_deref()
}

fn portable_root(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join(MARKER).is_file().then(|| dir.to_path_buf())
}

pub fn is_portable() -> bool {
    root().is_some()
}

/// Navržená složka pro nový rodokmen: vedle programu, ne v Dokumentech cizího počítače.
pub fn trees_dir() -> Option<PathBuf> {
    let dir = root()?.join(TREES_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Kde zapamatovaný rodokmen nebo složka je teď: na původním místě, nebo na stejném místě
/// disku, ze kterého program běží (viz `portable.ts`).
#[tauri::command]
pub async fn portable_path(path: String) -> String {
    match atavia_core::media::place::on_program_disk(&path) {
        Some(here) => here.to_string_lossy().into_owned(),
        None => path,
    }
}

/// Kopie rodokmenu na disku, ze kterého program běží, když je soubor i na původním místě
/// (celá složka zkopírovaná z `C:\cesta` na `D:\cesta`).
#[tauri::command]
pub async fn portable_copy(path: String) -> Option<PathBuf> {
    atavia_core::media::place::copy_on_program_disk(&path).filter(|_| Path::new(&path).is_file())
}

/// Kde má okno pro výběr souboru začít: u kopie rodokmenu na disku programu, jinak u rodokmenu
/// samotného, a když žádný není, ve složce Rodokmeny vedle programu.
#[tauri::command]
pub async fn portable_folder(tree: Option<String>) -> Option<PathBuf> {
    tree.and_then(|tree| {
        let file = atavia_core::media::place::copy_on_program_disk(&tree)
            .unwrap_or_else(|| PathBuf::from(tree));
        file.parent().map(Path::to_path_buf)
    })
    .filter(|dir| dir.is_dir())
    .or_else(trees_dir)
}

/// Před spuštěním: ověří, že program může běžet, a dočasné soubory přesměruje do `Data`.
/// Když běžet nemůže, ukáže proč a vrátí `false`. U nainstalovaného programu nic nedělá.
pub fn prepare() -> bool {
    let Some(root) = root() else {
        return !started_from_archive();
    };
    atavia_core::media::place::set_portable_root(root);
    let temp = root.join(DATA_DIR).join(TEMP_DIR);
    if !is_writable(&temp) {
        #[cfg(windows)]
        windows::read_only(root);
        return false;
    }
    #[cfg(windows)]
    {
        // SAFETY: volá se na začátku run(), kdy ještě neběží žádné další vlákno
        unsafe {
            std::env::set_var("TMP", &temp);
            std::env::set_var("TEMP", &temp);
        }
        if tauri::webview_version().is_err() {
            if windows::too_old() {
                windows::unsupported();
            } else {
                windows::missing_webview();
            }
            return false;
        }
    }
    true
}

/// Průzkumník spustí program i přímo ze ZIPu: rozbalí ale do dočasné složky jen jeho soubor
/// bez `portable.txt`, takže by se choval jako nainstalovaný a ukládal do počítače.
fn started_from_archive() -> bool {
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe()
        && in_archive_temp(&exe, &std::env::temp_dir())
    {
        windows::not_extracted();
        return true;
    }
    false
}

/// Leží program v dočasné složce, kam ho rozbalil Průzkumník (…zip…), 7-Zip nebo WinRAR?
#[cfg_attr(not(windows), allow(dead_code))]
fn in_archive_temp(exe: &Path, temp: &Path) -> bool {
    let (Ok(exe), Ok(temp)) = (exe.canonicalize(), temp.canonicalize()) else {
        return false;
    };
    exe.strip_prefix(temp).is_ok_and(|rest| {
        rest.parent().into_iter().flatten().any(|part| {
            let name = part.to_string_lossy().to_lowercase();
            name.contains(".zip") || name.starts_with("7zo") || name.starts_with("rar$")
        })
    })
}

/// Vytvoří složku a zkusí do ní zapsat.
fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!("zapis-{}.tmp", std::process::id()));
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"x").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Přesměruje složky programu do `Data` vedle něj (platí i pro data WebView2 a polohu okna).
pub fn configure(config: &mut tauri::Config) {
    use tauri::utils::config::AppDirectoriesOverride;
    let Some(root) = root() else { return };
    config.identifier = IDENTIFIER.into();
    config.app.app_directories_override = Some(AppDirectoriesOverride::Root(root.join(DATA_DIR)));
}

/// Řekne rozhraní, odkud přenosná verze běží (`features/portable/portable.ts`). Skript běží
/// před kódem stránky, protože ta hned při načtení čte naposledy otevřené rodokmeny.
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let mut plugin = tauri::plugin::Builder::new("portable");
    if let Some(root) = root() {
        let root = serde_json::Value::from(root.to_string_lossy());
        plugin = plugin.js_init_script(format!("window.__ATAVIA_PORTABLE__ = {root};"));
    }
    plugin.build()
}

/// Na konci smaže dočasné soubory (tisk, otevřené přílohy); co je ještě otevřené, zůstane
/// a smaže se příště.
pub fn on_run_event(event: &tauri::RunEvent) {
    if let tauri::RunEvent::Exit = event
        && let Some(root) = root()
    {
        let _ = std::fs::remove_dir_all(root.join(DATA_DIR).join(TEMP_DIR));
    }
}

/// Hlášky před spuštěním okna programu. Jazyk zvolený v programu ještě není známý
/// (je v datech okna), proto se řídí jazykem Windows: česky, slovensky, jinak anglicky.
#[cfg(windows)]
mod windows {
    use std::path::Path;

    /// Malý instalátor WebView2 od Microsoftu (Evergreen Bootstrapper).
    const WEBVIEW2_DOWNLOAD: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

    const MB_OK: u32 = 0x0;
    const MB_YESNO: u32 = 0x4;
    const MB_ICONWARNING: u32 = 0x30;
    const MB_SETFOREGROUND: u32 = 0x1_0000;
    const IDYES: i32 = 6;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }

    /// `OSVERSIONINFOW` z Windows API.
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }

    /// Windows starší než 10. WebView2 pro ně Microsoft už nevydává, nabídnout stažení by nepomohlo.
    pub fn too_old() -> bool {
        let mut info = OsVersionInfo {
            size: std::mem::size_of::<OsVersionInfo>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: struktura má rozvržení OSVERSIONINFOW a vyplněnou velikost
        unsafe { RtlGetVersion(&mut info) == 0 && info.major < 10 }
    }

    fn message(text: &str, kind: u32) -> i32 {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, caption) = (wide(text), wide("Atavia 2"));
        // SAFETY: oba texty končí nulou a po dobu volání existují
        unsafe {
            MessageBoxW(
                0,
                text.as_ptr(),
                caption.as_ptr(),
                kind | MB_ICONWARNING | MB_SETFOREGROUND,
            )
        }
    }

    fn localized<'a>(cs: &'a str, sk: &'a str, en: &'a str) -> &'a str {
        // SAFETY: volání bez parametrů
        match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
            0x05 => cs,
            0x1b => sk,
            _ => en,
        }
    }

    pub fn unsupported() {
        let text = localized(
            "Atavia potřebuje Windows 10 nebo novější.\n\nWindows 7 a 8 už nedostávají od Microsoftu \
             součást WebView2, bez které Atavia nepoběží.",
            "Atavia potrebuje Windows 10 alebo novší.\n\nWindows 7 a 8 už nedostávajú od Microsoftu \
             súčasť WebView2, bez ktorej Atavia nepobeží.",
            "Atavia requires Windows 10 or later.\n\nMicrosoft no longer provides the WebView2 \
             component for Windows 7 and 8, and Atavia cannot run without it.",
        );
        message(text, MB_OK);
    }

    pub fn missing_webview() {
        let text = localized(
            "V tomto počítači chybí součást Windows, kterou Atavia potřebuje k zobrazení okna: \
             Microsoft Edge WebView2 Runtime.\n\nStáhnout ji teď ze stránek Microsoftu? Stažený \
             soubor spusťte a po instalaci otevřete Atavii znovu.",
            "V tomto počítači chýba súčasť Windows, ktorú Atavia potrebuje na zobrazenie okna: \
             Microsoft Edge WebView2 Runtime.\n\nStiahnuť ju teraz zo stránok Microsoftu? Stiahnutý \
             súbor spustite a po inštalácii otvorte Ataviu znova.",
            "This computer is missing a Windows component that Atavia needs to show its window: \
             Microsoft Edge WebView2 Runtime.\n\nDownload it from Microsoft now? Run the downloaded \
             file, then open Atavia again.",
        );
        if message(text, MB_YESNO) == IDYES {
            let _ = tauri_plugin_opener::open_url(WEBVIEW2_DOWNLOAD, None::<&str>);
        }
    }

    pub fn read_only(root: &Path) {
        let text = localized(
            "Přenosná verze si ukládá nastavení vedle programu, ale do této složky nejde zapisovat:",
            "Prenosná verzia si ukladá nastavenia vedľa programu, ale do tohto priečinka sa nedá zapisovať:",
            "The portable version keeps its settings next to the program, but this folder is not writable:",
        );
        let advice = localized(
            "Zkontrolujte, jestli flash disk není plný nebo zamčený proti zápisu, nebo složku s programem zkopírujte jinam.",
            "Skontrolujte, či USB kľúč nie je plný alebo uzamknutý proti zápisu, alebo priečinok s programom skopírujte inam.",
            "Check whether the USB drive is full or write-protected, or copy the program folder elsewhere.",
        );
        message(&format!("{text}\n\n{}\n\n{advice}", root.display()), MB_OK);
    }

    pub fn not_extracted() {
        let text = localized(
            "Atavia je ještě zabalená v ZIPu. Nejdřív ho celý rozbalte (pravým tlačítkem → Extrahovat vše…) \
             a program spusťte z rozbalené složky.",
            "Atavia je ešte zabalená v ZIP-e. Najprv ho celý rozbaľte (pravým tlačidlom → Extrahovať všetko…) \
             a program spustite z rozbaleného priečinka.",
            "Atavia is still packed in the ZIP file. Extract all of it first (right-click → Extract All…) \
             and start the program from the extracted folder.",
        );
        message(text, MB_OK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_only_with_marker() {
        let dir = std::env::temp_dir().join(format!("atavia-prenosna-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Atavia 2.exe");
        assert_eq!(portable_root(&exe), None);
        std::fs::write(dir.join(MARKER), "x").unwrap();
        assert_eq!(portable_root(&exe), Some(dir.clone()));
        assert!(is_writable(&dir.join(DATA_DIR).join(TEMP_DIR)));
        // soubor místo složky: zapisovat nejde
        assert!(!is_writable(&dir.join(MARKER).join(DATA_DIR)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recognizes_program_started_inside_zip() {
        let temp = std::env::temp_dir().join(format!("atavia-zip-{}", std::process::id()));
        let program = |dir: &str| {
            let dir = temp.join(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("Atavia 2.exe");
            std::fs::write(&exe, b"x").unwrap();
            exe
        };
        assert!(in_archive_temp(
            &program("Temp1_Atavia.zip/Atavia 2"),
            &temp
        ));
        assert!(in_archive_temp(
            &program("ab12_Atavia.zip.b12/Atavia 2"),
            &temp
        ));
        assert!(in_archive_temp(&program("7zO4A1B/Atavia 2"), &temp));
        assert!(!in_archive_temp(&program("Atavia 2"), &temp));
        // rozbalený program jinde než v dočasné složce
        let other = temp.join("Temp1_Atavia.zip");
        assert!(!in_archive_temp(&program("Atavia 2"), &other));
        let _ = std::fs::remove_dir_all(&temp);
    }
}
