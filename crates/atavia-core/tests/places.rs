//! Místa: údaje místa, sloučení variant, mazání, převod starších souborů.
//! Data jsou syntetická.

use atavia_core::places::gazetteer::{CoordinateItem, MunicipalityRef};
use atavia_core::places::{PlaceData, PlaceInfo, PlaceName, variant_key};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn event(kind: &str, place: &str, date: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        ..Default::default()
    }
}

fn person(given: &str, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: given.into(),
            surname: "Místný".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn place<'a>(list: &'a [PlaceInfo], name: &str) -> &'a PlaceInfo {
    list.iter()
        .find(|p| p.data.name == name)
        .unwrap_or_else(|| panic!("místo {name} chybí"))
}

fn birth_place(s: &Store, id: i64) -> String {
    s.person_card(id)
        .unwrap()
        .unwrap()
        .events
        .into_iter()
        .find(|e| e.kind == "birth")
        .map(|e| e.place)
        .unwrap_or_default()
}

#[test]
fn details_rename_and_parents() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person("Jan", vec![event("birth", "Mor. Ostrava", "1900")]))
        .unwrap();
    let b = s
        .create_person(&person(
            "Petr",
            vec![
                event("birth", "Mor. Ostrava", "1930"),
                event("death", "Opava", "1990"),
            ],
        ))
        .unwrap();
    let places = s.places_overview().unwrap();
    let ostrava = place(&places, "Mor. Ostrava");
    assert_eq!((ostrava.events, ostrava.persons), (2, 2));

    // nadřazené místo bez události
    let region = s
        .add_place(&PlaceData {
            name: "Moravskoslezský kraj".into(),
            kind: "region".into(),
            ..Default::default()
        })
        .unwrap();
    let id = ostrava.id;
    s.update_place(
        id,
        &PlaceData {
            name: "  Ostrava  ".into(),
            kind: "town".into(),
            lat: Some(49.8347),
            lon: Some(18.282),
            parent: Some(region),
            note: "statutární město".into(),
            names: vec![PlaceName {
                name: "Mährisch Ostrau".into(),
                lang: "de".into(),
                from_year: None,
                to_year: Some(1945),
            }],
        },
    )
    .unwrap();
    // nový název se projeví u všech událostí
    assert_eq!(birth_place(&s, a), "Ostrava");
    assert_eq!(birth_place(&s, b), "Ostrava");
    let places = s.places_overview().unwrap();
    let ostrava = place(&places, "Ostrava");
    assert_eq!(ostrava.parents, vec!["Moravskoslezský kraj".to_string()]);
    assert_eq!(ostrava.data.lat, Some(49.8347));
    assert_eq!(ostrava.data.names[0].name, "Mährisch Ostrau");

    // název jiného místa, smyčka a špatné souřadnice se odmítnou
    let mut taken = ostrava.data.clone();
    taken.name = "Opava".into();
    assert!(s.update_place(id, &taken).is_err());
    let mut cycle = place(&places, "Moravskoslezský kraj").data.clone();
    cycle.parent = Some(id);
    assert!(s.update_place(region, &cycle).is_err());
    let mut bad = ostrava.data.clone();
    bad.lat = Some(120.0);
    assert!(s.update_place(id, &bad).is_err());

    // Zpět vrátí původní název i bez údajů
    s.undo().unwrap();
    assert_eq!(birth_place(&s, a), "Mor. Ostrava");
    let places = s.places_overview().unwrap();
    assert_eq!(place(&places, "Mor. Ostrava").data.lat, None);
    assert!(place(&places, "Mor. Ostrava").data.names.is_empty());
    s.redo().unwrap();
    assert_eq!(birth_place(&s, b), "Ostrava");
}

