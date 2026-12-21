//! Příbuzní a příbuzenské vztahy: seznamy příbuzných osoby (bratři, tety,
//! bratranci, švagři…) a pojmenování vztahu mezi dvěma osobami s cestou
//! přes rodokmen.

use std::collections::{BTreeSet, HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::model::{PersonId, Sex, UnionKind};
use crate::store::{Store, StoreError};

pub use parents::ParentsKinship;

/// Druh příbuzných (nabídka Příbuzní z Ancestry 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kin {
    Parents,
    Partners,
    Brothers,
    Sisters,
    Siblings,
    Sons,
    Daughters,
    Children,
    Grandsons,
    Granddaughters,
    Grandchildren,
    Grandfathers,
    Grandmothers,
    Grandparents,
    Uncles,
    Aunts,
    UnclesAndAunts,
    MaleCousins,
    FemaleCousins,
    Cousins,
    Nephews,
    Nieces,
    NephewsAndNieces,
    SonsInLaw,
    DaughtersInLaw,
    ParentsInLaw,
    BrothersInLaw,
    SistersInLaw,
    Ancestors,
    Descendants,
}

/// Krok na cestě mezi dvěma osobami: osoba a čím je předchozí osobě.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathStep {
    pub person: PersonRef,
    /// Vztah k předchozí osobě na cestě („otec“, „dcera“, „manželka“); u první prázdný.
    pub link: String,
    /// Druh kroku nezávislý na jazyce: `parent` (o generaci výš), `child`, `partner`; u první prázdný.
    pub edge: String,
}

/// Vztah osoby `to` k osobě `from`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Relationship {
    /// Pojmenování, čím je `to` osobě `from` („bratranec z otcovy strany“).
    pub name: String,
    /// Pokrevní příbuzenství (jinak přes partnerství).
    pub blood: bool,
    /// Cesta od `from` k `to` (nejkratší).
    pub path: Vec<PathStep>,
    /// Nejbližší společní předci (u pokrevních příbuzných).
    pub common_ancestors: Vec<PersonRef>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Edge {
    Parent,
    Child,
    Partner,
}

/// Rodokmen v paměti: rodiče, děti a partneři každé osoby.
struct Graph {
    sex: HashMap<PersonId, Sex>,
    parents: HashMap<PersonId, Vec<PersonId>>,
    children: HashMap<PersonId, Vec<PersonId>>,
    /// Partner a druh svazku („married“, „divorced“, „partners“).
    partners: HashMap<PersonId, Vec<(PersonId, String)>>,
}

