//! Příbuzní a příbuzenské vztahy: seznamy příbuzných osoby (bratři, tety,
//! bratranci, švagři…) a pojmenování vztahu mezi dvěma osobami s cestou
//! přes rodokmen.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::model::{PersonId, Sex, UnionKind};
use crate::store::{Store, StoreError};

pub(crate) use home::HomeRelations;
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

/// Blízký příbuzný osoby (viz [`Store::nearest_kin`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearKin {
    pub id: PersonId,
    /// Počet kroků po vazbách rodič, dítě a partner.
    pub distance: u32,
    /// Čím je osobě („otec“); prázdné, když pro to jazyk nemá krátké jméno.
    pub name: String,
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
                g.add_partners(a, b, &kind);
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
                g.add_child(p, child);
            }
        }
        Ok(g)
    }

    fn add_child(&mut self, parent: PersonId, child: PersonId) {
        let ps = self.parents.entry(child).or_default();
        if !ps.contains(&parent) {
            ps.push(parent);
        }
        let cs = self.children.entry(parent).or_default();
        if !cs.contains(&child) {
            cs.push(child);
        }
    }

    fn add_partners(&mut self, a: PersonId, b: PersonId, kind: &str) {
        self.partners.entry(a).or_default().push((b, kind.into()));
        self.partners.entry(b).or_default().push((a, kind.into()));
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
    /// Druh svazku dvojice. Když jich má víc (rozvod a nová svatba), platí manželství,
    /// jinak první z nich.
    fn union_kind(&self, a: PersonId, b: PersonId) -> &str {
        let mut kinds = self
            .partners
            .get(&a)
            .into_iter()
            .flatten()
            .filter(|(p, _)| *p == b)
            .map(|(_, k)| k.as_str());
        let first = kinds.next().unwrap_or("partners");
        let married = UnionKind::Married.code();
        if first == married || kinds.any(|k| k == married) {
            married
        } else {
            first
        }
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

    /// Nejkratší cesty z osoby `from` ke všem ostatním (BFS), nebo jen k `target`.
    fn paths(&self, from: PersonId, route: Route, target: Option<PersonId>) -> Paths {
        let start = (from, false);
        let mut paths = Paths {
            start,
            prev: HashMap::new(),
            first: HashMap::from([(from, start)]),
        };
        let mut queue = VecDeque::from([start]);
        while let Some(at @ (p, descending)) = queue.pop_front() {
            if target == Some(p) {
                break;
            }
            let mut next: Vec<(PersonId, Edge)> = Vec::new();
            if !descending {
                next.extend(self.parents(p).iter().map(|&q| (q, Edge::Parent)));
            }
            next.extend(self.children(p).iter().map(|&q| (q, Edge::Child)));
            if route == Route::Any {
                next.extend(self.partners(p).map(|q| (q, Edge::Partner)));
            }
            for (q, edge) in next {
                let to = (q, route == Route::Blood && edge == Edge::Child);
                if to != start
                    && let std::collections::hash_map::Entry::Vacant(e) = paths.prev.entry(to)
                {
                    e.insert((at, edge));
                    paths.first.entry(q).or_insert(to);
                    queue.push_back(to);
                }
            }
        }
        paths
    }
}

/// Kudy smí cesta mezi osobami vést.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    /// Přes společného předka: nejdřív jen k rodičům, pak jen k dětem.
    Blood,
    /// Po všech vazbách včetně partnerů.
    Any,
}

/// Osoba a zda už cesta k ní vede dolů (jen u [`Route::Blood`]).
type Stop = (PersonId, bool);

/// Nejkratší cesty z jedné osoby.
struct Paths {
    start: Stop,
    prev: HashMap<Stop, (Stop, Edge)>,
    /// Kterým způsobem se k osobě přišlo nejdřív (nejkratší cestou).
    first: HashMap<PersonId, Stop>,
}

impl Paths {
    /// Kroky za výchozí osobou až k osobě `to`.
    fn to(&self, to: PersonId) -> Option<Vec<(PersonId, Edge)>> {
        let mut at = *self.first.get(&to)?;
        let mut out = Vec::new();
        while at != self.start {
            let (before, edge) = self.prev[&at];
            out.push((at.0, edge));
            at = before;
        }
        out.reverse();
        Some(out)
    }
}

// ---- pojmenování vztahů ----
//
// Vztah se nejdřív popíše strukturou (generace, pohlaví, strana, svazek) a teprve
// pak se pojmenuje v jazyce programu (`cs.rs`, `en.rs` …), protože každý jazyk
// tvoří názvy jinak (prastrýc, great-uncle, Großonkel …).

/// Kolikrát se nejvýš opakuje předpona („prapraprapraděd“); dál se píše číslo generace.
const MAX_REPEAT: u32 = 4;

/// Vzdálený příbuzný, u kterého by se předpona opakovala víc než [`MAX_REPEAT`]krát.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FarKin {
    Ancestor,
    Descendant,
    /// Prastrýcové a pratety.
    SiblingOfAncestor,
    /// Prasynovci a praneteře.
    DescendantOfSibling,
}

