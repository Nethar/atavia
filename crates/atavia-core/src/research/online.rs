//! Kde hledat osobu online: archiv s digitalizovanými matrikami pro každé místo
//! narození, sňatku a úmrtí (kraj ze seznamu obcí) a odkazy s vyplněným hledáním na rodopisné
//! servery. Nic se neodesílá, okno jen otevře odkaz v prohlížeči.

use serde::Serialize;

use crate::card::CardEvent;
use crate::date::{DateQualifier, GenDate};
use crate::model::{NameKind, PersonId};
use crate::places::gazetteer::{self, GazetteerHit};
use crate::store::{Store, StoreError};

/// Archiv s digitalizovanými matrikami.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Archive {
    /// Zkratka archivu (`soahk`, `zao` …).
    pub id: &'static str,
    /// Úřední název archivu.
    pub name: &'static str,
    /// Portál s matrikami; prázdný u slovenských archivů.
    pub url: &'static str,
}

/// Odkaz s vyplněným hledáním na rodopisném serveru.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnlineLink {
    /// `familysearch`, `familysearch-sk`, `myheritage`, `geni`, `kdejsme`, `nazwiska` nebo `gedbas`.
    pub id: &'static str,
    pub url: String,
}

/// Událost, která bývá zapsaná v matrice.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegisterEvent {
    /// `birth` (i křest), `marriage` nebo `death` (i pohřeb).
    pub kind: &'static str,
    /// Roky od–do, ve kterých zápis hledat (u přibližného data širší rozmezí).
    pub years: Option<(i32, i32)>,
    /// Hledání v rejstříku s vyplněným příjmením a roky (Geneteka u polských míst).
    pub index_url: Option<String>,
}

/// Místo, kde hledat zápisy osoby v matrikách, a události, které se tam staly.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegisterPlace {
    pub events: Vec<RegisterEvent>,
    /// Místo, jak je v rodokmenu.
    pub place: String,
    /// Obec ze seznamu obcí, ke které místo patří.
    pub municipality: String,
    /// Okres („okres Ústí nad Orlicí“).
    pub district: String,
    /// Kraj („Pardubický kraj“).
    pub region: String,
    /// Stát (CZ, SK, PL, AT, DE), prázdný, když místo není v seznamu obcí.
    pub country: String,
    /// Archiv s matrikami pro toto místo (na Slovensku bez portálu, viz [`slovak_archive`]).
    pub archive: Option<Archive>,
    /// Portály s matrikami u rakouských a německých míst: diecéze, kterým území patří. Hranice diecézí
    /// se s okresy nekryjí, proto jich může být víc.
    pub portals: Vec<Archive>,
    /// Zábor, ke kterému polské místo patřilo (`russian`, `prussian`, `austrian`); podle něj se
    /// liší jazyk a podoba matrik. Prázdný, když okres zábory rozdělovaly nebo nejde o Polsko.
    pub partition: &'static str,
}

/// Podklady pro hledání osoby online.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnlineSearch {
    pub given: String,
    pub surname: String,
    /// Rodné příjmení, liší-li se od příjmení.
    pub birth_surname: String,
    pub birth_year: Option<i32>,
    /// Rok narození není přesný (okolo, před …), hledá se v širším rozmezí.
    pub birth_approx: bool,
    pub death_year: Option<i32>,
    /// Místo narození (nebo křtu), jak je v rodokmenu.
    pub place: String,
    /// Různá místa narození, sňatků a úmrtí (v tomto pořadí); události ze stejné obce
    /// jsou v jedné položce.
    pub registers: Vec<RegisterPlace>,
    pub links: Vec<OnlineLink>,
}

const AHMP: Archive = Archive {
    id: "ahmp",
    name: "Archiv hlavního města Prahy",
    url: "https://digi.ahmp.cz/pragapublica/",
};
const SOA_PRAHA: Archive = Archive {
    id: "soapraha",
    name: "Státní oblastní archiv v Praze",
    url: "https://ebadatelna.soapraha.cz/",
};
const SOA_TREBON: Archive = Archive {
    id: "soatrebon",
    name: "Státní oblastní archiv v Třeboni",
    url: "https://digi.ceskearchivy.cz/",
};
const SOA_PLZEN: Archive = Archive {
    id: "soaplzen",
    name: "Státní oblastní archiv v Plzni",
    url: "https://www.portafontium.eu/",
};
const SOA_LITOMERICE: Archive = Archive {
    id: "soalitomerice",
    name: "Státní oblastní archiv v Litoměřicích",
    url: "https://digi.soalitomerice.cz/digitalnibadatelna/",
};
const SOA_HK: Archive = Archive {
    id: "soahk",
    name: "Státní oblastní archiv v Hradci Králové",
    url: "https://aron.vychodoceskearchivy.cz/",
};
const MZA: Archive = Archive {
    id: "mza",
    name: "Moravský zemský archiv v Brně",
    url: "https://www.mza.cz/actapublica/",
};
const ZAO: Archive = Archive {
    id: "zao",
    name: "Zemský archiv v Opavě",
    url: "https://digi.archives.cz/",
};

/// Slovenské církevní matriky všech archivů (sbírka FamilySearch).
pub(super) const SLOVAK_REGISTERS: Archive = Archive {
    id: "familysearch-sk",
    name: "FamilySearch",
    url: "https://www.familysearch.org/search/collection/1554443",
};

