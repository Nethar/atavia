//! Rozšířené hledání, skupiny, hromadné operace a kontrola rodokmenu na syntetických datech.

use atavia_core::card::{CardNote, EventDetail};
use atavia_core::search::{DetailQuery, Expand, FillField, GroupFill, SearchResult, TextField};
use atavia_core::{
    AttributeData, EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
    UnionKind,
};

fn person(given: &str, surname: &str, sex: Sex, birth: &str, place: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![EventData {
            kind: "birth".into(),
            date: birth.into(),
            place: place.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Jan + Marie → Petr, Eva; Petr + Anna → Karel. Samostatně Zdeněk.
struct Family {
    s: Store,
    jan: i64,
    marie: i64,
    petr: i64,
    eva: i64,
    anna: i64,
    karel: i64,
    zdenek: i64,
}

fn family() -> Family {
    let mut s = Store::in_memory().unwrap();
    let mut jan = person("Jan", "Novák", Sex::Male, "12.3.1890", "Třebíč");
    jan.attributes.push(AttributeData {
        kind: "religion".into(),
        value: "římskokatolické".into(),
    });
    jan.living = false;
    jan.events.push(EventData {
        kind: "death".into(),
        date: "1950".into(),
        place: "Brno".into(),
        details: vec![EventDetail {
            kind: "cause".into(),
            value: "zápal plic".into(),
            person: None,
        }],
        ..Default::default()
    });
    jan.events.push(EventData {
        kind: "occupation".into(),
        description: "kovář".into(),
        ..Default::default()
    });
    let jan = s.create_person(&jan).unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(PersonData {
                living: false,
                ..person("Marie", "Nováková", Sex::Female, "1895", "Jihlava")
            }),
        )
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            date: "20.5.1915".into(),
            place: "Velké Meziříčí".into(),
            details: vec![EventDetail {
                kind: "witnesses".into(),
                value: "Josef Dvořák".into(),
                person: None,
            }],
            ..Default::default()
        }],
    )
    .unwrap();
    let child = |s: &mut Store, given: &str, sex, birth: &str| {
        s.add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person(given, "Novák", sex, birth, "Brno")),
        )
        .unwrap()
    };
    let petr = child(&mut s, "Petr", Sex::Male, "1920");
    let eva = child(&mut s, "Eva", Sex::Female, "6.1918");
    let anna = s
        .add_relative(
            petr,
            Relative::Partner,
            &RelativeSource::New(person("Anna", "Černá", Sex::Female, "1922", "Praha")),
        )
        .unwrap();
    let union = s.person_card(petr).unwrap().unwrap().unions[0].family_id;
    let karel = s
        .add_relative(
            petr,
            Relative::Child {
                family: Some(union),
            },
            &RelativeSource::New(person("Karel", "Novák", Sex::Male, "1950", "Brno")),
        )
        .unwrap();
    let mut zdenek = person("Zdeněk", "Šťastný", Sex::Male, "1900", "");
    zdenek.living = false;
    let zdenek = s.create_person(&zdenek).unwrap();
    Family {
        s,
        jan,
        marie,
        petr,
        eva,
        anna,
        karel,
        zdenek,
    }
}

fn ids(r: &atavia_core::search::SearchResult) -> Vec<i64> {
    let mut v: Vec<i64> = r.hits.iter().map(|h| h.person.id).collect();
    v.sort();
    v
}

/// Podrobné hledání bez omezení počtu.
fn search(s: &Store, text: &str, field: Option<TextField>, place_hierarchy: bool) -> SearchResult {
    let query = DetailQuery {
        text: text.into(),
        field,
        place_hierarchy,
        limit: 100,
        ..Default::default()
    };
    s.detail_search(&query, &|| false).unwrap().unwrap()
}

