//! Podklad webu po uplatnění výběru osob a ochrany soukromí.
//! Stránky pracují jen s těmito očištěnými daty, takže skrytý údaj se nemůže
//! omylem dostat na web.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::calendar::Highlights;
use crate::calendar::highlights::{self, Input, InputEvent, InputFamily, InputPerson};
use crate::card::{CardEvent, MediaInfo, PersonCard, PersonRef};
use crate::date::{GenDate, PartialDate};
use crate::edit::now_iso;
use crate::kin::HomeRelations;
use crate::media::focus::PortraitFocus;
use crate::model::{FamilyId, PersonId, PersonSummary, Sex};
use crate::store::{Store, StoreError};
use crate::web::data::{Dataset, Selection, cmp_cs, surname_of};

use super::SiteOptions;
use super::privacy::{Field, Privacy};
use super::scans::Blocked;
use super::source_list::SourceLists;

pub(crate) type MediaId = i64;

pub(crate) struct Person {
    pub summary: PersonSummary,
    /// Očištěná karta: jen údaje, které smějí na web, a odkazy jen na osoby na webu.
    pub card: PersonCard,
    pub living: bool,
    /// Zapsaná jako žijící a bez úmrtí, i když ji ochrana soukromí po 100 letech bere
    /// jako zesnulou (jen pro věk ve statistice).
    pub recorded_living: bool,
    /// Příjmení pro seznamy (současné, nebo rodné podle nastavení).
    pub list_surname: String,
}

impl Person {
    pub fn id(&self) -> PersonId {
        self.summary.id
    }
    pub fn surname(&self) -> &str {
        &self.list_surname
    }
}

pub(crate) struct Family {
    pub id: FamilyId,
    pub kind: String,
    pub partners: Vec<PersonId>,
    pub children: Vec<PersonId>,
    /// Dvojice (dítě, rodič), kde rodič není vlastní.
    pub not_own: HashSet<(PersonId, PersonId)>,
    pub events: Vec<CardEvent>,
}

pub(crate) struct Media {
    pub info: MediaInfo,
    pub people: Vec<PersonId>,
}

pub(crate) struct Model {
    pub people: Vec<Person>,
    pub index: HashMap<PersonId, usize>,
    pub families: BTreeMap<FamilyId, Family>,
    /// Fotky, dokumenty a soubory, které smějí na web.
    pub media: BTreeMap<MediaId, Media>,
    /// Portréty osob (id média portrétu).
    pub portraits: HashSet<MediaId>,
    /// Kam v portrétu osoby míří výřez.
    pub focuses: HashMap<PersonId, PortraitFocus>,
    /// Přípona souboru každého média na webu (fotky, dokumenty i portréty).
    pub exts: HashMap<MediaId, String>,
    /// Souřadnice míst podle názvu (pro mapu a odkazy do map).
    pub coords: HashMap<String, (f64, f64)>,
    /// Obec místa podle názvu (pro stránku Místa s volbou „jen obce“).
    pub towns: HashMap<String, String>,
    pub today: PartialDate,
    /// Seznamy pramenů (jen když se na web dávají).
    pub sources: SourceLists,
    /// Kalendář roku, žebříčky a krajní místa z údajů, které smějí na web.
    pub highlights: Highlights,
}

impl Model {
    pub fn person(&self, id: PersonId) -> Option<&Person> {
        self.index.get(&id).map(|&i| &self.people[i])
    }

    /// Vztahy k hlavní osobě, je-li na webu. Počítají se jen z osob a svazků na webu, takže
    /// cesta nemůže vést přes nikoho, kdo je z něj vynechaný.
    pub fn home_relations(&self, main: Option<PersonId>) -> Option<HomeRelations> {
        let main = self.person(main?)?.id();
        let sex = self
            .people
            .iter()
            .map(|p| (p.id(), p.summary.sex))
            .collect();
        let families = self
            .families
            .values()
            .map(|f| (f.kind.as_str(), &f.partners[..], &f.children[..]));
        Some(HomeRelations::new(main, sex, families))
    }
}

pub(crate) fn today() -> PartialDate {
    let s = now_iso();
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i32>().ok());
    PartialDate {
        year: n(0, 4).unwrap_or(2000),
        month: n(5, 7).map(|m| m as u8),
        day: n(8, 10).map(|d| d as u8),
    }
}

/// Bod v čase z textu data (u rozmezí začátek).
pub(crate) fn point(text: &str) -> Option<PartialDate> {
    match GenDate::parse_legacy(text)? {
        GenDate::Single { date, .. } => Some(date),
        GenDate::Between { from, .. } => Some(from),
        GenDate::Period { from, .. } => from,
        GenDate::Text(_) => None,
    }
}