#[test]
fn merging_variants_keeps_names_and_details() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person(
            "Jan",
            vec![event("birth", "Frýdek - Místek", "1900")],
        ))
        .unwrap();
    let b = s
        .create_person(&person(
            "Petr",
            vec![event("birth", "Frýdek-Místek", "1920")],
        ))
        .unwrap();
    let c = s
        .create_person(&person(
            "Pavel",
            vec![event("birth", "frydek mistek", "1940")],
        ))
        .unwrap();
    s.create_person(&person("Karel", vec![event("birth", "Brno", "1940")]))
        .unwrap();

    let places = s.places_overview().unwrap();
    let groups = s.place_variants().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].len(), 3);

    let target = place(&places, "Frýdek-Místek").id;
    let mut with_coords = place(&places, "frydek mistek").data.clone();
    with_coords.lat = Some(49.68);
    with_coords.lon = Some(18.35);
    with_coords.kind = "town".into();
    let other = place(&places, "frydek mistek").id;
    s.update_place(other, &with_coords).unwrap();

    let others: Vec<i64> = groups[0].iter().copied().filter(|&i| i != target).collect();
    s.merge_places(target, &others).unwrap();
    for id in [a, b, c] {
        assert_eq!(birth_place(&s, id), "Frýdek-Místek");
    }
    let places = s.places_overview().unwrap();
    assert_eq!(places.len(), 2);
    let merged = place(&places, "Frýdek-Místek");
    assert_eq!(merged.events, 3);
    assert_eq!(
        (merged.data.lat, merged.data.lon),
        (Some(49.68), Some(18.35))
    );
    assert_eq!(merged.data.kind, "town");
    let mut names: Vec<&str> = merged.data.names.iter().map(|n| n.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["Frýdek - Místek", "frydek mistek"]);
    assert!(s.place_variants().unwrap().is_empty());

    // jeden krok Zpět vrátí všechny varianty
    s.undo().unwrap();
    assert_eq!(birth_place(&s, a), "Frýdek - Místek");
    assert_eq!(birth_place(&s, c), "frydek mistek");
    assert_eq!(s.places_overview().unwrap().len(), 4);
}

#[test]
fn delete_only_unused_and_keep_detailed_places() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person("Jan", vec![event("birth", "Tábor", "1900")]))
        .unwrap();
    let places = s.places_overview().unwrap();
    let tabor = place(&places, "Tábor").id;
    assert!(s.delete_place(tabor).is_err());

    // místo s doplněnými údaji zůstane, i když zmizí poslední událost
    let mut data = place(&places, "Tábor").data.clone();
    data.lat = Some(49.41);
    data.lon = Some(14.68);
    s.update_place(tabor, &data).unwrap();
    s.update_person(a, &person("Jan", vec![event("birth", "Písek", "1900")]))
        .unwrap();
    let places = s.places_overview().unwrap();
    assert_eq!(place(&places, "Tábor").events, 0);
    // obyčejné místo bez události zmizí jako dosud
    s.update_person(a, &person("Jan", vec![])).unwrap();
    let places = s.places_overview().unwrap();
    assert!(places.iter().all(|p| p.data.name != "Písek"));

    // nepoužité místo jde smazat, podřízená místa přejdou o úroveň výš
    let country = s
        .add_place(&PlaceData {
            name: "Česko".into(),
            ..Default::default()
        })
        .unwrap();
    let region = s
        .add_place(&PlaceData {
            name: "Jihočeský kraj".into(),
            parent: Some(country),
            ..Default::default()
        })
        .unwrap();
    data.parent = Some(region);
    s.update_place(tabor, &data).unwrap();
    s.delete_place(region).unwrap();
    let places = s.places_overview().unwrap();
    assert_eq!(place(&places, "Tábor").parents, vec!["Česko".to_string()]);
}

#[test]
fn uses_list_persons_and_unions() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person("Jan", vec![event("birth", "Kolín", "1900")]))
        .unwrap();
    let places = s.places_overview().unwrap();
    let uses = s.place_uses(place(&places, "Kolín").id).unwrap();
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].person, a);
    assert_eq!(uses[0].kind, "birth");
    assert_eq!(uses[0].name, "Jan Místný");
    assert_eq!(uses[0].place, "");

    // dům v obci: u obce se ukáže i s názvem domu
    let b = s
        .create_person(&person(
            "Petr",
            vec![event("residence", "Kolín čp. 12", "1920")],
        ))
        .unwrap();
    let places = s.places_overview().unwrap();
    let kolin = place(&places, "Kolín").id;
    let house = place(&places, "Kolín čp. 12");
    let mut data = house.data.clone();
    data.parent = Some(kolin);
    s.update_place(house.id, &data).unwrap();
    let uses = s.place_uses(kolin).unwrap();
    assert_eq!(uses.len(), 2);
    let petr = uses.iter().find(|u| u.person == b).unwrap();
    assert_eq!(petr.place, "Kolín čp. 12");
    assert_eq!(s.place_uses(house.id).unwrap().len(), 1);
}

#[test]
fn variant_keys() {
    assert_eq!(
        variant_key("Brandýs n. Labem"),
        variant_key("Brandýs nad Labem")
    );
    assert_eq!(variant_key("Frýdek - Místek"), variant_key("frydek-mistek"));
    assert_ne!(variant_key("Praha"), variant_key("Praha 2"));
}