impl Graph {
    fn load(store: &Store) -> Result<Self, StoreError> {
        let conn = &store.conn;
        let mut sex = HashMap::new();
        let mut stmt = conn.prepare("SELECT id, sex FROM person")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, s) = row?;
            sex.insert(id, Sex::from_code(&s));
        }
        let mut g = Graph {
            sex,
            parents: HashMap::new(),
            children: HashMap::new(),
            partners: HashMap::new(),
        };
        let mut families: HashMap<i64, (Option<PersonId>, Option<PersonId>)> = HashMap::new();
        let mut stmt = conn.prepare("SELECT id, kind, partner1, partner2 FROM family")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<PersonId>>(2)?,
                r.get::<_, Option<PersonId>>(3)?,
            ))
        })? {
            let (id, kind, p1, p2) = row?;
            families.insert(id, (p1, p2));
            if let (Some(a), Some(b)) = (p1, p2) {
                g.partners.entry(a).or_default().push((b, kind.clone()));
                g.partners.entry(b).or_default().push((a, kind));
            }
        }
        let mut stmt = conn.prepare(
            "SELECT family_id, person_id FROM family_child ORDER BY family_id, position, person_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, PersonId>(1)?)))? {
            let (family, child) = row?;
            let Some(&(p1, p2)) = families.get(&family) else {
                continue;
            };
            for p in [p1, p2].into_iter().flatten() {
                let ps = g.parents.entry(child).or_default();
                if !ps.contains(&p) {
                    ps.push(p);
                }
                let cs = g.children.entry(p).or_default();
                if !cs.contains(&child) {
                    cs.push(child);
                }
            }
        }
        Ok(g)
    }

    fn sex(&self, id: PersonId) -> Sex {
        self.sex.get(&id).copied().unwrap_or(Sex::Unknown)
    }
    fn parents(&self, id: PersonId) -> &[PersonId] {
        self.parents.get(&id).map_or(&[], |v| v.as_slice())
    }
    fn children(&self, id: PersonId) -> &[PersonId] {
        self.children.get(&id).map_or(&[], |v| v.as_slice())
    }
    fn partners(&self, id: PersonId) -> impl Iterator<Item = PersonId> + '_ {
        self.partners
            .get(&id)
            .into_iter()
            .flatten()
            .map(|(p, _)| *p)
    }
    /// Manželé a manželky (bez rozvedených a bez druhů a družek).
    fn spouses(&self, id: PersonId) -> impl Iterator<Item = PersonId> + '_ {
        self.partners
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|(_, kind)| kind == UnionKind::Married.code())
            .map(|(p, _)| *p)
    }
    /// Osoby a za nimi jejich manželé a manželky.
    fn with_spouses(&self, ids: Vec<PersonId>) -> Vec<PersonId> {
        let spouses: Vec<PersonId> = ids.iter().flat_map(|&i| self.spouses(i)).collect();
        ids.into_iter().chain(spouses).collect()
    }
    fn union_kind(&self, a: PersonId, b: PersonId) -> &str {
        self.partners
            .get(&a)
            .and_then(|v| v.iter().find(|(p, _)| *p == b))
            .map_or("partners", |(_, k)| k.as_str())
    }

    fn siblings(&self, id: PersonId) -> Vec<PersonId> {
        let mut out = Vec::new();
        for &p in self.parents(id) {
            for &c in self.children(p) {
                if c != id && !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        out
    }

    /// Sourozenci rodičů (pokrevní strýcové a tety).
    fn parents_siblings(&self, id: PersonId) -> Vec<PersonId> {
        self.parents(id)
            .iter()
            .flat_map(|&p| self.siblings(p))
            .collect()
    }

    /// Osoby o `n` generací výš (rodiče = 1).
    fn up(&self, id: PersonId, n: u32) -> Vec<PersonId> {
        let mut level = vec![id];
        for _ in 0..n {
            let mut next = Vec::new();
            for p in level {
                for &q in self.parents(p) {
                    if !next.contains(&q) {
                        next.push(q);
                    }
                }
            }
            level = next;
        }
        level
    }

    /// Osoby o `n` generací níž (děti = 1).
    fn down(&self, id: PersonId, n: u32) -> Vec<PersonId> {
        let mut level = vec![id];
        for _ in 0..n {
            let mut next = Vec::new();
            for p in level {
                for &q in self.children(p) {
                    if !next.contains(&q) {
                        next.push(q);
                    }
                }
            }
            level = next;
        }
        level
    }

    /// Všichni předci s počtem generací (nejbližší cesta), bez cyklů.
    fn ancestors(&self, id: PersonId) -> HashMap<PersonId, u32> {
        let mut depth = HashMap::from([(id, 0)]);
        let mut queue = VecDeque::from([id]);
        while let Some(p) = queue.pop_front() {
            let d = depth[&p];
            for &q in self.parents(p) {
                if let std::collections::hash_map::Entry::Vacant(e) = depth.entry(q) {
                    e.insert(d + 1);
                    queue.push_back(q);
                }
            }
        }
        depth
    }

    fn descendants(&self, id: PersonId) -> Vec<PersonId> {
        let mut seen = BTreeSet::from([id]);
        let mut out = Vec::new();
        let mut queue = VecDeque::from([id]);
        while let Some(p) = queue.pop_front() {
            for &c in self.children(p) {
                if seen.insert(c) {
                    out.push(c);
                    queue.push_back(c);
                }
            }
        }
        out
    }

    fn of_sex(&self, ids: Vec<PersonId>, sex: Sex) -> Vec<PersonId> {
        ids.into_iter().filter(|&i| self.sex(i) == sex).collect()
    }

    fn kin(&self, id: PersonId, kind: Kin) -> Vec<PersonId> {
        use Kin::*;
        let m = Sex::Male;
        let f = Sex::Female;
        let uniq = |v: Vec<PersonId>| -> Vec<PersonId> {
            let mut seen = BTreeSet::new();
            v.into_iter()
                .filter(|&x| x != id && seen.insert(x))
                .collect()
        };
        match kind {
            Parents => self.parents(id).to_vec(),
            Partners => uniq(self.partners(id).collect()),
            Brothers => self.of_sex(self.siblings(id), m),
            Sisters => self.of_sex(self.siblings(id), f),
            Siblings => self.siblings(id),
            Sons => self.of_sex(self.children(id).to_vec(), m),
            Daughters => self.of_sex(self.children(id).to_vec(), f),
            Children => self.children(id).to_vec(),
            Grandsons => self.of_sex(self.down(id, 2), m),
            Granddaughters => self.of_sex(self.down(id, 2), f),
            Grandchildren => self.down(id, 2),
            Grandfathers => self.of_sex(self.up(id, 2), m),
            Grandmothers => self.of_sex(self.up(id, 2), f),
            Grandparents => self.up(id, 2),
            // sourozenci rodičů a jejich manželé a manželky; rodič sám strýcem ani tetou není,
            // ani když si vzal sourozence druhého rodiče
            UnclesAndAunts => uniq(
                self.with_spouses(self.parents_siblings(id))
                    .into_iter()
                    .filter(|u| !self.parents(id).contains(u))
                    .collect(),
            ),
            Uncles => self.of_sex(self.kin(id, UnclesAndAunts), m),
            Aunts => self.of_sex(self.kin(id, UnclesAndAunts), f),
            // jen děti pokrevních strýců a tet, ne děti přiženěných z jiných svazků
            Cousins => uniq(
                self.parents_siblings(id)
                    .into_iter()
                    .flat_map(|u| self.children(u).to_vec())
                    .filter(|c| !self.siblings(id).contains(c))
                    .collect(),
            ),
            MaleCousins => self.of_sex(self.kin(id, Cousins), m),
            FemaleCousins => self.of_sex(self.kin(id, Cousins), f),
            // děti vlastních sourozenců a sourozenců manžela nebo manželky
            NephewsAndNieces => uniq(
                self.siblings(id)
                    .into_iter()
                    .chain(self.spouses(id).flat_map(|p| self.siblings(p)))
                    .flat_map(|s| self.children(s).to_vec())
                    .filter(|c| !self.children(id).contains(c))
                    .collect(),
            ),
            Nephews => self.of_sex(self.kin(id, NephewsAndNieces), m),
            Nieces => self.of_sex(self.kin(id, NephewsAndNieces), f),
            SonsInLaw => self.of_sex(
                uniq(
                    self.children(id)
                        .iter()
                        .flat_map(|&c| self.partners(c).collect::<Vec<_>>())
                        .collect(),
                ),
                m,
            ),
            DaughtersInLaw => self.of_sex(
                uniq(
                    self.children(id)
                        .iter()
                        .flat_map(|&c| self.partners(c).collect::<Vec<_>>())
                        .collect(),
                ),
                f,
            ),
            ParentsInLaw => uniq(
                self.partners(id)
                    .flat_map(|p| self.parents(p).to_vec())
                    .collect(),
            ),
            BrothersInLaw | SistersInLaw => {
                let sex = if kind == BrothersInLaw { m } else { f };
                // sourozenci manžela nebo manželky se svými protějšky a protějšky vlastních sourozenců
                let mut v =
                    self.with_spouses(self.spouses(id).flat_map(|p| self.siblings(p)).collect());
                v.extend(self.siblings(id).into_iter().flat_map(|s| self.spouses(s)));
                self.of_sex(uniq(v), sex)
            }
            Ancestors => {
                let mut a: Vec<(PersonId, u32)> = self
                    .ancestors(id)
                    .into_iter()
                    .filter(|&(p, _)| p != id)
                    .collect();
                a.sort_by_key(|&(p, d)| (d, p));
                a.into_iter().map(|(p, _)| p).collect()
            }
            Descendants => self.descendants(id),
        }
    }

    /// Nejkratší cesta po vazbách rodič – dítě – partner (BFS).
    fn path(
        &self,
        from: PersonId,
        to: PersonId,
        allow_partner: bool,
    ) -> Option<Vec<(PersonId, Edge)>> {
        let mut prev: HashMap<PersonId, (PersonId, Edge)> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        let mut seen = BTreeSet::from([from]);
        while let Some(p) = queue.pop_front() {
            if p == to {
                let mut out = vec![];
                let mut cur = to;
                while cur != from {
                    let (before, edge) = prev[&cur];
                    out.push((cur, edge));
                    cur = before;
                }
                out.reverse();
                return Some(out);
            }
            let mut next: Vec<(PersonId, Edge)> = Vec::new();
            next.extend(self.parents(p).iter().map(|&q| (q, Edge::Parent)));
            next.extend(self.children(p).iter().map(|&q| (q, Edge::Child)));
            if allow_partner {
                next.extend(self.partners(p).map(|q| (q, Edge::Partner)));
            }
            for (q, e) in next {
                if seen.insert(q) {
                    prev.insert(q, (p, e));
                    queue.push_back(q);
                }
            }
        }
        None
    }
}

// ---- pojmenování vztahů ----
//
// Vztah se nejdřív popíše strukturou (generace, pohlaví, strana, svazek) a teprve
// pak se pojmenuje v jazyce programu (`cs.rs`, `en.rs` …), protože každý jazyk
// tvoří názvy jinak (prastrýc, great-uncle, Großonkel …).

mod cs;
mod de;
mod en;
mod fr;
mod parents;
mod pl;
mod pt;
mod sk;

/// Pokrevní vztah: osoba `to` je o `gb` generací pod společným předkem, osoba `from` o `ga`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BloodRel {
    pub ga: u32,
    pub gb: u32,
    /// Pohlaví osoby `to`.
    pub sex: Sex,
    /// Sourozenci jen s jedním společným rodičem.
    pub half: bool,
    /// Přes kterého rodiče osoby `from` vztah vede (otcova / matčina strana), je-li jednoznačné.
    pub side: Option<Sex>,
}

