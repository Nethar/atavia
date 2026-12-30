//! Souřadnice bez internetu: přibalený seznam obcí, jejich částí, okresů a krajů
//! Česka a Slovenska (data GeoNames, CC BY 4.0; viz `data/README.md`).

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::PlaceName;
use crate::search::fold;
use crate::store::{Store, StoreError};

const DATA: &[u8] = include_bytes!("../../data/gazetteer.zip");

/// Místo ze seznamu obcí.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GazetteerHit {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// Druh místa (kód jako v `PLACE_KINDS`).
    pub kind: String,
    /// Okres („okres Kladno“), u okresů a krajů prázdný.
    pub district: String,
    /// Kraj („Středočeský kraj“).
    pub region: String,
    /// Stát (CZ, SK).
    pub country: String,
    pub population: u32,
    /// Další názvy (historické, cizojazyčné).
    pub names: Vec<PlaceName>,
}

struct Entry {
    hit: GazetteerHit,
    /// Složené tvary hlavního a dalších názvů pro hledání.
    keys: Vec<String>,
    /// Složený okres a kraj (pro upřesnění „Lhota, Kladno“).
    area: String,
}

struct Index {
    entries: Vec<Entry>,
    by_key: HashMap<String, Vec<usize>>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        load().unwrap_or(Index {
            entries: Vec::new(),
            by_key: HashMap::new(),
        })
    })
}

fn load() -> Option<Index> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(DATA)).ok()?;
    let mut text = String::new();
    zip.by_name("places.tsv")
        .ok()?
        .read_to_string(&mut text)
        .ok()?;
    let mut entries = Vec::new();
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 9 {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (f[1].parse::<f64>(), f[2].parse::<f64>()) else {
            continue;
        };
        let country = f[6].to_string();
        let names: Vec<PlaceName> = f[8]
            .split('|')
            .filter(|s| !s.is_empty())
            .map(|s| {
                let mut p = s.split('~');
                PlaceName {
                    name: p.next().unwrap_or_default().to_string(),
                    lang: p.next().unwrap_or_default().to_string(),
                    from_year: p.next().and_then(|y| y.get(..4)?.parse().ok()),
                    to_year: p.next().and_then(|y| y.get(..4)?.parse().ok()),
                }
            })
            .collect();
        let population: u32 = f[7].parse().unwrap_or(0);
        // GeoNames značí většinu měst jen jako obydlené místo; větší je nejspíš město
        let kind = match f[3] {
            "village" if population >= 5000 => "town",
            k => k,
        };
        let hit = GazetteerHit {
            name: f[0].to_string(),
            lat,
            lon,
            kind: kind.to_string(),
            // GeoNames píše „Jindřichŭv Hradec“ s obloučkem místo kroužku
            district: district_name(&f[4].replace('ŭ', "ů"), &country),
            region: region_name(f[5], &country),
            country,
            population,
            names,
        };
        let mut keys = vec![fold(&hit.name)];
        keys.extend(hit.names.iter().map(|n| fold(&n.name)));
        keys.dedup();
        let area = fold(&format!("{} {}", hit.district, hit.region));
        let i = entries.len();
        for k in &keys {
            by_key.entry(k.clone()).or_default().push(i);
        }
        entries.push(Entry { hit, keys, area });
    }
    Some(Index { entries, by_key })
}

/// „Okres Kladno“ i „Kladno“ → „okres Kladno“.
fn district_name(raw: &str, country: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    let base = raw
        .strip_prefix("Okres ")
        .or_else(|| raw.strip_prefix("okres "))
        .unwrap_or(raw);
    let _ = country;
    format!("okres {base}")
}

/// Úřední název kraje („Liberecký“ → „Liberecký kraj“, „Banskobystrický“ → „Banskobystrický kraj“).
fn region_name(raw: &str, _country: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() || raw.to_lowercase().contains("kraj") || raw.starts_with("Hlavní město") {
        raw.to_string()
    } else {
        format!("{raw} kraj")
    }
}