/// Společný portál polských státních archivů. Matriky jsou rozdělené mezi státní archivy, archivy
/// diecézí a úřady, proto se u obce neuvádí jeden archiv.
pub(super) const POLISH_ARCHIVES: Archive = Archive {
    id: "szukajwarchiwach",
    name: "Szukaj w Archiwach",
    url: "https://www.szukajwarchiwach.gov.pl/",
};

/// Zábor podle dnešního vojvodství a okresu. Okresy, které hranice záborů dělila, a Bělostocko,
/// kde platila jiná pravidla než v Království polském, zůstávají prázdné.
fn partition(region: &str, district: &str) -> &'static str {
    let region = crate::search::fold(region);
    let district = crate::search::fold(district);
    let within = |names: &[&str]| names.iter().any(|n| district.ends_with(n));
    match region.trim_start_matches("wojewodztwo ") {
        "dolnoslaskie"
        | "opolskie"
        | "lubuskie"
        | "zachodniopomorskie"
        | "pomorskie"
        | "warminsko-mazurskie" => "prussian",
        "podkarpackie" => "austrian",
        "mazowieckie" | "lodzkie" | "swietokrzyskie" | "lubelskie" => "russian",
        "podlaskie" => {
            if within(&[
                "lomzynski",
                "lomza",
                "zambrowski",
                "kolnenski",
                "grajewski",
                "augustowski",
                "suwalski",
                "suwalki",
                "sejnenski",
            ]) {
                "russian"
            } else {
                ""
            }
        }
        "kujawsko-pomorskie" => {
            if within(&["golubsko-dobrzynski"]) {
                ""
            } else if within(&[
                "aleksandrowski",
                "lipnowski",
                "radziejowski",
                "rypinski",
                "wloclawski",
                "wloclawek",
            ]) {
                "russian"
            } else {
                "prussian"
            }
        }
        "wielkopolskie" => {
            if within(&[
                "kaliski", "kalisz", "kolski", "koninski", "konin", "slupecki", "turecki",
            ]) {
                "russian"
            } else {
                "prussian"
            }
        }
        "malopolskie" => {
            if within(&["krakowski", "krakow"]) {
                ""
            } else if within(&["miechowski", "olkuski", "proszowicki"]) {
                "russian"
            } else {
                "austrian"
            }
        }
        "slaskie" => {
            if within(&[
                "bielski",
                "bielsko-biala",
                "cieszynski",
                "zywiecki",
                "jaworzno",
            ]) {
                "austrian"
            } else if within(&[
                "bedzinski",
                "czestochowski",
                "czestochowa",
                "dabrowa gornicza",
                "klobucki",
                "myszkowski",
                "sosnowiec",
                "zawiercianski",
            ]) {
                "russian"
            } else {
                "prussian"
            }
        }
        _ => "",
    }
}

macro_rules! matricula {
    ($id:literal, $country:literal, $name:literal) => {
        Archive {
            id: concat!("matricula-", $id),
            name: $name,
            url: concat!(
                "https://data.matricula-online.eu/de/",
                $country,
                "/",
                $id,
                "/"
            ),
        }
    };
}

/// Evangelické matriky Německa (placený přístup).
const ARCHION: Archive = Archive {
    id: "archion",
    name: "Archion",
    url: "https://www.archion.de/",
};

/// Portály s matrikami místa v Rakousku nebo v Německu.
pub(super) fn portals(country: &str, region: &str, district: &str) -> Vec<Archive> {
    match country {
        "AT" => austrian_portals(region, district),
        "DE" => german_portals(region, district),
        _ => Vec::new(),
    }
}

/// Portály s katolickými matrikami rakouského místa podle spolkové země a okresu. Dolní Rakousy dělí
/// diecéze St. Pölten a arcidiecéze vídeňská; okresy Kremže a Tulln leží v obou. Burgenland má
/// vlastní placený portál.
fn austrian_portals(region: &str, district: &str) -> Vec<Archive> {
    const WIEN: Archive = matricula!("wien", "oesterreich", "Erzdiözese Wien");
    const POELTEN: Archive = matricula!("st-poelten", "oesterreich", "Diözese St. Pölten");
    let west = [
        "Amstetten",
        "Gmünd",
        "Horn",
        "Lilienfeld",
        "Melk",
        "Pölten",
        "Scheibbs",
        "Waidhofen",
        "Zwettl",
    ];
    match region {
        "Wien" => vec![WIEN],
        "Niederösterreich" => {
            if west.iter().any(|d| district.contains(d)) {
                vec![POELTEN]
            } else if ["Krems", "Tulln"].iter().any(|d| district.contains(d)) {
                vec![POELTEN, WIEN]
            } else {
                vec![WIEN]
            }
        }
        "Oberösterreich" => vec![matricula!("oberoesterreich", "oesterreich", "Diözese Linz")],
        "Salzburg" => vec![matricula!("salzburg", "oesterreich", "Erzdiözese Salzburg")],
        "Steiermark" => vec![matricula!(
            "graz-seckau",
            "oesterreich",
            "Diözese Graz-Seckau"
        )],
        "Kärnten" => vec![matricula!("gurk", "oesterreich", "Diözese Gurk")],
        "Tirol" => vec![matricula!("tirol", "oesterreich", "Tiroler Landesarchiv")],
        "Vorarlberg" => vec![matricula!(
            "vorarlberg",
            "oesterreich",
            "Vorarlberger Landesarchiv"
        )],
        "Burgenland" => vec![
            Archive {
                id: "matriken-at",
                name: "Diözese Eisenstadt",
                url: "https://matriken.at/",
            },
            Archive {
                id: "familysearch-hu",
                name: "FamilySearch",
                url: "https://www.familysearch.org/search/collection/1452460",
            },
        ],
        _ => Vec::new(),
    }
}

