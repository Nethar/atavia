//! Kniha rodu: životopisy osoby a jejích potomků (nebo předků) po generacích v jednom PDF.
//! Potomci mají čísla podle d'Abovilla (1, 1.2, 1.2.3 …), předkové podle Kekuleho
//! (1 osoba, 2 otec, 3 matka, 4–7 prarodiče …); u dětí a rodičů v textu stojí odkaz
//! na jejich číslo, takže se v knize dá listovat po rodech.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{Biography, BiographyOptions};
use crate::calendar::doc::{Block, Column, PdfDocument};
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Nastavení knihy rodu (a PDF životopisu jedné osoby, kde `generations` = 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookOptions {
    /// Název na první straně; prázdný = podle výchozí osoby.
    pub title: String,
    /// Počet generací včetně výchozí osoby (1 = jen ona).
    pub generations: u32,
    /// Předkové místo potomků (vývod předků s čísly podle Kekuleho).
    pub ancestors: bool,
    /// Portrét a další fotografie osob.
    pub photos: bool,
    /// Tabulka časové osy u každé osoby.
    pub timeline: bool,
    /// Každá generace začíná na nové stránce; jinak jdou za sebou jen s nadpisem.
    pub generation_pages: bool,
    /// ID osoby u jména v nadpisu (podle volby seznamu osob v rozhraní).
    pub ids: bool,
    #[serde(flatten)]
    pub biography: BiographyOptions,
}

impl Default for BookOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            generations: 10,
            ancestors: false,
            photos: true,
            timeline: false,
            generation_pages: true,
            ids: false,
            biography: BiographyOptions::default(),
        }
    }
}

/// Nejvýše tolik dalších fotek u jedné osoby (kromě portrétu).
const MAX_PHOTOS: usize = 8;

