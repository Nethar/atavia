//! Vykreslování okna na Linuxu s ovladačem NVIDIA.
//!
//! WebKitGTK kreslí posuvnou oblast (třeba dlouhou poznámku) jako samostatnou vrstvu přes
//! grafickou kartu a s ovladačem NVIDIA v ní text vypadá zdvojeně. Bez skládání vrstev
//! (`WEBKIT_DISABLE_COMPOSITING_MODE`) je text všude stejný. Jinde se nic nemění, protože
//! vykreslování přes grafickou kartu je rychlejší.

use std::ffi::OsStr;
use std::path::Path;

const DISABLE_COMPOSITING: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";

/// Soubor, který vytváří ovladač NVIDIA (i otevřená varianta), když je zavedený v jádře.
/// Ovladač nouveau ho nemá.
const NVIDIA_DRIVER: &str = "/proc/driver/nvidia/version";

/// Nastaví vykreslování. Volá se na začátku `run()`, WebKitGTK čte proměnnou při vzniku okna.
pub fn prepare() {
    let user_value = std::env::var_os(DISABLE_COMPOSITING);
    if disable_compositing(user_value.as_deref(), Path::new(NVIDIA_DRIVER).exists()) {
        // SAFETY: volá se na začátku run(), kdy ještě neběží žádné další vlákno
        unsafe { std::env::set_var(DISABLE_COMPOSITING, "1") };
    }
}

/// Hodnota, kterou si uživatel nastavil sám (i `0`), má přednost.
fn disable_compositing(user_value: Option<&OsStr>, nvidia: bool) -> bool {
    user_value.is_none() && nvidia
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_with_nvidia_driver_and_without_user_value() {
        assert!(!disable_compositing(None, false));
        assert!(disable_compositing(None, true));
        assert!(!disable_compositing(Some(OsStr::new("0")), true));
        assert!(!disable_compositing(Some(OsStr::new("1")), true));
    }
}
