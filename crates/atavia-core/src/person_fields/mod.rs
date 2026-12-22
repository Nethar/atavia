//! Údaje na kartě osoby: názvy vlastních údajů (v Ancestry 1 tlačítko „Definuj“).

mod custom_move;

pub use custom_move::{CustomTarget, MoveItem, MoveReport, MoveStatus};

use rusqlite::params;

use crate::store::{Store, StoreError};

/// Počet vlastních údajů osoby (`custom1` až `custom5`).
pub const CUSTOM_FIELDS: usize = 5;

/// Pevné pořadí dalších údajů osoby (SQL výraz nad sloupcem `kind`): osobní, vlastní 1–5
/// a nakonec kontakty. Stejné druhy se řadí podle `position`. Totéž pořadí má formulář
/// (`ATTRIBUTE_ORDER` v `app/src/lib/labels.ts`).
pub(crate) const ATTRIBUTE_ORDER: &str = "CASE
    WHEN a.kind = 'citizenship' THEN 0
    WHEN a.kind = 'nationality' THEN 1
    WHEN a.kind = 'religion' THEN 2
    WHEN a.kind LIKE 'custom%' THEN 4
    WHEN a.kind = 'email' THEN 5
    WHEN a.kind = 'phone' THEN 6
    WHEN a.kind = 'web' THEN 7
    WHEN a.kind = 'address' THEN 8
    ELSE 3 END, a.kind, a.position, a.id";

/// Výchozí popisky nepojmenovaných polí z Ancestry 1 („Uživ.def.:“ ve všech jeho jazycích).
/// Rodokmeny převedené dřív je mají uložené jako název; znamenají, že údaj pojmenovaný není.
const LEGACY_DEFAULT_LABELS: [&str; 5] = [
    "uživ.def.",
    "užív. def.",
    "user def.",
    "anwendersdefinition",
    "definicja użytkownika",
];

/// Je název vlastního údaje jen výchozí popisek z Ancestry 1 (tedy údaj bez názvu)?
pub fn is_default_label(label: &str) -> bool {
    let l = label.trim().trim_end_matches(':').trim().to_lowercase();
    LEGACY_DEFAULT_LABELS.contains(&l.as_str())
}

impl Store {
    /// Názvy vlastních údajů 1–5 (prázdný text, pokud údaj pojmenovaný není).
    pub fn custom_labels(&self) -> Result<Vec<String>, StoreError> {
        (1..=CUSTOM_FIELDS)
            .map(|i| {
                self.meta(&format!("custom{i}_label")).map(|l| {
                    let l = l.unwrap_or_default();
                    if is_default_label(&l) {
                        String::new()
                    } else {
                        l
                    }
                })
            })
            .collect()
    }

    /// Pojmenuje vlastní údaj `index` (1–5) v celém rodokmenu; jde vrátit tlačítkem Zpět.
    /// Prázdný název pojmenování zruší.
    pub fn set_custom_label(&mut self, index: usize, label: &str) -> Result<(), StoreError> {
        if !(1..=CUSTOM_FIELDS).contains(&index) {
            return Err(StoreError::Invalid(format!(
                "vlastní údaj {index} neexistuje"
            )));
        }
        let label = label.trim();
        let old = self.custom_labels()?[index - 1].clone();
        if old == label {
            return Ok(());
        }
        let key = format!("custom{index}_label");
        let step = if label.is_empty() {
            format!("Zrušení názvu vlastního údaje {index}")
        } else {
            format!("Název vlastního údaje {index}: {label}")
        };
        self.edit(&step, |conn| {
            if label.is_empty() {
                conn.execute("DELETE FROM meta WHERE key = ?1", [&key])?;
            } else {
                conn.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, label],
                )?;
            }
            Ok(())
        })
    }
}