impl Store {
    /// Osoby knihy po generacích s čísly: potomci podle d'Abovilla, každý jen jednou;
    /// předkové (`ancestors`) podle Kekuleho. Předek, který se ve vývodu opakuje
    /// (sňatek mezi příbuznými), je v seznamu i pod dalším číslem, ale jeho předkové
    /// se už znovu neprocházejí; v knize se pod ním jen odkáže na první výskyt.
    pub fn book_people(
        &self,
        root: PersonId,
        generations: u32,
        ancestors: bool,
    ) -> Result<Vec<Vec<(PersonId, String)>>, StoreError> {
        if ancestors {
            return self.book_ancestors(root, generations);
        }
        let mut seen = HashSet::from([root]);
        let mut levels = vec![vec![(root, "1".to_string())]];
        while (levels.len() as u32) < generations.max(1) {
            let mut next = Vec::new();
            for (id, number) in levels.last().into_iter().flatten() {
                let Some(card) = self.person_card(*id)? else {
                    continue;
                };
                let mut i = 0;
                for u in &card.unions {
                    for c in &u.children {
                        i += 1;
                        if seen.insert(c.id) {
                            next.push((c.id, format!("{number}.{i}")));
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            levels.push(next);
        }
        Ok(levels)
    }

    fn book_ancestors(
        &self,
        root: PersonId,
        generations: u32,
    ) -> Result<Vec<Vec<(PersonId, String)>>, StoreError> {
        // číslo prvního výskytu; čísla v generaci rostou, takže první je nejmenší
        let mut first = HashMap::from([(root, 1u64)]);
        let mut levels: Vec<Vec<(PersonId, u64)>> = vec![vec![(root, 1)]];
        // nejvýše 60 generací: čísla se vejdou do u64
        while (levels.len() as u32) < generations.clamp(1, 60) {
            let mut next = Vec::new();
            for &(id, number) in levels.last().into_iter().flatten() {
                // opakovaný předek: jeho předkové už jsou pod prvním číslem
                if first.get(&id) != Some(&number) {
                    continue;
                }
                let Some(card) = self.person_card(id)? else {
                    continue;
                };
                let (father, mother) = book_parents(&card);
                for (parent, n) in [(father, number * 2), (mother, number * 2 + 1)] {
                    if let Some(p) = parent {
                        first.entry(p).or_insert(n);
                        next.push((p, n));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            levels.push(next);
        }
        Ok(levels
            .into_iter()
            .map(|l| l.into_iter().map(|(p, n)| (p, n.to_string())).collect())
            .collect())
    }

    /// Počet osob v knize rodu (pro okno před vytvořením); opakovaný předek jen jednou.
    pub fn book_count(
        &self,
        root: PersonId,
        generations: u32,
        ancestors: bool,
    ) -> Result<usize, StoreError> {
        Ok(self
            .book_people(root, generations, ancestors)?
            .iter()
            .flatten()
            .map(|(id, _)| *id)
            .collect::<HashSet<_>>()
            .len())
    }

    /// Kniha rodu jako dokument k vytištění (obrázky jsou odkazy `media:ID`).
    pub fn family_book(
        &self,
        root: PersonId,
        options: &BookOptions,
    ) -> Result<Option<PdfDocument>, StoreError> {
        let birth = options.biography.birth_surnames;
        let Some(root_ref) = self.bio_ref(root, birth)? else {
            return Ok(None);
        };
        let levels = self.book_people(root, options.generations, options.ancestors)?;
        let single = levels.iter().map(Vec::len).sum::<usize>() == 1;
        // číslo prvního výskytu osoby (na něj odkazují texty i opakovaný předek)
        let mut refs: HashMap<PersonId, String> = HashMap::new();
        if !single {
            for (id, number) in levels.iter().flatten() {
                refs.entry(*id).or_insert_with(|| number.clone());
            }
        }
        let mut blocks = Vec::new();
        for (g, level) in levels.iter().enumerate() {
            if !single {
                if g > 0 && options.generation_pages {
                    blocks.push(Block::PageBreak);
                }
                blocks.push(Block::Heading {
                    text: tr!("bio.generation", n = g + 1),
                });
            }
            for (id, number) in level {
                if let Some(first) = refs.get(id).filter(|first| *first != number) {
                    let name = self
                        .bio_ref(*id, birth)?
                        .map(|p| super::with_years(&p))
                        .unwrap_or_default();
                    blocks.push(Block::Note {
                        text: tr!("bio.same_as", number = number, name = name, first = first),
                    });
                    blocks.push(Block::Gap);
                    continue;
                }
                let Some(bio) = self.biography_with_refs(*id, &options.biography, &refs)? else {
                    continue;
                };
                let ident = if options.ids {
                    self.person_ident(*id)?
                } else {
                    None
                };
                person_blocks(
                    &bio,
                    (!single).then_some(number.as_str()),
                    ident.as_deref(),
                    options,
                    &mut blocks,
                );
            }
        }
        let title = match options.title.trim() {
            "" if single => super::with_years(&root_ref),
            "" if options.ancestors => tr!("bio.ancestors_title", name = root_ref.name),
            "" => tr!("bio.book_title", name = root_ref.name),
            t => t.to_string(),
        };
        let count = refs.len().max(1);
        let subtitle = if single {
            tr!("bio.biography_subtitle")
        } else {
            tr!("bio.book_subtitle", n = count, generations = levels.len())
        };
        Ok(Some(PdfDocument {
            title,
            subtitle,
            landscape: false,
            blocks,
        }))
    }
}

impl Store {
    /// ID osoby, jak ho ukazuje seznam osob (vlastní, nebo číslo osoby).
    fn person_ident(&self, id: PersonId) -> Result<Option<String>, StoreError> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                "SELECT coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) FROM person WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }
}

/// Rodiče z rodiny, ve které osoba vyrůstala (vlastní rodiče přednostně).
fn book_parents(card: &crate::card::PersonCard) -> (Option<PersonId>, Option<PersonId>) {
    let family = card
        .parents
        .iter()
        .find(|f| f.relation == "birth")
        .or(card.parents.first());
    match family {
        Some(f) => (
            f.father.as_ref().map(|p| p.id),
            f.mother.as_ref().map(|p| p.id),
        ),
        None => (None, None),
    }
}

fn person_blocks(
    bio: &Biography,
    number: Option<&str>,
    ident: Option<&str>,
    options: &BookOptions,
    blocks: &mut Vec<Block>,
) {
    let mut heading = match number {
        Some(n) => format!("{n}  {}", bio.title),
        None => bio.title.clone(),
    };
    if let Some(ident) = ident {
        heading = tr!("bio.with_ident", name = heading, ident = ident);
    }
    if number.is_some() {
        blocks.push(Block::Heading { text: heading });
    }
    if options.photos
        && let Some(p) = bio.portrait
    {
        blocks.push(Block::Photos {
            media: vec![p],
            size: 130.0,
        });
    }
    for p in &bio.paragraphs {
        blocks.push(Block::Text { text: p.clone() });
        blocks.push(Block::Gap);
    }
    if options.photos && !bio.photos.is_empty() {
        blocks.push(Block::Photos {
            media: bio.photos.iter().take(MAX_PHOTOS).copied().collect(),
            size: 110.0,
        });
    }
    if options.timeline && !bio.timeline.is_empty() {
        blocks.push(Block::Table {
            columns: vec![
                Column {
                    title: tr!("bio.col.date"),
                    width: 1.3,
                    right: false,
                },
                Column {
                    title: tr!("bio.col.age"),
                    width: 0.5,
                    right: true,
                },
                Column {
                    title: tr!("bio.col.event"),
                    width: 2.6,
                    right: false,
                },
                Column {
                    title: tr!("bio.col.detail"),
                    width: 2.6,
                    right: false,
                },
            ],
            rows: bio
                .timeline
                .iter()
                .map(|t| {
                    vec![
                        t.date.clone(),
                        t.age.map(|a| a.to_string()).unwrap_or_default(),
                        t.text.clone(),
                        t.detail.clone(),
                    ]
                })
                .collect(),
        });
    }
    if !bio.sources.is_empty() {
        blocks.push(Block::Note {
            text: tr!("bio.sources"),
        });
        for s in &bio.sources {
            let text = if s.url.is_empty() {
                format!("[{}] {}", s.number, s.text)
            } else {
                format!("[{}] {} – {}", s.number, s.text, s.url)
            };
            blocks.push(Block::Note { text });
        }
    }
    blocks.push(Block::Gap);
}
