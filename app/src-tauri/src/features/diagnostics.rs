//! Podklady pro popis chyby, který uživatel zkopíruje a pošle (rozhraní: `features/diagnostics`).
//!
//! Vydaný program při `panic!` hned skončí (`panic = "abort"`), takže okno už nic neukáže. Místo
//! v kódu a zpráva se proto ještě před koncem zapíšou do souboru a nabídnou po dalším spuštění.
//! Soubor zůstává v počítači; osobní údaje ze zprávy odebírá až rozhraní (`redact.ts`).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::Manager;

const CRASH_FILE: &str = "pad-programu.json";

/// Poslední příkazy, které okno poslalo jádru (jen názvy).
static COMMANDS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
const COMMANDS_MAX: usize = 15;

#[derive(Serialize, Deserialize)]
pub struct Crash {
    version: String,
    /// Milisekundy od roku 1970.
    at: u64,
    thread: String,
    /// Soubor, řádek a sloupec ve zdrojovém kódu.
    place: String,
    message: String,
    commands: Vec<String>,
}

fn crash_path() -> Option<PathBuf> {
    let dir = crate::APP.get()?.path().app_data_dir().ok()?;
    Some(dir.join(CRASH_FILE))
}

/// Od teď se pád jádra zapíše. Volá se jako první při spuštění.
pub fn watch_crashes() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let _ = write_crash(info);
    }));
}

fn write_crash(info: &std::panic::PanicHookInfo<'_>) -> Option<()> {
    let path = crash_path()?;
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    let crash = Crash {
        version: env!("CARGO_PKG_VERSION").to_string(),
        at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64),
        thread: std::thread::current().name().unwrap_or("?").to_string(),
        place: info.location().map(place).unwrap_or_default(),
        message,
        // zámek může držet právě vlákno, které padá: nečekat na něj
        commands: COMMANDS
            .try_lock()
            .map(|c| c.iter().cloned().collect())
            .unwrap_or_default(),
    };
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::write(path, serde_json::to_vec(&crash).ok()?).ok()
}

/// Místo v kódu bez začátku cesty z počítače, kde se program sestavil.
fn place(l: &std::panic::Location<'_>) -> String {
    let file = l.file().replace('\\', "/");
    let short = ["/registry/src/", "/library/"]
        .iter()
        .find_map(|dir| file.split_once(dir).map(|(_, rest)| rest.to_string()))
        .unwrap_or(file);
    format!("{short}:{}:{}", l.line(), l.column())
}

/// Obsluha příkazů, která si pamatuje názvy posledních.
pub fn recorded<R: tauri::Runtime>(
    handler: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        if let Ok(mut commands) = COMMANDS.lock() {
            if commands.len() >= COMMANDS_MAX {
                commands.pop_front();
            }
            commands.push_back(invoke.message.command().to_string());
        }
        handler(invoke)
    }
}

/// Zápis o pádu při minulém spuštění (vyzvedne se jen jednou).
#[tauri::command]
pub async fn take_crash() -> Option<Crash> {
    let path = crash_path()?;
    let data = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&data).ok()
}

/// Jen pro testy ovládání: pád na jiném vlákně (ladicí sestavení po něm běží dál).
#[tauri::command]
pub fn test_crash() {
    if super::system::automated_test() {
        let _ = std::thread::spawn(|| panic!("zkušební pád u osoby „Karel Zkušební“")).join();
    }
}

#[derive(Serialize)]
pub struct SystemInfo {
    os: String,
    arch: &'static str,
    webview: String,
    /// Způsob instalace.
    package: String,
}

/// Systém, ve kterém program běží. Prohlížeč jeho verzi neprozradí (Windows hlásí vždy 10,
/// Mac 10.15).
#[tauri::command]
pub async fn system_info() -> SystemInfo {
    SystemInfo {
        os: os_name(),
        arch: std::env::consts::ARCH,
        webview: tauri::webview_version().unwrap_or_else(|_| "?".into()),
        package: if super::portable::is_portable() {
            "přenosná verze".into()
        } else {
            tauri::utils::platform::bundle_type()
                .map_or_else(|| "nezabalený program".into(), |b| b.to_string())
        },
    }
}

#[cfg(target_os = "macos")]
fn os_name() -> String {
    let version = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    format!("macOS {version}")
}

#[cfg(windows)]
fn os_name() -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let text = std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    windows_name(&text)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_name() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .unwrap_or("Linux")
        .trim_matches('"');
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    format!("{name} {session}").trim_end().to_string()
}

/// Název Windows z výpisu příkazu `ver`: Windows 11 mají v čísle taky 10.0, liší se sestavením.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_name(ver: &str) -> String {
    let version: String = ver
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let build: u32 = version
        .split('.')
        .nth(2)
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let name = if build >= 22000 { "11" } else { "10" };
    format!("Windows {name} ({version})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_by_build() {
        assert_eq!(
            windows_name("\r\nMicrosoft Windows [Version 10.0.22631.4602]\r\n"),
            "Windows 11 (10.0.22631.4602)"
        );
        assert_eq!(
            windows_name("Microsoft Windows [Verze 10.0.19045.5247]"),
            "Windows 10 (10.0.19045.5247)"
        );
    }

    #[test]
    fn place_without_build_folder() {
        let here = std::panic::Location::caller();
        assert!(place(here).contains("diagnostics.rs:"));
    }
}
