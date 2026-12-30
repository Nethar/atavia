//! Možné duplicity: dvojice osob jednoho rodokmenu, které jsou nejspíš totožné
//! (po importu GEDCOM nebo spojení rodokmenů zůstanou Jan / Johann / Joannes Novák
//! dvakrát). Hledá se podle jména včetně variant (český, německý, latinský tvar),
//! příjmení bez přechýlení a s drobnými rozdíly v pravopisu, dat a míst narození
//! a úmrtí, rodičů a partnerů. Osoby, jejichž rodiče se jmenují jinak, se nenabízejí. Dvojice, které uživatel označí „nejsou totožné“,
//! se už nenabízejí.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::duplicate_parents::{
    BirthSurname, Parents, ParentsMatch, compare_parents, known, known_given,
};
use crate::card::PersonRef;
use crate::media::merge::{PersonRow, TreeData, read_tree, surname_base};
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Nejvýš tolik dvojic se vrátí (nejpravděpodobnější první).
const MAX_PAIRS: usize = 500;

/// Klíč v tabulce `meta` se seznamem dvojic označených „nejsou totožné“.
const IGNORED_KEY: &str = "duplicates_ignored";

/// Dvojice možná totožných osob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DuplicatePair {
    pub a: PersonRef,
    pub b: PersonRef,
    /// Míra shody 0–100.
    pub score: u32,
    /// Proč se dvojice nabízí („varianta jména Jan / Johann“, „stejní rodiče“ …).
    pub reasons: Vec<String>,
}

// ───────────────────────── varianty jmen ─────────────────────────

