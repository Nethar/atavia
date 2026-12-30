//! Volba Jména žen platí ve všem, co skládá jádro. Smyšlená data.
//!
//! Volba je společná pro celý proces, proto je tu jediný test (vlastní soubor testů).

use atavia_core::calendar::{AnniversaryFilter, AnniversaryScope, ListOrder, Ymd};
use atavia_core::forms::FormSelection;
use atavia_core::gedcom::GedcomExportOptions;
use atavia_core::names::set_birth_surnames;
use atavia_core::places::PlaceData;
use atavia_core::web::site::{SiteOptions, generate};
use atavia_core::web::table::{Column, TableOptions, build_table};
use atavia_core::{
    EventData, Name, NameKind, PersonData, PersonId, Relative, RelativeSource, Sex, Store,
    UnionKind,
};

fn person(given: &str, surname: &str, birth_surname: &str, sex: Sex) -> PersonData {
    let mut names = vec![Name {
        given: given.into(),
        surname: surname.into(),
        ..Default::default()
    }];
    if !birth_surname.is_empty() {
        names.push(Name {
            surname: birth_surname.into(),
            kind: NameKind::Birth,
            ..Default::default()
        });
    }
    PersonData {
        sex: Some(sex),
        names,
        ..Default::default()
    }
}

fn with_event(mut p: PersonData, kind: &str, date: &str) -> PersonData {
    p.events.push(EventData {
        kind: kind.into(),
        date: date.into(),
        place: "Zkušebnov".into(),
        ..Default::default()
    });
    p
}

fn json(v: impl serde::Serialize) -> String {
    serde_json::to_string(&v).unwrap()
}

/// Všechno, kde jádro ukazuje jméno: název výstupu a jeho text.
fn outputs(s: &Store, eva: PersonId, son: PersonId) -> Vec<(&'static str, String)> {
    let day = Ymd {
        year: 2000,
        month: 2,
        day: 1,
    };
    let place = s
        .places_overview()
        .unwrap()
        .iter()
        .find(|p| p.data.name == "Zkušebnov")
        .unwrap()
        .id;
    let table = TableOptions {
        columns: vec![Column::Surname, Column::BirthSurname, Column::MotherName],
        ..Default::default()
    };
    let site = generate(s, &SiteOptions::default()).unwrap();
    let page = site
        .files
        .iter()
        .find(|f| f.path.ends_with(&format!("{eva}.html")))
        .expect("stránka osoby");
    vec![
        ("karta", json(s.person_card(son).unwrap())),
        ("osoba", s.person(eva).unwrap().unwrap().display_name()),
        (
            "formulář",
            s.person_forms(FormSelection::Person { id: eva })
                .unwrap()
                .concat(),
        ),
        ("shrnutí", s.person_summary_text(eva).unwrap().unwrap()),
        (
            "výročí",
            json(
                s.anniversaries(day, AnniversaryScope::Day, &AnniversaryFilter::default())
                    .unwrap(),
            ),
        ),
        (
            "seznam osob",
            json(s.person_list(Some(eva), ListOrder::Generations).unwrap()),
        ),
        ("statistika", json(s.tree_statistics(day).unwrap())),
        ("časová osa", json(s.timeline(None).unwrap())),
        ("mapa", json(s.map_data(None, None).unwrap())),
        ("místo", json(s.place_uses(place).unwrap())),
        ("kontrola", json(s.check_tree().unwrap())),
        ("duplicity", json(s.find_duplicates().unwrap())),
        ("tabulka", json(build_table(s, &table, None).unwrap())),
        ("web", String::from_utf8(page.data.clone()).unwrap()),
    ]
}

fn fan_surnames(s: &Store, root: PersonId) -> Vec<String> {
    let fan = s.fan_chart(root, 2).unwrap().unwrap();
    fan.slots.into_iter().map(|x| x.surname).collect()
}

/// GEDCOM bez hlavičky (je v ní čas vytvoření).
fn gedcom(s: &Store) -> String {
    let e = s.export_gedcom(&GedcomExportOptions::default()).unwrap();
    let text = String::from_utf8_lossy(&e.bytes()).into_owned();
    text[text.find("INDI").unwrap()..].to_string()
}

