//! Data pro stromy: výřez rodokmenu kolem jedné osoby (předci a potomci
//! do zvoleného počtu generací, případně sourozenci a jen mužská nebo ženská
//! linie předků). Rozvržení stromu dělá uživatelské rozhraní.

mod step;

pub use step::StepDown;

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::model::{FamilyId, PersonId, Sex};
use crate::relation::{ChildLink, father_unknown, link_in, own_link};
use crate::store::{Store, StoreError};

/// Rodina ve výřezu: partneři a děti, které do výřezu patří.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeFamily {
    pub id: FamilyId,
    /// Druh svazku pro čáru ve stromu (viz [`UNION_KIND_SQL`]).
    pub kind: String,
    pub partner1: Option<PersonId>,
    pub partner2: Option<PersonId>,
    /// Pořadí svazku mezi svazky prvního a druhého partnera (stejné jako na kartě osoby).
    pub position1: i64,
    pub position2: i64,
    pub children: Vec<PersonId>,
}

/// Druh svazku (`family f`) pro kreslení: partneři se zapsaným datem nebo místem sňatku
/// (hlavně ze starších souborů) jsou manželé, manželství se zapsaným rozvodem je rozvedené.
pub(crate) const UNION_KIND_SQL: &str = "CASE
    WHEN f.kind = 'divorced' OR EXISTS (SELECT 1 FROM event e WHERE e.family_id = f.id
        AND e.kind = 'divorce' AND (e.date_text <> '' OR e.place_id IS NOT NULL)) THEN 'divorced'
    WHEN f.kind = 'partners' AND EXISTS (SELECT 1 FROM event e WHERE e.family_id = f.id
        AND e.kind = 'marriage' AND (e.date_text <> '' OR e.place_id IS NOT NULL)) THEN 'married'
    ELSE f.kind END";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeGraph {
    pub root: PersonId,
    pub people: Vec<PersonRef>,
    pub families: Vec<TreeFamily>,
    /// Osoby, jejichž rodiče existují, ale do výřezu se nevešli.
    pub more_ancestors: Vec<PersonId>,
    /// Osoby, které mají partnery nebo děti mimo výřez.
    pub more_descendants: Vec<PersonId>,
    /// Osoby ve výřezu, které mají zapsáno „otec neznámý“: strom jim na místo otce nakreslí
    /// rámeček, aby bylo vidět, že větev končí (ne že otec chybí).
    #[serde(default)]
    pub father_unknown: Vec<PersonId>,
    /// Osoby ve výřezu, které mají zapsaného vlastního otce i matku, i když je strom nekreslí
    /// (třeba rodiče partnerů): „Přidat rodiče“ se jim nenabízí.
    #[serde(default)]
    pub both_parents: Vec<PersonId>,
}

/// Nejvíc generací, které strom ukáže na jednu stranu (tolik jich nemá ani hodně dlouhý rod).
pub const MAX_GENERATIONS: u32 = 100;

/// Kolik generací je potřeba, aby strom ukázal všechny zapsané předky a potomky osoby.
/// Poslední generace potomků může být i samotný partner bez dětí.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeDepth {
    pub up: u32,
    pub down: u32,
}

/// Kterými rodiči se pokračuje k předkům.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeLine {
    /// Oba rodiče (rodový vývod).
    #[default]
    All,
    /// Jen otcové (agnátní vývod).
    Agnatic,
    /// Jen matky (kognátní vývod).
    Cognatic,
}

/// Co dalšího patří do výřezu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeOptions {
    /// Sourozenci osoby a jejich potomci (strom příbuzenstva).
    pub siblings: bool,
    pub line: TreeLine,
    /// Jen vlastní děti; adoptivní, nevlastní a svěřené se vynechají i se svými potomky.
    pub own_children_only: bool,
}

struct Builder<'a> {
    store: &'a Store,
    people: BTreeMap<PersonId, PersonRef>,
    families: BTreeMap<FamilyId, TreeFamily>,
    more_ancestors: HashSet<PersonId>,
    more_descendants: HashSet<PersonId>,
    line: TreeLine,
    own_only: bool,
    /// Předci s neznámým otcem, jejichž rodiče se do výřezu ještě vejdou.
    open_unknown: HashSet<PersonId>,
    /// Rodiny ukázané kvůli předkům a rodiny ukázané kvůli partnerům a potomkům.
    up: HashSet<FamilyId>,
    down: HashSet<FamilyId>,
}