/// Skupiny variant křestních jmen (česky, slovensky, německy, latinsky, polsky,
/// maďarsky, anglicky …). První tvar je zástupce skupiny.
const GIVEN_VARIANTS: &[&[&str]] = &[
    &[
        "jan", "johann", "johannes", "joannes", "ioannes", "iohannes", "johan", "hans", "john",
        "jean", "giovanni", "juan", "joao", "janos",
    ],
    &[
        "josef", "joseph", "josephus", "jozef", "giuseppe", "jose", "jozsef", "josip",
    ],
    &["marie", "maria", "marja", "mary", "marija"],
    &["anna", "ana", "anne", "anny"],
    &["anezka", "agnes", "agnetha", "agneta", "agnieszka"],
    &[
        "frantisek",
        "franz",
        "franciscus",
        "francis",
        "francesco",
        "francois",
        "franciszek",
        "ferenc",
    ],
    &[
        "vaclav",
        "wenzel",
        "wenceslaus",
        "venceslaus",
        "wenzeslaus",
        "waclaw",
    ],
    &[
        "jiri", "georg", "georgius", "george", "juraj", "jerzy", "gyorgy", "jorge",
    ],
    &[
        "karel", "karl", "carolus", "charles", "karol", "carlo", "carlos", "karoly",
    ],
    &["matej", "matthias", "mathias", "matyas", "mattia"],
    &[
        "matous",
        "matthaeus",
        "matthaus",
        "matthew",
        "mateusz",
        "matteo",
    ],
    &["tomas", "thomas", "tomasz", "tommaso"],
    &[
        "petr", "peter", "petrus", "pierre", "piotr", "pietro", "pedro",
    ],
    &["pavel", "paul", "paulus", "pawel", "paolo", "pal", "paulo"],
    &[
        "antonin", "anton", "antonius", "antal", "antoni", "antonio", "antoine", "anthony",
    ],
    &["martin", "martinus", "marcin", "martino"],
    &[
        "jakub", "jakob", "jacobus", "jacob", "jakab", "giacomo", "jacques", "james",
    ],
    &[
        "ondrej", "andreas", "andrej", "andrew", "andrzej", "andras", "andrea", "andre",
    ],
    &["vojtech", "adalbert", "adalbertus", "wojciech"],
    &[
        "katerina",
        "katharina",
        "catharina",
        "katarina",
        "katalin",
        "katarzyna",
        "catherine",
        "caterina",
    ],
    &[
        "alzbeta",
        "elisabeth",
        "elisabetha",
        "elizabeth",
        "elzbieta",
        "erzsebet",
        "elisabetta",
    ],
    &["magdalena", "magdalene", "madlena", "magdolna"],
    &[
        "terezie", "tereza", "theresia", "terezia", "teresa", "therese", "terez",
    ],
    &["barbora", "barbara", "borbala"],
    &["dorota", "dorothea", "dorotea", "dorottya"],
    &["ludmila", "ludmilla"],
    &["rozalie", "rozalia", "rosalia", "rosalie"],
    &["veronika", "veronica"],
    &["johana", "johanna", "joanna", "jana", "giovanna", "juana"],
    &["josefa", "josepha", "jozefa"],
    &["frantiska", "franziska", "francisca", "franciszka"],
    &[
        "mikulas", "nikolaus", "nicolaus", "nicholas", "mikolaj", "miklos", "nicola", "nicolas",
        "niklas",
    ],
    &[
        "vavrinec",
        "laurentius",
        "lorenz",
        "wawrzyniec",
        "lorenzo",
        "laurent",
        "lawrence",
    ],
    &[
        "rehor",
        "gregor",
        "gregorius",
        "gregory",
        "grzegorz",
        "gergely",
    ],
    &[
        "bartolomej",
        "bartholomaus",
        "bartholomaeus",
        "bartlomiej",
        "bartholomew",
    ],
    &["ignac", "ignaz", "ignatius", "ignacy", "ignacio"],
    &[
        "vincenc",
        "vinzenz",
        "vincentius",
        "wincenty",
        "vincent",
        "vincenzo",
    ],
    &["kristyna", "christina", "krystyna", "christine", "kristina"],
    &[
        "ludvik",
        "ludwig",
        "ludovicus",
        "ludwik",
        "louis",
        "luigi",
        "lajos",
    ],
    &["filip", "philipp", "philippus", "filippo", "philippe"],
    &["michal", "michael", "mihaly", "michele", "michel", "miguel"],
    &[
        "stepan",
        "stephan",
        "stephanus",
        "stefan",
        "istvan",
        "stefano",
        "etienne",
        "stephen",
    ],
    &[
        "jindrich", "heinrich", "henricus", "henryk", "henri", "henry", "enrico", "henrik",
    ],
    &["vit", "veit", "vitus", "wit", "vito"],
    &["prokop", "procopius"],
    &["augustin", "augustinus", "augustyn", "agoston"],
    &["leopold", "leopoldus"],
    &["emanuel", "immanuel"],
    &["eva", "eve"],
    &["zuzana", "susanna", "zsuzsanna", "zuzanna", "susanne"],
    &["zofie", "sofie", "sophia", "zofia", "sophie"],
    &[
        "marketa",
        "margaretha",
        "margareta",
        "margarete",
        "malgorzata",
        "margaret",
    ],
    &["rozina", "rosina"],
    &["apolena", "apollonia", "apolonia"],
    &["havel", "gallus"],
    &["blazej", "blasius"],
    &["kaspar", "caspar", "casparus"],
    &["lukas", "lucas"],
    &["krystof", "christoph", "christophorus", "krzysztof"],
    &["bedrich", "friedrich", "fridericus", "fryderyk"],
    &["oldrich", "ulrich", "udalricus"],
    &["alois", "aloysius", "aloisius"],
    &["jachym", "joachim"],
    &["valentin", "valentinus", "walenty"],
    &["vilem", "wilhelm", "guilielmus", "william", "wilhelmus"],
    &["linhart", "leonhard", "leonardus"],
    &["jilji", "aegidius", "egidius"],
    &["simon", "szymon"],
    &["urban", "urbanus"],
];