/// Druh vzdáleného příbuzného a číslo generace (rodiče a děti jsou první).
/// `plain` je, o kolik generací dál je první prastrýc nebo prasynovec, který v daném
/// jazyce ještě předponu nemá (strýc 2; francouzsky grand-oncle 3).
fn far_kin(ga: u32, gb: u32, plain: u32) -> Option<(FarKin, u32)> {
    match (ga, gb) {
        (0, g) if g > MAX_REPEAT + 2 => Some((FarKin::Descendant, g)),
        (g, 0) if g > MAX_REPEAT + 2 => Some((FarKin::Ancestor, g)),
        (1, g) if g > MAX_REPEAT + plain => Some((FarKin::DescendantOfSibling, g - 1)),
        (g, 1) if g > MAX_REPEAT + plain => Some((FarKin::SiblingOfAncestor, g - 1)),
        _ => None,
    }
}

/// Pojmenování vzdáleného příbuzného: „předek“ + „ v 7. generaci“.
struct FarName {
    head: String,
    /// Tvar za partnerem: „předka“, „de l'ancêtre“.
    genitive: String,
    tail: String,
}

impl FarName {
    fn nominative(&self) -> String {
        format!("{}{}", self.head, self.tail)
    }
    /// Příbuzný partnera: „předek manželky v 7. generaci z otcovy strany“.
    fn of_partner(&self, partner: &str, side: &str) -> String {
        format!("{} {partner}{}{side}", self.head, self.tail)
    }
    /// Partner příbuzného: „manželka předka v 7. generaci z otcovy strany“.
    fn partner_of(&self, partner: &str, side: &str) -> String {
        format!("{partner} {}{}{side}", self.genitive, self.tail)
    }
}

mod cs;
mod de;
mod en;
mod fr;
mod home;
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

/// Krok na cestě s přivlastněním předchozí osobě („jeho matka“, „její syn“).
/// `owner` je pohlaví předchozí osoby, `sex` té, o které se mluví.
fn owned_label(label: &str, owner: Sex, sex: Sex) -> String {
    use crate::i18n::Lang;
    match crate::i18n::language() {
        Lang::Cs => cs::owned(label, owner),
        Lang::Sk => sk::owned(label, owner),
        Lang::De => de::owned(label, owner, sex),
        Lang::Fr => fr::owned(label, sex),
        Lang::Pl => pl::owned(label, owner),
        Lang::Pt => pt::owned(label, owner),
        _ => en::owned(label, owner),
    }
}

/// Pokrevní vztah `to` k `from`, je-li, se společnými předky.
struct Blood {
    rel: BloodRel,
    common: Vec<PersonId>,
}

fn blood(g: &Graph, from: PersonId, to: PersonId) -> Option<Blood> {
    blood_from(g, from, &g.ancestors(from), to)
}

/// Jako [`blood`], s předem spočítanými předky `a` osoby `from`.
fn blood_from(
    g: &Graph,
    from: PersonId,
    a: &HashMap<PersonId, u32>,
    to: PersonId,
) -> Option<Blood> {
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

/// Osoba, vůči které se vztahy počítají, s předky jejími i jejích partnerů.
struct Origin {
    id: PersonId,
    ancestors: HashMap<PersonId, u32>,
    partners: Vec<(PersonId, HashMap<PersonId, u32>)>,
}

impl Origin {
    fn new(g: &Graph, id: PersonId) -> Self {
        Origin {
            id,
            ancestors: g.ancestors(id),
            partners: g.partners(id).map(|p| (p, g.ancestors(p))).collect(),
        }
    }
}

fn affinal(g: &Graph, origin: &Origin, to: PersonId) -> Option<RelName> {
    let from = origin.id;
    // přímo partneři
    if g.partners(from).any(|p| p == to) {
        return Some(RelName::Partner {
            kind: g.union_kind(from, to).to_string(),
            sex: g.sex(to),
        });
    }
    let mut options: Vec<(u32, RelName)> = Vec::new();
    // `to` je pokrevní příbuzný partnera osoby `from`
    for (p, ancestors) in &origin.partners {
        let p = *p;
        if let Some(b) = blood_from(g, p, ancestors, to) {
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
        if let Some(b) = blood_from(g, from, &origin.ancestors, q) {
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

    /// Nejbližší příbuzní osoby do vzdálenosti `max` kroků (rodič, partner nebo dítě = 1)
    /// od nejbližších, ve stejné vzdálenosti rodiče, partneři a děti, s pojmenováním vztahu.
    /// Osoba sama v seznamu není.
    pub fn nearest_kin(&self, person: PersonId, max: u32) -> Result<Vec<NearKin>, StoreError> {
        let g = Graph::load(self)?;
        let origin = Origin::new(&g, person);
        let mut seen = HashSet::from([person]);
        let mut level = vec![person];
        let mut out = Vec::new();
        for distance in 1..=max {
            let mut next = Vec::new();
            for &p in &level {
                let around = g.parents(p).iter().copied().chain(g.partners(p));
                for n in around.chain(g.children(p).iter().copied()) {
                    if seen.insert(n) {
                        next.push(n);
                    }
                }
            }
            for &id in &next {
                let name = match blood(&g, person, id) {
                    Some(b) => relationship_name(&RelName::Blood(b.rel)),
                    None => affinal(&g, &origin, id)
                        .map(|n| relationship_name(&n))
                        .unwrap_or_default(),
                };
                out.push(NearKin { id, distance, name });
            }
            level = next;
        }
        Ok(out)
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
            None => match affinal(&g, &Origin::new(&g, from), to) {
                Some(n) => (n, false, Vec::new()),
                None => (RelName::Distant, false, Vec::new()),
            },
        };
        let name = relationship_name(&rel);
        // cesta: u pokrevních přes společného předka, jinak i přes partnery
        let route = if is_blood { Route::Blood } else { Route::Any };
        let path = g.paths(from, route, Some(to)).to(to);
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
