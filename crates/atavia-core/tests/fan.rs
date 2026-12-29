//! Vějířový graf předků na syntetických datech.

use atavia_core::places::PlaceData;
use atavia_core::{EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store};

fn person(given: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Vějířová".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn born_in(mut p: PersonData, place: &str) -> PersonData {
    p.events.push(EventData {
        kind: "birth".into(),
        date: "1900".into(),
        place: place.into(),
        ..Default::default()
    });
    p
}

#[test]
fn fan_numbers_ancestors_and_finds_birth_country() {
    let mut s = Store::in_memory().unwrap();
    let me = s
        .create_person(&born_in(person("Petr", Sex::Male), "Brno, Česko"))
        .unwrap();
    // matka zapsaná dřív než otec: pořadí rozhodne pohlaví
    let mother = s
        .add_relative(
            me,
            Relative::Parent,
            &RelativeSource::New(born_in(person("Marie", Sex::Female), "Vídeň")),
        )
        .unwrap();
    let father = s
        .add_relative(
            me,
            Relative::Parent,
            &RelativeSource::New(person("Jan", Sex::Male)),
        )
        .unwrap();
    let grandma = s
        .add_relative(
            mother,
            Relative::Parent,
            &RelativeSource::New(person("Ida", Sex::Female)),
        )
        .unwrap();
    let great = s
        .add_relative(
            grandma,
            Relative::Parent,
            &RelativeSource::New(person("Oto", Sex::Male)),
        )
        .unwrap();
    let _ = father;

    // Vídeň leží v zemi Rakousko
    let austria = s
        .add_place(&PlaceData {
            name: "Rakousko".into(),
            kind: "country".into(),
            ..Default::default()
        })
        .unwrap();
    let places = s.places_overview().unwrap();
    let vien = places.iter().find(|p| p.data.name == "Vídeň").unwrap();
    s.update_place(
        vien.id,
        &PlaceData {
            parent: Some(austria),
            ..vien.data.clone()
        },
    )
    .unwrap();

    let fan = s.fan_chart(me, 2).unwrap().unwrap();
    let numbers: Vec<u32> = fan.slots.iter().map(|x| x.number).collect();
    // praděd Oto (číslo 14) je až ve 3. generaci
    assert_eq!(numbers, vec![1, 2, 3, 7]);
    let slot = |n: u32| fan.slots.iter().find(|x| x.number == n).unwrap();
    assert_eq!(slot(2).given, "Jan");
    assert_eq!(slot(3).person.id, mother);
    assert_eq!(slot(7).person.id, grandma);
    assert!(slot(7).has_parents);
    assert!(!slot(2).has_parents);
    assert_eq!(slot(1).country.as_deref(), Some("Česko"));
    assert_eq!(slot(3).country.as_deref(), Some("Rakousko"));
    assert_eq!(slot(2).country, None);

    let fan = s.fan_chart(me, 3).unwrap().unwrap();
    let oto = fan.slots.iter().find(|x| x.number == 14).unwrap();
    assert_eq!(oto.person.id, great);
    assert!(s.fan_chart(9999, 4).unwrap().is_none());
}

#[test]
fn fan_reaches_fifteen_generations() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    // linie samých otců přes 16 generací
    let mut child = me;
    for g in 1..=16 {
        child = s
            .add_relative(
                child,
                Relative::Parent,
                &RelativeSource::New(person(&format!("Otec {g}"), Sex::Male)),
            )
            .unwrap();
    }
    let fan = s.fan_chart(me, 99).unwrap().unwrap();
    assert_eq!(fan.generations, 15);
    let numbers: Vec<u32> = fan.slots.iter().map(|x| x.number).collect();
    // jen známí předkové: osoba a otcové 2, 4, 8 … 2^15
    assert_eq!(numbers, (0..=15).map(|g| 1u32 << g).collect::<Vec<_>>());
    assert!(fan.slots.last().unwrap().has_parents);
}

#[test]
fn coverage_counts_places_people_and_records() {
    let mut s = Store::in_memory().unwrap();
    let me = s
        .create_person(&born_in(person("Petr", Sex::Male), "Brno"))
        .unwrap();
    let mut parent = |child, given: &str, sex| {
        s.add_relative(
            child,
            Relative::Parent,
            &RelativeSource::New(born_in(person(given, sex), "Brno")),
        )
        .unwrap()
    };
    let father = parent(me, "Jan", Sex::Male);
    let mother = parent(me, "Marie", Sex::Female);
    parent(mother, "Ida", Sex::Female);
    s.set_father_unknown(mother, true).unwrap();
    let c = s.ancestor_coverage(me).unwrap();
    let rows: Vec<_> = c
        .generations
        .iter()
        .map(|g| (g.known, g.expected, g.closed, g.remaining))
        .collect();
    // matka má otce neznámého: možná jsou 3 místa ze 4 a v další generaci 6 z 8
    assert_eq!(rows, [(2, 2, 0, 0), (1, 3, 1, 2), (0, 6, 2, 2)]);
    assert_eq!((c.people, c.documented), (3, 0));

    // stejná čísla ukáže i Co mi chybí
    assert_eq!(s.tree_gaps(me).unwrap().unwrap().generations, c.generations);
    assert!(s.pedigree_fill(father).unwrap().generations.is_empty());
}