#[test]
fn surname_choice_applies_everywhere() {
    let mut s = Store::in_memory().unwrap();
    // úmrtí před narozením, aby ji ukázala i kontrola rodokmenu
    let eva_data = with_event(
        with_event(
            person("Eva", "Vdaná", "Rodná", Sex::Female),
            "birth",
            "1.2.1900",
        ),
        "death",
        "1.2.1890",
    );
    let eva = s.create_person(&eva_data).unwrap();
    s.create_person(&eva_data).unwrap(); // táž osoba podruhé kvůli duplicitám
    let father = with_event(person("Petr", "Vdaný", "", Sex::Male), "birth", "1.2.1895");
    let father = s
        .add_relative(eva, Relative::Partner, &RelativeSource::New(father))
        .unwrap();
    let family = s.person_card(father).unwrap().unwrap().unions[0].family_id;
    let son = s
        .add_relative(
            eva,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person("Ivan", "Vdaný", "", Sex::Male)),
        )
        .unwrap();
    let only_married = s
        .create_person(&person("Jana", "Jediná", "", Sex::Female))
        .unwrap();
    let only_birth = s
        .create_person(&person("Hana", "", "Svobodná", Sex::Female))
        .unwrap();
    let place = s.places_overview().unwrap()[0].id;
    s.update_place(
        place,
        &PlaceData {
            name: "Zkušebnov".into(),
            lat: Some(49.0),
            lon: Some(15.0),
            ..Default::default()
        },
    )
    .unwrap();

    let ged = gedcom(&s);
    for (birth, shown, hidden) in [
        (false, "Eva Vdaná", "Eva Rodná"),
        (true, "Eva Rodná", "Eva Vdaná"),
        (false, "Eva Vdaná", "Eva Rodná"),
    ] {
        set_birth_surnames(birth);
        for (what, text) in outputs(&s, eva, son) {
            assert!(text.contains(shown), "{what}: chybí {shown}: {text}");
            assert!(!text.contains(hidden), "{what}: je tu {hidden}: {text}");
        }
        let eva_surname = if birth { "Rodná" } else { "Vdaná" };
        assert_eq!(fan_surnames(&s, son), ["Vdaný", "Vdaný", eva_surname]);
        // jediné příjmení se ukáže vždy
        for (id, name) in [
            (only_married, "Jana Jediná"),
            (only_birth, "Hana Svobodná"),
            (father, "Petr Vdaný"),
        ] {
            assert_eq!(s.person_ref(id).unwrap().unwrap().name, name);
        }
        // uložená data a GEDCOM na volbě nezávisí
        let r = s.person_ref(eva).unwrap().unwrap();
        assert_eq!((&*r.surname, &*r.birth_surname), ("Vdaná", "Rodná"));
        assert_eq!(gedcom(&s), ged);
    }

    // druhé příjmení se neztratí: „provd.“ místo „roz.“
    set_birth_surnames(true);
    let out = outputs(&s, eva, son);
    let text = |what: &str| &out.iter().find(|o| o.0 == what).unwrap().1;
    assert!(text("výročí").contains("Eva Rodná (provd. Vdaná)"));
    assert!(text("formulář").contains("Eva Rodná (provd. Vdaná)"));
    assert!(text("shrnutí").contains("příjmení po sňatku: Vdaná"));
    assert!(text("web").contains("provdaná Vdaná"));
    // „provd.“ jen u ženy s manželstvím, jinak „pozd.“
    let wedding = EventData {
        kind: "marriage".into(),
        date: "1.2.1920".into(),
        ..Default::default()
    };
    for (kind, events, wedded) in [
        (UnionKind::Partners, vec![], false),
        // partneři se zapsaným sňatkem jsou manželé stejně jako ve stromu
        (UnionKind::Partners, vec![wedding], true),
        (UnionKind::Divorced, vec![], true),
        (UnionKind::Partners, vec![], false),
    ] {
        s.update_family(family, kind, &events).unwrap();
        assert_eq!(s.person_ref(eva).unwrap().unwrap().wedded, wedded);
        let list = s.person_summaries().unwrap();
        assert_eq!(list.iter().find(|p| p.id == eva).unwrap().wedded, wedded);
        let (short, summary, web) = if wedded {
            ("provd.", "příjmení po sňatku", "provdaná")
        } else {
            ("pozd.", "pozdější příjmení", "později")
        };
        let out = outputs(&s, eva, son);
        for (what, part) in [
            ("výročí", format!("Eva Rodná ({short} Vdaná)")),
            ("formulář", format!("Eva Rodná ({short} Vdaná)")),
            ("shrnutí", format!("{summary}: Vdaná")),
            ("web", format!("{web} Vdaná")),
        ] {
            let text = &out.iter().find(|o| o.0 == what).unwrap().1;
            assert!(text.contains(&part), "{what}: chybí {part}: {text}");
        }
    }
    // popis kroku historie
    s.delete_person(eva).unwrap();
    assert!(s.history_state().undo.unwrap().contains("Eva Rodná"));
}