/// Soubor verze 4 dostane při otevření nové sloupce míst a tabulku dalších názvů.
#[test]
fn version_4_file_gets_place_details() {
    let dir = std::env::temp_dir().join(format!("atavia-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v4.atavia");
    let id = {
        let mut s = Store::open(&path).unwrap();
        let id = s
            .create_person(&person("Jan", vec![event("birth", "Beroun", "1900")]))
            .unwrap();
        s.save_as(&path).unwrap();
        id
    };
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP TABLE place_name; DROP INDEX place_parent;
             ALTER TABLE place DROP COLUMN kind; ALTER TABLE place DROP COLUMN lat;
             ALTER TABLE place DROP COLUMN lon; ALTER TABLE place DROP COLUMN note;",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 4).unwrap();
    }
    let mut s = Store::open(&path).unwrap();
    assert_eq!(birth_place(&s, id), "Beroun");
    let places = s.places_overview().unwrap();
    let mut data = place(&places, "Beroun").data.clone();
    data.lat = Some(49.96);
    data.lon = Some(14.07);
    s.update_place(place(&places, "Beroun").id, &data).unwrap();
    drop(s);
    let version: i64 = rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, atavia_core::store::SCHEMA_VERSION);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn map_data_places_paths_and_missing() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person(
            "Jan",
            vec![
                event("death", "Brno", ""),
                event("residence", "Praha", "1930"),
                event("birth", "Tábor", "1900"),
                event("residence", "Kocourkov", "1950"),
            ],
        ))
        .unwrap();
    let b = s
        .create_person(&person(
            "Petr",
            vec![event("birth", "Praha-Smíchov", "1920")],
        ))
        .unwrap();
    let places = s.places_overview().unwrap();
    let set = |s: &mut Store, name: &str, lat: f64, lon: f64, parent: Option<i64>| {
        let p = place(&places, name);
        let mut d = p.data.clone();
        d.lat = Some(lat);
        d.lon = Some(lon);
        d.parent = parent;
        s.update_place(p.id, &d).unwrap();
    };
    set(&mut s, "Tábor", 49.41, 14.68, None);
    set(&mut s, "Praha", 50.08, 14.42, None);
    set(&mut s, "Brno", 49.19, 16.61, None);
    // část obce bez souřadnic převezme souřadnice nadřazeného místa
    let smichov = place(&places, "Praha-Smíchov");
    let mut d = smichov.data.clone();
    d.parent = Some(place(&places, "Praha").id);
    s.update_place(smichov.id, &d).unwrap();

    let map = s.map_data(None, None).unwrap();
    assert_eq!(map.places.len(), 4);
    let sm = map
        .places
        .iter()
        .find(|p| p.name == "Praha-Smíchov")
        .unwrap();
    assert!(sm.inherited);
    assert_eq!(sm.lat, 50.08);
    assert_eq!(map.missing, vec![("Kocourkov".to_string(), 1)]);
    // Jan: narození Tábor → Praha → úmrtí bez data na konci
    assert_eq!(map.paths.len(), 1);
    let names: Vec<&str> = map.paths[0]
        .places
        .iter()
        .map(|id| {
            map.places
                .iter()
                .find(|p| p.id == *id)
                .unwrap()
                .name
                .as_str()
        })
        .collect();
    assert_eq!(names, ["Tábor", "Praha", "Brno"]);
    let tabor = map.places.iter().find(|p| p.name == "Tábor").unwrap();
    assert_eq!(tabor.events[0].year, Some(1900));
    assert_eq!(tabor.events[0].person, a);

    // jen vybrané osoby a druhy
    let only_b = s.map_data(Some(&[b]), None).unwrap();
    assert_eq!(only_b.places.len(), 1);
    let births = s.map_data(None, Some(&["birth".to_string()])).unwrap();
    assert_eq!(births.places.len(), 2);
    assert!(births.paths.is_empty());
}