/// Sjednotí pravopis pro porovnání: bez diakritiky, w = v, th = t, ph = f, y = i,
/// ck = k, tz = c, sch = s, zdvojené souhlásky jednou, počáteční I před samohláskou = J.
pub(crate) fn normalize(s: &str) -> String {
    let f = super::fold(s.trim());
    let mut t = f
        .replace("sch", "s")
        .replace("th", "t")
        .replace("ph", "f")
        .replace("ck", "k")
        .replace("tz", "c")
        .replace("cz", "c")
        .replace('w', "v")
        .replace('y', "i");
    if t.starts_with('i') && t[1..].starts_with(['a', 'e', 'o', 'u']) {
        t.replace_range(0..1, "j");
    }
    // německé koncové z po souhlásce se píše česky c (Schwarz – Švarc, Kunz – Kunc)
    for end in ["rz", "nz", "lz"] {
        if t.len() > 3 && t.ends_with(end) {
            t.replace_range(t.len() - 1.., "c");
        }
    }
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if out.ends_with(c) && c.is_alphabetic() && !"aeiou".contains(c) {
            continue;
        }
        out.push(c);
    }
    out
}

fn variants() -> &'static HashMap<String, String> {
    static MAP: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        for group in GIVEN_VARIANTS {
            let head = normalize(group[0]);
            for v in *group {
                m.insert(normalize(v), head.clone());
            }
        }
        m
    })
}

/// Zástupce varianty jednoho křestního jména (Johann → jan).
fn canonical(token: &str) -> String {
    let n = normalize(token);
    variants().get(&n).cloned().unwrap_or(n)
}

/// Křestní jména rozdělená na slova (bez teček u zkratek a bez vlastních značek).
fn given_tokens(given: &str) -> Vec<String> {
    given
        .split(|c: char| c.is_whitespace() || c == '-' || c == ',')
        .map(letters_only)
        .filter(|t| !t.is_empty() && !AGE_MARKS.contains(&super::fold(t).as_str()))
        .map(str::to_string)
        .collect()
}

/// Rozlišení otce a syna; není to jméno, jinak by „Jan ml.“ a „Josef ml.“ měli jedno společné.
const AGE_MARKS: &[&str] = &["ml", "st", "mladsi", "starsi", "jun", "sen", "jr", "sr"];

/// Slovo bez znaků okolo („/Čermák/“, „(Anna)“, „J.“); vlastní značka bez písmen („%“, „//“)
/// není jméno a zbude z ní prázdný text.
fn letters_only(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphabetic())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GivenMatch {
    None,
    /// Jen počáteční písmeno („J.“ a „Jan“).
    Initial,
    /// Varianta téhož jména (Jan a Johann).
    Variant,
    Same,
}

/// Křestní jméno připravené k porovnání (spočítá se jednou za osobu).
#[derive(Debug, Default)]
pub(super) struct GivenKey {
    /// První jméno normalizované; prázdné = bez jména.
    pub(super) first: String,
    /// Zástupce varianty prvního jména.
    first_canon: String,
    /// Zástupci variant všech jmen.
    all: BTreeSet<String>,
    /// První jméno je zkratka („J.“).
    short: bool,
}

pub(super) fn given_key(given: &str) -> GivenKey {
    let tokens = given_tokens(given);
    let Some(first) = tokens.first() else {
        return GivenKey::default();
    };
    GivenKey {
        first: normalize(first),
        first_canon: canonical(first),
        all: tokens.iter().map(|t| canonical(t)).collect(),
        short: first.chars().count() == 1,
    }
}

/// Společný klíč osob, které mají místo jména „?“, „neznámý“ apod.
fn unnamed_key() -> GivenKey {
    GivenKey {
        first: "?".into(),
        first_canon: "?".into(),
        all: BTreeSet::from(["?".to_string()]),
        short: true,
    }
}

pub(super) fn given_match_keys(a: &GivenKey, b: &GivenKey) -> GivenMatch {
    if a.first.is_empty() || b.first.is_empty() {
        return GivenMatch::None;
    }
    if a.first == b.first {
        return GivenMatch::Same;
    }
    if a.first_canon == b.first_canon || !a.all.is_disjoint(&b.all) {
        return GivenMatch::Variant;
    }
    if (a.short || b.short) && a.first.chars().next() == b.first.chars().next() {
        return GivenMatch::Initial;
    }
    GivenMatch::None
}

