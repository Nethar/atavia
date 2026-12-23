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
