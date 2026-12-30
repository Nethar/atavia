//! Import a export GEDCOM 5.5, 5.5.1 a 7.0 (i balíčky GEDZIP).
//!
//! Čtení je tolerantní ke zvláštnostem různých programů a kódování (UTF-8,
//! UTF-16, ANSEL, windows-1250, CP852). Export píše GEDCOM 5.5.1 nebo 7.0.

pub mod dates;
pub mod export;
pub(crate) mod files;
pub mod html;
pub mod import;
mod maiden;
mod notes;
pub mod parse;
pub(crate) mod uid;

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

pub use export::{GedcomExport, GedcomExportOptions, GedcomVersion};
pub use files::MediaSource;
pub use import::GedcomImportOptions;
pub(crate) use maiden::is_slovak_adjective;
pub use parse::{GedFile, Node};

use crate::import::ImportReport;
use crate::store::{Store, StoreError};

/// Načte soubor `.ged` nebo balíček `.gdz`/`.zip` a převede ho do nového rodokmenu v paměti.
pub fn import_file(
    path: impl AsRef<Path>,
    opts: &GedcomImportOptions,
) -> Result<(Store, ImportReport), StoreError> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)?;
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut store = Store::in_memory()?;
    let report = if bytes.starts_with(b"PK") {
        let (mut files, odd) = read_zip(&bytes)?;
        let ged = files
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("gedcom.ged"))
            .or_else(|| {
                files
                    .iter()
                    .find(|(k, _)| k.to_lowercase().ends_with(".ged"))
            })
            .map(|(_, v)| v.clone())
            .ok_or_else(|| StoreError::Invalid(tr!("gedcom.no_file_in_zip")))?;
        let mut file = parse::parse(&ged);
        check(&file)?;
        html::clean_file(&mut file);
        files::fix_names(&mut files, odd, &file);
        store.import_gedcom(&file, &name, MediaSource::Files(&files), opts)?
    } else {
        let mut file = parse::parse(&bytes);
        check(&file)?;
        html::clean_file(&mut file);
        let dir = path.parent().unwrap_or(Path::new("."));
        store.import_gedcom(&file, &name, MediaSource::Dir(dir), opts)?
    };
    #[cfg(debug_assertions)]
    crate::links::assert_kept(&store.conn, &[], "import GEDCOM")?;
    Ok((store, report))
}

/// Nejvíc příkladů pod jedním upozorněním.
const EXAMPLES: usize = 5;

/// Upozornění `head` s příklady, každý na vlastním řádku; `total` je počet všech případů.
fn with_examples(head: String, examples: &[String], total: usize) -> String {
    let mut out = head;
    for example in examples {
        out.push('\n');
        // příklad je vždy jeden řádek, i když je v textu zalomení
        out.push_str(&example.replace(['\n', '\r'], " "));
    }
    if total > examples.len() {
        out.push('\n');
        out.push_str(&trn!("gedcom.more_examples", total - examples.len()));
    }
    out
}

/// Ověří, že jde opravdu o GEDCOM.
fn check(file: &GedFile) -> Result<(), StoreError> {
    if file
        .records
        .iter()
        .any(|r| r.tag == "INDI" || r.tag == "HEAD")
    {
        Ok(())
    } else {
        Err(StoreError::Invalid(tr!("gedcom.not_gedcom")))
    }
}

/// Soubory balíčku podle názvu.
type Packed = HashMap<String, Vec<u8>>;
/// Názvy v balíčku, které nejsou v UTF-8, s původními bajty.
type OddNames = Vec<(String, Vec<u8>)>;

/// Přečte celý balíček.
fn read_zip(bytes: &[u8]) -> Result<(Packed, OddNames), StoreError> {
    let io = |e: zip::result::ZipError| StoreError::Io(std::io::Error::other(e));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(io)?;
    let mut files = HashMap::new();
    let mut odd = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(io)?;
        if f.is_dir() {
            continue;
        }
        // UTF-8 poznáme i v balíčku, který ho neoznačuje
        let name = match std::str::from_utf8(f.name_raw()) {
            Ok(name) => name.replace('\\', "/"),
            Err(_) => {
                let raw = f.name_raw().to_vec();
                let name = match f.name() {
                    Ok(name) => name.replace('\\', "/"),
                    Err(_) => String::from_utf8_lossy(&raw).replace('\\', "/"),
                };
                odd.push((name.clone(), raw));
                name
            }
        };
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        files.insert(name, data);
    }
    Ok((files, odd))
}