/// Přesné datum (s dnem i měsícem, bez upřesnění „asi“ apod.).
pub(crate) fn exact(text: &str) -> Option<PartialDate> {
    match GenDate::parse_legacy(text)? {
        GenDate::Single {
            date,
            qualifier: crate::date::DateQualifier::Exact,
        } if date.day.is_some() && date.month.is_some() => Some(date),
        _ => None,
    }
}

pub(super) fn event_field(kind: &str) -> Field {
    match kind {
        "birth" | "baptism" => Field::Birth,
        "death" | "burial" => Field::Death,
        "residence" => Field::Residence,
        "occupation" => Field::Occupation,
        "education" => Field::Education,
        _ => Field::Notes,
    }
}

fn attribute_field(kind: &str) -> Field {
    match kind {
        "email" | "phone" => Field::Contact,
        "web" => Field::Web,
        "religion" => Field::Religion,
        "nationality" | "citizenship" => Field::Nationality,
        k if k.starts_with("custom") => Field::Custom,
        _ => Field::Notes,
    }
}

pub(super) fn media_field(kind: &str) -> Field {
    match kind {
        "photo" => Field::Photos,
        "document" => Field::Documents,
        _ => Field::Files,
    }
}

fn first_date(events: &[CardEvent], kind: &str) -> Option<String> {
    events
        .iter()
        .filter(|e| e.kind == kind && !e.date.trim().is_empty())
        .max_by_key(|e| e.primary)
        .map(|e| e.date.clone())
}

/// Osoba je označená jako žijící a nemá úmrtí ani pohřeb.
fn recorded_living(s: &PersonSummary, card: &PersonCard) -> bool {
    s.living
        && !card
            .events
            .iter()
            .any(|e| e.kind == "death" || e.kind == "burial")
}

/// Osoba se považuje za žijící podle příznaku; volitelně ne, pokud se narodila před víc než 100 lety.
fn is_living(s: &PersonSummary, card: &PersonCard, options: &SiteOptions, now: i32) -> bool {
    if !recorded_living(s, card) {
        return false;
    }
    if options.assume_dead_after_100
        // u rozmezí a nečitelného roku („19xx“) nejpozdější možný, ať se neukáže někdo žijící
        && let Some((_, latest)) = s.birth.as_deref().and_then(crate::calendar::age::ends)
        && latest.year < now - 100
    {
        return false;
    }
    true
}

/// Podklady společné statistiky z očištěných údajů webu.
fn highlights_input(
    people: &[Person],
    families: &BTreeMap<FamilyId, Family>,
    today: PartialDate,
) -> Input {
    let events = |events: &[CardEvent]| {
        let mut out: Vec<&CardEvent> = events.iter().collect();
        out.sort_by_key(|e| !e.primary);
        out.into_iter()
            .map(|e| InputEvent {
                kind: e.kind.clone(),
                date: GenDate::parse_legacy(&e.date),
                place: e.place.clone(),
                description: e.description.clone(),
            })
            .collect()
    };
    Input {
        today,
        persons: people
            .iter()
            .map(|p| InputPerson {
                id: p.id(),
                name: p.card.person.name.clone(),
                given: p.summary.given.clone(),
                sex: p.summary.sex,
                living: p.recorded_living,
                events: events(&p.card.events),
            })
            .collect(),
        families: families
            .values()
            .map(|f| InputFamily {
                partners: f.partners.clone(),
                children: f.children.clone(),
                not_own: f.not_own.clone(),
                divorced: f.kind == "divorced" || f.events.iter().any(|e| e.kind == "divorce"),
                events: events(&f.events),
            })
            .collect(),
    }
}