/// Popis vztahu osoby `to` k osobě `from` nezávislý na jazyce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelName {
    Blood(BloodRel),
    /// Přímo partneři; `kind` je druh svazku („married“, „divorced“, „partners“).
    Partner {
        kind: String,
        sex: Sex,
    },
    /// `to` je pokrevní příbuzný (`rel`) partnera osoby `from` (tchán, švagr, sestřenice manželky).
    PartnersRelative {
        rel: BloodRel,
        partner_kind: String,
        partner_sex: Sex,
    },
    /// `to` (pohlaví `sex`) je partnerem pokrevního příbuzného `rel` osoby `from` (zeť, manželka strýce).
    RelativesPartner {
        rel: BloodRel,
        kind: String,
        sex: Sex,
    },
    /// Spojení přes více sňatků.
    Distant,
}

/// Krok na cestě (otec, dcera, manželka …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link<'a> {
    Parent(Sex),
    Child(Sex),
    Partner(&'a str, Sex),
}

/// Pojmenování vztahu v jazyce programu. Jazyky bez vlastních pravidel zatím
/// používají angličtinu (polština, portugalština).
pub fn relationship_name(rel: &RelName) -> String {
    use crate::i18n::Lang;
    match crate::i18n::language() {
        Lang::Cs => cs::name(rel),
        Lang::Sk => sk::name(rel),
        Lang::De => de::name(rel),
        Lang::Fr => fr::name(rel),
        Lang::Pl => pl::name(rel),
        Lang::Pt => pt::name(rel),
        _ => en::name(rel),
    }
}

