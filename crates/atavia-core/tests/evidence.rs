//! Co je doložené: stav narození, úmrtí a sňatku pro barvy ve stromu předků.

use atavia_core::research::EvidenceState as S;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, Name, PersonData, Relative, RelativeSource, Sex, Store, UnionKind};

fn person(given: &str, living: bool, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        living,
        names: vec![Name {
            given: given.into(),
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn event(kind: &str, date: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        ..Default::default()
    }
}

fn store() -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika".into(),
            ..Default::default()
        })
        .unwrap();
    (s, source)
}

fn cited(mut e: EventData, source: i64, share: Option<i64>) -> EventData {
    e.citations = Some(vec![Citation {
        source,
        page: "fol. 7".into(),
        share,
        ..Default::default()
    }]);
    e
}

#[test]
fn states_of_birth_and_death() {
    let (mut s, src) = store();
    let mut add = |living, events| s.create_person(&person("Jan", living, events)).unwrap();
    let ids = [
        add(false, vec![cited(event("birth", "1.2.1850"), src, None)]),
        // křest dokládá narození, pohřeb úmrtí
        add(
            false,
            vec![
                event("birth", "1.2.1850"),
                cited(event("baptism", "3.2.1850"), src, None),
                cited(event("burial", "9.9.1900"), src, None),
            ],
        ),
        add(
            true,
            vec![
                cited(event("birth", "1850"), src, None),
                event("death", "1900"),
            ],
        ),
        add(true, vec![]),
        add(false, vec![event("birth", "")]),
        // neověřený údaj není doložený, i když u něj zápis je
        add(
            false,
            vec![EventData {
                unverified: true,
                verify_note: "jiný rok u svatby".into(),
                ..cited(event("birth", "1850"), src, None)
            }],
        ),
    ];
    let mut all = ids.to_vec();
    all.push(9999);
    let e = s.evidence(&all, &[]).unwrap();
    let states: Vec<_> = e
        .people
        .iter()
        .map(|p| (p.birth.state, p.death.state))
        .collect();
    assert_eq!(
        states,
        [
            (S::Record, S::Unknown),
            (S::Record, S::Record),
            (S::Record, S::Known),
            (S::Unknown, S::Living),
            (S::Unknown, S::Unknown),
            (S::Known, S::Unknown),
        ]
    );
    assert_eq!(e.people[1].birth.date, "1.2.1850");
    assert_eq!(e.people[1].death.kind, "burial");
    assert_eq!(e.people[5].birth.note, "jiný rok u svatby");
}

#[test]
fn marriage_and_records() {
    let (mut s, src) = store();
    let a = s
        .create_person(&person(
            "Karel",
            false,
            vec![
                cited(event("birth", "1.2.1850"), src, Some(5)),
                cited(event("baptism", "3.2.1850"), src, Some(5)),
            ],
        ))
        .unwrap();
    s.add_relative(
        a,
        Relative::Partner,
        &RelativeSource::New(person("Marie", false, vec![])),
    )
    .unwrap();
    let family = s.person_card(a).unwrap().unwrap().unions[0].family_id;
    let state = |s: &Store| s.evidence(&[], &[family]).unwrap().unions[0].clone();
    assert_eq!(state(&s).marriage.state, S::Unknown);
    assert_eq!(state(&s).people.len(), 2);
    for (e, want) in [
        (event("marriage", "1875"), S::Known),
        (cited(event("marriage", "1875"), src, None), S::Record),
    ] {
        s.update_family(family, UnionKind::Married, &[e]).unwrap();
        assert_eq!(state(&s).marriage.state, want);
    }
    // společný zápis narození a křtu je jeden
    let birth = &s.evidence(&[a], &[]).unwrap().people[0].birth;
    assert_eq!(birth.cited.len(), 2);
    assert_eq!(s.event_records(&birth.cited).unwrap().len(), 1);
}

