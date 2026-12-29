//! Data s nečitelnou číslicí („28.4.19xx“): zápis zůstane, řazení, věk, kontrola a GEDCOM
//! počítají se všemi možnými dny. Smyšlené osoby.

use atavia_core::gedcom::export::GedcomVersion;
use atavia_core::gedcom::import::MediaSource;
use atavia_core::{EventData, Name, NameKind, PersonData, Store};

fn person(given: &str, birth: &str, death: &str) -> PersonData {
    let event = |kind: &str, date: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        ..Default::default()
    };
    PersonData {
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: [event("birth", birth), event("death", death)]
            .into_iter()
            .filter(|e| !e.date.is_empty())
            .collect(),
        ..Default::default()
    }
}

#[test]
fn age_is_a_range_and_text_stays() {
    let mut s = Store::in_memory().unwrap();
    let id = s
        .create_person(&person("Jan", "28.4.190x", "1.5.1945"))
        .unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    assert_eq!(card.events[0].date, "28.4.190x");
    let boxes = s.box_details(&[id]).unwrap();
    assert_eq!(boxes[0].fields["age"], "36–45");
    let summary = s.person_summary_text(id).unwrap().unwrap();
    for part in ["28.4.190x", "36–45 let", "býk"] {
        assert!(summary.to_lowercase().contains(part), "{summary}");
    }
    let bio = s.biography(id, &Default::default()).unwrap().unwrap();
    let death = bio.timeline.iter().find(|t| t.text == "Úmrtí").unwrap();
    assert_eq!(death.age.as_deref(), Some("36–45"));
    let story = format!("{bio:?}");
    assert!(story.contains("28.4.190x"), "{story}");
    assert!(story.contains("ve věku 36–45 let"), "{story}");
    let list = s.person_summaries().unwrap();
    assert_eq!(list[0].birth_sort, Some(19000428));
    assert!(s.check_tree().unwrap().is_empty());
}

#[test]
fn check_warns_only_when_no_possible_day_fits() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person("Jan", "28.4.19xx", "1.5.1945"))
        .unwrap();
    assert!(s.check_tree().unwrap().is_empty());
    s.create_person(&person("Petr", "28.4.195x", "1.5.1945"))
        .unwrap();
    assert_eq!(s.check_tree().unwrap().len(), 1);
}

#[test]
fn gedcom_keeps_range_and_original_text() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person("Jan", "28.4.19x5", "2x.4.1996"))
        .unwrap();
    for version in [GedcomVersion::V70, GedcomVersion::V551] {
        let opts = atavia_core::gedcom::export::GedcomExportOptions {
            version,
            ..Default::default()
        };
        let export = s.export_gedcom(&opts).unwrap();
        let text = &export.text;
        assert!(
            text.contains("DATE BET 28 APR 1905 AND 28 APR 1995"),
            "{text}"
        );
        assert!(text.contains("PHRASE 28.4.19x5"), "{text}");
        let mut t = Store::in_memory().unwrap();
        let file = atavia_core::gedcom::parse::parse(text.as_bytes());
        t.import_gedcom(&file, "zpět", MediaSource::None, &Default::default())
            .unwrap();
        let list = t.person_summaries().unwrap();
        assert_eq!(list[0].birth.as_deref(), Some("28.4.19x5"));
        assert_eq!(list[0].birth_sort, Some(19050428));
        assert_eq!(list[0].death.as_deref(), Some("2x.4.1996"));
    }
}

/// Soubor z dřívější verze, kde je takové datum uložené jen jako text.
#[test]
fn older_file_gets_the_range_on_open() {
    let dir = std::env::temp_dir().join(format!("atavia-unclear-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strom.atavia");
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person("Jan", "28.4.19xx", "za Rakouska"))
        .unwrap();
    s.save_as(&path).unwrap();
    drop(s);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "UPDATE event SET sort_key = NULL, date_json = '{\"Text\":\"' || date_text || '\"}'",
        )
        .unwrap();
    }
    let s = Store::open(&path).unwrap();
    let list = s.person_summaries().unwrap();
    assert_eq!(list[0].birth.as_deref(), Some("28.4.19xx"));
    assert_eq!(list[0].birth_sort, Some(19000428));
    assert_eq!(list[0].death.as_deref(), Some("za Rakouska"));
    drop(s);
    std::fs::remove_dir_all(&dir).ok();
}

/// Osoba narozená „19xx“ může žít, takže ji web nesmí brát jako dávno zemřelou.
#[test]
fn web_protects_a_person_who_may_be_living() {
    use atavia_core::web::{SiteOptions, generate, summary};
    let mut s = Store::in_memory().unwrap();
    let mut living = |given: &str, birth: &str| {
        let mut p = person(given, birth, "");
        p.living = true;
        s.create_person(&p).unwrap();
    };
    living("Eva", "28.4.19xx");
    living("Jan", "28.4.18xx");
    s.create_person(&person("Petr", "28.4.190x", "1.5.1945"))
        .unwrap();
    let options = SiteOptions {
        privacy: atavia_core::web::site::Profile::Public.privacy(),
        ..Default::default()
    };
    assert_eq!(summary(&s, &options).unwrap().living, 1);
    let site = generate(&s, &options).unwrap();
    let pages: String = site
        .files
        .iter()
        .filter(|f| f.path.ends_with(".html"))
        .map(|f| String::from_utf8_lossy(&f.data).into_owned())
        .collect();
    assert!(!pages.contains("28.4.19xx"));
    assert!(pages.contains("28.4.190x"));
    assert!(pages.contains("190x–1945"));
    assert!(pages.contains("36–45 let"));
}
