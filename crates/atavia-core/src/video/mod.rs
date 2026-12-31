//! Podklady pro krátké video z rodokmenu (sociální sítě): předkové vybrané osoby
//! po generacích, události jejího života, místa rodu se souřadnicemi a pár čísel
//! o celém rodokmenu. Video samo kreslí rozhraní; jádro jen vybere data a uplatní
//! soukromí žijících osob, protože video se sdílí mimo rodinu.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::calendar::Ymd;
use crate::card::{MediaId, PersonCard, PersonRef};
use crate::date::{GenDate, PartialDate, unclear};
use crate::kin::{Link, link_label};
use crate::model::{NameKind, PersonId, Sex};
use crate::store::{Store, StoreError};

#[cfg(test)]
mod tests;

/// Nejvíc generací předků ve videu; vzdálené generace jsou už jen tečky bez jmen.
pub const MAX_GENERATIONS: u32 = 12;

/// Jak ukázat žijící osoby.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LivingMode {
    /// Úplně vynechat (ve stromu zůstane jen prázdné místo).
    Hide,
    /// Jen křestní jméno, bez dat a míst.
    #[default]
    FirstName,
    /// Vše jako u zemřelých.
    Show,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoOptions {
    /// Počet generací předků nebo potomků (rodiče či děti = 1).
    pub generations: u32,
    pub living: LivingMode,
    /// Rodokmen roste k potomkům (děti, vnoučata …) místo k předkům.
    pub descendants: bool,
}

impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            generations: 5,
            living: LivingMode::FirstName,
            descendants: false,
        }
    }
}

/// Osoba ve videu (u skrytých žijících bez dat).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VideoPerson {
    pub id: PersonId,
    pub name: String,
    pub sex: Sex,
    pub birth: Option<i32>,
    pub death: Option<i32>,
    /// Žijící osoba, jejíž údaje jsou skryté.
    pub hidden: bool,
    pub portrait: Option<MediaId>,
}

/// Událost na časové ose života.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LifeItem {
    pub year: i32,
    /// Druh události („birth“, „marriage“ …), u příbuzných „child“ nebo „relative“.
    pub kind: String,
    pub text: String,
    pub detail: String,
}

/// Fotka osoby s rokem, kdy ji ukázat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LifePhoto {
    pub id: MediaId,
    pub year: Option<i32>,
    /// Název fotky (pro výběr fotek v okně).
    pub title: String,
}

/// Zastávka rodu na mapě: kdo, kdy a kde, a odkud přišel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JourneyStop {
    pub year: i32,
    pub person: PersonId,
    pub name: String,
    pub kind: String,
    pub place: String,
    pub lat: f64,
    pub lon: f64,
    /// Index předchozí zastávky, odkud vede oblouk (stejná osoba, nebo rodič).
    pub from: Option<usize>,
}

/// Osoba s číslem pro karty „rodina v číslech“.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedNumber {
    pub name: String,
    pub value: i64,
}

/// Čísla o celém rodokmenu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeFacts {
    pub people: usize,
    pub generations: usize,
    pub families: usize,
    pub places: usize,
    pub surnames: usize,
    /// Nejdřív narozená osoba a rok narození.
    pub earliest: Option<NamedNumber>,
    /// Nejčastější mužské a ženské jméno s počtem.
    pub male_name: Option<NamedNumber>,
    pub female_name: Option<NamedNumber>,
    /// Nejdelší život (zemřelí) v celých letech.
    pub longest: Option<NamedNumber>,
    /// Nejvíc dětí v jednom svazku nebo u jedné osoby.
    pub most_children: Option<NamedNumber>,
}

/// Potomek ve videu a jeho rodič v předchozí generaci.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VideoDescendant {
    pub person: VideoPerson,
    /// Pořadí rodiče v předchozí generaci (u dětí osoby 0 = osoba sama).
    pub parent: usize,
}