pub(crate) fn given_match(a: &str, b: &str) -> GivenMatch {
    given_match_keys(&given_key(a), &given_key(b))
}

/// Příjmení k porovnání: bez přechýlení (Nováková → novák) a se sjednoceným pravopisem.
pub(crate) fn surname_key(s: &str) -> String {
    normalize(&surname_base(&super::fold(&surname_words(s))))
}

/// Příjmení bez vlastních značek a znaků okolo slov („/Čermáková/“ → „Čermáková“).
pub(super) fn surname_words(s: &str) -> String {
    let words: Vec<&str> = s
        .split_whitespace()
        .map(letters_only)
        .filter(|w| !w.is_empty())
        .collect();
    words.join(" ")
}

pub(crate) fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurnameMatch {
    /// Jedno z příjmení chybí.
    Unknown,
    None,
    Similar,
    Same,
}

pub(crate) fn surname_match(a: &BTreeSet<String>, b: &BTreeSet<String>) -> SurnameMatch {
    if a.is_empty() || b.is_empty() {
        return SurnameMatch::Unknown;
    }
    if !a.is_disjoint(b) {
        return SurnameMatch::Same;
    }
    let close = |x: &String, y: &String| {
        let n = x.chars().count().min(y.chars().count());
        let d = levenshtein(x, y);
        (n >= 5 && d <= 1) || (n >= 8 && d <= 2)
    };
    if a.iter().any(|x| b.iter().any(|y| close(x, y))) {
        SurnameMatch::Similar
    } else {
        SurnameMatch::None
    }
}

// ───────────────────────── porovnání osob ─────────────────────────

/// Údaje osoby připravené k porovnání.
struct Candidate<'a> {
    row: &'a PersonRow,
    given: String,
    given_key: GivenKey,
    /// Křestní jméno je opravdu zapsané, ne jen „?“, „neznámý“ nebo „syn“.
    named: bool,
    surnames: BTreeSet<String>,
    /// Jisté rodné příjmení ženy.
    birth_surname: BirthSurname,
    birth_year: Option<i64>,
    death_year: Option<i64>,
    /// Pořadové číslo dne narození a úmrtí, je-li datum celé a jisté.
    birth_day: Option<i64>,
    death_day: Option<i64>,
    birth_place: String,
    parents: BTreeSet<PersonId>,
    partners: BTreeSet<PersonId>,
    children: BTreeSet<PersonId>,
    /// Vlastní rodiče (bez adoptivních a nevlastních) k porovnání podle jména.
    birth_parents: Parents,
}

/// Rodiče, partneři a děti všech osob (jedním průchodem rodinami).
#[derive(Default)]
struct Kin {
    parents: BTreeMap<PersonId, BTreeSet<PersonId>>,
    partners: BTreeMap<PersonId, BTreeSet<PersonId>>,
    children: BTreeMap<PersonId, BTreeSet<PersonId>>,
    /// Vlastní rodiče (bez adoptivních a nevlastních).
    birth_parents: BTreeMap<PersonId, BTreeSet<PersonId>>,
}

/// `not_birth` jsou dvojice (dítě, rodič), kde druhý partner rodiny není vlastní rodič.
fn kin(data: &TreeData, not_birth: &BTreeSet<(PersonId, PersonId)>) -> Kin {
    let mut k = Kin::default();
    for f in data.families.values() {
        let partners: Vec<PersonId> = f.partners().collect();
        for &p in &partners {
            for &q in partners.iter().filter(|&&q| q != p) {
                k.partners.entry(p).or_default().insert(q);
            }
            for c in &f.children {
                k.children.entry(p).or_default().insert(c.0);
            }
        }
        for c in &f.children {
            k.parents
                .entry(c.0)
                .or_default()
                .extend(partners.iter().copied());
            if c.1 == "birth" {
                k.birth_parents.entry(c.0).or_default().extend(
                    partners
                        .iter()
                        .copied()
                        .filter(|&p| !not_birth.contains(&(c.0, p))),
                );
            }
        }
    }
    k
}