#[test]
fn text_search_in_chosen_fields_ignores_diacritics() {
    let f = family();
    let q = |text: &str, field: TextField| search(&f.s, text, Some(field), false);
    // bez diakritiky a bez ohledu na velikost písmen
    assert_eq!(ids(&q("stastny", TextField::Surname)), [f.zdenek]);
    // pole, které není zvolené, se neprohledává
    assert!(q("Třebíč", TextField::Surname).hits.is_empty());
    let r = q("trebic", TextField::BirthPlace);
    assert_eq!(ids(&r), [f.jan]);
    assert_eq!(r.hits[0].matches[0].field, "birth_place");
    assert_eq!(r.hits[0].matches[0].value, "Třebíč");
    // sňatek patří oběma partnerům
    assert_eq!(
        ids(&q("meziříčí", TextField::MarriagePlace)),
        [f.jan, f.marie]
    );
    assert_eq!(ids(&q("dvořák", TextField::Witnesses)), [f.jan, f.marie]);
    assert_eq!(ids(&q("plic", TextField::DeathCause)), [f.jan]);
    assert_eq!(ids(&q("kovar", TextField::Occupation)), [f.jan]);
    assert_eq!(ids(&q("katol", TextField::Religion)), [f.jan]);
    // všechna slova musí sedět, každé může být v jiném poli
    assert_eq!(
        ids(&search(&f.s, "novák brno", None, false)),
        [f.jan, f.petr, f.eva, f.karel]
    );
    // prázdný dotaz nic nehledá
    assert!(search(&f.s, "  ", None, false).ids.is_empty());
}

#[test]
fn text_search_counts_fields_and_limits_hits() {
    let f = family();
    let r = search(&f.s, "brno", None, false);
    assert_eq!(r.everywhere, r.ids.len());
    let places = r.counts.iter().find(|c| c.0 == TextField::BirthPlace);
    assert_eq!(places, Some(&(TextField::BirthPlace, 3)));
    // zúžení na pole nechá počty všech polí
    let narrowed = search(&f.s, "brno", Some(TextField::BirthPlace), false);
    assert_eq!(narrowed.ids.len(), 3);
    assert_eq!(narrowed.counts, r.counts);
    assert_eq!(narrowed.everywhere, r.everywhere);
    // s údaji jen první osoby, seznam všech zůstane
    let query = DetailQuery {
        text: "brno".into(),
        limit: 1,
        ..Default::default()
    };
    let r = f.s.detail_search(&query, &|| false).unwrap().unwrap();
    assert_eq!((r.hits.len(), r.ids.len()), (1, r.everywhere));
    assert_eq!(r.hits[0].person.id, r.ids[0]);
    assert!(f.s.detail_search(&query, &|| true).unwrap().is_none());
    // z nálezu je skupina jedním krokem
    let mut s = f.s;
    let g = s.create_group_with("Brno", &r.ids).unwrap();
    assert_eq!(s.group_members(g).unwrap().len(), r.ids.len());
    s.undo().unwrap();
    assert!(s.groups().unwrap().is_empty());
}

#[test]
fn place_search_can_include_parent_places_and_other_names() {
    use atavia_core::places::{PlaceData, PlaceName};
    let mut f = family();
    let places = f.s.places_overview().unwrap();
    let id = |name: &str| places.iter().find(|p| p.data.name == name).unwrap().id;
    let morava =
        f.s.add_place(&PlaceData {
            name: "Morava".into(),
            kind: "region".into(),
            ..Default::default()
        })
        .unwrap();
    let mut brno = places
        .iter()
        .find(|p| p.data.name == "Brno")
        .unwrap()
        .data
        .clone();
    brno.parent = Some(morava);
    brno.names.push(PlaceName {
        name: "Brünn".into(),
        lang: "de".into(),
        ..Default::default()
    });
    f.s.update_place(id("Brno"), &brno).unwrap();
    fn q(s: &Store, text: &str, wide: bool) -> atavia_core::search::SearchResult {
        search(&s, text, Some(TextField::BirthPlace), wide)
    }
    // bez volby jen podle vlastního názvu místa
    assert!(q(&f.s, "morava", false).hits.is_empty());
    assert!(q(&f.s, "brunn", false).hits.is_empty());
    // s volbou najde i narozené v podřízeném místě a podle jiného názvu
    let r = q(&f.s, "morava", true);
    assert_eq!(ids(&r), [f.petr, f.eva, f.karel]);
    assert_eq!(r.hits[0].matches[0].value, "Brno (Brünn, Morava)");
    assert_eq!(ids(&q(&f.s, "brunn", true)), [f.petr, f.eva, f.karel]);
    // jiný název nadřazeného místa platí i pro podřízená místa
    let mut m = PlaceData {
        name: "Morava".into(),
        kind: "region".into(),
        ..Default::default()
    };
    m.names.push(PlaceName {
        name: "Moravia".into(),
        lang: "en".into(),
        ..Default::default()
    });
    f.s.update_place(morava, &m).unwrap();
    assert_eq!(ids(&q(&f.s, "moravia", true)), [f.petr, f.eva, f.karel]);
    // ostatní místa se nemění
    assert_eq!(ids(&q(&f.s, "trebic", true)), [f.jan]);
}