/// Nejvýš tolik potomků se do videu vejde (jinak by byly jen nečitelné tečky).
const MAX_DESCENDANTS: usize = 3000;

/// Vše, z čeho rozhraní poskládá video.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VideoData {
    pub person: VideoPerson,
    /// Předkové po generacích; generace `k` má `2^k` míst (otec na sudém, matka na lichém).
    pub ancestors: Vec<Vec<Option<VideoPerson>>>,
    /// Kolik předků je ve stromu celkem (bez osoby samé).
    pub ancestor_count: usize,
    /// Potomci po generacích (jen s volbou `descendants`); děti jednoho rodiče jdou za sebou.
    pub descendants: Vec<Vec<VideoDescendant>>,
    pub descendant_count: usize,
    pub life: Vec<LifeItem>,
    pub photos: Vec<LifePhoto>,
    pub journey: Vec<JourneyStop>,
    /// Kolik míst událostí předků na cestě rodu nemá souřadnice (na mapě chybí).
    pub journey_missing: usize,
    pub facts: TreeFacts,
}

/// První křestní jméno osoby (u žijících místo celého jména).
fn first_name(s: &Store, id: PersonId) -> Result<String, StoreError> {
    Ok(s.person(id)?
        .and_then(|p| {
            let n = p
                .names
                .iter()
                .find(|n| n.kind == NameKind::Primary)
                .or(p.names.first())?;
            Some(n.given.split_whitespace().next()?.to_string())
        })
        .unwrap_or_default())
}

fn year(text: Option<&str>) -> Option<i32> {
    let text = text?;
    // „19xx“ není rok, který by šel ukázat
    if unclear::year_text(text).is_some() {
        return None;
    }
    match GenDate::parse_legacy(text)? {
        GenDate::Single { date, .. } => Some(date.year),
        GenDate::Between { from, .. } => Some(from.year),
        GenDate::Period { from, to } => from.or(to).map(|d: PartialDate| d.year),
        GenDate::Text(_) => None,
    }
}

/// Rok z volného textu („1925“, „asi 1925“, „1925–1930“): první tří- až čtyřmístné číslo.
fn loose_year(text: &str) -> Option<i32> {
    if unclear::year_text(text).is_some() {
        return None;
    }
    year(Some(text)).or_else(|| {
        text.split(|c: char| !c.is_ascii_digit())
            .find(|s| matches!(s.len(), 3 | 4))
            .and_then(|s| s.parse().ok())
    })
}

