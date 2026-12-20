//! Značka „rodokmen je otevřený“: vedle souboru rodokmenu leží po dobu práce soubor
//! `Rodokmen.atavia.otevreno` s názvem počítače a časem poslední obnovy. Program ji při
//! otevření založí, za běhu obnovuje a při zavření smaže. Když při otevření najde čerstvou
//! značku od jiného počítače (rodokmen ve sdílené složce, na flashce …), upozorní, že by
//! se práce na obou počítačích navzájem přepsala.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Přípona značky za celým názvem souboru rodokmenu.
pub const MARKER_SUFFIX: &str = ".otevreno";
/// Jak často se značka za běhu obnovuje.
pub const REFRESH_EVERY: Duration = Duration::from_secs(2 * 60);
/// Do jakého stáří značka znamená, že program na tom počítači ještě běží
/// (starší je zbytek po pádu nebo vypnutí počítače).
pub const FRESH_FOR: Duration = Duration::from_secs(10 * 60);

/// Kdo má rodokmen otevřený.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMarker {
    /// Název počítače.
    pub computer: String,
    /// Čas poslední obnovy (sekundy od 1. 1. 1970).
    pub time: u64,
}

/// Rodokmen je otevřený na jiném počítači.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OpenElsewhere {
    pub computer: String,
    /// Před kolika minutami se značka naposledy obnovila.
    pub minutes: u64,
}

/// Cesta ke značce vedle souboru rodokmenu.
pub fn marker_path(tree: &Path) -> PathBuf {
    let mut name = tree.as_os_str().to_owned();
    name.push(MARKER_SUFFIX);
    PathBuf::from(name)
}

/// Teď v sekundách od 1. 1. 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Přečte značku; poškozená nebo chybějící = žádná.
pub fn read(tree: &Path) -> Option<OpenMarker> {
    let text = std::fs::read_to_string(marker_path(tree)).ok()?;
    let mut computer = None;
    let mut time = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("computer=") {
            computer = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("time=") {
            time = v.trim().parse().ok();
        }
    }
    Some(OpenMarker {
        computer: computer.filter(|c| !c.is_empty())?,
        time: time?,
    })
}

/// Založí nebo obnoví značku tohoto počítače.
pub fn write(tree: &Path, computer: &str, time: u64) -> std::io::Result<()> {
    let text = format!(
        "# Rodokmen je právě otevřený v programu Atavia 2. Soubor se sám smaže po zavření rodokmenu.\n\
         computer={}\ntime={time}\n",
        computer.replace(['\r', '\n'], " ")
    );
    std::fs::write(marker_path(tree), text)
}

/// Smaže značku (jen vlastní: cizí čerstvou značku nechá být).
pub fn remove(tree: &Path, computer: &str) {
    if read(tree).is_none_or(|m| m.computer == computer) {
        let _ = std::fs::remove_file(marker_path(tree));
    }
}

/// Je rodokmen otevřený na jiném počítači? Starou značku (pád, vypnutý počítač)
/// a značku tohoto počítače nebere v úvahu.
pub fn elsewhere(tree: &Path, this_computer: &str, now: u64) -> Option<OpenElsewhere> {
    let m = read(tree)?;
    if m.computer == this_computer {
        return None;
    }
    // čas z jiného počítače může jít trochu napřed
    let age = now.saturating_sub(m.time);
    (age < FRESH_FOR.as_secs()).then_some(OpenElsewhere {
        computer: m.computer,
        minutes: age / 60,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("atavia-marker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn tree_in(dir: &Path) -> PathBuf {
        let p = dir.join("Rodokmen.atavia");
        std::fs::write(&p, b"").unwrap();
        p
    }

    #[test]
    fn marker_next_to_tree() {
        assert_eq!(
            marker_path(Path::new("/x/Rodokmen.atavia")),
            PathBuf::from("/x/Rodokmen.atavia.otevreno")
        );
    }

    #[test]
    fn fresh_marker_of_other_computer_warns() {
        let dir = temp("fresh");
        let tree = tree_in(&dir);
        assert_eq!(elsewhere(&tree, "DOMA", 1000), None);
        write(&tree, "PRACE", 1000).unwrap();
        assert_eq!(
            read(&tree),
            Some(OpenMarker {
                computer: "PRACE".into(),
                time: 1000
            })
        );
        assert_eq!(
            elsewhere(&tree, "DOMA", 1000 + 3 * 60 + 5),
            Some(OpenElsewhere {
                computer: "PRACE".into(),
                minutes: 3
            })
        );
        // hodiny druhého počítače jdou napřed
        assert_eq!(elsewhere(&tree, "DOMA", 900).map(|e| e.minutes), Some(0));
        // vlastní značka (zbytek po pádu) neupozorňuje
        assert_eq!(elsewhere(&tree, "PRACE", 1000), None);
        // stará značka (vypnutý počítač) neupozorňuje
        assert_eq!(elsewhere(&tree, "DOMA", 1000 + 11 * 60), None);
    }

    #[test]
    fn remove_keeps_foreign_marker() {
        let dir = temp("remove");
        let tree = tree_in(&dir);
        write(&tree, "PRACE", 1000).unwrap();
        remove(&tree, "DOMA");
        assert!(marker_path(&tree).exists());
        remove(&tree, "PRACE");
        assert!(!marker_path(&tree).exists());
        // poškozená značka se smaže a nebere se v úvahu
        std::fs::write(marker_path(&tree), "nesmysl").unwrap();
        assert_eq!(elsewhere(&tree, "DOMA", 1000), None);
        remove(&tree, "DOMA");
        assert!(!marker_path(&tree).exists());
    }
}