#[test]
fn offline_coordinates_from_gazetteer() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person(
        "Jan",
        vec![
            event("birth", "Tábor", "1900"),
            event("residence", "Lhota", "1930"),
            event("death", "Kocourkov", "1950"),
        ],
    ))
    .unwrap();
    let proposals = s.coordinate_proposals(None).unwrap();
    let tabor = proposals.iter().find(|p| p.place_name == "Tábor").unwrap();
    assert!(!tabor.ambiguous);
    assert!((tabor.hit.lat - 49.41).abs() < 0.05, "{tabor:?}");
    let lhota = proposals.iter().find(|p| p.place_name == "Lhota").unwrap();
    assert!(lhota.ambiguous, "Lhot je mnoho");
    assert!(proposals.iter().all(|p| p.place_name != "Kocourkov"));

    let items = vec![CoordinateItem {
        place: tabor.place,
        lat: tabor.hit.lat,
        lon: tabor.hit.lon,
        kind: tabor.hit.kind.clone(),
        municipality: None,
    }];
    s.set_place_coordinates(&items).unwrap();
    let places = s.places_overview().unwrap();
    assert_eq!(place(&places, "Tábor").data.lat, Some(tabor.hit.lat));
    assert_eq!(place(&places, "Tábor").data.kind, "town");
    assert!(
        s.coordinate_proposals(None)
            .unwrap()
            .iter()
            .all(|p| p.place_name != "Tábor")
    );
    s.undo().unwrap();
    assert_eq!(place(&s.places_overview().unwrap(), "Tábor").data.lat, None);
}

#[test]
fn house_number_goes_under_municipality() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person(
        "Jan",
        vec![
            event("birth", "Tábor 303", "1900"),
            event("death", "Tábor č.p. 17", "1950"),
        ],
    ))
    .unwrap();
    let proposals = s.coordinate_proposals(None).unwrap();
    assert_eq!(proposals.len(), 2);
    let items: Vec<CoordinateItem> = proposals
        .iter()
        .map(|p| {
            assert_eq!(p.base_name, "Tábor");
            assert!(p.house.is_some());
            CoordinateItem {
                place: p.place,
                lat: p.hit.lat,
                lon: p.hit.lon,
                kind: "address".into(),
                municipality: Some(MunicipalityRef {
                    name: p.hit.name.clone(),
                    lat: p.hit.lat,
                    lon: p.hit.lon,
                    kind: p.hit.kind.clone(),
                }),
            }
        })
        .collect();
    s.set_place_coordinates(&items).unwrap();
    let places = s.places_overview().unwrap();
    // obec se založila jednou a oba domy leží v ní
    let tabor = place(&places, "Tábor");
    assert_eq!(tabor.data.kind, "town");
    assert!(tabor.data.lat.is_some());
    for house in ["Tábor 303", "Tábor č.p. 17"] {
        let h = place(&places, house);
        assert_eq!(h.data.parent, Some(tabor.id));
        assert_eq!(h.data.kind, "address");
    }
    // jen pro jedno místo
    s.undo().unwrap();
    let one = s.coordinate_proposals(Some(proposals[0].place)).unwrap();
    assert_eq!(one.len(), 1);
}

#[test]
fn renamed_place_with_coordinates_gets_new_proposal() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person("Jan", vec![event("birth", "Pardubice", "1900")]))
        .unwrap();
    let first = s.coordinate_proposals(None).unwrap().remove(0);
    s.set_place_coordinates(&[CoordinateItem {
        place: first.place,
        lat: first.hit.lat,
        lon: first.hit.lon,
        kind: first.hit.kind.clone(),
        municipality: None,
    }])
    .unwrap();
    let mut data = place(&s.places_overview().unwrap(), "Pardubice")
        .data
        .clone();
    data.name = "Vysoké Mýto".into();
    s.update_place(first.place, &data).unwrap();
    // hromadné doplnění místo se souřadnicemi vynechá, dotaz na jedno místo hledá nový název
    assert!(s.coordinate_proposals(None).unwrap().is_empty());
    let again = s.coordinate_proposals(Some(first.place)).unwrap();
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].hit.name, "Vysoké Mýto");
    assert!(!again[0].ambiguous);
}