impl Store {
    /// Podklady videa pro osobu `id`; `None`, když osoba neexistuje.
    pub fn video_data(
        &self,
        id: PersonId,
        options: &VideoOptions,
        today: Ymd,
    ) -> Result<Option<VideoData>, StoreError> {
        let Some(card) = self.person_card(id)? else {
            return Ok(None);
        };
        let mode = options.living;
        let video_person = |s: &Store, p: &PersonRef| -> Result<Option<VideoPerson>, StoreError> {
            let hidden = p.living && mode != LivingMode::Show;
            if hidden && mode == LivingMode::Hide {
                return Ok(None);
            }
            Ok(Some(VideoPerson {
                id: p.id,
                name: if hidden {
                    first_name(s, p.id)?
                } else {
                    p.name.clone()
                },
                sex: p.sex,
                birth: if hidden {
                    None
                } else {
                    year(p.birth.as_deref())
                },
                death: if hidden {
                    None
                } else {
                    year(p.death.as_deref())
                },
                hidden,
                portrait: if hidden { None } else { p.portrait },
            }))
        };

        // Osoba sama se ukáže vždy, i žijící (aspoň křestním jménem).
        let person = match video_person(self, &card.person)? {
            Some(p) => p,
            None => VideoPerson {
                id,
                name: first_name(self, id)?,
                sex: card.person.sex,
                birth: None,
                death: None,
                hidden: true,
                portrait: None,
            },
        };

        // ── předkové po generacích ──
        let generations = options.generations.clamp(1, MAX_GENERATIONS) as usize;
        let mut ancestors: Vec<Vec<Option<VideoPerson>>> = Vec::new();
        let mut cards: Vec<Option<PersonCard>> = vec![Some(card.clone())];
        let mut all_ids: Vec<PersonId> = vec![id];
        let mut parents_of: HashMap<PersonId, [Option<PersonId>; 2]> = HashMap::new();
        for _ in 0..generations {
            let mut row = Vec::with_capacity(cards.len() * 2);
            let mut next = Vec::with_capacity(cards.len() * 2);
            for c in &cards {
                let pf = c.as_ref().and_then(|c| c.parents.first());
                let pair = [
                    pf.and_then(|f| f.father.clone()),
                    pf.and_then(|f| f.mother.clone()),
                ];
                if let Some(c) = c {
                    parents_of.insert(
                        c.person.id,
                        [
                            pair[0].as_ref().map(|p| p.id),
                            pair[1].as_ref().map(|p| p.id),
                        ],
                    );
                }
                for p in pair {
                    match p {
                        Some(p) => {
                            all_ids.push(p.id);
                            row.push(video_person(self, &p)?);
                            next.push(self.person_card(p.id)?);
                        }
                        None => {
                            row.push(None);
                            next.push(None);
                        }
                    }
                }
            }
            if row.iter().all(Option::is_none) {
                break;
            }
            ancestors.push(row);
            cards = next;
        }
        let ancestor_count = ancestors.iter().flatten().flatten().count();

        // ── potomci po generacích ──
        let mut descendants: Vec<Vec<VideoDescendant>> = Vec::new();
        if options.descendants {
            let mut seen: std::collections::HashSet<PersonId> =
                std::collections::HashSet::from([id]);
            let mut parents: Vec<PersonCard> = vec![card.clone()];
            let mut total = 0;
            for _ in 0..generations {
                let mut row = Vec::new();
                let mut next = Vec::new();
                for (j, c) in parents.iter().enumerate() {
                    for child in c.unions.iter().flat_map(|u| &u.children) {
                        if total >= MAX_DESCENDANTS || !seen.insert(child.id) {
                            continue;
                        }
                        // skrytý žijící potomek se ve videu nekreslí, ani jeho potomci
                        let Some(person) = video_person(self, child)? else {
                            continue;
                        };
                        let Some(card) = self.person_card(child.id)? else {
                            continue;
                        };
                        total += 1;
                        row.push(VideoDescendant { person, parent: j });
                        next.push(card);
                    }
                }
                if row.is_empty() {
                    break;
                }
                descendants.push(row);
                parents = next;
            }
        }
        let descendant_count = descendants.iter().map(Vec::len).sum();

        // ── život osoby ──
        let mut life = Vec::new();
        let mut photos = Vec::new();
        if !person.hidden {
            life = self.life_items(&card, mode)?;
            for m in &card.media {
                if m.kind == "photo" && m.has_data && Some(m.id) != card.person.portrait {
                    photos.push(LifePhoto {
                        id: m.id,
                        year: loose_year(&m.year),
                        title: m.title.trim().to_string(),
                    });
                }
            }
        }

        // ── cesta rodu po mapě ──
        let shown: Vec<PersonId> = std::iter::once(&person)
            .chain(ancestors.iter().flatten().flatten())
            .filter(|p| !p.hidden)
            .map(|p| p.id)
            .collect();
        let (journey, journey_missing) = self.journey(&shown, &parents_of)?;

        let facts = self.tree_facts(today, mode)?;
        Ok(Some(VideoData {
            person,
            ancestors,
            ancestor_count,
            descendants,
            descendant_count,
            life,
            photos,
            journey,
            journey_missing,
            facts,
        }))
    }

