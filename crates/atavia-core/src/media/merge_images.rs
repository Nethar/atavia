//! Načtení změn z GEDCOM: odebrání snímku od zápisu z pramene a výměna snímku za jiný soubor.
//!
//! Snímek i zápis se poznají jen podle stálého čísla z exportu (`_UID`). Data snímku se smažou,
//! až když ho nepoužívá žádný zápis, osoba ani portrét. Co v rodokmenu není, se přeskočí
//! a vypíše. U snímku, který je jen odkazem na disk, se mění odkaz, soubor na disku zůstane.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::merge::{MergeChoices, TreeData, read_tree, same_media};
use super::merge_notes::MergeChoice;
use super::shrink::{MAX_STEP, remember_original};
use crate::card::MediaId;
use crate::gedcom::uid::{self, UidKind};
use crate::model::PersonId;
use crate::sources::uploads::UNUSED;
use crate::store::{Store, StoreError};

/// Pokyn ze souboru GEDCOM (`0 _REMOVE` s `1 _IMAGE`, nebo `0 _REPLACE`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ImageOrder {
    /// Odebrat snímek od zápisů `from`.
    Remove { image: String, from: Vec<String> },
    /// Vyměnit obsah snímku za médium načteného souboru; `None` = pokyn neuvádí soubor.
    Replace {
        image: String,
        media: Option<MediaId>,
    },
}

const ORDERS: &str = "merge_image_orders";

pub(crate) fn remember_orders(conn: &Connection, list: &[ImageOrder]) -> Result<(), StoreError> {
    if !list.is_empty() {
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [
                ORDERS,
                &serde_json::to_string(list).expect("seznam jde serializovat"),
            ],
        )?;
    }
    Ok(())
}

fn orders(other: &Connection) -> Result<Vec<ImageOrder>, StoreError> {
    let text: Option<String> = other
        .query_row("SELECT value FROM meta WHERE key = ?1", [ORDERS], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

/// Média načteného souboru, která jsou jen náhradou za jiný snímek; sama se nepřidávají.
pub(super) fn replacements(other: &Connection) -> Result<HashSet<MediaId>, StoreError> {
    Ok(orders(other)?
        .into_iter()
        .filter_map(|o| match o {
            ImageOrder::Replace { media, .. } => media,
            ImageOrder::Remove { .. } => None,
        })
        .collect())
}

/// Kde se snímek používá.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageUse {
    pub person: Option<PersonId>,
    /// Jméno osoby nebo partnerů.
    pub name: String,
    /// Událost, kterou zápis dokládá; u osoby obecně, fotky a portrétu jejich název.
    pub what: String,
    /// Kniha a strana; u fotky osoby prázdné.
    pub book: String,
    pub page: String,
    /// Zápis, ke kterému snímek patří (zápis u víc událostí má všude stejné číslo);
    /// `None` = fotka nebo portrét osoby.
    pub record: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageAction {
    Remove,
    Replace,
}

/// Snímek, který se má podle souboru odebrat od zápisu nebo vyměnit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageChange {
    /// Klíč volby: provede se jen s `true`.
    pub key: String,
    pub action: ImageAction,
    pub media: MediaId,
    pub title: String,
    /// Velikost uloženého obrázku v bajtech (u odkazu 0).
    pub size: u64,
    /// Snímek je jen odkazem na soubor na disku.
    pub linked: bool,
    /// Zápis, od kterého se snímek odebere (u víc událostí víc řádků); u výměny všechna použití.
    pub uses: Vec<ImageUse>,
    /// Odebrání: kde jinde se snímek používá.
    pub elsewhere: Vec<ImageUse>,
    /// Výměna: nový obrázek (médium načteného souboru) a jeho velikost.
    pub new_media: Option<MediaId>,
    pub new_size: u64,
    /// Výměna: kolik zápisů přijde o rámeček, protože má nový obrázek jiný poměr stran.
    pub frames_lost: usize,
}

/// Co se podle souboru stane se snímky.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePlan {
    pub changes: Vec<ImageChange>,
    /// Pokyny, které v tomto rodokmenu není na co použít, a proč.
    pub skipped: Vec<String>,
}