impl<'a> Builder<'a> {
    fn new(store: &'a Store, options: &TreeOptions) -> Self {
        Self {
            store,
            people: BTreeMap::new(),
            families: BTreeMap::new(),
            more_ancestors: HashSet::new(),
            more_descendants: HashSet::new(),
            line: options.line,
            own_only: options.own_children_only,
            open_unknown: HashSet::new(),
            up: HashSet::new(),
            down: HashSet::new(),
        }
    }

    fn person(&mut self, id: PersonId) -> Result<(), StoreError> {
        if !self.people.contains_key(&id)
            && let Some(r) = self.store.person_ref(id)?
        {
            self.people.insert(id, r);
        }
        Ok(())
    }

    fn family(&mut self, id: FamilyId) -> Result<&mut TreeFamily, StoreError> {
        if !self.families.contains_key(&id) {
            let f = self.store.conn.query_row(
                &format!(
                    "SELECT f.id, {UNION_KIND_SQL}, f.partner1, f.partner2, f.position1, f.position2
                     FROM family f WHERE f.id = ?1"
                ),
                [id],
                |r| {
                    Ok(TreeFamily {
                        id: r.get(0)?,
                        kind: r.get(1)?,
                        partner1: r.get(2)?,
                        partner2: r.get(3)?,
                        position1: r.get(4)?,
                        position2: r.get(5)?,
                        children: Vec::new(),
                    })
                },
            )?;
            for p in [f.partner1, f.partner2].into_iter().flatten() {
                self.person(p)?;
            }
            self.families.insert(id, f);
        }
        Ok(self.families.get_mut(&id).expect("rodina je ve výřezu"))
    }

    fn add_child(&mut self, family: FamilyId, child: PersonId) -> Result<(), StoreError> {
        self.person(child)?;
        let f = self.family(family)?;
        if !f.children.contains(&child) {
            f.children.push(child);
        }
        Ok(())
    }