impl Model {
    pub fn build(store: &Store, options: &SiteOptions) -> Result<Self, StoreError> {
        let mut data = Dataset::load(store, &options.selection)?;
        let scope = options.scope.people(store, options.main_person)?;
        let in_scope = |id: &PersonId| scope.as_ref().is_none_or(|s| s.contains(id));
        let today = today();
        let privacy: &Privacy = &options.privacy;

        // zápisy z pramenů, které soukromí skrývá u kohokoli v rodokmenu
        let blocked_records = if options.source_scans || options.source_list {
            let everyone;
            let all = if options.selection == Selection::default() {
                &data.people
            } else {
                everyone = Dataset::load(store, &Selection::default())?.people;
                &everyone
            };
            let living: HashMap<PersonId, bool> = all
                .iter()
                .map(|e| {
                    let l = is_living(&e.summary, &e.card, options, today.year);
                    (e.summary.id, l)
                })
                .collect();
            let selected: HashSet<PersonId> = data.people.iter().map(|e| e.summary.id).collect();
            Some(Blocked::find(all, privacy, &living, |id| {
                selected.contains(&id) && in_scope(&id) && !(privacy.omit_living && living[&id])
            }))
        } else {
            None
        };

        // 1. kdo je na webu a kdo žije
        data.people.retain(|e| in_scope(&e.summary.id));
        let mut living: HashMap<PersonId, bool> = HashMap::new();
        let mut raw = Vec::new();
        for e in data.people {
            let l = is_living(&e.summary, &e.card, options, today.year);
            if l && privacy.omit_living {
                continue;
            }
            living.insert(e.summary.id, l);
            raw.push(e);
        }

        // 2. očištění údajů každé osoby
        let mut people: Vec<Person> = raw
            .into_iter()
            .map(|e| {
                let l = living[&e.summary.id];
                // na webu bez žijících se o nikom nepíše, že žije
                let recorded_living =
                    l || (!privacy.omit_living && recorded_living(&e.summary, &e.card));
                let mut card = e.card;
                if let Some(blocked) = &blocked_records {
                    blocked.clean(&mut card);
                }
                let hide = |f: Field| privacy.hides(f, l);
                card.events.retain(|ev| !hide(event_field(&ev.kind)));
                if hide(Field::Notes) {
                    for ev in &mut card.events {
                        ev.details.clear();
                    }
                }
                card.attributes
                    .retain(|a| !a.value.trim().is_empty() && !hide(attribute_field(&a.kind)));
                card.notes.retain(|n| {
                    !n.text.trim().is_empty()
                        && !hide(if n.kind == "registry" {
                            Field::Registry
                        } else {
                            Field::Notes
                        })
                });
                // odškrtnutá část webu znamená, že na něm ty soubory nejsou vůbec
                card.media
                    .retain(|m| options.sections.shows(&m.kind) && !hide(media_field(&m.kind)));
                if hide(Field::Portrait) {
                    card.person.portrait = None;
                }
                card.groups.clear();
                // neznámý otec je citlivý údaj o původu: skryje se s narozením i s poznámkami
                if hide(Field::Birth) || hide(Field::Notes) {
                    card.father_unknown = false;
                }
                // kdy byla osoba vložena, může u malého dítěte prozradit skryté narození
                if hide(Field::Birth) {
                    card.created_at = None;
                    card.changed_at = None;
                }
                card.person.living = l;
                card.person.birth = first_date(&card.events, "birth");
                card.person.death = first_date(&card.events, "death");
                let birth = e.summary.birth_surname.trim();
                let list_surname = if options.birth_surnames && !birth.is_empty() {
                    birth.to_string()
                } else {
                    surname_of(&e.summary).to_string()
                };
                Person {
                    summary: e.summary,
                    card,
                    living: l,
                    recorded_living,
                    list_surname,
                }
            })
            .collect();

        if options.birth_surnames {
            people.sort_by(|a, b| {
                cmp_cs(&a.list_surname, &b.list_surname)
                    .then_with(|| cmp_cs(&a.summary.given, &b.summary.given))
                    .then_with(|| a.summary.birth_sort.cmp(&b.summary.birth_sort))
                    .then_with(|| a.id().cmp(&b.id()))
            });
        }

        // 3. odkazy na příbuzné jen na osoby na webu a s jejich očištěnými údaji
        let refs: HashMap<PersonId, PersonRef> = people
            .iter()
            .map(|p| (p.id(), p.card.person.clone()))
            .collect();
        let fix = |r: &Option<PersonRef>| r.as_ref().and_then(|r| refs.get(&r.id).cloned());
        let fix_all = |v: &mut Vec<PersonRef>| {
            *v = v.iter().filter_map(|r| refs.get(&r.id).cloned()).collect();
        };
        for p in &mut people {
            for f in &mut p.card.parents {
                f.father = fix(&f.father);
                f.mother = fix(&f.mother);
                fix_all(&mut f.siblings);
                fix_all(&mut f.paternal_half_siblings);
                fix_all(&mut f.maternal_half_siblings);
            }
            p.card
                .parents
                .retain(|f| f.father.is_some() || f.mother.is_some());
            for u in &mut p.card.unions {
                u.partner = fix(&u.partner);
                fix_all(&mut u.children);
            }
        }

        // 4. svazky: údaje o sňatku podle soukromí obou partnerů
        let mut families: BTreeMap<FamilyId, Family> = BTreeMap::new();
        for p in &people {
            for u in &p.card.unions {
                let mut partners = vec![p.id()];
                if let Some(q) = &u.partner {
                    partners.push(q.id);
                }
                let family = families.entry(u.family_id).or_insert_with(|| Family {
                    id: u.family_id,
                    kind: u.kind.clone(),
                    partners,
                    children: u.children.iter().map(|c| c.id).collect(),
                    not_own: HashSet::new(),
                    events: u.events.clone(),
                });
                // vztah dětí je na kartě každého z rodičů zvlášť
                family
                    .not_own
                    .extend(u.child_relations.keys().map(|c| (*c, p.id())));
            }
        }
        for f in families.values_mut() {
            let l = f.partners.iter().any(|id| living.get(id) == Some(&true));
            let hide_date = privacy.hides(Field::MarriageDate, l);
            let hide_place = privacy.hides(Field::MarriagePlace, l);
            let hide_notes = privacy.hides(Field::Notes, l);
            for e in &mut f.events {
                if hide_date {
                    e.date.clear();
                }
                if hide_place {
                    e.place.clear();
                }
                if hide_notes {
                    e.details.clear();
                    e.description.clear();
                }
            }
            // partneři svazku se seřadí jako na kartě: nejdřív muž
            f.partners.sort_by_key(|id| {
                people
                    .iter()
                    .find(|p| p.id() == *id)
                    .map(|p| p.summary.sex != Sex::Male)
                    .unwrap_or(true)
            });
        }
        for p in &mut people {
            for u in &mut p.card.unions {
                if let Some(f) = families.get(&u.family_id) {
                    u.events = f.events.clone();
                }
            }
        }

        // 5. média: jen ta, která smějí na web u všech osob, ke kterým patří
        let mut media: BTreeMap<MediaId, Media> = BTreeMap::new();
        let mut blocked: HashSet<MediaId> = HashSet::new();
        for p in &people {
            let kept: HashSet<MediaId> = p.card.media.iter().map(|m| m.id).collect();
            // původní seznam médií osoby (před očištěním) se zjistí z databáze
            for id in store.person_media_ids(p.id())? {
                if !kept.contains(&id) {
                    blocked.insert(id);
                }
            }
            for m in &p.card.media {
                let available = m.has_data
                    || m.linked_path
                        .as_ref()
                        .is_some_and(|l| std::path::Path::new(l).is_file());
                if !available {
                    blocked.insert(m.id);
                }
                media
                    .entry(m.id)
                    .or_insert_with(|| Media {
                        info: m.clone(),
                        people: Vec::new(),
                    })
                    .people
                    .push(p.id());
            }
        }
        for id in &blocked {
            media.remove(id);
        }
        for p in &mut people {
            p.card.media.retain(|m| media.contains_key(&m.id));
        }
        let portraits: HashSet<MediaId> = people
            .iter()
            .filter_map(|p| p.card.person.portrait)
            .collect();
        let mut exts = HashMap::new();
        for id in media.keys().chain(portraits.iter()) {
            exts.insert(*id, store.media_ext(*id)?);
        }

        let index = people
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id(), i))
            .collect();
        let highlights = if options.sections.statistics {
            highlights::compute(
                &highlights_input(&people, &families, today),
                &store.place_index()?,
            )
        } else {
            Highlights::default()
        };
        let sources = if options.source_list {
            SourceLists::collect(store, &people, &families)?
        } else {
            SourceLists::default()
        };
        Ok(Model {
            sources,
            people,
            index,
            families,
            media,
            portraits,
            focuses: store
                .portrait_focuses()?
                .done
                .into_iter()
                .map(|f| (f.person, f))
                .collect(),
            exts,
            coords: store.place_coordinates()?,
            towns: store.place_town_names()?,
            today,
            highlights,
        })
    }
}

impl Store {
    /// Přípona souboru média (podle typu, případně podle odkazovaného souboru).
    pub(crate) fn media_ext(&self, id: MediaId) -> Result<String, StoreError> {
        let (file_type, linked): (String, Option<String>) = self.conn.query_row(
            "SELECT file_type, linked_path FROM media WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let ext = if file_type.trim().is_empty() {
            linked
                .as_deref()
                .and_then(|l| std::path::Path::new(l).extension())
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            file_type
        };
        let ext: String = ext
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(8)
            .collect();
        Ok(match ext.as_str() {
            "" => "bin".into(),
            "jpeg" => "jpg".into(),
            "htm" => "html".into(),
            _ => ext,
        })
    }

    /// Id všech médií připojených k osobě.
    pub(crate) fn person_media_ids(&self, id: PersonId) -> Result<Vec<MediaId>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT media_id FROM media_link WHERE person_id = ?1")?;
        let ids = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }
}