#[test]
fn towns_group_and_rename_in_one_step() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person(
            "Adam",
            vec![event("birth", "Husova 5, Hořice v Podkrkonoší", "1900")],
        ))
        .unwrap();
    let b = s
        .create_person(&person(
            "Bedřich",
            vec![event("birth", "Hořice v Podkrkonoší", "1901")],
        ))
        .unwrap();
    let c = s
        .create_person(&person(
            "Cyril",
            vec![event("birth", "Husova 5, Hořice", "1902")],
        ))
        .unwrap();
    s.create_person(&person(
        "David",
        vec![event("birth", "Bratrouchov, č. 41", "1903")],
    ))
    .unwrap();
    s.create_person(&person(
        "Emil",
        vec![event("birth", "Bratrouchov č. 71", "1904")],
    ))
    .unwrap();

    let list = s.places_overview().unwrap();
    let towns = s.place_towns().unwrap();
    let town = |name: &str| {
        let id = place(&list, name).id;
        towns.iter().find(|t| t.place == id).unwrap().town.clone()
    };
    assert_eq!(
        town("Husova 5, Hořice v Podkrkonoší"),
        "Hořice v Podkrkonoší"
    );
    assert_eq!(town("Bratrouchov, č. 41"), "Bratrouchov");
    assert_eq!(town("Bratrouchov č. 71"), "Bratrouchov");

    // přejmenování: „Husova 5, Hořice“ už existuje, sloučí se
    let plan = s
        .rename_town_preview("Hořice v Podkrkonoší", "Hořice")
        .unwrap();
    let pairs: Vec<(&str, &str, bool)> = plan
        .iter()
        .map(|r| (r.old.as_str(), r.new.as_str(), r.merge))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("Hořice v Podkrkonoší", "Hořice", false),
            ("Husova 5, Hořice v Podkrkonoší", "Husova 5, Hořice", true),
        ]
    );
    assert_eq!(s.rename_town("Hořice v Podkrkonoší", "Hořice").unwrap(), 2);
    assert_eq!(birth_place(&s, a), "Husova 5, Hořice");
    assert_eq!(birth_place(&s, b), "Hořice");
    assert_eq!(birth_place(&s, c), "Husova 5, Hořice");
    let list = s.places_overview().unwrap();
    assert!(!list.iter().any(|p| p.data.name.contains("Podkrkonoší")));

    // jeden krok Zpět vrátí všechno
    s.undo().unwrap();
    assert_eq!(birth_place(&s, a), "Husova 5, Hořice v Podkrkonoší");
    assert_eq!(birth_place(&s, b), "Hořice v Podkrkonoší");
    assert_eq!(birth_place(&s, c), "Husova 5, Hořice");
}

/// Nadřazené místo je obcí, jen když jí opravdu je; okres bez druhu ani s druhem ne.
#[test]
fn district_above_is_not_a_town() {
    let town = |name: &str, kind: &str, above: &[(&str, &str)]| {
        let mut s = Store::in_memory().unwrap();
        let mut parent = None;
        for (name, kind) in above.iter().rev().chain([&(name, kind)]) {
            let data = PlaceData {
                name: (*name).into(),
                kind: (*kind).into(),
                parent,
                ..Default::default()
            };
            parent = Some(s.add_place(&data).unwrap());
        }
        let towns = s.place_towns().unwrap();
        let t = towns.iter().find(|t| Some(t.place) == parent).unwrap();
        (t.town.clone(), t.by_parent)
    };
    let own = |t: &str| (t.to_owned(), false);
    let above = |t: &str| (t.to_owned(), true);

    // okres a kraj, s druhem i bez něj, i když se okres jmenuje jako město
    for (name, kind) in [
        ("okres Jičín", ""),
        ("Okres Jičín", ""),
        ("Jičín", "district"),
        ("Jičín", ""),
        ("Královéhradecký kraj", ""),
        ("Královéhradecký", ""),
    ] {
        let parent = [(name, kind)];
        assert_eq!(town("Husova 5, Hořice", "", &parent), own("Hořice"));
        assert_eq!(town("Hořice", "", &parent), own("Hořice"));
    }
    assert_eq!(town("Lhotka", "village", &[("Jičín", "")]), own("Lhotka"));
    // okres jen v názvu místa obcí také není
    let name = "Neznámá samota, okres Bardejov";
    assert_eq!(town(name, "", &[]), own(name));

    // obec: podle druhu, nebo ze seznamu obcí
    assert_eq!(
        town("Dům 5", "", &[("Horní Vymyšlená", "village")]),
        above("Horní Vymyšlená")
    );
    assert_eq!(town("Husova 5", "", &[("Jičín", "")]), above("Jičín"));
    assert_eq!(
        town("Husova 5", "", &[("Jičín", ""), ("okres Jičín", "")]),
        above("Jičín")
    );
    // část obce: rozhoduje obec, ve které leží
    assert_eq!(
        town("Husova 5", "", &[("Žižkov", "part"), ("Praha", "town")]),
        above("Praha")
    );
    assert_eq!(town("Husova 5", "", &[("Žižkov", "part")]), above("Žižkov"));
    assert_eq!(
        town("Husova 5, Hořice", "", &[("Žižkov", "part")]),
        own("Hořice")
    );
}