    fn life_items(&self, card: &PersonCard, mode: LivingMode) -> Result<Vec<LifeItem>, StoreError> {
        let hide = |p: &PersonRef| p.living && mode != LivingMode::Show;
        let birth = card
            .events
            .iter()
            .find(|e| e.kind == "birth" || e.kind == "baptism")
            .and_then(|e| year(Some(&e.date)));
        let death = card
            .events
            .iter()
            .find(|e| e.kind == "death" || e.kind == "burial")
            .and_then(|e| year(Some(&e.date)));
        let mut items: Vec<(i32, u8, LifeItem)> = Vec::new();
        let mut push = |y: i32, order: u8, kind: &str, text: String, detail: String| {
            items.push((
                y,
                order,
                LifeItem {
                    year: y,
                    kind: kind.to_string(),
                    text,
                    detail,
                },
            ));
        };
        for e in &card.events {
            if let Some(y) = year(Some(&e.date)) {
                let (head, note) = crate::event_note::split(&e.kind, &e.description);
                let what = if head.is_empty() { note } else { head };
                let detail = [what, e.place.trim()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                let order = match e.kind.as_str() {
                    "birth" => 0,
                    "death" | "burial" | "cremation" => 3,
                    _ => 1,
                };
                push(y, order, &e.kind, crate::i18n::event_label(&e.kind), detail);
            }
        }
        for u in &card.unions {
            let partner = match &u.partner {
                Some(p) if hide(p) => self
                    .person(p.id)?
                    .map(|x| x.names.first().map(|n| n.given.clone()).unwrap_or_default())
                    .unwrap_or_default(),
                Some(p) => p.name.clone(),
                None => String::new(),
            };
            for e in &u.events {
                if let Some(y) = year(Some(&e.date)) {
                    let detail = [partner.as_str(), e.place.trim()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    push(y, 1, &e.kind, crate::i18n::event_label(&e.kind), detail);
                }
            }
            for c in &u.children {
                if hide(c) {
                    continue;
                }
                // děti narozené po smrti osoby (u otce nejvýš rok po ní) jsou spíš chyba dat
                if let Some(y) = year(c.birth.as_deref())
                    && death.is_none_or(|d| y <= d + 1)
                {
                    let rel = link_label(Link::Child(c.sex));
                    let text = trs!("bio.tl.born", Some(c.sex), relation = rel, name = c.name);
                    push(y, 2, "child", text, String::new());
                }
            }
        }
        // úmrtí blízkých za života osoby
        let mut relatives: Vec<(String, &PersonRef)> = Vec::new();
        if let Some(pf) = card.parents.first() {
            for p in [&pf.father, &pf.mother].into_iter().flatten() {
                relatives.push((link_label(Link::Parent(p.sex)), p));
            }
        }
        for u in &card.unions {
            if let Some(p) = &u.partner {
                relatives.push((link_label(Link::Partner(&u.kind, p.sex)), p));
            }
            for c in &u.children {
                relatives.push((link_label(Link::Child(c.sex)), c));
            }
        }
        for (rel, p) in relatives {
            if hide(p) {
                continue;
            }
            let Some(y) = year(p.death.as_deref()) else {
                continue;
            };
            if birth.is_some_and(|b| y < b) || death.is_some_and(|d| y > d) {
                continue;
            }
            let text = trs!("bio.tl.died", Some(p.sex), relation = rel, name = p.name);
            push(y, 2, "relative", text, String::new());
        }
        items.sort_by_key(|(y, o, _)| (*y, *o));
        Ok(items.into_iter().map(|(_, _, i)| i).collect())
    }

    fn journey(
        &self,
        persons: &[PersonId],
        parents_of: &HashMap<PersonId, [Option<PersonId>; 2]>,
    ) -> Result<(Vec<JourneyStop>, usize), StoreError> {
        let map = self.map_data(Some(persons), None)?;
        let mut stops: Vec<JourneyStop> = Vec::new();
        for place in &map.places {
            for e in &place.events {
                let Some(y) = e.year else { continue };
                stops.push(JourneyStop {
                    year: y as i32,
                    person: e.person,
                    name: e.name.clone(),
                    kind: e.kind.clone(),
                    place: place.name.clone(),
                    lat: place.lat,
                    lon: place.lon,
                    from: None,
                });
            }
        }
        let rank = |k: &str| match k {
            "birth" | "baptism" => 0,
            "death" | "burial" | "cremation" => 2,
            _ => 1,
        };
        stops.sort_by(|a, b| {
            (a.year, rank(&a.kind), a.person, &a.place).cmp(&(
                b.year,
                rank(&b.kind),
                b.person,
                &b.place,
            ))
        });
        // stejná osoba na stejném místě ve stejném roce jen jednou (narození + křest),
        // svatba obou partnerů také
        stops.dedup_by(|b, a| {
            a.place == b.place && a.year == b.year && (a.person == b.person || a.kind == b.kind)
        });
        // odkud: předchozí místo téže osoby, u první zastávky poslední místo rodiče
        let mut last: HashMap<PersonId, usize> = HashMap::new();
        for i in 0..stops.len() {
            let p = stops[i].person;
            let from = last.get(&p).copied().or_else(|| {
                parents_of
                    .get(&p)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter_map(|parent| last.get(parent).copied())
                    .max()
            });
            stops[i].from =
                from.filter(|&f| (stops[f].lat, stops[f].lon) != (stops[i].lat, stops[i].lon));
            last.insert(p, i);
        }
        Ok((stops, map.missing.len()))
    }

    fn tree_facts(&self, today: Ymd, mode: LivingMode) -> Result<TreeFacts, StoreError> {
        let stats = self.tree_statistics(today)?;
        let shown = |s: &Store, id: PersonId, name: &str| -> Result<Option<String>, StoreError> {
            let living = s.person_ref(id)?.is_some_and(|p| p.living);
            Ok((!living || mode == LivingMode::Show).then(|| name.to_string()))
        };
        let earliest = match &stats.earliest_birth {
            Some(pa) => match (
                shown(self, pa.person.id, &pa.person.name)?,
                self.person_ref(pa.person.id)?,
            ) {
                (Some(name), Some(r)) => year(r.birth.as_deref()).map(|y| NamedNumber {
                    name,
                    value: y as i64,
                }),
                _ => None,
            },
            None => None,
        };
        let common = |i: usize| {
            stats.groups.get(i).and_then(|g| {
                g.common_names.first().map(|n| NamedNumber {
                    name: n.clone(),
                    value: g.common_name_count as i64,
                })
            })
        };
        let longest = match stats.groups.get(2).and_then(|g| g.oldest_deceased.as_ref()) {
            Some(pa) => shown(self, pa.person.id, &pa.person.name)?.map(|name| NamedNumber {
                name,
                value: pa.years.round() as i64,
            }),
            None => None,
        };
        let surnames: BTreeSet<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT DISTINCT surname FROM person_name WHERE trim(surname) <> ''")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.filter_map(Result::ok)
                .map(|s| s.trim().to_lowercase())
                .collect()
        };
        let most_children: Option<NamedNumber> = self
            .conn
            .query_row(
                "SELECT COUNT(*) AS n FROM family_child GROUP BY family_id ORDER BY n DESC LIMIT 1",
                [],
                |r| r.get::<_, i64>(0),
            )
            .ok()
            .filter(|n| *n >= 3)
            .map(|n| NamedNumber {
                name: String::new(),
                value: n,
            });
        Ok(TreeFacts {
            people: stats.people,
            generations: stats.generations,
            families: stats.families,
            places: stats.places,
            surnames: surnames.len(),
            earliest,
            male_name: common(0),
            female_name: common(1),
            longest,
            most_children,
        })
    }
}