/// Najde místo v seznamu obcí. Dotaz je název místa, za čárkou může být upřesnění
/// (okres, kraj): „Lhota, Kladno“. Nejdřív přesné shody hlavního názvu, pak dalších
/// názvů; v rámci nich shody s upřesněním a větší obce dřív.
pub fn lookup(query: &str, limit: usize) -> Vec<GazetteerHit> {
    let mut parts = query.split(',');
    let name = fold(parts.next().unwrap_or_default().trim());
    if name.is_empty() {
        return Vec::new();
    }
    let hint: Vec<String> = parts
        .map(|p| fold(p.trim()))
        .filter(|p| !p.is_empty())
        .collect();
    let idx = index();
    let Some(found) = idx.by_key.get(&name) else {
        return Vec::new();
    };
    let mut scored: Vec<(i64, &Entry)> = found
        .iter()
        .map(|&i| {
            let e = &idx.entries[i];
            let main = (e.keys[0] == name) as i64;
            let hinted = hint
                .iter()
                .filter(|h| {
                    e.area.contains(h.as_str())
                        || h.split_whitespace()
                            .filter(|w| *w != "okres" && *w != "kraj" && *w != "okr")
                            .any(|w| w.len() > 2 && e.area.contains(w))
                })
                .count() as i64;
            let kind = match e.hit.kind.as_str() {
                "town" | "village" => 2,
                "part" => 1,
                _ => 0,
            };
            (hinted * 1000 + main * 100 + kind * 10, e)
        })
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.hit.population.cmp(&a.1.hit.population))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, e)| e.hit.clone())
        .collect()
}

/// Je název obcí ze seznamu obcí (hlavní nebo další název, bez ohledu na diakritiku)?
pub fn is_known_town(name: &str) -> bool {
    let key = fold(name.trim());
    !key.is_empty() && index().by_key.contains_key(&key)
}

/// Oddělí od názvu místa číslo domu: „Sloupnice 303“, „Sloupnice č.p. 303“,
/// „Sloupnice čp. 303/2“, „Sloupnice, č. 12a“ → („Sloupnice“, „303“ …). Označení může
/// být i nalepené na číslo („Sloupnice č.303“) nebo oddělené pevnou mezerou.
/// Vrátí `None`, když název žádné číslo domu nekončí.
pub fn split_house_number(name: &str) -> Option<(String, String)> {
    let name = name.replace(['\u{a0}', '\u{202f}'], " ");
    let (head, last) = name
        .trim()
        .rsplit_once(|c: char| c.is_whitespace() || c == ',')?;
    // „č.303“, „čp.303“: označení nalepené na číslo patří k názvu před ním, kde se odřízne
    let (label, last) = last.split_at(last.find(|c: char| c.is_ascii_digit())?);
    let head = head.trim_end_matches([' ', ',']);
    let labelled = format!("{head} {label}");
    let mut chars = last.chars().peekable();
    // číslo: číslice, případně /číslice a jedno písmeno na konci („12a“, „303/2“)
    if !chars.peek().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let valid = last
        .trim_end_matches(|c: char| c.is_alphabetic())
        .chars()
        .all(|c| c.is_ascii_digit() || c == '/')
        && last.chars().filter(|c| c.is_alphabetic()).count() <= 1
        && !last.ends_with('/');
    if !valid {
        return None;
    }
    // označení před číslem („č.p.“, „čp.“, „č. p.“, „č.“, „č.ev.“, „čo.“, „No.“)
    let mut base = labelled.trim_end_matches([' ', ',']).to_string();
    loop {
        let folded = fold(&base);
        let Some(cut) = [
            "c.p.", "c. p.", "cp.", "cp", "c.", "c.ev.", "c. ev.", "ev.c.", "c.o.", "co.", "no.",
            "nr.", "cislo", "c.d.", "cd.",
        ]
        .iter()
        .filter(|m| {
            folded.ends_with(*m)
                && folded[..folded.len() - m.len()]
                    .chars()
                    .last()
                    .is_none_or(|c| c == ' ' || c == ',')
        })
        .map(|m| m.chars().count())
        .max() else {
            break;
        };
        let keep = base.chars().count() - cut;
        base = base.chars().take(keep).collect::<String>();
        base = base.trim_end_matches([' ', ',']).to_string();
    }
    let base = base.trim().to_string();
    // text před číslicemi není označení čísla domu („Sloupnice x303“)
    if !label.is_empty() && base.len() > head.len() {
        return None;
    }
    // obec musí mít název z písmen („Praha 2“ zůstane, jen když ho seznam obcí zná)
    if base.is_empty() || !base.chars().any(|c| c.is_alphabetic()) {
        return None;
    }
    Some((base, last.to_string()))
}