/// Pojmenování kroku na cestě v jazyce programu.
pub fn link_label(link: Link) -> String {
    use crate::i18n::Lang;
    match crate::i18n::language() {
        Lang::Cs => cs::link(link),
        Lang::Sk => sk::link(link),
        Lang::De => de::link(link),
        Lang::Fr => fr::link(link),
        Lang::Pl => pl::link(link),
        Lang::Pt => pt::link(link),
        _ => en::link(link),
    }
}

/// Pokrevní vztah `to` k `from`, je-li, se společnými předky.
struct Blood {
    rel: BloodRel,
    common: Vec<PersonId>,
}

fn blood(g: &Graph, from: PersonId, to: PersonId) -> Option<Blood> {
    let a = g.ancestors(from);
    let b = g.ancestors(to);
    let best = a
        .iter()
        .filter_map(|(p, da)| b.get(p).map(|db| (*da + db, *da, *db)))
        .min()?;
    let (_, ga, gb) = best;
    let common: Vec<PersonId> = a
        .iter()
        .filter(|(p, da)| **da == ga && b.get(p) == Some(&gb))
        .map(|(p, _)| *p)
        .collect();
    // sourozenci se jen jedním společným rodičem jsou nevlastní
    let half = ga == 1 && gb == 1 && common.len() == 1;
    let mut side = None;
    if ga >= 2 {
        // z otcovy nebo matčiny strany: podle rodiče osoby `from`, přes kterého vede cesta
        let mut sides: Vec<Sex> = g
            .parents(from)
            .iter()
            .filter(|&&p| {
                let up = g.ancestors(p);
                common.iter().any(|c| up.get(c) == Some(&(ga - 1)))
            })
            .map(|&p| g.sex(p))
            .collect();
        sides.dedup();
        if let [s @ (Sex::Male | Sex::Female)] = sides[..] {
            side = Some(s);
        }
    }
    Some(Blood {
        rel: BloodRel {
            ga,
            gb,
            sex: g.sex(to),
            half,
            side,
        },
        common,
    })
}