/// Zapsané rodné příjmení ženy. Stejné jako u partnera bývá příjmení po sňatku na špatném
/// místě, a proto jisté není.
fn birth_surname(data: &TreeData, row: &PersonRow, partners: &BTreeSet<PersonId>) -> BirthSurname {
    if row.sex != "F" {
        return BirthSurname::default();
    }
    let own = BirthSurname::new(row);
    let of_partner = partners
        .iter()
        .filter_map(|p| data.persons.get(p))
        .flat_map(|p| &p.names)
        .any(|n| known(&n.surname) && own.is(&surname_key(&n.surname)));
    if of_partner {
        BirthSurname::default()
    } else {
        own
    }
}

fn candidate<'a>(data: &'a TreeData, kin: &Kin, row: &'a PersonRow) -> Candidate<'a> {
    let given = row.primary().map(|n| n.given.clone()).unwrap_or_default();
    let named = known_given(&given);
    let surnames = row
        .names
        .iter()
        .filter(|n| known(&n.surname))
        .map(|n| surname_key(&n.surname))
        .filter(|s| !s.is_empty())
        .collect();
    let partners = kin.partners.get(&row.id).cloned().unwrap_or_default();
    let birth_surname = birth_surname(data, row, &partners);
    let day = |kind: &str| row.event(kind)?.date()?.exact_day();
    let birth_parents = Parents::new(
        kin.birth_parents
            .get(&row.id)
            .into_iter()
            .flatten()
            .filter_map(|p| data.persons.get(p)),
    );
    Candidate {
        row,
        // osoby s nahrazeným jménem se porovnají jen mezi sebou, ať je zapsané jakkoli
        given_key: match named {
            false if !given.trim().is_empty() => unnamed_key(),
            _ => given_key(&given),
        },
        given,
        named,
        surnames,
        birth_surname,
        birth_year: row.year("birth"),
        death_year: row.year("death"),
        birth_day: day("birth"),
        death_day: day("death"),
        birth_place: row
            .event("birth")
            .filter(|e| known(&e.place))
            .map(|e| normalize(&e.place))
            .unwrap_or_default(),
        parents: kin.parents.get(&row.id).cloned().unwrap_or_default(),
        partners,
        children: kin.children.get(&row.id).cloned().unwrap_or_default(),
        birth_parents,
    }
}

/// Body za shodu roků: `None` = údaje si odporují (nejde o tutéž osobu).
fn year_points(a: Option<i64>, b: Option<i64>, exact: u32, close: u32) -> Option<u32> {
    match (a, b) {
        (Some(a), Some(b)) => match (a - b).abs() {
            0 => Some(exact),
            1 => Some(close),
            2 => Some(close / 2),
            _ => None,
        },
        _ => Some(0),
    }
}