#[test]
fn years_alone_and_with_words() {
    let f = family();
    let query = |text: &str, from: &str, to: &str, event: &str| DetailQuery {
        text: text.into(),
        from: from.into(),
        to: to.into(),
        event: (!event.is_empty()).then(|| event.into()),
        limit: 100,
        ..Default::default()
    };
    let q = |text: &str, from: &str, to: &str, event: &str| {
        let r = f.s.detail_search(&query(text, from, to, event), &|| false);
        r.unwrap().unwrap()
    };
    assert_eq!(ids(&q("", "1890", "1890", "birth")), [f.jan]);
    assert_eq!(ids(&q("", "12.3.1890", "12.3.1890", "birth")), [f.jan]);
    assert!(q("", "13.3.1890", "13.3.1890", "birth").ids.is_empty());
    // neúplné datum (jen měsíc) vyhovuje dni uvnitř měsíce
    assert_eq!(ids(&q("", "15.6.1918", "15.6.1918", "birth")), [f.eva]);
    assert_eq!(
        ids(&q("", "1918", "1922", "birth")),
        [f.petr, f.eva, f.anna]
    );
    assert_eq!(ids(&q("", "1949", "", "birth")), [f.karel]);
    assert_eq!(ids(&q("", "", "1891", "birth")), [f.jan]);
    assert_eq!(
        ids(&q("", "5.1915", "5.1915", "marriage")),
        [f.jan, f.marie]
    );
    assert_eq!(ids(&q("", "1950", "1950", "death")), [f.jan]);
    // kterákoli událost a slova zároveň
    let r = q("kovář", "1915", "1915", "");
    assert_eq!(ids(&r), [f.jan]);
    assert_eq!(r.hits[0].matches[0].field, "occupation");
    assert_eq!(r.hits[0].years[0].field, "marriage");
    assert_eq!(r.hits[0].years[0].value, "20.5.1915");
    assert!(q("kovář", "1920", "1930", "").ids.is_empty());
    for (from, to) in [("1950", "1900"), ("nesmysl", "")] {
        let bad = f.s.detail_search(&query("", from, to, ""), &|| false);
        assert!(bad.is_err());
    }
}

