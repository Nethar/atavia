//! Rámeček kolem zápisu na snímku celé stránky. Patří k zápisu, ne k obrázku: na jedné
//! stránce matriky může být víc zápisů a každý má svůj. Obrázek sám se nemění.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::store::StoreError;

/// Rozměr celého obrázku v jednotkách rámečku.
const FULL: u32 = 1_000_000;
/// Menší rámeček vznikne jen omylem (klepnutí s nepatrným tahem).
const SMALLEST: u32 = 2_000;

/// Výsek obrázku v milióntinách jeho šířky a výšky, tak jak se obrázek zobrazuje
/// (po otočení podle EXIF).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageFrame {
    pub media: i64,
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl ImageFrame {
    /// Rámeček oříznutý na obrázek; `None`, když nic nevymezuje (celý obrázek nebo skoro nic).
    pub fn cleaned(self) -> Option<Self> {
        let left = self.left.min(FULL);
        let top = self.top.min(FULL);
        let width = self.width.min(FULL - left);
        let height = self.height.min(FULL - top);
        let whole = width == FULL && height == FULL;
        (!whole && width >= SMALLEST && height >= SMALLEST).then_some(Self {
            media: self.media,
            left,
            top,
            width,
            height,
        })
    }

    /// Zápis do databáze; prázdný text = bez rámečku.
    pub(crate) fn to_column(self) -> String {
        format!("{},{},{},{}", self.left, self.top, self.width, self.height)
    }

    pub(crate) fn from_column(media: i64, text: &str) -> Option<Self> {
        let mut n = text.split(',').map(|p| p.trim().parse::<u32>().ok());
        let frame = Self {
            media,
            left: n.next()??,
            top: n.next()??,
            width: n.next()??,
            height: n.next()??,
        };
        frame.cleaned()
    }

    /// Levý horní roh a rozměry v bodech obrázku velikosti `size`; vždy uvnitř obrázku.
    pub fn to_pixels(self, size: (u32, u32)) -> (u32, u32, u32, u32) {
        let span = |from: u32, len: u32, full: u32| {
            let px = |v: u32| {
                ((u64::from(v) * u64::from(full) + u64::from(FULL) / 2) / u64::from(FULL)) as u32
            };
            let start = px(from).min(full.saturating_sub(1));
            let end = px(from.saturating_add(len)).clamp(start + 1, full.max(start + 1));
            (start, end - start)
        };
        let (left, width) = span(self.left, self.width, size.0);
        let (top, height) = span(self.top, self.height, size.1);
        (left, top, width, height)
    }

    /// Rámeček z bodů obrázku (GEDCOM `CROP`); chybějící rozměr sahá do kraje.
    pub fn from_pixels(
        media: i64,
        (left, top): (u32, u32),
        (width, height): (Option<u32>, Option<u32>),
        size: (u32, u32),
    ) -> Option<Self> {
        if size.0 == 0 || size.1 == 0 || left >= size.0 || top >= size.1 {
            return None;
        }
        let part = |v: u32, full: u32| {
            ((u64::from(v) * u64::from(FULL) + u64::from(full) / 2) / u64::from(full)) as u32
        };
        let span = |from: u32, len: Option<u32>, full: u32| {
            let end = len.map_or(full, |l| from.saturating_add(l).min(full));
            let start = part(from, full);
            (start, part(end, full) - start)
        };
        let (left, width) = span(left, width, size.0);
        let (top, height) = span(top, height, size.1);
        Self {
            media,
            left,
            top,
            width,
            height,
        }
        .cleaned()
    }
}

/// Rozměry obrázku tak, jak se zobrazí; čte se obsah z rodokmenu nebo propojený soubor.
pub(crate) fn image_size(conn: &Connection, media: i64) -> Result<Option<(u32, u32)>, StoreError> {
    let row: Option<(Option<Vec<u8>>, Option<String>)> = conn
        .query_row(
            "SELECT data, linked_path FROM media WHERE id = ?1",
            [media],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((data, path)) = row else {
        return Ok(None);
    };
    let data = data.or_else(|| path.and_then(|p| std::fs::read(p).ok()));
    Ok(data.and_then(|d| crate::media::print::printable_size(&d)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_survives_column_and_pixels() {
        let f = ImageFrame {
            media: 7,
            left: 100_000,
            top: 250_000,
            width: 800_000,
            height: 125_000,
        };
        assert_eq!(ImageFrame::from_column(7, &f.to_column()), Some(f));
        assert_eq!(ImageFrame::from_column(7, ""), None);
        assert_eq!(ImageFrame::from_column(7, "1,2,x,4"), None);
        let size = (4000, 3000);
        let (l, t, w, h) = f.to_pixels(size);
        assert_eq!((l, t, w, h), (400, 750, 3200, 375));
        assert_eq!(
            ImageFrame::from_pixels(7, (l, t), (Some(w), Some(h)), size),
            Some(f)
        );
        // bez rozměrů až do kraje, přes kraj se ořízne, mimo obrázek nic
        let rest = ImageFrame::from_pixels(7, (2000, 0), (None, Some(9000)), size).unwrap();
        assert_eq!(
            (rest.left, rest.width, rest.height),
            (500_000, 500_000, FULL)
        );
        assert_eq!(
            ImageFrame::from_pixels(7, (4000, 0), (None, None), size),
            None
        );
        assert_eq!(ImageFrame::from_pixels(7, (0, 0), (None, None), size), None);
    }

    #[test]
    fn useless_frame_is_dropped() {
        let f = |left, top, width, height| ImageFrame {
            media: 1,
            left,
            top,
            width,
            height,
        };
        assert_eq!(f(0, 0, FULL, FULL).cleaned(), None);
        assert_eq!(f(5, 5, 100, 500_000).cleaned(), None);
        assert_eq!(
            f(900_000, 0, 500_000, 500_000).cleaned(),
            Some(f(900_000, 0, 100_000, 500_000))
        );
        assert!(f(999_999, 0, 1, 1).to_pixels((3, 3)).2 >= 1);
    }
}