/// Míra shody dvou osob a důvody, nebo `None`, když totožné být nemohou.
fn compare(a: &Candidate, b: &Candidate) -> Option<(u32, Vec<String>)> {
    let (pa, pb) = (a.row, b.row);
    if pa.sex != pb.sex && pa.sex != "U" && pb.sex != "U" {
        return None;
    }
    // přímí příbuzní (rodič, dítě, partner) nejsou tatáž osoba
    if a.parents.contains(&pb.id)
        || b.parents.contains(&pa.id)
        || a.partners.contains(&pb.id)
        || a.children.contains(&pb.id)
    {
        return None;
    }
    let mut reasons = Vec::new();
    // nesouhlasící roky narození a úmrtí vylučují hned (levná kontrola napřed)
    year_points(a.birth_year, b.birth_year, 0, 0)?;
    year_points(a.death_year, b.death_year, 0, 0)?;
    let given = given_match_keys(&a.given_key, &b.given_key);
    if a.named != b.named {
        return None;
    }
    // třeba dvě manželky téhož muže se stejným křestním jménem
    if a.birth_surname.differs(&b.birth_surname) {
        return None;
    }
    let mut name = match given {
        // chybějící jméno není shoda
        _ if !a.named => 0,
        GivenMatch::None => return None,
        GivenMatch::Initial => 10,
        GivenMatch::Variant => {
            reasons.push(tr!(
                "duplicates.reason.name_variant",
                a = a.given.trim(),
                b = b.given.trim()
            ));
            25
        }
        GivenMatch::Same => 30,
    };
    let surname = surname_match(&a.surnames, &b.surnames);
    match surname {
        SurnameMatch::None => return None,
        SurnameMatch::Unknown => {}
        SurnameMatch::Similar => {
            reasons.push(tr!("duplicates.reason.similar_surname"));
            name += 20;
        }
        SurnameMatch::Same => name += 30,
    }
    if given == GivenMatch::Same && name >= 60 {
        reasons.insert(0, tr!("duplicates.reason.same_name"));
    }

    // celé datum (ne jen rok) se shoduje
    let same_day = |a: Option<i64>, b: Option<i64>| a.is_some() && a == b;
    let born_same_day = same_day(a.birth_day, b.birth_day);
    // Dítě dostávalo jméno po zemřelém sourozenci: kdo umřel dřív, než se druhý narodil, je někdo jiný
    // (u stejného dne narození je chyba v datu úmrtí).
    let before =
        |died: Option<i64>, born: Option<i64>| matches!((died, born), (Some(d), Some(b)) if d < b);
    if !born_same_day && (before(a.death_day, b.birth_day) || before(b.death_day, a.birth_day)) {
        return None;
    }
    let parents = compare_parents(&a.birth_parents, &b.birth_parents, born_same_day);
    if parents == ParentsMatch::Other {
        return None;
    }

    let mut evidence = 0u32;
    // dvě různá celá data nejsou shoda, i když mají stejný rok
    let other_day = |a: Option<i64>, b: Option<i64>| a.is_some() && b.is_some() && a != b;
    // o kolik se sníží zobrazená míra shody
    let mut discount = 0u32;
    // narození a úmrtí: rozdíl víc než 2 roky vylučuje
    if born_same_day {
        evidence += 30;
        reasons.push(tr!("duplicates.reason.birth_date"));
    } else if !other_day(a.birth_day, b.birth_day) {
        let p = year_points(a.birth_year, b.birth_year, 20, 14)?;
        if p > 0 {
            evidence += p;
            // jméno a rok narození mívá společné víc lidí: samy dají nejvýš 70 %
            discount = p / 2;
            reasons.push(tr!(
                "duplicates.reason.birth_year",
                year = a.birth_year.unwrap_or_default()
            ));
        }
    }
    if same_day(a.death_day, b.death_day) {
        evidence += 20;
        reasons.push(tr!("duplicates.reason.death_date"));
    } else if !other_day(a.death_day, b.death_day) {
        let p = year_points(a.death_year, b.death_year, 12, 8)?;
        if p > 0 {
            evidence += p;
            reasons.push(tr!(
                "duplicates.reason.death_year",
                year = a.death_year.unwrap_or_default()
            ));
        }
    }
    let dated = evidence > 0;
    if !a.birth_place.is_empty() && a.birth_place == b.birth_place {
        evidence += 10;
        reasons.push(tr!("duplicates.reason.birth_place"));
    }
    if !a.parents.is_disjoint(&b.parents) {
        evidence += 25;
        reasons.push(tr!("duplicates.reason.same_parents"));
    } else {
        match parents {
            ParentsMatch::Both => {
                evidence += 10;
                reasons.push(tr!("duplicates.reason.parent_names"));
            }
            ParentsMatch::Father => {
                evidence += 5;
                reasons.push(tr!("duplicates.reason.father_name"));
            }
            ParentsMatch::Mother => {
                evidence += 5;
                reasons.push(tr!("duplicates.reason.mother_name"));
            }
            ParentsMatch::Unknown | ParentsMatch::Other => {}
        }
    }
    if !a.partners.is_disjoint(&b.partners) {
        evidence += 25;
        reasons.push(tr!("duplicates.reason.same_partner"));
    }
    if !a.children.is_disjoint(&b.children) {
        evidence += 25;
        reasons.push(tr!("duplicates.reason.same_children"));
    }
    let enough_name = if a.named {
        name >= 40 || given == GivenMatch::Same && surname == SurnameMatch::Unknown
    } else {
        // beze jména rozhoduje datum narození nebo úmrtí
        dated
    };
    // samotné stejné jméno nestačí (Jan Novák bývá v rodokmenu víckrát)
    if evidence < 14 || !enough_name || name + evidence < 60 {
        return None;
    }
    Some(((name + evidence - discount).min(100), reasons))
}