#[test]
fn groups_manager_fill_lock_and_undo() {
    let mut f = family();
    let s = &mut f.s;
    let g = s.create_group("Novákovi").unwrap();
    assert!(
        s.create_group("novakovi").is_err(),
        "název musí být jedinečný"
    );
    assert!(s.create_group(" ").is_err());

    s.fill_group(g, &GroupFill::SurnameStarts("nov".into()))
        .unwrap();
    let mut m = s.group_members(g).unwrap();
    m.sort();
    assert_eq!(m, [f.jan, f.marie, f.petr, f.eva, f.karel]);

    let women = s.create_group("Ženy").unwrap();
    s.fill_group(women, &GroupFill::Women).unwrap();
    assert_eq!(s.group_members(women).unwrap(), [f.marie, f.eva, f.anna]);
    s.fill_group(women, &GroupFill::Invert).unwrap();
    assert_eq!(
        s.group_members(women).unwrap(),
        [f.jan, f.petr, f.karel, f.zdenek]
    );

    let copy = s.copy_group(g, "Kopie").unwrap();
    assert_eq!(s.group_members(copy).unwrap().len(), 5);
    s.rename_group(copy, "Rod Nováků").unwrap();
    assert!(s.groups().unwrap().iter().any(|x| x.name == "Rod Nováků"));
    s.clear_group(copy).unwrap();
    assert!(s.group_members(copy).unwrap().is_empty());
    s.undo().unwrap();
    assert_eq!(s.group_members(copy).unwrap().len(), 5);
    s.delete_group(copy).unwrap();
    assert_eq!(s.groups().unwrap().len(), 2);

    // příbuzní členů
    let kids = s.create_group("Rodina Karla").unwrap();
    s.set_group_member(kids, f.karel, true).unwrap();
    s.fill_group(kids, &GroupFill::Relatives(Expand::Ancestors))
        .unwrap();
    assert_eq!(
        s.group_members(kids).unwrap(),
        [f.jan, f.marie, f.petr, f.anna, f.karel]
    );

    // uzamčení a hromadné vyplnění přeskočí uzamčené
    assert_eq!(s.set_group_locked(kids, true).unwrap(), 5);
    let info = s.groups().unwrap();
    assert_eq!(info.iter().find(|x| x.id == kids).unwrap().locked, 5);
    s.set_group_member(kids, f.anna, false).unwrap();
    let report = s
        .fill_field(Some(g), FillField::Nationality, "česká")
        .unwrap();
    assert_eq!(report.changed, 1, "jen Eva není uzamčená");
    assert_eq!(report.skipped_locked, 4);
    let eva = s.person_card(f.eva).unwrap().unwrap();
    assert!(
        eva.attributes
            .iter()
            .any(|a| a.kind == "nationality" && a.value == "česká")
    );
    s.set_group_locked(kids, false).unwrap();

    let report = s
        .fill_field(Some(g), FillField::BurialPlace, "Brno")
        .unwrap();
    assert_eq!(report.changed, 2, "jen zemřelí Jan a Marie");
    assert_eq!(report.skipped_living, 3);
    let report = s.fill_field(None, FillField::Residence, "Brno").unwrap();
    assert_eq!(
        (report.changed, report.skipped_locked),
        (6, 1),
        "Anna zůstala uzamčená"
    );
    // podruhé se stejné bydliště nepřidá
    assert_eq!(
        s.fill_field(None, FillField::Residence, "Brno")
            .unwrap()
            .changed,
        0
    );
    let report = s
        .fill_field(Some(g), FillField::BirthPlace, "Telč")
        .unwrap();
    assert_eq!(report.changed, 5);
    let jan = s.person_card(f.jan).unwrap().unwrap();
    let births: Vec<_> = jan.events.iter().filter(|e| e.kind == "birth").collect();
    assert_eq!(births.len(), 1);
    assert_eq!(births[0].place, "Telč");
    s.undo().unwrap();
    let jan = s.person_card(f.jan).unwrap().unwrap();
    assert_eq!(
        jan.events.iter().find(|e| e.kind == "birth").unwrap().place,
        "Třebíč"
    );

    // vybraným osobám (Hromadné úpravy): uzamčená Anna se přeskočí
    let report = s
        .fill_field_persons(
            &[f.jan, f.anna, f.eva],
            FillField::Citizenship,
            "Rakousko-Uhersko",
            false,
        )
        .unwrap();
    assert_eq!((report.changed, report.skipped_locked), (2, 1));
    let eva = s.person_card(f.eva).unwrap().unwrap();
    assert!(
        eva.attributes
            .iter()
            .any(|a| a.kind == "citizenship" && a.value == "Rakousko-Uhersko")
    );
    let karel = s.person_card(f.karel).unwrap().unwrap();
    assert!(!karel.attributes.iter().any(|a| a.kind == "citizenship"));
}