#[test]
fn gaps_by_event_agree_with_evidence() {
    let (mut s, src) = store();
    let relative =
        |s: &mut Store, of, rel, data| s.add_relative(of, rel, &RelativeSource::New(data)).unwrap();
    // žijící kořen: narození doložené křtem, úmrtí nechybí
    let root = s
        .create_person(&person(
            "Jan",
            true,
            vec![
                event("birth", "1950"),
                cited(event("baptism", "1950"), src, None),
            ],
        ))
        .unwrap();
    // otec: jen obecný pramen u celé osoby
    let father = relative(
        &mut s,
        root,
        Relative::Parent,
        PersonData {
            citations: Some(vec![Citation {
                source: src,
                ..Default::default()
            }]),
            ..person(
                "Josef",
                false,
                vec![event("birth", "1920"), event("death", "1990")],
            )
        },
    );
    // matka: neověřené narození se zápisem pramen má, úmrtí dokládá pohřeb
    let mut mother = person(
        "Marie",
        false,
        vec![
            EventData {
                unverified: true,
                ..cited(event("birth", "1922"), src, None)
            },
            event("death", "1999"),
            cited(event("burial", "1999"), src, None),
        ],
    );
    mother.sex = Some(Sex::Female);
    let mother = relative(&mut s, root, Relative::Parent, mother);
    let family = s.person_card(father).unwrap().unwrap().unions[0].family_id;

    let ids = |l: &[atavia_core::research::SourceGap]| -> Vec<(i64, bool)> {
        l.iter().map(|g| (g.person.id, g.general)).collect()
    };
    s.update_family(family, UnionKind::Partners, &[]).unwrap();
    let g = s.tree_gaps(root).unwrap().unwrap();
    assert_eq!(ids(&g.no_birth_source), [(father, true)]);
    assert_eq!(ids(&g.no_death_source), [(father, true)]);
    // partnerům bez svatby pramen svatby nechybí
    assert!(g.no_marriage_source.is_empty());
    // seznam osob bez jakéhokoli pramene se nemění
    assert!(g.no_sources.is_empty());
    let records: Vec<_> = g
        .no_source_image
        .iter()
        .map(|x| (x.person.id, x.records.clone()))
        .collect();
    assert_eq!(
        records,
        [
            (root, vec!["baptism".to_string()]),
            (father, vec![String::new()]),
            (mother, vec!["birth".to_string(), "burial".to_string()]),
        ]
    );

    // manželství je v seznamu jednou, i když jsou v něm předci oba
    for events in [vec![], vec![event("marriage", "1945")]] {
        s.update_family(family, UnionKind::Married, &events)
            .unwrap();
        let g = s.tree_gaps(root).unwrap().unwrap();
        assert_eq!(ids(&g.no_marriage_source), [(father, true)]);
        let w = &g.no_marriage_source[0];
        assert_eq!(w.partner.as_ref().map(|p| p.id), Some(mother));
        assert_eq!(w.family, Some(family));
    }
    let wedding = cited(event("marriage", "1945"), src, None);
    s.update_family(family, UnionKind::Married, &[wedding])
        .unwrap();
    let g = s.tree_gaps(root).unwrap().unwrap();
    assert!(g.no_marriage_source.is_empty());
    assert!(
        g.no_source_image
            .iter()
            .any(|x| x.person.id == mother && x.records.iter().any(|k| k == "marriage"))
    );

    // zápis s obrázkem v seznamu není
    let image = s.add_citation_image("Výřez", "png", b"obrazek").unwrap();
    let mut baptism = cited(event("baptism", "1950"), src, None);
    baptism.citations.as_mut().unwrap()[0].images = vec![image];
    s.update_person(root, &person("Jan", true, vec![baptism]))
        .unwrap();
    let g = s.tree_gaps(root).unwrap().unwrap();
    assert!(g.no_source_image.iter().all(|x| x.person.id != root));
}

#[test]
fn unverified_parents_of_shown_children() {
    let (mut s, _) = store();
    let child = s.create_person(&person("Cyril", true, vec![])).unwrap();
    let other = s.create_person(&person("Karel", true, vec![])).unwrap();
    let relative =
        |s: &mut Store, of, rel, data| s.add_relative(of, rel, &RelativeSource::New(data)).unwrap();
    let father = relative(
        &mut s,
        child,
        Relative::Parent,
        person("Adam", false, vec![]),
    );
    let stranger = relative(
        &mut s,
        other,
        Relative::Parent,
        person("Emil", false, vec![]),
    );
    let marks = |s: &Store, people: &[i64]| s.evidence(people, &[]).unwrap().unverified_parents;
    assert!(marks(&s, &[child, father]).is_empty());

    s.set_parent_unverified(child, father, true).unwrap();
    s.set_parent_unverified(other, stranger, true).unwrap();
    assert_eq!(marks(&s, &[child, father]), [(child, father)]);
    // rozhoduje dítě: bez něj ve výběru značka není
    assert!(marks(&s, &[father]).is_empty());

    s.set_parent_unverified(child, father, false).unwrap();
    assert!(marks(&s, &[child, father]).is_empty());
}