    /// Rodiny vlastních rodičů. Adoptivní, nevlastní a pěstounští rodiče nejsou předci,
    /// stromy je nad osobou nekreslí.
    fn parent_families(&self, child: PersonId) -> Result<Vec<FamilyId>, StoreError> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT family_id FROM family_child WHERE person_id = ?1 AND relation = 'birth' ORDER BY family_id",
        )?;
        let ids = stmt
            .query_map([child], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Dítě, které je ve výřezu u vlastních i u jiných (adoptivních …) rodičů, zůstane
    /// jen u vlastních, aby se nekreslilo dvakrát.
    fn keep_own_parents(&mut self) -> Result<(), StoreError> {
        let mut count: HashMap<PersonId, usize> = HashMap::new();
        for c in self.families.values().flat_map(|f| &f.children) {
            *count.entry(*c).or_default() += 1;
        }
        for child in count.into_iter().filter(|(_, n)| *n > 1).map(|(c, _)| c) {
            let own = self.parent_families(child)?;
            if own.iter().any(|f| {
                self.families
                    .get(f)
                    .is_some_and(|f| f.children.contains(&child))
            }) {
                for f in self.families.values_mut().filter(|f| !own.contains(&f.id)) {
                    f.children.retain(|c| *c != child);
                }
            }
        }
        Ok(())
    }

    /// Rodina vlastních rodičů osoby; nic, když v ní žádný vlastní rodič není.
    fn own_family(&self, child: PersonId) -> Result<Option<ChildLink>, StoreError> {
        Ok(own_link(&self.store.conn, child)?
            .filter(|l| l.own_count() > 0 || l.partners().next().is_none()))
    }

    /// Přidá nad osobu rodinu jejích rodičů.
    fn parents_above(&mut self, family: FamilyId, child: PersonId) -> Result<(), StoreError> {
        self.up.insert(family);
        self.add_child(family, child)
    }

    /// V rodinách předků vynechá rodiče, který není vlastní nikomu z ukázaných dětí
    /// (otčím, adoptivní matka). Kde je rodina ukázaná jako svazek, zůstane.
    fn hide_other_parents(&mut self, root: PersonId) -> Result<(), StoreError> {
        let ids: Vec<FamilyId> = self.up.difference(&self.down).copied().collect();
        for id in ids {
            let Some(f) = self.families.get(&id) else {
                continue;
            };
            let links = f
                .children
                .iter()
                .filter_map(|&c| link_in(&self.store.conn, id, c).transpose())
                .collect::<Result<Vec<_>, _>>()?;
            let hidden: Vec<PersonId> = [f.partner1, f.partner2]
                .into_iter()
                .flatten()
                .filter(|&p| !links.is_empty() && links.iter().all(|l| !l.is_own(p)))
                .collect();
            for p in hidden {
                let f = self.families.get_mut(&id).expect("rodina je ve výřezu");
                for slot in [&mut f.partner1, &mut f.partner2] {
                    if *slot == Some(p) {
                        *slot = None;
                    }
                }
                let used = p == root
                    || self.families.values().any(|f| {
                        f.partner1 == Some(p) || f.partner2 == Some(p) || f.children.contains(&p)
                    });
                if !used {
                    self.people.remove(&p);
                }
            }
        }
        Ok(())
    }

    /// Má osoba zapsáno „otec neznámý“? V linii matek se otcové nekreslí.
    fn father_unknown(&self, person: PersonId) -> Result<bool, StoreError> {
        Ok(self.line != TreeLine::Cognatic && father_unknown(&self.store.conn, person)?)
    }

    /// Osoby výřezu s neznámým otcem. Kdo je ve výřezu jen jako dítě adoptivních a jiných
    /// nevlastních rodičů, mezi ně nepatří: místo otce by bylo u cizího svazku. Partneři a poslední
    /// generace předků se počítají jen s `everyone`, jinde se jejich rodiče nekreslí.
    fn unknown_fathers(&self, everyone: bool) -> Result<Vec<PersonId>, StoreError> {
        let mut out = Vec::new();
        for &p in self.people.keys() {
            let child = self.families.values().any(|f| f.children.contains(&p));
            let shown = everyone || child || self.open_unknown.contains(&p);
            if !shown || !self.father_unknown(p)? {
                continue;
            }
            let mut other = false;
            for f in self.families.values().filter(|f| f.children.contains(&p)) {
                other |= link_in(&self.store.conn, f.id, p)?.is_some_and(|l| !l.is_primary());
            }
            if !other {
                out.push(p);
            }
        }
        Ok(out)
    }

    /// Osoby výřezu, které mají zapsané oba vlastní rodiče.
    fn both_parents(&self) -> Result<Vec<PersonId>, StoreError> {
        let mut out = Vec::new();
        for &p in self.people.keys() {
            if own_link(&self.store.conn, p)?.is_some_and(|l| l.own_count() == 2) {
                out.push(p);
            }
        }
        Ok(out)
    }

    fn unions(&self, person: PersonId) -> Result<Vec<FamilyId>, StoreError> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT id, CASE WHEN partner1 = ?1 THEN position1 ELSE position2 END AS pos
             FROM family WHERE partner1 = ?1 OR partner2 = ?1 ORDER BY pos, id",
        )?;
        let ids = stmt
            .query_map([person], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    fn children(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT person_id FROM family_child WHERE family_id = ?1 ORDER BY position, person_id",
        )?;
        let ids = stmt
            .query_map([family], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Děti rodiny, které do stromu patří. Bez adoptivních, nevlastních a svěřených dětí
    /// (`own_only`) jen ty, které jsou vlastní aspoň jednomu z `parents`; nejsou-li rodiče
    /// známí, rozhoduje vztah k celé rodině.
    fn shown_children(
        &self,
        family: FamilyId,
        parents: &[PersonId],
    ) -> Result<Vec<PersonId>, StoreError> {
        let mut children = self.children(family)?;
        if self.own_only {
            let mut own = HashSet::new();
            for &c in &children {
                if let Some(link) = link_in(&self.store.conn, family, c)?
                    && (parents.iter().any(|&p| link.is_own(p))
                        || (parents.is_empty() && link.is_primary()))
                {
                    own.insert(c);
                }
            }
            children.retain(|c| own.contains(c));
        }
        Ok(children)
    }

    /// Svazky osoby s dětmi, které do stromu patří. Svazek bez partnera, ve kterém
    /// po vynechání dětí nikdo nezbyl, se neukáže.
    fn shown_unions(&self, person: PersonId) -> Result<Vec<(FamilyId, Vec<PersonId>)>, StoreError> {
        let mut shown = Vec::new();
        for family in self.unions(person)? {
            let children = self.shown_children(family, &[person])?;
            if self.own_only && children.is_empty() {
                let alone: bool = self.store.conn.query_row(
                    "SELECT partner1 IS NULL OR partner2 IS NULL FROM family WHERE id = ?1",
                    [family],
                    |r| r.get(0),
                )?;
                if alone && !self.children(family)?.is_empty() {
                    continue;
                }
            }
            shown.push((family, children));
        }
        Ok(shown)
    }

    fn ancestors(
        &mut self,
        person: PersonId,
        generations: u32,
        seen: &mut HashSet<PersonId>,
    ) -> Result<(), StoreError> {
        if !seen.insert(person) {
            return Ok(());
        }
        let link = self.own_family(person)?;
        let unknown = self.father_unknown(person)?;
        if generations == 0 {
            if link.is_some() || unknown {
                self.more_ancestors.insert(person);
            }
            return Ok(());
        }
        if unknown {
            self.open_unknown.insert(person);
        }
        let Some(link) = link else {
            return Ok(());
        };
        self.parents_above(link.family, person)?;
        for p in self.line_parents(&link) {
            self.ancestors(p, generations - 1, seen)?;
        }
        Ok(())
    }

    /// Vlastní rodiče, kterými strom pokračuje k dalším předkům (oba, nebo jen ten v linii).
    /// Rodiče musí být ve výřezu (`person`), jinak není známé jejich pohlaví.
    fn line_parents(&self, link: &ChildLink) -> Vec<PersonId> {
        let (p1, p2) = link.own_parents();
        match self.line {
            TreeLine::All => p1.into_iter().chain(p2).collect(),
            line => {
                let (want, other, fallback) = if line == TreeLine::Agnatic {
                    (Sex::Male, Sex::Female, p1)
                } else {
                    (Sex::Female, Sex::Male, p2)
                };
                let sex = |p: PersonId| self.people.get(&p).map(|r| r.sex);
                // Rodič daného pohlaví; když pohlaví chybí, otec bývá partner1, matka partner2.
                let chosen = [p1, p2]
                    .into_iter()
                    .flatten()
                    .find(|&p| sex(p) == Some(want))
                    .or(fallback.filter(|&p| sex(p) != Some(other)));
                chosen.into_iter().collect()
            }
        }
    }

    /// Kolik generací předků je nad osobou. Prochází je stejně jako `ancestors`,
    /// takže osoba, která je mezi předky víckrát, se počítá jen u prvního výskytu.
    fn ancestor_depth(
        &mut self,
        person: PersonId,
        limit: u32,
        seen: &mut HashSet<PersonId>,
    ) -> Result<u32, StoreError> {
        if limit == 0 || !seen.insert(person) {
            return Ok(0);
        }
        // i rámeček „otec neznámý“ zabere generaci
        let unknown = u32::from(self.father_unknown(person)?);
        let Some(link) = self.own_family(person)? else {
            return Ok(unknown);
        };
        if self.line != TreeLine::All {
            for p in link.partners() {
                self.person(p)?;
            }
        }
        let mut depth = unknown;
        for p in self.line_parents(&link) {
            depth = depth.max(1 + self.ancestor_depth(p, limit - 1, seen)?);
        }
        Ok(depth)
    }

    /// Kolik generací potomků je pod osobou (stejný průchod jako `descendants`).
    fn descendant_depth(
        &self,
        person: PersonId,
        limit: u32,
        seen: &mut HashSet<PersonId>,
    ) -> Result<u32, StoreError> {
        if limit == 0 || !seen.insert(person) {
            return Ok(0);
        }
        let mut depth = 0;
        for (_, children) in self.shown_unions(person)? {
            depth = depth.max(1);
            for child in children {
                depth = depth.max(1 + self.descendant_depth(child, limit - 1, seen)?);
            }
        }
        Ok(depth)
    }

    /// Dá do výřezu rodinu s těmito dětmi v pořadí, v jakém je rodina má.
    fn set_children(&mut self, family: FamilyId, children: &[PersonId]) -> Result<(), StoreError> {
        for &c in children {
            self.person(c)?;
        }
        self.family(family)?.children = children.to_vec();
        Ok(())
    }

    /// Všechny sourozence osoby (i s ní) z rodiny jejích vlastních rodičů dá do výřezu.
    fn all_siblings(&mut self, link: &ChildLink) -> Result<Vec<PersonId>, StoreError> {
        let children = self.siblings(link)?;
        self.set_children(link.family, &children)?;
        Ok(children)
    }

    /// Děti rodiny, ze které osoba pochází, i s ní samotnou. Když se její rodiče vzali
    /// víckrát, patří k nim i děti z ostatních svazků téže dvojice.
    fn siblings(&self, link: &ChildLink) -> Result<Vec<PersonId>, StoreError> {
        let (p1, p2) = link.own_parents();
        let parents: Vec<PersonId> = p1.into_iter().chain(p2).collect();
        if parents.len() < 2 {
            return self.shown_children(link.family, &parents);
        }
        let mut all = Vec::new();
        for family in self.store.couple_families(link.family)? {
            for child in self.shown_children(family, &parents)? {
                if !all.contains(&child) {
                    all.push(child);
                }
            }
        }
        Ok(all)
    }

    /// Širší rodina nad rodičem partnera: jeho rodiče, sourozenci s partnery a jejich děti.
    /// Do `direct` přidá rodiče a rodinu, ze které pochází.
    fn parent_kin(
        &mut self,
        parent: PersonId,
        direct: &mut Vec<(PersonId, FamilyId)>,
    ) -> Result<(), StoreError> {
        let Some(link) = self.own_family(parent)? else {
            return Ok(());
        };
        self.parents_above(link.family, parent)?;
        direct.push((parent, link.family));
        for sibling in self.all_siblings(&link)? {
            if sibling == parent {
                continue;
            }
            for (union, children) in self.shown_unions(sibling)? {
                self.down.insert(union);
                self.set_children(union, &children)?;
            }
        }
        Ok(())
    }

    fn descendants(
        &mut self,
        person: PersonId,
        generations: u32,
        seen: &mut HashSet<PersonId>,
    ) -> Result<(), StoreError> {
        if !seen.insert(person) {
            return Ok(());
        }
        let unions = self.shown_unions(person)?;
        if unions.is_empty() {
            return Ok(());
        }
        if generations == 0 {
            self.more_descendants.insert(person);
            return Ok(());
        }
        for (family, children) in unions {
            self.down.insert(family);
            self.family(family)?;
            for child in children {
                self.add_child(family, child)?;
                self.descendants(child, generations - 1, seen)?;
            }
        }
        Ok(())
    }
}

/// Svazek osoby k výběru ve stromu „Rodina“.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnionChoice {
    pub id: FamilyId,
    pub partner: Option<PersonRef>,
}