/// Portály s matrikami německého místa: Archion a biskupství, která mají na daném území knihy na Matricule.
/// Bavorsko je rozdělené podle okresů, ostatní země vcelku.
fn german_portals(region: &str, district: &str) -> Vec<Archive> {
    const AACHEN: Archive = matricula!("aachen", "deutschland", "Bistum Aachen");
    const AUGSBURG: Archive = matricula!("augsburg", "deutschland", "Bistum Augsburg");
    const BAMBERG: Archive = matricula!("bamberg", "deutschland", "Erzbistum Bamberg");
    const DRESDEN: Archive = matricula!("dresden", "deutschland", "Bistum Dresden-Meißen");
    const EICHSTAETT: Archive = matricula!("eichstaett", "deutschland", "Bistum Eichstätt");
    const ESSEN: Archive = matricula!("essen", "deutschland", "Bistum Essen");
    const FULDA: Archive = matricula!("fulda", "deutschland", "Bistum Fulda");
    const HILDESHEIM: Archive = matricula!("hildesheim", "deutschland", "Bistum Hildesheim");
    const LIMBURG: Archive = matricula!("limburg", "deutschland", "Bistum Limburg");
    const MAGDEBURG: Archive = matricula!("magdeburg", "deutschland", "Bistum Magdeburg");
    const MAINZ: Archive = matricula!("mainz", "deutschland", "Bistum Mainz");
    const MUENCHEN: Archive =
        matricula!("muenchen", "deutschland", "Erzbistum München und Freising");
    const MUENSTER: Archive = matricula!("muenster", "deutschland", "Bistum Münster");
    const OSNABRUECK: Archive = matricula!("osnabrueck", "deutschland", "Bistum Osnabrück");
    const PADERBORN: Archive = matricula!("paderborn", "deutschland", "Erzbistum Paderborn");
    const PASSAU: Archive = matricula!("passau", "deutschland", "Bistum Passau");
    const REGENSBURG: Archive = matricula!("regensburg", "deutschland", "Bistum Regensburg");
    const ROTTENBURG: Archive = matricula!(
        "rottenburg-stuttgart",
        "deutschland",
        "Diözese Rottenburg-Stuttgart"
    );
    const BADEN: Archive = matricula!(
        "baden_wuerttemberg",
        "deutschland",
        "Landesarchiv Baden-Württemberg"
    );
    const VECHTA: Archive = matricula!("vechta", "deutschland", "Offizialat Vechta");
    const WUERZBURG: Archive = matricula!("wuerzburg", "deutschland", "Bistum Würzburg");

    // bavorské okresy bez „Landkreis“ a „Stadt“
    let name = ["Landkreis ", "Stadt "]
        .iter()
        .find_map(|p| district.strip_prefix(p))
        .unwrap_or(district);
    let bavaria = || match name {
        "Passau" | "Freyung-Grafenau" => vec![PASSAU],
        "Altötting" => vec![PASSAU, MUENCHEN],
        "Deggendorf" | "Regen" | "Rottal-Inn" | "Dingolfing-Landau" => vec![PASSAU, REGENSBURG],
        "Regensburg"
        | "Cham"
        | "Schwandorf"
        | "Straubing"
        | "Straubing-Bogen"
        | "Kelheim"
        | "Amberg"
        | "Weiden in der Oberpfalz"
        | "Neustadt an der Waldnaab"
        | "Tirschenreuth"
        | "Wunsiedel im Fichtelgebirge" => vec![REGENSBURG],
        "Amberg-Sulzbach" => vec![REGENSBURG, EICHSTAETT],
        "Landshut" => vec![REGENSBURG, MUENCHEN],
        "München"
        | "Dachau"
        | "Freising"
        | "Erding"
        | "Ebersberg"
        | "Miesbach"
        | "Rosenheim"
        | "Traunstein"
        | "Berchtesgadener Land"
        | "Bad Tölz-Wolfratshausen"
        | "Mühldorf am Inn" => vec![MUENCHEN],
        "Fürstenfeldbruck" | "Starnberg" | "Garmisch-Partenkirchen" => vec![MUENCHEN, AUGSBURG],
        "Pfaffenhofen an der Ilm" => vec![AUGSBURG, MUENCHEN, REGENSBURG, EICHSTAETT],
        "Augsburg"
        | "Aichach-Friedberg"
        | "Dillingen an der Donau"
        | "Günzburg"
        | "Neu-Ulm"
        | "Memmingen"
        | "Unterallgäu"
        | "Ostallgäu"
        | "Oberallgäu"
        | "Kaufbeuren"
        | "Kempten"
        | "Lindau"
        | "Landsberg am Lech"
        | "Weilheim-Schongau" => vec![AUGSBURG],
        "Donau-Ries" | "Neuburg-Schrobenhausen" => vec![AUGSBURG, EICHSTAETT],
        "Eichstätt" | "Ingolstadt" | "Neumarkt in der Oberpfalz" => {
            vec![EICHSTAETT, REGENSBURG]
        }
        "Roth" | "Weißenburg-Gunzenhausen" | "Schwabach" => vec![EICHSTAETT],
        "Ansbach" => vec![EICHSTAETT, BAMBERG, AUGSBURG],
        "Nürnberg" | "Nürnberger Land" | "Fürth" => vec![BAMBERG, EICHSTAETT],
        "Bamberg"
        | "Forchheim"
        | "Bayreuth"
        | "Kulmbach"
        | "Kronach"
        | "Lichtenfels"
        | "Hof"
        | "Coburg"
        | "Erlangen"
        | "Erlangen-Höchstadt" => vec![BAMBERG],
        "Neustadt an der Aisch-Bad Windsheim" => vec![BAMBERG, WUERZBURG],
        // celé Dolní Franky
        _ => vec![WUERZBURG],
    };
    let catholic = match region {
        "Bayern" => bavaria(),
        "Baden-Württemberg" => vec![BADEN, ROTTENBURG],
        "Hessen" => vec![FULDA, LIMBURG, MAINZ],
        "Rheinland-Pfalz" => vec![LIMBURG, MAINZ],
        "Nordrhein-Westfalen" => vec![AACHEN, ESSEN, MUENSTER, PADERBORN],
        "Niedersachsen" => vec![HILDESHEIM, OSNABRUECK, VECHTA],
        "Bremen" => vec![HILDESHEIM, OSNABRUECK],
        "Sachsen" => vec![DRESDEN],
        "Thüringen" => vec![DRESDEN, FULDA],
        "Sachsen-Anhalt" => vec![MAGDEBURG],
        _ => Vec::new(),
    };
    std::iter::once(ARCHION).chain(catholic).collect()
}

