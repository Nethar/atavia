//! Náhled stránek PDF v oknech tisku: stránky SVG jako obrázky PNG.

use tauri::ipc::Response;

use crate::{UiError, ui_error};

/// Odpověď pro `PdfPages.svelte`: bajt 1, když dokument pokračuje, pak u každé stránky délka
/// (u32, little endian) a PNG. `scale` je počet bodů obrázku na bod stránky, `image` vrací
/// obrázky vložené na stránkách.
pub fn response(
    pages: &[String],
    more: bool,
    scale: f32,
    image: &(dyn Fn(i64) -> Option<Vec<u8>> + Sync),
) -> Result<Response, UiError> {
    let mut out = vec![u8::from(more)];
    for page in pages {
        let png = atavia_core::render::svg_to_png(page, scale, 96.0 * scale, image)
            .map_err(|e| ui_error(e.to_string()))?;
        out.extend((png.len() as u32).to_le_bytes());
        out.extend(png);
    }
    Ok(Response::new(out))
}