/// Co se se snímky při spojení stalo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageReport {
    /// Kolikrát se snímek odebral od zápisu.
    pub removed: usize,
    /// Kolik obrázků se smazalo úplně.
    pub deleted: usize,
    pub replaced: usize,
    /// Kolik vybraných pokynů zbylo na další načtení (najednou jich bylo moc).
    pub left: usize,
}

pub(super) struct Current {
    pub title: String,
    pub size: u64,
    pub linked: bool,
}

pub(super) fn current(conn: &Connection, id: MediaId) -> Result<Current, StoreError> {
    Ok(conn.query_row(
        "SELECT title, ifnull(length(data), 0), data IS NULL FROM media WHERE id = ?1",
        [id],
        |r| {
            Ok(Current {
                title: r.get(0)?,
                size: r.get::<_, i64>(1)? as u64,
                linked: r.get(2)?,
            })
        },
    )?)
}

/// První citace zápisu s číslem z exportu.
fn record(conn: &Connection, tree: u64, uid: &str) -> Result<Option<i64>, StoreError> {
    for (kind, column) in [(UidKind::SharedRecord, "share_id"), (UidKind::Record, "id")] {
        let Some(id) = uid::parse(tree, kind, uid) else {
            continue;
        };
        let citation: Option<i64> = conn
            .query_row(
                &format!("SELECT id FROM citation WHERE {column} = ?1 ORDER BY id LIMIT 1"),
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(citation) = citation {
            return Ok(Some(crate::sources::record::first_of(conn, citation)?));
        }
    }
    Ok(None)
}

/// Všechna použití snímku v rodokmenu.
pub(super) fn uses_of(
    conn: &Connection,
    tree: &TreeData,
    media: MediaId,
) -> Result<Vec<ImageUse>, StoreError> {
    let name = |id: PersonId| {
        tree.persons
            .get(&id)
            .map_or_else(String::new, |p| p.display())
    };
    /// Citace, její událost nebo osoba, kniha a strana.
    type Cited = (i64, Option<i64>, Option<PersonId>, String, String);
    let mut out = Vec::new();
    let cited: Vec<Cited> = conn
        .prepare_cached(
            "SELECT c.id, c.event_id, c.person_id, s.title, c.page
             FROM citation c JOIN source s ON s.id = c.source_id
             WHERE c.media_id = ?1
                OR EXISTS (SELECT 1 FROM citation_image i WHERE i.citation_id = c.id AND i.media_id = ?1)
             ORDER BY c.id",
        )?
        .query_map([media], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    for (citation, event, person, book, page) in cited {
        let (people, what) = match event {
            Some(event) => {
                let (kind, person, family): (String, Option<PersonId>, Option<i64>) = conn
                    .query_row(
                        "SELECT kind, person_id, family_id FROM event WHERE id = ?1",
                        [event],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )?;
                let people = match person {
                    Some(p) => vec![p],
                    None => family
                        .and_then(|f| tree.families.get(&f))
                        .map(|f| f.partners().collect())
                        .unwrap_or_default(),
                };
                (people, crate::i18n::event_label(&kind))
            }
            None => (person.into_iter().collect(), tr!("merge.image.person")),
        };
        out.push(ImageUse {
            person: people.first().copied(),
            name: crate::i18n::join_and(people.into_iter().map(name).collect()),
            what,
            book,
            page,
            record: Some(crate::sources::record::first_of(conn, citation)?),
        });
    }
    for (sql, what) in [
        (
            "SELECT person_id FROM media_link WHERE media_id = ?1 ORDER BY person_id",
            tr!("merge.image.photo"),
        ),
        (
            "SELECT id FROM person WHERE portrait_media_id = ?1 ORDER BY id",
            tr!("merge.portrait"),
        ),
    ] {
        let people: Vec<PersonId> = conn
            .prepare_cached(sql)?
            .query_map([media], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        out.extend(people.into_iter().map(|p| ImageUse {
            person: Some(p),
            name: name(p),
            what: what.clone(),
            book: String::new(),
            page: String::new(),
            record: None,
        }));
    }
    Ok(out)
}

/// Obsah média: uložený, nebo ze souboru na disku.
pub(super) fn content(conn: &Connection, id: MediaId) -> Result<Option<Vec<u8>>, StoreError> {
    let (data, path): (Option<Vec<u8>>, Option<String>) = conn.query_row(
        "SELECT data, linked_path FROM media WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(data
        .or_else(|| std::fs::read(path?).ok())
        .filter(|d| !d.is_empty()))
}

/// Má nový obrázek stejný poměr stran? Rámeček je uložený v poměru k obrázku, takže pak sedí
/// i v jiném rozlišení.
fn same_shape(a: Option<(u32, u32)>, b: Option<(u32, u32)>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let (x, y) = (
        u64::from(a.0) * u64::from(b.1),
        u64::from(b.0) * u64::from(a.1),
    );
    x.abs_diff(y) * 100 <= x.max(y)
}

/// Připraví seznam změn a vypíše, co se přeskočí. Nic nemění.
pub(super) fn plan(
    conn: &Connection,
    other: &Connection,
    tree: &TreeData,
) -> Result<ImagePlan, StoreError> {
    let mut out = ImagePlan::default();
    let number = uid::tree_number(conn)?;
    let mut used: BTreeMap<MediaId, Vec<ImageUse>> = BTreeMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    for order in orders(other)? {
        let (ImageOrder::Remove { image, .. } | ImageOrder::Replace { image, .. }) = &order;
        let Some(media) = uid::find_media(conn, image)? else {
            out.skipped
                .push(tr!("merge.image.unknown", uid = image.as_str()));
            continue;
        };
        let now = current(conn, media)?;
        let title = match now.title.trim() {
            "" => image.clone(),
            t => t.to_string(),
        };
        if let std::collections::btree_map::Entry::Vacant(e) = used.entry(media) {
            e.insert(uses_of(conn, tree, media)?);
        }
        let uses = &used[&media];
        let change = |action, key, uses, elsewhere| ImageChange {
            key,
            action,
            media,
            title: now.title.clone(),
            size: now.size,
            linked: now.linked,
            uses,
            elsewhere,
            new_media: None,
            new_size: 0,
            frames_lost: 0,
        };
        match &order {
            ImageOrder::Remove { from, .. } => {
                if from.is_empty() {
                    out.skipped
                        .push(tr!("merge.image.no_record", title = title.as_str()));
                }
                for uid in from {
                    let found = match number {
                        Some(tree) => record(conn, tree, uid)?,
                        None => None,
                    };
                    let Some(found) = found else {
                        out.skipped.push(tr!(
                            "merge.image.unknown_record",
                            title = title.as_str(),
                            uid = uid.as_str()
                        ));
                        continue;
                    };
                    let (here, elsewhere): (Vec<_>, Vec<_>) =
                        uses.iter().cloned().partition(|u| u.record == Some(found));
                    if here.is_empty() {
                        out.skipped.push(tr!(
                            "merge.image.not_there",
                            title = title.as_str(),
                            uid = uid.as_str()
                        ));
                        continue;
                    }
                    let key = format!("i{media}:remove:{found}");
                    if seen.insert(key.clone()) {
                        out.changes
                            .push(change(ImageAction::Remove, key, here, elsewhere));
                    }
                }
            }
            ImageOrder::Replace { media: new, .. } => {
                let data = match new {
                    Some(new) => content(other, *new)?,
                    None => None,
                };
                let (Some(new), Some(data)) = (*new, data) else {
                    out.skipped
                        .push(tr!("merge.image.no_file", title = title.as_str()));
                    continue;
                };
                if same_media(conn, media, other, new)? {
                    out.skipped
                        .push(tr!("merge.image.same", title = title.as_str()));
                    continue;
                }
                let key = format!("i{media}:replace");
                if !seen.insert(key.clone()) {
                    out.skipped
                        .push(tr!("merge.image.twice", title = title.as_str()));
                    continue;
                }
                let mut change = change(ImageAction::Replace, key, uses.clone(), Vec::new());
                change.new_media = Some(new);
                change.new_size = data.len() as u64;
                if !same_shape(
                    crate::sources::frame::image_size(conn, media)?,
                    super::print::printable_size(&data),
                ) {
                    let framed: Vec<i64> = conn
                        .prepare_cached(
                            "SELECT citation_id FROM citation_image WHERE media_id = ?1 AND frame <> ''",
                        )?
                        .query_map([media], |r| r.get(0))?
                        .collect::<Result<_, _>>()?;
                    let records = framed
                        .into_iter()
                        .map(|c| crate::sources::record::first_of(conn, c))
                        .collect::<Result<HashSet<_>, _>>()?;
                    change.frames_lost = records.len();
                }
                out.changes.push(change);
            }
        }
    }
    Ok(out)
}

/// Změny, které uživatel zaškrtl. Smazaná data zůstávají v paměti kvůli Zpět, proto se jich
/// najednou provede jen omezené množství; `limit` je v bajtech. Vrátí i počet odložených.
pub(super) fn chosen(
    plan: ImagePlan,
    choices: &MergeChoices,
    limit: u64,
) -> (Vec<ImageChange>, usize) {
    let mut bytes = 0;
    let mut counted: HashSet<MediaId> = HashSet::new();
    let (mut take, mut left) = (Vec::new(), 0);
    for change in plan.changes {
        if choices.get(&change.key) != Some(&MergeChoice::Take(true)) {
            continue;
        }
        if bytes >= limit {
            left += 1;
            continue;
        }
        if counted.insert(change.media) {
            bytes += change.size;
        }
        bytes += change.new_size;
        take.push(change);
    }
    (take, left)
}

pub(super) const LIMIT: u64 = MAX_STEP;

/// Vymění obsah vybraných snímků. `embed` = soubory z disku vložit do rodokmenu, `jpeg` vrátí
/// úspornější podobu nového obrázku, pokud ji uživatel chce.
pub(super) fn replace(
    conn: &Connection,
    other: &Connection,
    changes: &[ImageChange],
    embed: bool,
    jpeg: impl Fn(MediaId) -> Result<Option<Vec<u8>>, StoreError>,
) -> Result<usize, StoreError> {
    let mut done = 0;
    for change in changes {
        let Some(new) = change.new_media else {
            continue;
        };
        let (file_type, path): (String, Option<String>) = other.query_row(
            "SELECT file_type, CASE WHEN data IS NULL THEN linked_path END FROM media WHERE id = ?1",
            [new],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        conn.execute(
            "DELETE FROM media_original WHERE media_id = ?1",
            [change.media],
        )?;
        match path.filter(|_| change.linked || !embed) {
            Some(path) => {
                conn.execute(
                    "UPDATE media SET data = NULL, linked_path = ?2, file_type = ?3 WHERE id = ?1",
                    params![change.media, path, file_type],
                )?;
            }
            None => {
                let Some(data) = content(other, new)? else {
                    return Err(StoreError::Invalid(tr!(
                        "merge.image.no_file",
                        title = change.title.as_str()
                    )));
                };
                let small = jpeg(new)?;
                let (file_type, stored) = match &small {
                    Some(jpeg) => ("jpg", jpeg),
                    None => (file_type.as_str(), &data),
                };
                conn.execute(
                    "UPDATE media SET data = ?2, linked_path = NULL, file_type = ?3 WHERE id = ?1",
                    params![change.media, stored, file_type],
                )?;
                if small.is_some() {
                    remember_original(conn, change.media, &data)?;
                }
            }
        }
        if change.frames_lost > 0 {
            conn.execute(
                "UPDATE citation_image SET frame = '' WHERE media_id = ?1",
                [change.media],
            )?;
        }
        touch(conn, &change.uses)?;
        done += 1;
    }
    Ok(done)
}

/// Odebere vybrané snímky od zápisů a smaže ty, které už nikdo nepoužívá. Volá se až po
/// spojení: co soubor k témuž zápisu přidal znovu, zase zmizí, a co přidal jinam, zůstane.
pub(super) fn remove(
    conn: &Connection,
    changes: &[ImageChange],
    report: &mut ImageReport,
) -> Result<(), StoreError> {
    let removals = || changes.iter().filter(|c| c.action == ImageAction::Remove);
    for change in removals() {
        let Some(record) = change.uses.first().and_then(|u| u.record) else {
            continue;
        };
        detach(conn, record, change.media)?;
        touch(conn, &change.uses)?;
        report.removed += 1;
    }
    let media: HashSet<MediaId> = removals().map(|c| c.media).collect();
    report.deleted += drop_unused(conn, &media)?;
    Ok(())
}

/// Odebere snímek od všech citací zápisu.
pub(super) fn detach(conn: &Connection, record: i64, media: MediaId) -> Result<(), StoreError> {
    for citation in crate::sources::record::same_record(conn, record)? {
        conn.execute(
            "DELETE FROM citation_image WHERE citation_id = ?1 AND media_id = ?2",
            [citation, media],
        )?;
        // sloupec pro starší verze drží první snímek zápisu
        conn.execute(
            "UPDATE citation SET media_id = (SELECT media_id FROM citation_image
                 WHERE citation_id = ?1 ORDER BY position LIMIT 1)
             WHERE id = ?1 AND media_id = ?2",
            [citation, media],
        )?;
    }
    Ok(())
}

/// Smaže ty ze snímků, které už nikdo nepoužívá. Vrátí jejich počet.
pub(super) fn drop_unused(
    conn: &Connection,
    media: &HashSet<MediaId>,
) -> Result<usize, StoreError> {
    let mut delete = conn.prepare_cached(&format!(
        "DELETE FROM media WHERE id IN (SELECT m.id FROM media m WHERE m.id = ?1 AND {UNUSED})"
    ))?;
    let mut deleted = 0;
    for id in media {
        deleted += delete.execute([id])?;
    }
    Ok(deleted)
}

/// Osobám, kterých se změna týká, posune datum poslední změny.
pub(super) fn touch(conn: &Connection, uses: &[ImageUse]) -> Result<(), StoreError> {
    let people: HashSet<PersonId> = uses.iter().filter_map(|u| u.person).collect();
    for person in people {
        conn.execute(
            "UPDATE person SET changed_at = ?2 WHERE id = ?1",
            params![person, crate::edit::now_iso()],
        )?;
    }
    Ok(())
}

impl Store {
    /// Které snímky se mají podle souboru `other` odebrat nebo vyměnit a co se přeskočí.
    pub fn merge_images(&self, other: &Store) -> Result<ImagePlan, StoreError> {
        if orders(&other.conn)?.is_empty() {
            return Ok(ImagePlan::default());
        }
        plan(&self.conn, &other.conn, &read_tree(&self.conn)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_ignores_resolution_only() {
        assert!(same_shape(Some((4000, 3000)), Some((2000, 1500))));
        assert!(same_shape(Some((3999, 3000)), Some((1333, 1000))));
        assert!(!same_shape(Some((4000, 3000)), Some((3000, 4000))));
        assert!(!same_shape(Some((4000, 3000)), Some((1534, 368))));
        assert!(!same_shape(None, Some((10, 10))));
    }

    #[test]
    fn too_much_data_is_left_for_the_next_time() {
        let change = |media, size| ImageChange {
            key: format!("i{media}"),
            action: ImageAction::Remove,
            media,
            title: String::new(),
            size,
            linked: false,
            uses: Vec::new(),
            elsewhere: Vec::new(),
            new_media: None,
            new_size: 0,
            frames_lost: 0,
        };
        let plan = ImagePlan {
            changes: vec![change(1, 60), change(2, 60), change(3, 60), change(4, 60)],
            skipped: Vec::new(),
        };
        // nezaškrtnutý se nepočítá ani mezi odložené
        let choices: MergeChoices = [1, 2, 4]
            .map(|m| (format!("i{m}"), MergeChoice::Take(true)))
            .into();
        let (take, left) = chosen(plan, &choices, 100);
        assert_eq!(take.iter().map(|c| c.media).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(left, 1);
    }
}