/// Hledání v rejstříku Geneteka (Polskie Towarzystwo Genealogiczne) ve vojvodství daného místa.
fn geneteka(event: &RegisterEvent, at: &RegisterPlace, surname: &str) -> Option<String> {
    const REGIONS: [(&str, &str); 16] = [
        ("dolnoslaskie", "01ds"),
        ("kujawsko-pomorskie", "02kp"),
        ("lubelskie", "03lb"),
        ("lubuskie", "04ls"),
        ("lodzkie", "05ld"),
        ("malopolskie", "06mp"),
        ("mazowieckie", "07mz"),
        ("opolskie", "08op"),
        ("podkarpackie", "09pk"),
        ("podlaskie", "10pl"),
        ("pomorskie", "11pm"),
        ("slaskie", "12sl"),
        ("swietokrzyskie", "13sk"),
        ("warminsko-mazurskie", "14wm"),
        ("wielkopolskie", "15wp"),
        ("zachodniopomorskie", "16zp"),
    ];
    if at.country != "PL" || surname.is_empty() {
        return None;
    }
    let region = crate::search::fold(&at.region);
    let region = region.trim_start_matches("wojewodztwo ");
    let code = if at.district == "miasto Warszawa" {
        "71wa"
    } else {
        REGIONS.iter().find(|(name, _)| *name == region)?.1
    };
    let kind = match event.kind {
        "birth" => "B",
        "marriage" => "S",
        _ => "D",
    };
    let mut url = format!(
        "https://geneteka.genealodzy.pl/index.php?op=gt&lang=pol&w={code}&bdm={kind}&rid={kind}&search_lastname={}",
        encode(surname)
    );
    if let Some((from, to)) = event.years {
        url.push_str(&format!("&from_date={from}&to_date={to}"));
    }
    Some(url)
}

/// Archiv s matrikami podle kraje a okresu. Matriky leží podle hranic krajů
/// z let 1960–2000, takže okresy Vysočiny, Prostějov, Vsetín a Semily patří
/// jinam než zbytek dnešního kraje.
pub fn archive_for(region: &str, district: &str) -> Option<Archive> {
    let district = crate::search::fold(district);
    let in_district = |name: &str| district.contains(name);
    let region = crate::search::fold(region);
    let in_region = |name: &str| region.contains(name);
    let archive = if in_region("praha") {
        AHMP
    } else if in_region("stredocesk") {
        SOA_PRAHA
    } else if in_region("jihocesk") {
        SOA_TREBON
    } else if in_region("plzen") || in_region("karlovar") {
        SOA_PLZEN
    } else if in_region("ustec") {
        SOA_LITOMERICE
    } else if in_region("liberec") {
        if in_district("semily") {
            SOA_HK
        } else {
            SOA_LITOMERICE
        }
    } else if in_region("kralovehradec") || in_region("pardubic") {
        SOA_HK
    } else if in_region("vysocin") {
        if in_district("pelhrimov") {
            SOA_TREBON
        } else if in_district("havlick") {
            SOA_HK
        } else {
            MZA
        }
    } else if in_region("olomouc") {
        if in_district("prostejov") { MZA } else { ZAO }
    } else if in_region("moravskoslez") {
        ZAO
    } else if in_region("zlin") {
        if in_district("vsetin") { ZAO } else { MZA }
    } else if in_region("jihomorav") {
        MZA
    } else {
        return None;
    };
    Some(archive)
}

