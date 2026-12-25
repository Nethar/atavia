//! Kam v portrétu míří výřez (kulatý portrét ve stromu, portrét na kartě a na webu).
//!
//! Střed obličeje hledá na pozadí okno programu detektorem [`super::face_detect`] a uloží
//! se do tabulky `media_focus`, takže se u každé fotky hledá jen jednou. Je to jen
//! odvozený údaj: ukládá se mimo historii změn a fotka sama se nemění. Obličej, který
//! u osoby označil uživatel, má přednost před nalezeným.

use std::collections::BTreeMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::MediaId;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Výška středu u fotky na výšku, na které se obličej nenašel (horní třetina).
const UPPER_THIRD: f64 = 1.0 / 3.0;

/// Otisk obsahu fotky: změní-li se obsah nebo se číslo média použije znovu (Zpět a nová
/// fotka), uložený střed přestane platit. Délka se čte z hlavičky řádku, ne z celých dat.
const STAMP: &str = "coalesce(CAST(length(m.data) AS TEXT), m.linked_path, '')";

/// Střed výřezu portrétu osoby; souřadnice jsou zlomky rozměrů obrázku (0–1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PortraitFocus {
    pub person: PersonId,
    pub media: MediaId,
    pub x: f64,
    pub y: f64,
    /// Šířka obrázku ku výšce.
    pub ratio: f64,
}

/// Portrét, ve kterém se obličej ještě nehledal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingFocus {
    pub media: MediaId,
    pub stamp: String,
}

/// Středy portrétů všech osob a portréty, které ještě čekají na hledání.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PortraitFocuses {
    pub done: Vec<PortraitFocus>,
    pub pending: Vec<PendingFocus>,
}

/// Výsledek hledání v jedné fotce; bez obličeje je `center` `None`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FoundFocus {
    pub media: MediaId,
    pub stamp: String,
    pub ratio: f64,
    pub center: Option<(f64, f64)>,
}

impl PortraitFocus {
    /// Umístění obrázku v rámečku o poměru stran `frame` (šířka ku výšce), který obrázek
    /// celý vyplní: hodnota CSS `object-position`.
    pub fn object_position(&self, frame: f64) -> String {
        // viditelná část strany, která rámeček přesahuje, a střed v ní
        let part = |visible: f64, center: f64| {
            if visible >= 1.0 {
                return 50.0;
            }
            (center - visible / 2.0).clamp(0.0, 1.0 - visible) / (1.0 - visible) * 100.0
        };
        format!(
            "{:.1}% {:.1}%",
            part(frame / self.ratio, self.x),
            part(self.ratio / frame, self.y)
        )
    }
}

impl Store {
    /// Středy portrétů osob a portréty, které je teprve potřeba prohledat.
    pub fn portrait_focuses(&self) -> Result<PortraitFocuses, StoreError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT p.id, m.id, {STAMP}, f.ratio, f.x, f.y,
                    l.face_x + l.face_w / 2, l.face_y + l.face_h / 2
             FROM person p
             JOIN media m ON m.id = p.portrait_media_id
             LEFT JOIN media_focus f ON f.media_id = m.id AND f.stamp = {STAMP}
             LEFT JOIN media_link l ON l.media_id = m.id AND l.person_id = p.id
             ORDER BY p.id"
        ))?;
        let mut rows = stmt.query([])?;
        let mut done = Vec::new();
        let mut pending = BTreeMap::new();
        while let Some(r) = rows.next()? {
            let media: MediaId = r.get(1)?;
            let Some(ratio) = r.get::<_, Option<f64>>(3)? else {
                pending.insert(media, r.get(2)?);
                continue;
            };
            let point = |x: usize, y: usize| -> Result<Option<(f64, f64)>, rusqlite::Error> {
                Ok(r.get::<_, Option<f64>>(x)?.zip(r.get::<_, Option<f64>>(y)?))
            };
            let (x, y) = match (point(6, 7)?, point(4, 5)?) {
                (Some(tagged), _) => tagged,
                (None, Some(found)) => found,
                (None, None) if ratio < 1.0 => (0.5, UPPER_THIRD),
                (None, None) => (0.5, 0.5),
            };
            done.push(PortraitFocus {
                person: r.get(0)?,
                media,
                x,
                y,
                ratio,
            });
        }
        Ok(PortraitFocuses {
            done,
            pending: pending
                .into_iter()
                .map(|(media, stamp)| PendingFocus { media, stamp })
                .collect(),
        })
    }

    /// Uloží, co se ve fotkách našlo. Není to úprava rodokmenu (nejde do historie změn);
    /// výsledek pro fotku, která se mezitím změnila nebo zmizela, se zahodí.
    pub fn save_portrait_focuses(&self, found: &[FoundFocus]) -> Result<(), StoreError> {
        // jen urychlení pro příště; do rodokmenu jen pro čtení se nezapisuje
        if self.is_read_only() {
            return Ok(());
        }
        self.write_aside(|conn| {
            conn.execute(
                "DELETE FROM media_focus WHERE media_id NOT IN (SELECT id FROM media)",
                [],
            )?;
            for f in found {
                if !(f.ratio.is_finite() && f.ratio > 0.0) {
                    continue;
                }
                let center = f
                    .center
                    .filter(|(x, y)| x.is_finite() && y.is_finite())
                    .map(|(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
                conn.execute(
                    &format!(
                        "INSERT OR REPLACE INTO media_focus (media_id, stamp, ratio, x, y)
                     SELECT m.id, ?2, ?3, ?4, ?5 FROM media m WHERE m.id = ?1 AND {STAMP} = ?2"
                    ),
                    params![
                        f.media,
                        f.stamp,
                        f.ratio,
                        center.map(|c| c.0),
                        center.map(|c| c.1)
                    ],
                )?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_follows_face() {
        let f = |x, y, ratio| PortraitFocus {
            person: 1,
            media: 1,
            x,
            y,
            ratio,
        };
        // na výšku 1 : 2 v čtverci: obličej ve čtvrtině výšky je přesně u horního okraje
        assert_eq!(f(0.5, 0.25, 0.5).object_position(1.0), "50.0% 0.0%");
        assert_eq!(f(0.5, 0.5, 0.5).object_position(1.0), "50.0% 50.0%");
        // za okraj obrázku výřez nevyjede
        assert_eq!(f(0.5, 0.95, 0.5).object_position(1.0), "50.0% 100.0%");
        // na šířku se posouvá jen vodorovně
        assert_eq!(f(0.625, 0.1, 2.0).object_position(1.0), "75.0% 50.0%");
        assert_eq!(f(0.2, 0.2, 1.0).object_position(1.0), "50.0% 50.0%");
    }
}