/// Vzdálenost dvou bodů v kilometrech (přibližně, stačí na porovnání).
/// Část místa, která může být obcí: ne číslo domu, ne zkratka ani název země.
pub fn is_place_name(part: &str) -> bool {
    const COUNTRIES: [&str; 8] = [
        "česko",
        "česká republika",
        "čr",
        "slovensko",
        "slovenská republika",
        "czech republic",
        "czechia",
        "slovakia",
    ];
    let lower = part.to_lowercase();
    part.chars().filter(|c| c.is_alphabetic()).count() > 2 && !COUNTRIES.contains(&lower.as_str())
}

pub(super) fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let k = (a.0.to_radians().cos() + b.0.to_radians().cos()) / 2.0;
    let dx = (a.1 - b.1) * k;
    let dy = a.0 - b.0;
    (dx * dx + dy * dy).sqrt() * 111.0
}

/// Návrh souřadnic pro místo rodokmenu bez souřadnic.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoordinateProposal {
    pub place: i64,
    pub place_name: String,
    /// Počet událostí s místem.
    pub events: usize,
    /// Nejpravděpodobnější obec.
    pub hit: GazetteerHit,
    /// Seznam obcí zná víc míst tohoto názvu; navržené je to nejpravděpodobnější.
    pub ambiguous: bool,
    /// U víc obcí téhož jména: všechny možnosti (navržená první).
    pub options: Vec<GazetteerHit>,
    /// Navržená obec je ze stejného jména nejblíž ostatním místům rodokmenu.
    pub nearest: bool,
    /// Číslo domu oddělené od názvu („Sloupnice 303“ → „303“).
    pub house: Option<String>,
    /// Název bez čísla domu („Sloupnice“).
    pub base_name: String,
}

/// Kolik možností se nabídne u víc obcí téhož jména.
const OPTIONS: usize = 30;

/// Jedno doplnění souřadnic: místo, poloha a druh; volitelně obec, pod kterou
/// se místo (dům) zařadí.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CoordinateItem {
    pub place: i64,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub municipality: Option<MunicipalityRef>,
}

/// Obec, pod kterou se zařadí dům (najde se podle názvu, chybějící se založí).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MunicipalityRef {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub kind: String,
}

impl Store {
    /// Navrhne souřadnice pro místa bez souřadnic podle seznamu obcí
    /// (`only` = jen pro jedno místo, i když už souřadnice má: třeba po přejmenování).
    pub fn coordinate_proposals(
        &self,
        only: Option<i64>,
    ) -> Result<Vec<CoordinateProposal>, StoreError> {
        let all = self.places_overview()?;
        // těžiště míst se souřadnicemi: u víc obcí téhož jména vyhraje ta nejbližší
        // (dosavadní poloha hledaného místa nerozhoduje, může patřit starému názvu)
        let known: Vec<(f64, f64)> = all
            .iter()
            .filter(|p| only != Some(p.id))
            .filter_map(|p| Some((p.data.lat?, p.data.lon?)))
            .collect();
        let center = (!known.is_empty()).then(|| {
            let n = known.len() as f64;
            (
                known.iter().map(|k| k.0).sum::<f64>() / n,
                known.iter().map(|k| k.1).sum::<f64>() / n,
            )
        });
        let mut out = Vec::new();
        for p in all {
            let wanted = match only {
                Some(id) => p.id == id,
                None => p.data.lat.is_none(),
            };
            if !wanted {
                continue;
            }
            if let Some(proposal) = propose(&p.data.name, &p.parents, center) {
                out.push(CoordinateProposal {
                    place: p.id,
                    place_name: p.data.name,
                    events: p.events,
                    ..proposal
                });
            }
        }
        Ok(out)
    }