#[test]
fn bulk_fill_shows_today_and_keeps_filled() {
    let mut f = family();
    let s = &mut f.s;
    s.fill_field_persons(&[f.jan], FillField::Religion, "evangelické", false)
        .unwrap();
    let values = |s: &Store, field, id| {
        s.field_values(field)
            .unwrap()
            .into_iter()
            .find(|v| v.person == id)
            .map(|v| v.values)
            .unwrap_or_default()
    };
    assert_eq!(values(s, FillField::Religion, f.jan), ["evangelické"]);
    assert_eq!(values(s, FillField::BirthPlace, f.jan), ["Třebíč"]);
    assert!(values(s, FillField::Religion, f.eva).is_empty());

    // jen prázdné: Jan zůstane, Eva se doplní
    let r = s
        .fill_field_persons(&[f.jan, f.eva], FillField::Religion, "katolické", true)
        .unwrap();
    assert_eq!((r.changed, r.skipped_filled), (1, 1));
    assert_eq!(values(s, FillField::Religion, f.jan), ["evangelické"]);
    assert_eq!(values(s, FillField::Religion, f.eva), ["katolické"]);

    // povolání se bez volby přidá jako další záznam, s volbou ne
    for (job, only_empty, changed) in [
        ("kovář", false, 1),
        ("mlynář", true, 0),
        ("mlynář", false, 1),
    ] {
        let r = s
            .fill_field_persons(&[f.karel], FillField::Occupation, job, only_empty)
            .unwrap();
        assert_eq!(r.changed, changed);
    }
    assert!(
        values(s, FillField::Occupation, f.karel).ends_with(&["kovář".into(), "mlynář".into()])
    );
}

#[test]
fn person_form_sets_groups() {
    let mut f = family();
    let s = &mut f.s;
    let a = s.create_group("A").unwrap();
    let b = s.create_group("B").unwrap();
    let mut data = person("Nový", "Člověk", Sex::Male, "", "");
    data.groups = Some(vec![a, b]);
    let id = s.create_person(&data).unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    assert_eq!(card.groups, ["A", "B"]);
    assert_eq!(card.group_ids, [a, b]);
    data.groups = Some(vec![b]);
    s.update_person(id, &data).unwrap();
    assert_eq!(s.person_groups(id).unwrap(), [b]);
    // bez údaje o skupinách zůstanou beze změny
    data.groups = None;
    s.update_person(id, &data).unwrap();
    assert_eq!(s.person_groups(id).unwrap(), [b]);
}

#[test]
fn selection_unconnected_bulk_delete_and_extract() {
    let mut f = family();
    let s = &mut f.s;
    assert_eq!(s.unconnected_persons().unwrap(), [f.zdenek]);
    assert_eq!(
        s.expand_selection(&[f.petr], Expand::Descendants).unwrap(),
        [f.petr, f.karel]
    );
    assert_eq!(
        s.expand_selection(&[f.petr], Expand::Siblings).unwrap(),
        [f.petr, f.eva]
    );
    assert_eq!(
        s.expand_selection(&[f.petr], Expand::Partners).unwrap(),
        [f.petr, f.anna]
    );

    let g = s.create_group("Vše").unwrap();
    s.fill_group(g, &GroupFill::Invert).unwrap();

    // nový rodokmen z Petra, Anny a Karla; původní se nemění
    let part = s.extract(&[f.petr, f.anna, f.karel]).unwrap();
    assert_eq!(part.stats().unwrap().people, 3);
    assert_eq!(part.stats().unwrap().families, 1);
    assert_eq!(part.group_members(g).unwrap(), [f.petr, f.anna, f.karel]);
    let petr = part.person_card(f.petr).unwrap().unwrap();
    assert!(petr.parents.is_empty());
    assert_eq!(petr.unions[0].children[0].id, f.karel);
    assert_eq!(s.stats().unwrap().people, 7);

    // hromadné smazání jedním krokem a návrat
    let before = s.stats().unwrap();
    assert_eq!(s.delete_persons(&[f.jan, f.marie, f.zdenek]).unwrap(), 3);
    let after = s.stats().unwrap();
    assert_eq!(after.people, 4);
    assert!(
        s.history_state()
            .undo
            .unwrap()
            .contains("hromadné smazání 3 osob")
    );
    // sourozenci Petr a Eva zůstanou sourozenci s neznámými rodiči
    let parents = &s.person_card(f.petr).unwrap().unwrap().parents;
    assert!(parents[0].father.is_none() && parents[0].siblings[0].id == f.eva);
    s.undo().unwrap();
    assert_eq!(s.stats().unwrap(), before);
    assert_eq!(
        s.person_card(f.petr).unwrap().unwrap().parents[0]
            .father
            .as_ref()
            .unwrap()
            .id,
        f.jan
    );
}

