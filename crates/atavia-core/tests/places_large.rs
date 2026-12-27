//! Správa míst u velkého rodokmenu: 15 000 osob a 10 000 míst. Data jsou syntetická.

use std::collections::HashSet;
use std::fmt::Write;
use std::time::{Duration, Instant};

use atavia_core::Store;
use atavia_core::gedcom::{GedcomImportOptions, MediaSource, parse::parse};
use atavia_core::places::gazetteer::{CoordinateItem, MunicipalityRef};

const PERSONS: usize = 15_000;
const PLACES: usize = 10_000;
const TOWNS: [&str; 8] = [
    "Sloupnice",
    "Lhota",
    "Choceň",
    "Nová Ves",
    "Tábor",
    "Stachy",
    "Neznámá Ves",
    "Hořice",
];

fn place_name(i: usize) -> String {
    let i = i % PLACES;
    format!("{} {}", TOWNS[i % TOWNS.len()], i / TOWNS.len() + 1)
}

/// Osoby s narozením, křtem a úmrtím a svazek každé dvojice, každá událost má místo.
fn large_tree() -> Store {
    let mut g = String::from("0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n");
    for i in 0..PERSONS {
        let sex = if i % 2 == 0 { "M" } else { "F" };
        write!(
            g,
            "0 @I{i}@ INDI\n1 NAME Osoba{i} /Místný/\n1 SEX {sex}\n1 BIRT\n2 PLAC {}\n1 BAPM\n2 PLAC {}\n1 DEAT\n2 PLAC {}\n1 FAMS @F{}@\n",
            place_name(i),
            place_name(i),
            place_name(i * 7 + 3),
            i / 2
        )
        .unwrap();
    }
    for f in 0..PERSONS / 2 {
        write!(
            g,
            "0 @F{f}@ FAM\n1 HUSB @I{}@\n1 WIFE @I{}@\n1 MARR\n2 PLAC {}\n",
            f * 2,
            f * 2 + 1,
            place_name(f * 3)
        )
        .unwrap();
    }
    g.push_str("0 TRLR\n");
    let mut s = Store::in_memory().unwrap();
    s.import_gedcom(
        &parse(g.as_bytes()),
        "velký rodokmen",
        MediaSource::None,
        &GedcomImportOptions::default(),
    )
    .unwrap();
    s
}

/// Změří krok a ohlídá, že netrvá déle než 5 s. Zdravý stav jsou desetiny sekundy i v ladicím
/// sestavení; počítání zvlášť pro každé místo by trvalo desítky sekund.
fn quick<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = f();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(5), "{what}: trvalo {took:?}");
    value
}

/// Všechny kroky okna Správa míst: načtení, výběr místa, potvrzení polohy i s dalšími
/// místy téže obce.
#[test]
fn place_manager_is_fast_with_ten_thousand_places() {
    let mut s = large_tree();

    let places = quick("přehled míst", || s.places_overview().unwrap());
    assert_eq!(places.len(), PLACES);
    // tři události každé osoby a jedna každého svazku
    let events: usize = places.iter().map(|p| p.events).sum();
    assert_eq!(events, PERSONS * 3 + PERSONS / 2);
    for p in places.iter().step_by(997) {
        let persons: HashSet<_> = s
            .place_uses(p.id)
            .unwrap()
            .iter()
            .map(|u| u.person)
            .collect();
        assert_eq!(p.persons, persons.len(), "{}", p.data.name);
    }
    quick("varianty", || s.place_variants().unwrap());
    quick("obce", || s.place_towns().unwrap());
    let proposals = quick("návrhy poloh", || s.coordinate_proposals(None).unwrap());

    let first = proposals
        .iter()
        .find(|p| p.base_name == "Hořice")
        .expect("návrh obce");
    quick("použití místa", || s.place_uses(first.place).unwrap());
    let one = quick("návrh jednoho místa", || {
        s.coordinate_proposals(Some(first.place)).unwrap()
    });
    assert_eq!(one.len(), 1);

    let items: Vec<CoordinateItem> = proposals
        .iter()
        .filter(|p| p.base_name == first.base_name)
        .map(|p| CoordinateItem {
            place: p.place,
            lat: first.hit.lat,
            lon: first.hit.lon,
            kind: "address".into(),
            municipality: Some(MunicipalityRef {
                name: first.hit.name.clone(),
                lat: first.hit.lat,
                lon: first.hit.lon,
                kind: first.hit.kind.clone(),
            }),
        })
        .collect();
    assert_eq!(items.len(), PLACES / TOWNS.len());
    let after = quick("potvrzení polohy", || {
        s.set_place_coordinates(&items).unwrap();
        s.places_overview().unwrap()
    });
    // doplněná místa a založená obec
    let located = after.iter().filter(|p| p.data.lat.is_some()).count();
    assert_eq!(located, items.len() + 1);
}