/// Dvojice označené „nejsou totožné“ (menší id první).
pub(crate) fn ignored_pairs(
    conn: &Connection,
) -> Result<BTreeSet<(PersonId, PersonId)>, StoreError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [IGNORED_KEY],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .and_then(|r| serde_json::from_str::<Vec<(PersonId, PersonId)>>(&r).ok())
        .unwrap_or_default()
        .into_iter()
        .collect())
}

/// Dvojice (dítě, rodič), kde je dítě vlastní jen druhému z partnerů.
fn not_birth_parents(conn: &Connection) -> Result<BTreeSet<(PersonId, PersonId)>, StoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT person_id, other_parent FROM family_child
         WHERE other_parent IS NOT NULL AND other_relation IS NOT NULL AND other_relation <> 'birth'",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn ordered(a: PersonId, b: PersonId) -> (PersonId, PersonId) {
    (a.min(b), a.max(b))
}

/// Klíče, podle kterých se osoby dělí do skupin, aby se nemusel porovnávat každý s každým:
/// zástupce prvního křestního jména a počáteční písmeno.
fn buckets(c: &Candidate) -> Vec<String> {
    let k = &c.given_key;
    if k.first.is_empty() {
        return Vec::new();
    }
    let initial: String = k.first.chars().take(1).collect();
    let mut keys = vec![format!("i:{initial}")];
    if !k.short {
        keys.push(format!("g:{}", k.first_canon));
    }
    keys
}