/// Strom „Rodina“: jeden svazek osoby s partnery, jejich rodiči a dětmi, u širší
/// rodiny i se sourozenci, prarodiči, strýci, tetami, bratranci a sestřenicemi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamilyTree {
    pub graph: TreeGraph,
    /// Zobrazený svazek (žádný, když osoba nemá partnera ani děti).
    pub family: Option<FamilyId>,
    /// Všechny svazky osoby v pořadí, ve kterém je osoba má.
    pub unions: Vec<UnionChoice>,
}

impl Store {
    /// Strom „Rodina“ pro osobu: svazek `family` (nebo první svazek osoby),
    /// oba partneři, rodiče obou partnerů a děti svazku. Bez svazku jen
    /// osoba a její rodiče. `wide` (širší rodina) přidá sourozence a prarodiče obou partnerů,
    /// děti prarodičů s partnery (strýce a tety) a bratrance a sestřenice.
    /// `own_children_only` vynechá adoptivní, nevlastní a svěřené děti.
    pub fn family_tree(
        &self,
        person: PersonId,
        family: Option<FamilyId>,
        wide: bool,
        own_children_only: bool,
    ) -> Result<Option<FamilyTree>, StoreError> {
        let mut b = Builder {
            store: self,
            people: BTreeMap::new(),
            families: BTreeMap::new(),
            more_ancestors: HashSet::new(),
            more_descendants: HashSet::new(),
            line: TreeLine::All,
            own_only: own_children_only,
            open_unknown: HashSet::new(),
            up: HashSet::new(),
            down: HashSet::new(),
        };
        b.person(person)?;
        if b.people.is_empty() {
            return Ok(None);
        }
        let all = b.unions(person)?;
        let chosen = family
            .filter(|f| all.contains(f))
            .or_else(|| all.first().copied());
        let mut unions = Vec::new();
        for &id in &all {
            let (p1, p2): (Option<PersonId>, Option<PersonId>) = self.conn.query_row(
                "SELECT partner1, partner2 FROM family WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let other = if p1 == Some(person) { p2 } else { p1 };
            let partner = match other {
                Some(p) => self.person_ref(p)?,
                None => None,
            };
            unions.push(UnionChoice { id, partner });
        }
        let partners = match chosen {
            Some(f) => {
                b.down.insert(f);
                let (p1, p2) = {
                    let fam = b.family(f)?;
                    (fam.partner1, fam.partner2)
                };
                for child in b.shown_children(f, &[person])? {
                    b.add_child(f, child)?;
                }
                [p1, p2].into_iter().flatten().collect()
            }
            None => vec![person],
        };
        let mut direct = Vec::new();
        for p in partners {
            if let Some(link) = b.own_family(p)? {
                b.parents_above(link.family, p)?;
                direct.push((p, link.family));
                if wide {
                    b.all_siblings(&link)?;
                    let (p1, p2) = link.own_parents();
                    for parent in [p1, p2].into_iter().flatten() {
                        b.parent_kin(parent, &mut direct)?;
                    }
                }
            }
        }
        if wide {
            // partneři a jejich rodiče jsou jen u vlastních rodičů (ne třeba i u strýce,
            // který je adoptoval), jinak by nebylo jasné, kde ve stromu stojí
            for (child, own) in direct {
                for f in b.families.values_mut() {
                    if f.id != own && Some(f.id) != chosen {
                        f.children.retain(|c| *c != child);
                    }
                }
            }
        }
        b.hide_other_parents(person)?;
        let father_unknown = b.unknown_fathers(true)?;
        let both_parents = b.both_parents()?;
        Ok(Some(FamilyTree {
            graph: TreeGraph {
                root: person,
                people: b.people.into_values().collect(),
                families: b.families.into_values().collect(),
                more_ancestors: Vec::new(),
                more_descendants: Vec::new(),
                father_unknown,
                both_parents,
            },
            family: chosen,
            unions,
        }))
    }

    /// Výřez rodokmenu kolem osoby: `up` generací předků a `down` generací potomků
    /// (u sourozenců také `down` generací).
    pub fn tree_graph(
        &self,
        root: PersonId,
        up: u32,
        down: u32,
        options: &TreeOptions,
    ) -> Result<Option<TreeGraph>, StoreError> {
        let mut b = Builder::new(self, options);
        b.person(root)?;
        if b.people.is_empty() {
            return Ok(None);
        }
        b.ancestors(root, up, &mut HashSet::new())?;
        let mut seen = HashSet::new();
        b.descendants(root, down, &mut seen)?;
        if options.siblings
            && let Some(link) = b.own_family(root)?
        {
            for sibling in b.all_siblings(&link)? {
                if sibling != root {
                    b.descendants(sibling, down, &mut seen)?;
                }
            }
        }
        b.keep_own_parents()?;
        b.hide_other_parents(root)?;
        let father_unknown = b.unknown_fathers(false)?;
        let both_parents = b.both_parents()?;
        let mut more_ancestors: Vec<_> = b.more_ancestors.into_iter().collect();
        let mut more_descendants: Vec<_> = b.more_descendants.into_iter().collect();
        more_ancestors.sort_unstable();
        more_descendants.sort_unstable();
        Ok(Some(TreeGraph {
            root,
            people: b.people.into_values().collect(),
            families: b.families.into_values().collect(),
            more_ancestors,
            more_descendants,
            father_unknown,
            both_parents,
        }))
    }

    /// Kolik generací předků a potomků má strom osoby se stejnými volbami jako `tree_graph`
    /// (nejvýš `MAX_GENERATIONS`).
    pub fn tree_depth(
        &self,
        root: PersonId,
        options: &TreeOptions,
    ) -> Result<TreeDepth, StoreError> {
        let mut b = Builder::new(self, options);
        let up = b.ancestor_depth(root, MAX_GENERATIONS, &mut HashSet::new())?;
        let mut seen = HashSet::new();
        let mut down = b.descendant_depth(root, MAX_GENERATIONS, &mut seen)?;
        if options.siblings
            && let Some(link) = b.own_family(root)?
        {
            for sibling in b.siblings(&link)? {
                down = down.max(b.descendant_depth(sibling, MAX_GENERATIONS, &mut seen)?);
            }
        }
        Ok(TreeDepth { up, down })
    }
}

// ---- údaje do boxů stromu ----

/// Údaje osoby pro šablonu řádků boxu: klíč údaje (např. `birth_place`) a text.
/// Prázdné údaje chybí.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoxDetails {
    pub id: PersonId,
    pub fields: BTreeMap<String, String>,
}