/// Slovenský státní archiv, který podle okresu přebírá starší matriky. Prohlížet jdou církevní
/// matriky na FamilySearch, proto nemá vlastní portál (`url` je prázdné).
pub fn slovak_archive(region: &str, district: &str) -> Option<Archive> {
    let district = crate::search::fold(district);
    let in_district = |names: &[&str]| names.iter().any(|n| district.contains(n));
    let region = crate::search::fold(region);
    let (id, name) = if region.contains("bratislav") {
        ("saba", "Štátny archív v Bratislave")
    } else if region.contains("trnav") || in_district(&["sala"]) {
        ("satt", "Štátny archív v Trnave")
    } else if region.contains("nitrian") || in_district(&["banovce", "partizanske"]) {
        ("sanr", "Štátny archív v Nitre")
    } else if region.contains("trencian") {
        ("satn", "Štátny archív v Trenčíne")
    } else if region.contains("zilin") {
        ("saza", "Štátny archív v Žiline so sídlom v Bytči")
    } else if region.contains("banskobystri") {
        ("sabb", "Štátny archív v Banskej Bystrici")
    } else if region.contains("presov") {
        ("sapo", "Štátny archív v Prešove")
    } else if region.contains("kosic") {
        ("sake", "Štátny archív v Košiciach")
    } else {
        return None;
    };
    Some(Archive { id, name, url: "" })
}

/// Rok z data události a zda je jen přibližný.
fn year_of(date: &str) -> Option<(i32, bool)> {
    let parsed = GenDate::parse_legacy(date)?;
    let year = parsed.known_year()?;
    let approx = match parsed {
        GenDate::Single { qualifier, .. } => qualifier != DateQualifier::Exact,
        _ => true,
    };
    Some((year, approx))
}

/// Rozmezí let, ve kterém zápis hledat.
fn search_years(year: i32, approx: bool) -> (i32, i32) {
    let spread = if approx { 5 } else { 2 };
    (year - spread, year + spread)
}

fn first<'a>(events: &'a [CardEvent], kinds: &[&str]) -> Option<&'a CardEvent> {
    kinds
        .iter()
        .find_map(|k| events.iter().find(|e| e.kind == *k))
}

/// Místo první z událostí daných druhů, která ho má vyplněné.
fn place_of(events: &[CardEvent], kinds: &[&str]) -> String {
    first(events, kinds)
        .filter(|e| !e.place.trim().is_empty())
        .or_else(|| {
            kinds.iter().find_map(|k| {
                events
                    .iter()
                    .find(|e| e.kind == *k && !e.place.trim().is_empty())
            })
        })
        .map(|e| e.place.trim().to_string())
        .unwrap_or_default()
}

/// Táž obec, u míst mimo seznam obcí stejně zapsané místo.
fn same_place(a: &RegisterPlace, b: &RegisterPlace) -> bool {
    if a.municipality.is_empty() && b.municipality.is_empty() {
        a.place.to_lowercase() == b.place.to_lowercase()
    } else {
        (&a.municipality, &a.district, &a.region, &a.country)
            == (&b.municipality, &b.district, &b.region, &b.country)
    }
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Najde obec ze seznamu obcí k místu z rodokmenu. Bere v úvahu nadřazená místa
/// (okres, kraj) jako upřesnění a souřadnice místa, jsou-li známé. Když první část
/// místa v seznamu není (osada, samota: „Šebestov 111, Stachy, CZ“), zkusí postupně
/// další části oddělené čárkou; čísla domů a země se přeskočí.
fn municipality(
    place: &str,
    parents: &[String],
    coords: Option<(f64, f64)>,
) -> Option<GazetteerHit> {
    let parts: Vec<String> = place
        .split(',')
        .map(|p| {
            let p = p.trim();
            gazetteer::split_house_number(p)
                .map(|(name, _)| name)
                .unwrap_or_else(|| p.to_string())
        })
        .collect();
    (0..parts.len())
        .filter(|&i| gazetteer::is_place_name(&parts[i]))
        .find_map(|i| municipality_from(&parts[i], &parts[i + 1..], parents, coords))
}

fn municipality_from(
    head: &str,
    hints: &[String],
    parents: &[String],
    coords: Option<(f64, f64)>,
) -> Option<GazetteerHit> {
    let mut query = head.to_string();
    for hint in hints.iter().chain(parents) {
        query.push_str(", ");
        query.push_str(hint);
    }
    let hits = gazetteer::lookup(&query, 20);
    if let Some((lat, lon)) = coords {
        // nejbližší shoda do 30 km
        let near = hits
            .iter()
            .map(|h| {
                (
                    ((h.lat - lat).powi(2) + ((h.lon - lon) * 0.65).powi(2)).sqrt(),
                    h,
                )
            })
            .filter(|(d, _)| *d < 0.3)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h.clone());
        if near.is_some() {
            return near;
        }
        if let Some(near) = gazetteer::lookup_near(&query, (lat, lon), 20.0) {
            return Some(near);
        }
    }
    hits.into_iter()
        .find(|h| h.kind != "region" && h.kind != "district")
}