#[test]
fn whole_tree_check_lists_issues() {
    let mut f = family();
    let s = &mut f.s;
    assert!(s.check_tree().unwrap().is_empty(), "{:?}", s.check_tree());
    // dítě narozené před otcem, osoba bez jména, nesmyslné datum a duplicita
    let mut karel = person("Karel", "Novák", Sex::Male, "1910", "Brno");
    s.update_person(f.karel, &karel).unwrap();
    s.create_person(&PersonData {
        sex: Some(Sex::Female),
        living: true,
        ..Default::default()
    })
    .unwrap();
    karel.events[0].date = "31.2.1890".into();
    let other = s
        .create_person(&person("Eva", "Nováková", Sex::Female, "1930", ""))
        .unwrap();
    let twin = s
        .create_person(&person("Eva", "Novakova", Sex::Female, "1930", ""))
        .unwrap();
    let wrong = s.create_person(&karel).unwrap();
    let issues = s.check_tree().unwrap();
    let has = |id: i64, kind: &str| issues.iter().any(|i| i.person.id == id && i.kind == kind);
    assert!(has(f.karel, "parents"), "{issues:?}");
    assert!(issues.iter().any(|i| i.kind == "name"));
    assert!(has(wrong, "date"));
    assert!(has(other, "duplicate") && has(twin, "duplicate"));
    let msg = &issues
        .iter()
        .find(|i| i.person.id == f.karel && i.kind == "parents")
        .unwrap()
        .message;
    assert!(msg.starts_with("Otec Petr Novák"), "{msg}");
}

fn note(text: &str) -> Vec<CardNote> {
    vec![CardNote {
        kind: "note".into(),
        text: text.into(),
    }]
}

fn code(field: TextField) -> String {
    serde_json::to_value(field)
        .unwrap()
        .as_str()
        .unwrap()
        .into()
}

fn quick(s: &Store, text: &str) -> Vec<(i64, Vec<(String, String)>)> {
    s.quick_search(text, 5, true, &|| false)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|h| {
            let m = h.matches.into_iter().map(|m| (m.field, m.text)).collect();
            (h.person, m)
        })
        .collect()
}

#[test]
fn quick_search_finds_people_by_other_details() {
    let mut f = family();
    let kovar = |id| vec![(id, vec![(code(TextField::Occupation), "kovář".to_string())])];
    assert_eq!(quick(&f.s, "KOVAR"), kovar(f.jan));
    // jméno dohromady s údajem; ukáže se jen údaj, který ve jménu není
    assert_eq!(quick(&f.s, "novak kovar"), kovar(f.jan));
    assert!(quick(&f.s, "svoboda kovar").is_empty());
    // jen podle jména hledá okno samo
    assert!(quick(&f.s, "novak").is_empty());
    assert!(quick(&f.s, "nikdenic").is_empty());
    assert!(quick(&f.s, "  ").is_empty());
    // sňatek patří oběma partnerům
    let both: Vec<i64> = quick(&f.s, "mezirici").iter().map(|h| h.0).collect();
    assert_eq!(both, [f.jan, f.marie]);
    assert_eq!(quick(&f.s, "dvorak")[0].1[0].0, code(TextField::Witnesses));
    // slova v různých údajích téže osoby
    assert_eq!(
        quick(&f.s, "plic trebic"),
        [(
            f.jan,
            vec![
                (code(TextField::BirthPlace), "Třebíč".to_string()),
                (code(TextField::DeathCause), "zápal plic".to_string()),
            ]
        )]
    );

    // dlouhá poznámka: úryvek kolem slova; krátké údaje mají přednost
    let mut petr = person("Petr", "Novák", Sex::Male, "1920", "Brno");
    let filler = "Dlouhé vyprávění o rodině. ".repeat(50);
    petr.notes = note(&format!("{filler}Vyučil se jako kovář\nv Telči. {filler}"));
    f.s.update_person(f.petr, &petr).unwrap();
    let r = quick(&f.s, "kovar");
    assert_eq!(r.iter().map(|h| h.0).collect::<Vec<_>>(), [f.jan, f.petr]);
    let (field, text) = &r[1].1[0];
    assert_eq!(*field, code(TextField::Notes));
    assert!(text.starts_with("… "), "{text}");
    assert!(text.contains("jako kovář v Telči."), "{text}");
    assert!(text.ends_with('…') && text.chars().count() < 130, "{text}");
    // bez dlouhých textů jen krátké údaje
    let short = f.s.quick_search("kovar", 5, false, &|| false).unwrap();
    assert_eq!(short.unwrap().len(), 1);
    // nejvýš tolik, kolik se chce
    let one = f.s.quick_search("brno", 1, true, &|| false).unwrap();
    assert_eq!(one.unwrap().len(), 1);
    // přerušené hledání nic nevrátí
    assert!(
        f.s.quick_search("kovar", 5, true, &|| true)
            .unwrap()
            .is_none()
    );
}