/// Údaje svazku pro popisek svatby (`wedding`, `wedding_place`, `divorce`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnionDetails {
    pub id: FamilyId,
    pub fields: BTreeMap<String, String>,
}

fn put(f: &mut BTreeMap<String, String>, k: &str, v: &str) {
    let v = v.trim();
    if !v.is_empty() && !f.contains_key(k) {
        f.insert(k.to_owned(), v.to_owned());
    }
}

/// Počet celých let mezi dvěma texty dat (jen u čitelných dat); je-li některé datum
/// rozmezí, „35–44“, u „před“ a „po“ „nejméně 41“.
pub(crate) fn age_between(from: &str, to: Option<&str>) -> Option<String> {
    use crate::calendar::age::{Years, years_of};
    use crate::date::{GenDate, PartialDate};
    let a = GenDate::parse_legacy(from)?;
    let b = match to {
        Some(t) => GenDate::parse_legacy(t)?,
        None => {
            let now = crate::edit::now_iso();
            let n = |x: usize, y: usize| now.get(x..y).and_then(|s| s.parse::<i32>().ok());
            let today = PartialDate {
                year: n(0, 4)?,
                month: n(5, 7).map(|m| m as u8),
                day: n(8, 10).map(|d| d as u8),
            };
            GenDate::exact(today)
        }
    };
    let whole = |a: PartialDate, b: PartialDate| {
        let mut years = b.year - a.year;
        if let (Some(m1), Some(m2)) = (a.month, b.month)
            && (m2, b.day.unwrap_or(31)) < (m1, a.day.unwrap_or(1))
        {
            years -= 1;
        }
        (years >= 0).then_some(i64::from(years))
    };
    years_of(&a, &b, whole).map(Years::count)
}

