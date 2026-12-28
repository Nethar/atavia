//! Fotky přetažené z aplikace Fotky na Macu.
//!
//! Fotky při přetažení nabízejí dvě věci: cestu do své knihovny (je-li originál
//! jen v iCloudu, vede ke zmenšenému náhledu)
//! a příslib, že soubor v plné kvalitě vytvoří, až si o něj cíl řekne. Okno programu předává
//! stránce jen cesty, vložil by se tedy náhled. Příslib jde převzít jedině v okamžiku puštění,
//! proto se tu obsluha puštění doplní: originály se začnou ukládat do dočasné složky a stránka
//! si o jejich cesty řekne příkazem [`dropped_originals`].

use serde::Serialize;

use crate::UiError;

/// Soubory, které se mají vložit místo přetažených.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Dropped {
    paths: Vec<String>,
    /// Přetažené z aplikace Fotky: cesty vedou do dočasné složky, a kde se originál nepodařilo
    /// získat, k náhledu v knihovně (stránka to podle cesty pozná a řekne).
    photos: bool,
}

/// Počká na originály fotek z posledního puštění. Jiné soubory vrátí beze změny.
#[tauri::command]
pub(crate) async fn dropped_originals(paths: Vec<String>) -> Result<Dropped, UiError> {
    tauri::async_runtime::spawn_blocking(move || originals(paths))
        .await
        .map_err(|e| crate::ui_error(e.to_string()))
}