#[test]
fn quick_search_agrees_with_the_search_dialog() {
    use atavia_core::sources::{Citation, SourceData};
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika Kdovíkde".into(),
            ..Default::default()
        })
        .unwrap();
    let mut p = person("Jan", "Novák", Sex::Male, "1890", "Xbirth");
    p.events[0].citations = Some(vec![Citation {
        source,
        page: "fol. 12".into(),
        note: "Xcitation přepis zápisu".into(),
        ..Default::default()
    }]);
    let detail = |kind: &str, value: &str| EventDetail {
        kind: kind.into(),
        value: value.into(),
        person: None,
    };
    p.events[0].details = vec![detail("midwife", "Xmidwife")];
    for (kind, place, note, details) in [
        (
            "baptism",
            "Xbaptism",
            "",
            vec![detail("godparent", "Xgodparent")],
        ),
        ("emigration", "Xemigration", "Xeventnote", vec![]),
        ("residence", "Xresidence", "Xhouse", vec![]),
        ("occupation", "", "Xoccupation", vec![]),
    ] {
        p.events.push(EventData {
            kind: kind.into(),
            place: place.into(),
            description: note.into(),
            details,
            ..Default::default()
        });
    }
    p.attributes.push(AttributeData {
        kind: "religion".into(),
        value: "Xreligion".into(),
    });
    p.notes = note("Xnotes");
    let jan = s.create_person(&p).unwrap();
    s.add_relative(
        jan,
        Relative::Partner,
        &RelativeSource::New(person("Marie", "Malá", Sex::Female, "", "")),
    )
    .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            place: "Xmarriage".into(),
            description: "Xweddingnote".into(),
            // program zapisuje svědky po jednom, starší soubory dohromady
            details: vec![
                detail("witness", "Xwitnessone"),
                detail("witnesses", "Xwitnessmany"),
                detail("officiant", "Xpriest"),
            ],
            ..Default::default()
        }],
    )
    .unwrap();
    for (word, field) in [
        ("xbirth", TextField::BirthPlace),
        ("xcitation", TextField::Citations),
        ("kdovikde", TextField::Citations),
        ("xmidwife", TextField::Midwife),
        ("xbaptism", TextField::BaptismPlace),
        ("xgodparent", TextField::Godparents),
        ("xemigration", TextField::EventPlace),
        ("xeventnote", TextField::EventNote),
        ("xresidence", TextField::Residence),
        ("xhouse", TextField::Residence),
        ("xoccupation", TextField::Occupation),
        ("xreligion", TextField::Religion),
        ("xnotes", TextField::Notes),
        ("xmarriage", TextField::MarriagePlace),
        ("xweddingnote", TextField::EventNote),
        ("xwitnessone", TextField::Witnesses),
        ("xwitnessmany", TextField::Witnesses),
        ("xpriest", TextField::Officiant),
    ] {
        let q = quick(&s, word);
        assert_eq!(
            q.first().map(|h| h.1[0].0.clone()),
            Some(code(field)),
            "{word}"
        );
        let full = search(&s, word, Some(field), true);
        assert_eq!(
            ids(&full),
            q.iter().map(|h| h.0).collect::<Vec<_>>(),
            "{word}"
        );
    }
}