impl Store {
    /// Podklady pro hledání osoby online (`None`, když osoba neexistuje).
    pub fn online_search(&self, person: PersonId) -> Result<Option<OnlineSearch>, StoreError> {
        let Some(card) = self.person_card(person)? else {
            return Ok(None);
        };
        let primary = card
            .names
            .iter()
            .find(|n| n.kind == NameKind::Primary)
            .or(card.names.first());
        let given = primary
            .map(|n| n.given.trim().to_string())
            .unwrap_or_default();
        let surname = primary
            .map(|n| n.surname.trim().to_string())
            .unwrap_or_default();
        let birth_surname = card
            .names
            .iter()
            .find(|n| n.kind == NameKind::Birth)
            .map(|n| n.surname.trim().to_string())
            .filter(|s| !s.is_empty() && *s != surname)
            .unwrap_or_default();

        let birth = first(&card.events, &["birth", "baptism"]);
        let (birth_year, birth_approx) = match birth.and_then(|e| year_of(&e.date)) {
            Some((y, a)) => (Some(y), a),
            None => (None, false),
        };
        let death_year = first(&card.events, &["death", "burial"])
            .and_then(|e| year_of(&e.date))
            .map(|(y, _)| y);
        let birth_kinds = ["birth", "baptism"];
        let place = place_of(&card.events, &birth_kinds);

        // místa zápisů: narození, sňatky, úmrtí; stejná obec jen jednou
        let years = |date: &str| {
            let (y, approx) = year_of(date)?;
            Some(match GenDate::parse_legacy(date)? {
                // u rozmezí („194x“) celé a kousek kolem
                GenDate::Between { from, to } => (from.year - 2, to.year + 2),
                _ => search_years(y, approx),
            })
        };
        let mut found = vec![("birth", birth.and_then(|e| years(&e.date)), place.clone())];
        for e in card.unions.iter().flat_map(|u| &u.events) {
            if e.kind == "marriage" {
                found.push(("marriage", years(&e.date), e.place.trim().to_string()));
            }
        }
        let death_kinds = ["death", "burial"];
        found.push((
            "death",
            first(&card.events, &death_kinds).and_then(|e| years(&e.date)),
            place_of(&card.events, &death_kinds),
        ));
        let mut registers: Vec<RegisterPlace> = Vec::new();
        for (kind, years, place) in found {
            if place.is_empty() {
                continue;
            }
            let mut event = RegisterEvent {
                kind,
                years,
                index_url: None,
            };
            let at = self.register_place(place)?;
            // u úmrtí je zapsané příjmení po sňatku, jinde rodné
            let own = if kind == "death" || birth_surname.is_empty() {
                &surname
            } else {
                &birth_surname
            };
            event.index_url = geneteka(&event, &at, own);
            match registers.iter_mut().find(|r| same_place(r, &at)) {
                Some(r) => r.events.push(event),
                None => registers.push(RegisterPlace {
                    events: vec![event],
                    ..at
                }),
            }
        }
        let birth_at = registers
            .iter()
            .find(|r| r.events.iter().any(|e| e.kind == "birth"));
        let municipality = birth_at.map(|r| r.municipality.as_str()).unwrap_or("");
        let slovak = registers.iter().any(|r| r.country == "SK");
        let home = birth_at
            .or(registers.first())
            .map_or("", |r| r.country.as_str());
        let home = match home {
            "SK" | "PL" | "AT" | "DE" => home.to_string(),
            _ => "CZ".to_string(),
        };

        let search = OnlineSearch {
            links: links(
                &given,
                &surname,
                &birth_surname,
                birth_year,
                birth_approx,
                death_year,
                municipality,
                slovak,
                &home,
            ),
            given,
            surname,
            birth_surname,
            birth_year,
            birth_approx,
            death_year,
            place,
            registers,
        };
        Ok(Some(search))
    }

    /// Obec, kraj a archiv pro místo z rodokmenu (zatím bez událostí).
    fn register_place(&self, place: String) -> Result<RegisterPlace, StoreError> {
        let parents = self.place_parent_names(&place)?;
        let coords = self.place_coordinates()?.get(&place).copied();
        let (municipality, district, region, country) = match municipality(&place, &parents, coords)
        {
            Some(h) => (h.name, h.district, h.region, h.country),
            None => Default::default(),
        };
        let archive = match country.as_str() {
            "CZ" => archive_for(&region, &district),
            "SK" => slovak_archive(&region, &district),
            "PL" => Some(POLISH_ARCHIVES),
            _ => None,
        };
        let portals = portals(&country, &region, &district);
        let partition = if country == "PL" {
            partition(&region, &district)
        } else {
            ""
        };
        Ok(RegisterPlace {
            events: Vec::new(),
            place,
            municipality,
            district,
            region,
            country,
            archive,
            portals,
            partition,
        })
    }

    /// Názvy nadřazených míst (obec, okres, kraj …), od nejbližšího.
    fn place_parent_names(&self, place: &str) -> Result<Vec<String>, StoreError> {
        let mut stmt = self.conn.prepare(
            "WITH RECURSIVE up(id, name, parent, depth) AS (
                 SELECT id, name, parent, 0 FROM place WHERE name = ?1
                 UNION ALL
                 SELECT p.id, p.name, p.parent, up.depth + 1
                 FROM place p JOIN up ON p.id = up.parent WHERE up.depth < 20
             )
             SELECT name FROM up WHERE depth > 0 ORDER BY depth",
        )?;
        let names = stmt
            .query_map([place], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(names)
    }
}

