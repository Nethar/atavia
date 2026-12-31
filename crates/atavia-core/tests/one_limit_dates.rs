//! Data s jedinou hranicí („po 1908“, „před 1908“): rok se ukazuje i s hranicí a věk jen jako
//! „nejméně“ nebo „nejvýš“, všude stejně. Smyšlené osoby.

use atavia_core::web::{SiteOptions, generate};
use atavia_core::{EventData, Name, NameKind, PersonData, Store};

fn person(given: &str, events: &[(&str, &str)]) -> PersonData {
    PersonData {
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: events
            .iter()
            .map(|(kind, date)| EventData {
                kind: (*kind).into(),
                date: (*date).into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// Smyšlená osoba s narozením a úmrtím: rodokmen a její číslo.
fn tree(birth: &str, death: &str) -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let id = s
        .create_person(&person("Anna", &[("birth", birth), ("death", death)]))
        .unwrap();
    (s, id)
}

fn pages(s: &Store) -> String {
    let site = generate(s, &SiteOptions::default()).unwrap();
    site.files
        .iter()
        .filter(|f| f.path.ends_with(".html"))
        .map(|f| String::from_utf8_lossy(&f.data).replace('\u{a0}', " "))
        .collect()
}

#[test]
fn death_after_a_year() {
    let (s, id) = tree("5.9.1867", "po 1908");
    assert_eq!(s.box_details(&[id]).unwrap()[0].fields["age"], "nejméně 41");
    let summary = s.person_summary_text(id).unwrap().unwrap();
    assert!(
        summary.contains("délka života: nejméně 41 let"),
        "{summary}"
    );
    let bio = s.biography(id, &Default::default()).unwrap().unwrap();
    let story = format!("{bio:?}").replace("\\u{a0}", " ");
    assert!(story.contains("(1867 – po 1908)"), "{story}");
    let web = pages(&s);
    assert!(web.contains("1867 – po 1908"));
    assert!(web.contains("ve věku nejméně 41 let"));
    assert!(web.contains(r#"<td data-sort="41">nejméně 41</td>"#));
    assert!(web.contains(r#"<ol class="timeline wide">"#));
    assert!(!web.contains("1867–1908"));
}

#[test]
fn death_before_a_year() {
    let (s, id) = tree("5.9.1867", "před 1908");
    assert_eq!(s.box_details(&[id]).unwrap()[0].fields["age"], "nejvýš 40");
    let summary = s.person_summary_text(id).unwrap().unwrap();
    assert!(summary.contains("délka života: nejvýš 40 let"), "{summary}");
    assert!(pages(&s).contains("1867 – před 1908"));
}

#[test]
fn exact_years_stay_as_they_were() {
    let (s, id) = tree("1867", "1908");
    assert_eq!(s.box_details(&[id]).unwrap()[0].fields["age"], "41");
    let web = pages(&s);
    assert!(web.contains("1867–1908"));
    assert!(web.contains(r#"<ol class="timeline">"#));
}

/// Zemřelý v mládí je jen ten, kdo jím podle zapsané hranice opravdu je.
#[test]
fn young_death_needs_the_upper_limit() {
    let young = |birth: &str, death: &str| {
        let (s, _) = tree(birth, death);
        let found = s.marks(false, Some(15)).unwrap().died_young;
        found.first().map(|d| (d.years, d.age.clone()))
    };
    assert_eq!(young("1900", "po 1905"), None);
    assert_eq!(
        young("1900", "před 1905"),
        Some((4, "nejvýš 4 roky".into()))
    );
    assert_eq!(young("1867", "před 1908"), None);
}

/// „po 1908“ konec života neurčuje, takže i u pozdější události má osoba věk.
#[test]
fn later_event_keeps_the_age() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person(
        "Anna",
        &[
            ("birth", "5.9.1867"),
            ("residence", "1912"),
            ("death", "po 1908"),
        ],
    ))
    .unwrap();
    assert!(pages(&s).contains(">45 let<"));
}