impl Store {
    /// Údaje osob pro šablonu řádků v boxech stromu.
    pub fn box_details(&self, ids: &[PersonId]) -> Result<Vec<BoxDetails>, StoreError> {
        let mut person = self.conn.prepare_cached(
            "SELECT living, coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)), sex FROM person WHERE id = ?1",
        )?;
        let mut names = self.conn.prepare_cached(
            "SELECT kind, given, surname, prefix_title, suffix_title FROM person_name
             WHERE person_id = ?1 ORDER BY kind <> 'primary', position",
        )?;
        let mut unions = self.conn.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM family WHERE (partner1 = ?1 AND partner2 IS NOT NULL)
                                                  OR (partner2 = ?1 AND partner1 IS NOT NULL))",
        )?;
        let mut events = self.conn.prepare_cached(
            "SELECT e.kind, e.date_text, coalesce(pl.name, ''), e.description,
                    (SELECT group_concat(value, ', ') FROM event_detail WHERE event_id = e.id AND kind = 'cause')
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.person_id = ?1 ORDER BY e.is_primary DESC, e.sort_key, e.id",
        )?;
        let mut attrs = self.conn.prepare_cached(
            "SELECT kind, group_concat(value, ', ') FROM person_attribute
             WHERE person_id = ?1 AND kind LIKE 'custom%' AND trim(value) <> ''
             GROUP BY kind",
        )?;
        // vlastní údaje: `custom1` … a starší zápis pod názvem (`custom:Doklady`)
        let labels = self.custom_labels()?;
        let mut out = Vec::new();
        for &id in ids {
            let Some((living, ident, sex)) = person
                .query_row([id], |r| {
                    Ok((
                        r.get::<_, bool>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .optional()?
            else {
                continue;
            };
            let mut f = BTreeMap::new();
            put(&mut f, "ident", &ident);
            let rows = names
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (i, (kind, given, surname, pre, suf)) in rows.iter().enumerate() {
                if i == 0 {
                    put(&mut f, "given", given);
                    put(&mut f, "surname", surname);
                    put(&mut f, "title_before", pre);
                    put(&mut f, "title_after", suf);
                }
                match kind.as_str() {
                    "birth" => put(&mut f, "birth_surname", surname),
                    "married" => put(&mut f, "married_surname", surname),
                    "nickname" => put(&mut f, "nickname", given),
                    _ => {}
                }
            }
            // rodné příjmení jako příjmení, když chybí
            if !f.contains_key("surname")
                && let Some(b) = f.get("birth_surname").cloned()
            {
                f.insert("surname".into(), b);
            }
            // a naopak: muž bez rodného příjmení má rodné příjmení stejné jako příjmení
            // (jako v Ancestry 1, šablona „{jméno} {rodné příjmení}“ tak ukáže příjmení
            // i u mužů); stejně žena, která nemá žádného partnera (svobodná, příjmení
            // je tedy rodné, tak to ukládá např. Gramps). U vdané ženy zůstane prázdné,
            // aby „roz. …“ nevypsalo příjmení po sňatku.
            if !f.contains_key("birth_surname")
                && (sex != "F" || !unions.query_row([id], |r| r.get::<_, bool>(0))?)
                && let Some(s) = f.get("surname").cloned()
            {
                f.insert("birth_surname".into(), s);
            }
            let rows = events
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let mut lists: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            let mut baptism_note = "";
            for (kind, date, place, desc, cause) in &rows {
                match kind.as_str() {
                    "birth" | "baptism" | "death" | "burial" => {
                        put(&mut f, kind, date);
                        put(&mut f, &format!("{kind}_place"), place);
                        if kind == "death" {
                            put(&mut f, "death_cause", cause.as_deref().unwrap_or(desc));
                        }
                        if kind == "baptism" && baptism_note.is_empty() {
                            baptism_note = desc.trim().lines().next().unwrap_or("");
                        }
                    }
                    "occupation" | "education" | "residence" => {
                        // poznámka pod názvem do boxu nepatří
                        let desc = crate::event_note::first_line(desc);
                        let text = if desc.is_empty() { place } else { desc };
                        if !text.trim().is_empty() {
                            lists
                                .entry(kind.as_str())
                                .or_default()
                                .push(text.trim().to_owned());
                        }
                    }
                    _ => {}
                }
            }
            // křest bez data ukáže aspoň první řádek své poznámky (v Ancestry 1 byl křest volný text)
            put(&mut f, "baptism", baptism_note);
            for (kind, items) in lists {
                put(&mut f, kind, &items[0]);
                put(&mut f, &format!("{kind}_all"), &items.join(", "));
            }
            if let Some(birth) = f.get("birth").cloned() {
                let death = f.get("death").cloned();
                if (living || death.is_some())
                    && let Some(age) = age_between(&birth, death.as_deref())
                {
                    put(&mut f, "age", &age);
                }
            }
            let rows = attrs
                .query_map([id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (kind, value) in rows {
                let Some(n) = kind
                    .strip_prefix("custom")
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| (1..=crate::person_fields::CUSTOM_FIELDS).contains(n))
                else {
                    continue;
                };
                // šablona boxu má pevnou značku {vlastní 1} (přejmenování údaje ji nerozbije)
                put(&mut f, &kind, &value);
                // starší šablony (verze 2.1.9) mají údaj pod jeho názvem
                if let Some(label) = labels
                    .get(n - 1)
                    .map(|l| l.trim())
                    .filter(|l| !l.is_empty())
                {
                    put(&mut f, &format!("custom:{label}"), &value);
                }
            }
            out.push(BoxDetails { id, fields: f });
        }
        Ok(out)
    }

    /// Údaje svazků pro popisek svatby ve stromu.
    pub fn union_details(&self, ids: &[FamilyId]) -> Result<Vec<UnionDetails>, StoreError> {
        let mut events = self.conn.prepare_cached(
            "SELECT e.kind, e.date_text, coalesce(pl.name, '')
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.family_id = ?1 ORDER BY e.is_primary DESC, e.sort_key, e.id",
        )?;
        let mut out = Vec::new();
        for &id in ids {
            let mut f = BTreeMap::new();
            let rows = events
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (kind, date, place) in rows {
                let key = match kind.as_str() {
                    "marriage" => "wedding",
                    "divorce" => "divorce",
                    _ => continue,
                };
                if !date.trim().is_empty() {
                    f.entry(key.to_owned()).or_insert(date.trim().to_owned());
                }
                if !place.trim().is_empty() {
                    f.entry(format!("{key}_place"))
                        .or_insert(place.trim().to_owned());
                }
            }
            out.push(UnionDetails { id, fields: f });
        }
        Ok(out)
    }
}