#[allow(clippy::too_many_arguments)]
fn links(
    given: &str,
    surname: &str,
    birth_surname: &str,
    birth_year: Option<i32>,
    birth_approx: bool,
    death_year: Option<i32>,
    municipality: &str,
    slovak: bool,
    home: &str,
) -> Vec<OnlineLink> {
    let mut links = Vec::new();
    if given.is_empty() && surname.is_empty() {
        return links;
    }
    // v záznamech o narození je rodné příjmení
    let record_surname = if birth_surname.is_empty() {
        surname
    } else {
        birth_surname
    };
    let first_given = given.split_whitespace().next().unwrap_or_default();

    let mut fs = format!(
        "https://www.familysearch.org/search/record/results?q.givenName={}&q.surname={}",
        encode(given),
        encode(record_surname)
    );
    if let Some((from, to)) = birth_year.map(|y| search_years(y, birth_approx)) {
        fs.push_str(&format!(
            "&q.birthLikeDate.from={}&q.birthLikeDate.to={}",
            from, to
        ));
    }
    if !municipality.is_empty() {
        fs.push_str(&format!("&q.birthLikePlace={}", encode(municipality)));
    }
    if let Some(y) = death_year {
        fs.push_str(&format!(
            "&q.deathLikeDate.from={}&q.deathLikeDate.to={}",
            y - 2,
            y + 2
        ));
    }
    links.push(OnlineLink {
        id: "familysearch",
        url: fs.clone(),
    });
    if slovak {
        // slovenské matriky jsou digitalizované na FamilySearch (sbírka 1554443)
        links.push(OnlineLink {
            id: "familysearch-sk",
            url: fs.replacen(
                "/search/record/results?",
                "/search/record/results?f.collectionId=1554443&",
                1,
            ),
        });
    }
    if !first_given.is_empty() && !record_surname.is_empty() {
        let slug = format!("{}_{}", first_given, record_surname.replace(' ', "_")).to_lowercase();
        links.push(OnlineLink {
            id: "myheritage",
            url: format!("https://www.myheritage.com/names/{}", encode(&slug)),
        });
    }
    links.push(OnlineLink {
        id: "geni",
        url: format!(
            "https://www.geni.com/search?search_type=people&names={}",
            encode(format!("{given} {surname}").trim())
        ),
    });
    if !record_surname.is_empty() && home == "PL" {
        links.push(OnlineLink {
            id: "nazwiska",
            url: format!(
                "https://nazwiska-polskie.pl/{}",
                encode(record_surname).replace('+', "%20")
            ),
        });
    }
    if !record_surname.is_empty() && matches!(home, "AT" | "DE") {
        links.push(OnlineLink {
            id: "gedbas",
            url: format!(
                "https://gedbas.genealogy.net/search/simple?lastname={}&placename=",
                encode(record_surname)
            ),
        });
    }
    if !record_surname.is_empty() && home == "CZ" {
        links.push(OnlineLink {
            id: "kdejsme",
            url: format!(
                "https://www.kdejsme.cz/prijmeni/{}/hustota/",
                encode(record_surname).replace('+', "%20")
            ),
        });
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archives_by_region() {
        let a = |r: &str, d: &str| archive_for(r, d).map(|a| a.id);
        assert_eq!(
            a("Královéhradecký kraj", "okres Hradec Králové"),
            Some("soahk")
        );
        assert_eq!(a("Pardubický kraj", "okres Ústí nad Orlicí"), Some("soahk"));
        assert_eq!(a("Olomoucký kraj", "okres Olomouc"), Some("zao"));
        assert_eq!(a("Olomoucký kraj", "okres Prostějov"), Some("mza"));
        assert_eq!(a("Kraj Vysočina", "okres Pelhřimov"), Some("soatrebon"));
        assert_eq!(a("Kraj Vysočina", "okres Havlíčkův Brod"), Some("soahk"));
        assert_eq!(a("Kraj Vysočina", "okres Třebíč"), Some("mza"));
        assert_eq!(a("Zlínský kraj", "okres Vsetín"), Some("zao"));
        assert_eq!(a("Zlínský kraj", "okres Zlín"), Some("mza"));
        assert_eq!(a("Zlínský kraj", "okres Kroměříž"), Some("mza"));
        assert_eq!(a("Zlínský kraj", "okres Uherské Hradiště"), Some("mza"));
        assert_eq!(a("Jihomoravský kraj", "okres Znojmo"), Some("mza"));
        assert_eq!(a("Liberecký kraj", "okres Semily"), Some("soahk"));
        assert_eq!(a("Liberecký kraj", "okres Liberec"), Some("soalitomerice"));
        assert_eq!(a("Pardubický kraj", "okres Svitavy"), Some("soahk"));
        assert_eq!(
            a("Jihočeský kraj", "okres Jindřichův Hradec"),
            Some("soatrebon")
        );
        assert_eq!(a("Hlavní město Praha", ""), Some("ahmp"));
        assert_eq!(a("Středočeský kraj", "okres Kladno"), Some("soapraha"));
        assert_eq!(a("Žilinský kraj", "okres Žilina"), None);
    }

    #[test]
    fn archive_for_border_towns() {
        // názvy krajů a okresů bere ze seznamu obcí, tak jako okno Hledat online
        let a = |place: &str| {
            let hit = municipality(place, &[], None).expect(place);
            archive_for(&hit.region, &hit.district).map(|a| a.id)
        };
        assert_eq!(a("Valašské Meziříčí"), Some("zao"));
        assert_eq!(a("Holešov"), Some("mza"));
        assert_eq!(a("Jilemnice"), Some("soahk"));
        assert_eq!(a("Moravská Třebová"), Some("soahk"));
    }

    #[test]
    fn slovak_archives() {
        let a = |place: &str| {
            let hit = municipality(place, &[], None).expect(place);
            slovak_archive(&hit.region, &hit.district).map(|a| a.id)
        };
        assert_eq!(a("Bratislava"), Some("saba"));
        assert_eq!(a("Piešťany"), Some("satt"));
        assert_eq!(a("Šaľa"), Some("satt"));
        assert_eq!(a("Nagysurány"), Some("sanr"));
        assert_eq!(a("Partizánske"), Some("sanr"));
        assert_eq!(a("Prievidza"), Some("satn"));
        assert_eq!(a("Liptovský Mikuláš"), Some("saza"));
        assert_eq!(a("Lučenec"), Some("sabb"));
        assert_eq!(a("Humenné"), Some("sapo"));
        assert_eq!(a("Rožňava"), Some("sake"));
        assert_eq!(slovak_archive("Zlínský kraj", "okres Zlín"), None);
    }

    #[test]
    fn polish_partitions() {
        let a = |place: &str| {
            let hit = municipality(&format!("{place}, Polska"), &[], None).expect(place);
            partition(&hit.region, &hit.district)
        };
        for place in [
            "Warszawa",
            "Łódź",
            "Kielce",
            "Kalisz",
            "Częstochowa",
            "Suwałki",
        ] {
            assert_eq!(a(place), "russian", "{place}");
        }
        for place in [
            "Racibórz",
            "Poznań",
            "Toruń",
            "Gdańsk",
            "Wrocław",
            "Olsztyn",
        ] {
            assert_eq!(a(place), "prussian", "{place}");
        }
        for place in ["Rzeszów", "Tarnów", "Cieszyn", "Żywiec"] {
            assert_eq!(a(place), "austrian", "{place}");
        }
        // Svobodné město Krakov a Bělostocko mají vlastní pravidla
        assert_eq!(a("Kraków"), "");
        assert_eq!(a("Białystok"), "");
    }

    #[test]
    fn austrian_and_german_portals() {
        let a = |place: &str| {
            let hit = municipality(place, &[], None).expect(place);
            let list = portals(&hit.country, &hit.region, &hit.district);
            let ids: Vec<&str> = list.iter().map(|a| a.id).collect();
            ids.join(" ").replace("matricula-", "")
        };
        assert_eq!(a("Wien"), "wien");
        assert_eq!(a("Zwettl, Bezirk Zwettl"), "st-poelten");
        assert_eq!(a("Hollabrunn"), "wien");
        assert_eq!(a("Tulln, Niederösterreich"), "st-poelten wien");
        assert_eq!(a("Linz"), "oberoesterreich");
        assert_eq!(a("Innsbruck"), "tirol");
        assert_eq!(a("Eisenstadt"), "matriken-at familysearch-hu");
        assert_eq!(a("Dresden"), "archion dresden");
        assert_eq!(a("Passau"), "archion passau");
        assert_eq!(a("Furth im Wald"), "archion regensburg");
        assert_eq!(a("Würzburg"), "archion wuerzburg");
        assert_eq!(a("Hamburg"), "archion");
        // Dolní Franky jsou v tabulce bavorských okresů to, co zbude
        let rest = ["Aschaffenburg", "Schweinfurt", "Kitzingen", "Miltenberg"];
        for d in rest {
            assert_eq!(german_portals("Bayern", d)[1].id, "matricula-wuerzburg");
        }
        // každé rakouské místo má kde hledat
        for region in [
            "Wien",
            "Niederösterreich",
            "Oberösterreich",
            "Salzburg",
            "Steiermark",
            "Kärnten",
            "Tirol",
            "Vorarlberg",
            "Burgenland",
        ] {
            assert!(!austrian_portals(region, "").is_empty(), "{region}");
        }
    }

    #[test]
    fn place_parts_fall_back_to_municipality() {
        // osada se v seznamu obcí nenajde, obec za čárkou ano (číslo domu a země se přeskočí)
        let hit = municipality("Šebestov 111, Stachy, CZ", &[], None).expect("obec Stachy");
        assert_eq!(hit.name, "Stachy");
        assert!(hit.district.contains("Prachatice"), "{hit:?}");
        assert!(!gazetteer::is_place_name("CZ"));
        assert!(!gazetteer::is_place_name("111"));
        assert!(!gazetteer::is_place_name("Česká republika"));
        assert!(gazetteer::is_place_name("Stachy"));
    }

    #[test]
    fn encodes_query() {
        assert_eq!(encode("Jan Novák"), "Jan+Nov%C3%A1k");
    }
}