fn affinal(g: &Graph, from: PersonId, to: PersonId) -> Option<RelName> {
    // přímo partneři
    if g.partners(from).any(|p| p == to) {
        return Some(RelName::Partner {
            kind: g.union_kind(from, to).to_string(),
            sex: g.sex(to),
        });
    }
    let mut options: Vec<(u32, RelName)> = Vec::new();
    // `to` je pokrevní příbuzný partnera osoby `from`
    for p in g.partners(from) {
        if let Some(b) = blood(g, p, to) {
            options.push((
                b.rel.ga + 1,
                RelName::PartnersRelative {
                    rel: b.rel,
                    partner_kind: g.union_kind(from, p).to_string(),
                    partner_sex: g.sex(p),
                },
            ));
        }
    }
    // `to` je partner pokrevního příbuzného osoby `from`
    for q in g.partners(to) {
        if let Some(b) = blood(g, from, q) {
            options.push((
                b.rel.ga + 1,
                RelName::RelativesPartner {
                    rel: b.rel,
                    kind: g.union_kind(to, q).to_string(),
                    sex: g.sex(to),
                },
            ));
        }
    }
    // při shodě vzdálenosti rozhoduje pořadí jako dřív (podle názvu v češtině)
    options.sort_by_key(|(d, r)| (*d, cs::name(r)));
    options.into_iter().next().map(|(_, n)| n)
}

fn link_of(g: &Graph, prev: PersonId, cur: PersonId, edge: Edge) -> Link<'_> {
    let sex = g.sex(cur);
    match edge {
        Edge::Parent => Link::Parent(sex),
        Edge::Child => Link::Child(sex),
        Edge::Partner => Link::Partner(g.union_kind(prev, cur), sex),
    }
}

impl Store {
    /// Příbuzní osoby daného druhu.
    pub fn kin(&self, person: PersonId, kind: Kin) -> Result<Vec<PersonRef>, StoreError> {
        let g = Graph::load(self)?;
        self.refs(g.kin(person, kind))
    }

    /// Čím je osoba `to` osobě `from`, s cestou přes rodokmen.
    /// `None`, když spolu nejsou nijak spojené.
    pub fn relationship(
        &self,
        from: PersonId,
        to: PersonId,
    ) -> Result<Option<Relationship>, StoreError> {
        let g = Graph::load(self)?;
        let (rel, is_blood, common) = match blood(&g, from, to) {
            Some(b) => (RelName::Blood(b.rel), true, b.common),
            None => match affinal(&g, from, to) {
                Some(n) => (n, false, Vec::new()),
                None => (RelName::Distant, false, Vec::new()),
            },
        };
        let name = relationship_name(&rel);
        // cesta: u pokrevních jen přes rodiče a děti, jinak i přes partnery
        let path = if is_blood {
            g.path(from, to, false)
        } else {
            None
        }
        .or_else(|| g.path(from, to, true));
        let Some(path) = path else {
            return Ok(None);
        };
        let mut steps = Vec::new();
        if let Some(r) = self.person_ref(from)? {
            steps.push(PathStep {
                person: r,
                link: String::new(),
                edge: String::new(),
            });
        }
        let mut prev = from;
        for (p, e) in path {
            if let Some(r) = self.person_ref(p)? {
                steps.push(PathStep {
                    person: r,
                    link: link_label(link_of(&g, prev, p, e)),
                    edge: match e {
                        Edge::Parent => "parent",
                        Edge::Child => "child",
                        Edge::Partner => "partner",
                    }
                    .into(),
                });
            }
            prev = p;
        }
        Ok(Some(Relationship {
            name,
            blood: is_blood,
            path: steps,
            common_ancestors: self.refs(common)?,
        }))
    }
}