    /// Doplní souřadnice (a druh, pokud chybí) více místům najednou, jedním krokem
    /// historie. Místo s obcí se zařadí pod ni (jen když ještě nemá nadřazené místo);
    /// chybějící obec se založí se souřadnicemi ze seznamu obcí.
    pub fn set_place_coordinates(&mut self, items: &[CoordinateItem]) -> Result<(), StoreError> {
        if items.is_empty() {
            return Ok(());
        }
        let ok =
            |lat: f64, lon: f64| (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
        for i in items {
            if !ok(i.lat, i.lon) || i.municipality.as_ref().is_some_and(|m| !ok(m.lat, m.lon)) {
                return Err(StoreError::Invalid(tr!("places.bad_coords")));
            }
        }
        self.edit(&trn!("history.place_coords", items.len() as i64), |conn| {
            for i in items {
                conn.execute(
                    "UPDATE place SET lat = ?2, lon = ?3, kind = coalesce(kind, nullif(?4,''))
                         WHERE id = ?1",
                    rusqlite::params![i.place, i.lat, i.lon, i.kind],
                )?;
                let Some(m) = &i.municipality else { continue };
                let name = m.name.trim();
                if name.is_empty() {
                    continue;
                }
                let found: Option<i64> = conn
                    .query_row("SELECT id FROM place WHERE name = ?1", [name], |r| r.get(0))
                    .optional()?;
                let parent = match found {
                    Some(id) => {
                        conn.execute(
                            "UPDATE place SET lat = coalesce(lat, ?2), lon = coalesce(lon, ?3),
                                              kind = coalesce(kind, nullif(?4,''))
                             WHERE id = ?1",
                            rusqlite::params![id, m.lat, m.lon, m.kind],
                        )?;
                        id
                    }
                    None => {
                        conn.execute(
                            "INSERT INTO place (name, kind, lat, lon) VALUES (?1, nullif(?2,''), ?3, ?4)",
                            rusqlite::params![name, m.kind, m.lat, m.lon],
                        )?;
                        conn.last_insert_rowid()
                    }
                };
                if parent != i.place {
                    conn.execute(
                        "UPDATE place SET parent = ?2 WHERE id = ?1 AND parent IS NULL",
                        rusqlite::params![i.place, parent],
                    )?;
                }
            }
            Ok(())
        })
    }
}

/// Hledání obce, jak ho píše uživatel: celý název, bez čísla domu, po částech mezi čárkami.
pub fn search(query: &str, limit: usize) -> Vec<GazetteerHit> {
    let mut hits = lookup(query, limit);
    if hits.is_empty()
        && let Some((base, _)) = split_house_number(query)
    {
        hits = lookup(&base, limit);
    }
    if hits.is_empty()
        && let Some((found, ..)) = by_parts(query, &[])
    {
        hits = found;
        hits.truncate(limit);
    }
    hits
}

/// Výsledek hledání po částech: shody, číslo domu, hledaný název, upřesněno další částí.
type PartsHit = (Vec<GazetteerHit>, Option<String>, String, bool);

/// Hledání po částech názvu mezi čárkami: první část, která je obcí ze seznamu.
fn by_parts(name: &str, parents: &[String]) -> Option<PartsHit> {
    let parts: Vec<(String, Option<String>)> = name
        .split(',')
        .map(|p| {
            let p = p.trim();
            match split_house_number(p) {
                Some((base, number)) => (base, Some(number)),
                None => (p.to_string(), None),
            }
        })
        .collect();
    if parts.len() < 2 {
        return None;
    }
    (0..parts.len())
        .filter(|&i| is_place_name(&parts[i].0))
        .find_map(|i| {
            let mut q = parts[i].0.clone();
            for hint in parts[i + 1..].iter().map(|p| &p.0).chain(parents) {
                q.push_str(", ");
                q.push_str(hint);
            }
            let hits = lookup(&q, OPTIONS);
            let hinted = parts[i + 1..].iter().any(|p| is_place_name(&p.0));
            (!hits.is_empty()).then(|| (hits, parts[i].1.clone(), parts[i].0.clone(), hinted))
        })
}

/// Návrh pro jeden název (bez id místa): nejdřív celý název, pak bez čísla domu.
fn propose(
    name: &str,
    parents: &[String],
    center: Option<(f64, f64)>,
) -> Option<CoordinateProposal> {
    let query = |n: &str| {
        let mut q = n.to_string();
        // upřesnění z nadřazených míst („Lhota“ v okrese Kladno)
        for parent in parents {
            q.push_str(", ");
            q.push_str(parent);
        }
        q
    };
    // „Sloupnice, č. 303“: za čárkou je jen číslo domu, ne upřesnění obce
    let whole = match split_house_number(name) {
        Some((base, _)) if name.contains(',') && !base.contains(',') => Vec::new(),
        _ => lookup(&query(name), OPTIONS),
    };
    let (mut hits, mut house, mut base_name) = match whole {
        hits if !hits.is_empty() => (hits, None, name.trim().to_string()),
        _ => match split_house_number(name) {
            Some((base, number)) => (lookup(&query(&base), OPTIONS), Some(number), base),
            None => (Vec::new(), None, name.trim().to_string()),
        },
    };
    let mut hinted = !parents.is_empty();
    if hits.is_empty() {
        // „Šebestov 111, Stachy, CZ“: obec hledá po částech mezi čárkami,
        // další části upřesňují (Šebestov u Stach), čísla a země se přeskočí
        let by_hint;
        (hits, house, base_name, by_hint) = by_parts(name, parents)?;
        hinted |= by_hint;
    }
    // cizojazyčný název obce v jiném státě neruší obec, která se tak opravdu jmenuje
    // (Bělá v Česku proti maďarskému Béla)
    let key = fold(&base_name);
    let own: Vec<String> = hits
        .iter()
        .filter(|h| fold(&h.name) == key)
        .map(|h| h.country.clone())
        .collect();
    if !own.is_empty() {
        hits.retain(|h| fold(&h.name) == key || own.contains(&h.country));
    }
    // víc stejně pojmenovaných míst: jednoznačné jen při upřesnění nadřazeným
    // místem nebo když je první místo mnohem větší (Tábor proti osadě Tábor)
    let ambiguous = match hits.get(1) {
        None => false,
        Some(_) if hinted => false,
        Some(second) => second.population.saturating_mul(20) >= hits[0].population.max(1),
    };
    let mut nearest = false;
    if ambiguous && let Some(c) = center {
        hits.sort_by(|a, b| distance(c, (a.lat, a.lon)).total_cmp(&distance(c, (b.lat, b.lon))));
        nearest = true;
    }
    let options = if ambiguous { hits.clone() } else { Vec::new() };
    Some(CoordinateProposal {
        place: 0,
        place_name: String::new(),
        events: 0,
        hit: hits.swap_remove(0),
        ambiguous,
        options,
        nearest,
        house,
        base_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_loads_and_finds_places() {
        assert!(index().entries.len() > 20_000);
        let praha = &lookup("Praha", 1)[0];
        assert_eq!(praha.country, "CZ");
        assert!((praha.lat - 50.08).abs() < 0.1);
        // historický název
        let ostrava = &lookup("Mährisch-Ostrau", 1)[0];
        assert_eq!(ostrava.name, "Ostrava");
        // maďarské názvy slovenských obcí z matrik
        assert_eq!(lookup("Nagyszombat", 1)[0].name, "Trnava");
        assert_eq!(lookup("Privigye", 1)[0].name, "Prievidza");
        assert_eq!(lookup("Szered", 1)[0].name, "Sereď");
        // česká obec má před maďarským názvem přednost
        assert_eq!(lookup("Krakovany", 1)[0].name, "Krakovany");
        assert_eq!(lookup("Bělá", 1)[0].country, "CZ");
        // bez diakritiky a s upřesněním okresu
        let lhota = &lookup("lhota, kladno", 1)[0];
        assert_eq!(lhota.name, "Lhota");
        assert!(lhota.district.contains("Kladno"), "{lhota:?}");
        assert!(lookup("Neexistujícíves", 5).is_empty());
        // kraje mají úřední tvar
        assert!(index().entries.iter().all(|e| e.hit.region.is_empty()
            || e.hit.region.to_lowercase().contains("kraj")
            || e.hit.region.contains("Praha")));
    }

    #[test]
    fn house_numbers() {
        let s = |n: &str| split_house_number(n).map(|(a, b)| format!("{a}|{b}"));
        assert_eq!(s("Sloupnice 303").as_deref(), Some("Sloupnice|303"));
        assert_eq!(s("Sloupnice č.p. 303").as_deref(), Some("Sloupnice|303"));
        assert_eq!(s("Sloupnice čp. 17").as_deref(), Some("Sloupnice|17"));
        assert_eq!(s("Sloupnice čp 17").as_deref(), Some("Sloupnice|17"));
        assert_eq!(s("Sloupnice č. p. 17").as_deref(), Some("Sloupnice|17"));
        assert_eq!(
            s("Horní Sloupnice, č. 12a").as_deref(),
            Some("Horní Sloupnice|12a")
        );
        assert_eq!(s("Brno 303/2").as_deref(), Some("Brno|303/2"));
        // označení nalepené na číslo a pevná mezera
        for n in [
            "Sloupnice č.303",
            "Sloupnice čp.303",
            "Sloupnice č.p.303",
            "Sloupnice č. p.303",
            "Sloupnice, č.303",
            "Sloupnice, č. 303",
            "Sloupnice,č.p.303",
            "Sloupnice\u{a0}303",
            "Sloupnice č.\u{a0}303",
            "Sloupnice č.\u{a0}p.\u{a0}303",
        ] {
            assert_eq!(s(n).as_deref(), Some("Sloupnice|303"), "{n}");
        }
        assert_eq!(s("Sloupnice x303"), None);
        assert_eq!(s("Sloupnice A4"), None);
        assert_eq!(s("Sloupnice č.303b/"), None);
        assert_eq!(s("č.303"), None);
        assert_eq!(s("Sloupnice"), None);
        assert_eq!(s("Sloupnice 3a4"), None);
        assert_eq!(s("123"), None);
        assert_eq!(s("č.p. 5"), None);
    }

    #[test]
    fn proposal_by_comma_parts() {
        // osada Šebestov v seznamu obcí není: obec Stachy z další části (na Šumavě)
        let p = propose("Šebestov 111, Stachy, CZ", &[], None).expect("návrh");
        assert_eq!(p.hit.name, "Stachy");
        assert_eq!(p.hit.district, "okres Prachatice");
        assert!(!p.ambiguous);
        // číslo domu u obce v první části
        let p = propose("Tábor 303, Česko", &[], None).expect("návrh");
        assert_eq!(p.hit.name, "Tábor");
        assert_eq!(p.house.as_deref(), Some("303"));
        assert!(propose("Neexistující Ves 12, CZ", &[], None).is_none());
        // ruční hledání v Správě míst stejně
        assert_eq!(search("Šebestov 111, Stachy, CZ", 12)[0].name, "Stachy");
    }

    #[test]
    fn proposal_for_house_number() {
        let p = propose("Tábor 303", &[], None).expect("návrh");
        assert_eq!(p.hit.name, "Tábor");
        assert_eq!(p.house.as_deref(), Some("303"));
        assert_eq!(p.base_name, "Tábor");
        for n in ["Tábor č.303", "Tábor čp.303", "Tábor, č. 303", "Tábor, 303"] {
            let p = propose(n, &[], None).expect("návrh");
            assert_eq!(p.hit.name, "Tábor", "{n}");
            assert_eq!(p.house.as_deref(), Some("303"), "{n}");
            assert_eq!(p.base_name, "Tábor", "{n}");
        }
        let p = propose("Tábor", &[], None).expect("návrh");
        assert_eq!(p.house, None);
        // víc obcí téhož jména: nejbližší k ostatním místům rodokmenu
        let near_kladno = propose("Lhota", &[], Some((50.15, 14.1))).expect("návrh");
        assert!(near_kladno.ambiguous && near_kladno.nearest);
        assert!(near_kladno.options.len() > 2);
        assert!(
            near_kladno.hit.district.contains("Kladno"),
            "{:?}",
            near_kladno.hit
        );
    }
}