impl Store {
    /// Možné duplicity v celém rodokmenu, nejpravděpodobnější první.
    pub fn find_duplicates(&self) -> Result<Vec<DuplicatePair>, StoreError> {
        let data = read_tree(&self.conn)?;
        let ignored = ignored_pairs(&self.conn)?;
        let kin = kin(&data, &not_birth_parents(&self.conn)?);
        let cands: Vec<Candidate> = data
            .persons
            .values()
            .map(|p| candidate(&data, &kin, p))
            .collect();
        // Osoby se stejným zástupcem jména se porovnají spolu; zkratky („J.“) se
        // porovnají se všemi osobami stejného počátečního písmene.
        let mut by_key: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, c) in cands.iter().enumerate() {
            for k in buckets(c) {
                by_key.entry(k).or_default().push(i);
            }
        }
        let mut seen = BTreeSet::new();
        let mut found: Vec<(u32, usize, usize, Vec<String>)> = Vec::new();
        let mut check = |i: usize, j: usize, found: &mut Vec<_>| {
            let (pa, pb) = (cands[i].row.id, cands[j].row.id);
            if pa == pb || !seen.insert(ordered(pa, pb)) || ignored.contains(&ordered(pa, pb)) {
                return;
            }
            if let Some((score, reasons)) = compare(&cands[i], &cands[j]) {
                found.push((score, i, j, reasons));
            }
        };
        for (key, members) in &by_key {
            if key.starts_with("g:") {
                for (x, &i) in members.iter().enumerate() {
                    for &j in &members[x + 1..] {
                        check(i, j, &mut found);
                    }
                }
            } else {
                // jen dvojice, kde aspoň jedna osoba má křestní jméno zkratkou
                let short: Vec<usize> = members
                    .iter()
                    .copied()
                    .filter(|&i| cands[i].given_key.short)
                    .collect();
                for &i in &short {
                    for &j in members {
                        check(i, j, &mut found);
                    }
                }
            }
        }
        found.sort_by(|x, y| {
            y.0.cmp(&x.0)
                .then(cands[x.1].row.id.cmp(&cands[y.1].row.id))
        });
        found.truncate(MAX_PAIRS);
        let mut out = Vec::with_capacity(found.len());
        for (score, i, j, reasons) in found {
            // starší záznam (menší id) první, ten se při sloučení ponechá
            let (i, j) = if cands[i].row.id < cands[j].row.id {
                (i, j)
            } else {
                (j, i)
            };
            let (Some(a), Some(b)) = (
                self.person_ref(cands[i].row.id)?,
                self.person_ref(cands[j].row.id)?,
            ) else {
                continue;
            };
            out.push(DuplicatePair {
                a,
                b,
                score,
                reasons,
            });
        }
        Ok(out)
    }

    /// Označí dvojici jako „nejsou totožné“ (už se nebude nabízet); jde vrátit.
    pub fn mark_not_duplicate(&mut self, a: PersonId, b: PersonId) -> Result<(), StoreError> {
        let mut pairs = ignored_pairs(&self.conn)?;
        pairs.insert(ordered(a, b));
        let names = format!(
            "{} – {}",
            self.person_ref(a)?.map(|p| p.name).unwrap_or_default(),
            self.person_ref(b)?.map(|p| p.name).unwrap_or_default()
        );
        let json = serde_json::to_string(&pairs.into_iter().collect::<Vec<_>>())
            .unwrap_or_else(|_| "[]".into());
        self.edit(&tr!("history.not_duplicate", names = names), |c| {
            c.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [IGNORED_KEY, &json],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_variants() {
        assert_eq!(given_match("Jan", "Johann"), GivenMatch::Variant);
        assert_eq!(given_match("Joannes", "Jan Nepomuk"), GivenMatch::Variant);
        assert_eq!(given_match("Ioannes", "Johannes"), GivenMatch::Variant);
        assert_eq!(given_match("Wenzel", "Václav"), GivenMatch::Variant);
        assert_eq!(given_match("Marie", "Maria"), GivenMatch::Variant);
        assert_eq!(given_match("Jan", "Jan"), GivenMatch::Same);
        assert_eq!(given_match("J.", "Josef"), GivenMatch::Initial);
        assert_eq!(given_match("Jan", "Josef"), GivenMatch::None);
        assert_eq!(given_match("Anna", "Anežka"), GivenMatch::None);
    }

    #[test]
    fn own_marks_are_not_names() {
        assert_eq!(given_match("Emanuel %", "Václav %"), GivenMatch::None);
        assert_eq!(given_match("Anna %", "Anna"), GivenMatch::Same);
        assert_eq!(given_match("Jan ml.", "Josef ml."), GivenMatch::None);
        assert_eq!(given_match("Jan ml.", "Johann"), GivenMatch::Variant);
        assert_eq!(surname_key("/Čermáková/"), surname_key("Čermák"));
        assert_eq!(surname_key("% Botková"), surname_key("Botková"));
        assert_eq!(surname_key("//"), "");
    }

    #[test]
    fn surnames() {
        let set = |s: &[&str]| s.iter().map(|x| surname_key(x)).collect::<BTreeSet<_>>();
        assert_eq!(
            surname_match(&set(&["Nováková"]), &set(&["Novák"])),
            SurnameMatch::Same
        );
        assert_eq!(
            surname_match(&set(&["Schwarz"]), &set(&["Švarc"])),
            SurnameMatch::Same
        );
        assert_eq!(
            surname_match(&set(&["Dvořák"]), &set(&["Dvorák"])),
            SurnameMatch::Same
        );
        assert_eq!(
            surname_match(&set(&["Procházka"]), &set(&["Procháska"])),
            SurnameMatch::Similar
        );
        assert_eq!(
            surname_match(&set(&["Novák"]), &set(&["Svoboda"])),
            SurnameMatch::None
        );
    }
}