#[cfg(not(target_os = "macos"))]
fn originals(paths: Vec<String>) -> Dropped {
    Dropped {
        paths,
        photos: false,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn setup<R: tauri::Runtime>(_app: &tauri::AppHandle<R>) {}

#[cfg(target_os = "macos")]
use mac::originals;
#[cfg(target_os = "macos")]
pub use mac::setup;

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::runtime::{AnyObject, Bool, Imp, ProtocolObject, Sel};
    use objc2::{ClassType, sel};
    use objc2_app_kit::{NSDraggingInfo, NSFilePromiseReceiver};
    use objc2_foundation::{NSArray, NSDictionary, NSError, NSOperationQueue, NSString, NSURL};
    use tauri::{AppHandle, Manager, Runtime};

    use super::Dropped;

    /// Jak dlouho se čeká na další fotku. Originál uložený jen v iCloudu se nejdřív stahuje.
    const WAIT: Duration = Duration::from_secs(120);
    /// Formáty, které ukáže jen Mac; převedou se na JPG v plném rozlišení.
    const APPLE_ONLY: [&str; 4] = ["heic", "heif", "hif", "dng"];

    /// Hotový soubor příslibu s daným pořadím; `None`, když ho Fotky nedodaly.
    type Received = (usize, Option<PathBuf>);

    /// Přísliby z posledního puštění.
    struct Pending {
        /// Kolik souborů slíbila každá z přetažených fotek.
        promised: Vec<usize>,
        received: Receiver<Received>,
    }

    static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
    /// Původní obsluha puštění v okně programu.
    static ORIGINAL_DROP: OnceLock<Imp> = OnceLock::new();
    static DROPS: AtomicUsize = AtomicUsize::new(0);

    type PerformDrop =
        unsafe extern "C-unwind" fn(&AnyObject, Sel, &ProtocolObject<dyn NSDraggingInfo>) -> Bool;

    fn folder() -> PathBuf {
        std::env::temp_dir().join("atavia-fotky")
    }

    /// Doplní obsluhu puštění souborů do okna a uklidí fotky z minulého spuštění.
    pub fn setup<R: Runtime>(app: &AppHandle<R>) {
        let _ = std::fs::remove_dir_all(folder());
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let _ = window.with_webview(|webview| {
            // SAFETY: ukazatel na prohlížeč okna je po dobu volání platný
            let Some(view) = (unsafe { webview.inner().cast::<AnyObject>().as_ref() }) else {
                return;
            };
            let Some(method) = view.class().instance_method(sel!(performDragOperation:)) else {
                return;
            };
            if ORIGINAL_DROP.set(method.implementation()).is_err() {
                return;
            }
            // SAFETY: obě funkce mají stejnou podobu, jakou má metoda `performDragOperation:`
            unsafe {
                let new: PerformDrop = perform_drop;
                method.set_implementation(std::mem::transmute::<PerformDrop, Imp>(new));
            }
        });
    }

    /// Puštění souborů do okna: nejdřív převezme přísliby, pak pokračuje jako dřív.
    unsafe extern "C-unwind" fn perform_drop(
        view: &AnyObject,
        command: Sel,
        info: &ProtocolObject<dyn NSDraggingInfo>,
    ) -> Bool {
        *PENDING.lock().expect("zámek fotek") = receive(info);
        let Some(original) = ORIGINAL_DROP.get() else {
            return Bool::NO;
        };
        // SAFETY: uložená je původní metoda se stejnou podobou
        unsafe {
            let original = std::mem::transmute::<Imp, PerformDrop>(*original);
            original(view, command, info)
        }
    }

    /// Řekne si Fotkám o originály. `None`, když se nepřetahuje z Fotek nebo nic neslibují.
    fn receive(info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<Pending> {
        let board = info.draggingPasteboard();
        // SAFETY: obě třídy umí číst ze schránky přetahování
        let (urls, promises) = unsafe {
            (
                board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None),
                board.readObjectsForClasses_options(
                    &NSArray::from_slice(&[NSFilePromiseReceiver::class()]),
                    None,
                ),
            )
        };
        let from_photos = urls?.iter().any(|url| {
            url.downcast_ref::<NSURL>()
                .and_then(|u| u.path())
                .is_some_and(|p| in_library(&p.to_string()))
        });
        let promises: Vec<_> = promises?
            .iter()
            .filter_map(|p| p.downcast::<NSFilePromiseReceiver>().ok())
            .collect();
        if !from_photos || promises.is_empty() {
            return None;
        }
        let batch = folder().join(DROPS.fetch_add(1, Ordering::Relaxed).to_string());
        let (sender, received) = channel();
        let queue = NSOperationQueue::new();
        let promised = promises
            .iter()
            .enumerate()
            .map(|(i, promise)| {
                // každá fotka má svou složku, dvě se mohou jmenovat stejně
                let dir = batch.join(i.to_string());
                if std::fs::create_dir_all(&dir).is_err() {
                    let _ = sender.send((i, None));
                    return 1;
                }
                accept(promise, i, &dir, &queue, sender.clone());
                promise.fileTypes().count().max(1)
            })
            .collect();
        Some(Pending { promised, received })
    }

    fn accept(
        promise: &NSFilePromiseReceiver,
        i: usize,
        dir: &Path,
        queue: &NSOperationQueue,
        sender: Sender<Received>,
    ) {
        let reader = RcBlock::new(move |url: NonNull<NSURL>, error: *mut NSError| {
            // SAFETY: systém předává platnou adresu po dobu volání
            let path = unsafe { url.as_ref() }.path().map(|p| p.to_string());
            let _ = sender.send((i, path.filter(|_| error.is_null()).map(PathBuf::from)));
        });
        let dir = NSURL::fileURLWithPath(&NSString::from_str(&dir.to_string_lossy()));
        // SAFETY: prázdné volby mají správný typ a blok smí běžet na jiném vlákně
        unsafe {
            promise.receivePromisedFilesAtDestination_options_operationQueue_reader(
                &dir,
                &NSDictionary::new(),
                queue,
                &reader,
            );
        }
    }

    /// Je soubor uvnitř knihovny aplikace Fotky?
    fn in_library(path: &str) -> bool {
        path.contains(".photoslibrary/")
    }

    pub(super) fn originals(paths: Vec<String>) -> Dropped {
        let Some(pending) = PENDING.lock().expect("zámek fotek").take() else {
            return Dropped {
                photos: paths.iter().any(|p| in_library(p)),
                paths,
            };
        };
        let mut files = vec![Vec::new(); pending.promised.len()];
        for _ in 0..pending.promised.iter().sum() {
            match pending.received.recv_timeout(WAIT) {
                Ok((i, Some(path))) if path.is_file() => {
                    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
                    files[i].push(readable(path, &dir));
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let complete = files.iter().all(|f| !f.is_empty());
        let paths = if complete || paths.len() == files.len() {
            let mut out = Vec::new();
            for (i, mut found) in files.into_iter().enumerate() {
                found.sort();
                out.extend(found.iter().map(|p| p.to_string_lossy().into_owned()));
                if found.is_empty() {
                    // originál v knihovně může být HEIC; do ní se nic nezapisuje
                    let dir = folder().join(format!("nahradni-{i}"));
                    let path = readable(PathBuf::from(&paths[i]), &dir);
                    out.push(path.to_string_lossy().into_owned());
                }
            }
            out
        } else {
            // neví se, který náhled k chybějící fotce patří
            paths
        };
        Dropped {
            paths,
            photos: true,
        }
    }

    /// Fotku ve formátu Applu převede na JPG v plném rozlišení, aby byla vidět i na jiných
    /// počítačích, v knize a na webu. Když se to nepovede, zůstane, jaká je.
    fn readable(path: PathBuf, dir: &Path) -> PathBuf {
        let ext = atavia_core::media::extension(&path.to_string_lossy());
        if !APPLE_ONLY.contains(&ext.as_str()) {
            return path;
        }
        let _ = std::fs::create_dir_all(dir);
        let jpeg = dir
            .join(path.file_name().unwrap_or_default())
            .with_extension("jpg");
        let done = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "jpeg", "-s", "formatOptions", "90"])
            .arg(&path)
            .arg("--out")
            .arg(&jpeg)
            .output();
        if done.is_ok_and(|o| o.status.success()) && jpeg.is_file() {
            jpeg
        } else {
            path
        }
    }
}