#[test]
fn quick_search_finds_dates_of_events() {
    let mut f = family();
    // rok narození spolu s jiným údajem; ukáže se jen ten údaj
    let r = quick(&f.s, "kovář 1890");
    assert_eq!(r, [(f.jan, vec![("occupation".into(), "kovář".into())])]);
    assert_eq!(quick(&f.s, "kovář 12. 3. 1890"), r);
    assert_eq!(quick(&f.s, "kovář 1950"), r);
    assert!(quick(&f.s, "kovář 1891").is_empty());
    // samotné narození a úmrtí hledá okno mezi jmény
    assert!(quick(&f.s, "1890").is_empty());
    assert!(quick(&f.s, "12. 3. 1890").is_empty());
    // svatba u obou partnerů, rok i celé datum s mezerami i bez nich
    let wedding = |id| (id, vec![("marriage".to_string(), "20.5.1915".to_string())]);
    for text in ["1915", "20.5.1915", "20. 5. 1915", "5. 1915"] {
        assert_eq!(
            quick(&f.s, text),
            [wedding(f.jan), wedding(f.marie)],
            "{text}"
        );
        let full = search(&f.s, text, Some(TextField::Dates), false);
        assert_eq!(ids(&full), [f.jan, f.marie], "{text}");
        assert_eq!(full.hits[0].matches[0].field, "marriage");
    }
    assert!(quick(&f.s, "0.5.1915").is_empty());
    // druhé narození okno neukazuje, proto je to údaj
    let mut eva = person("Eva", "Novák", Sex::Female, "6.1918", "Brno");
    eva.events[0].primary = true;
    eva.events.push(EventData {
        kind: "birth".into(),
        date: "7.1919".into(),
        ..Default::default()
    });
    f.s.update_person(f.eva, &eva).unwrap();
    assert_eq!(
        quick(&f.s, "1919"),
        [(f.eva, vec![("birth".to_string(), "7.1919".to_string())])]
    );
}

#[test]
fn house_number_matches_only_whole() {
    let mut s = Store::in_memory().unwrap();
    let mut live_at = |given: &str, birth: &str, place: &str, note: &str| {
        let mut p = person(given, "Novák", Sex::Male, birth, "Semily");
        p.events.push(EventData {
            kind: "residence".into(),
            description: note.into(),
            place: place.into(),
            ..Default::default()
        });
        s.create_person(&p).unwrap()
    };
    let two = live_at("Jan", "1.3.1890", "Sytová 2", "");
    // den a měsíc narození nejsou číslo domu
    live_at("Petr", "2.2.1890", "Sytová 26", "");
    live_at("Pavel", "1.3.1890", "Sytová 52", "");
    let split = live_at("Karel", "1.3.1890", "Sytová", "čp. 2");
    for field in [Some(TextField::Residence), None] {
        let r = search(&s, "Sytová 2", field, true);
        let mut found = ids(&r);
        found.sort();
        assert_eq!(found, [two, split]);
    }
    let mut found: Vec<i64> = quick(&s, "Sytová 2").iter().map(|h| h.0).collect();
    found.sort();
    assert_eq!(found, [two, split]);
}

#[test]
fn place_of_occupation_shows_the_occupation() {
    let mut s = Store::in_memory().unwrap();
    let mut p = person("Jan", "Novák", Sex::Male, "1890", "Brno");
    p.events.push(EventData {
        kind: "occupation".into(),
        description: "kovář".into(),
        place: "Telč".into(),
        ..Default::default()
    });
    s.create_person(&p).unwrap();
    for text in ["telc", "kovar telc"] {
        let r = search(&s, text, None, false);
        let shown: Vec<_> = r.hits[0].matches.iter().map(|m| m.value.as_str()).collect();
        assert_eq!(shown, ["kovář, Telč"], "{text}");
    }
}
