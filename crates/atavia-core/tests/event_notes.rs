//! Poznámka pod názvem povolání nebo vzdělání a víceřádkové poznámky událostí:
//! našeptávač, životopis a web. Smyšlená data.

use atavia_core::biography::BiographyOptions;
use atavia_core::edit::{EventData, PersonData};
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{Name, NameKind, Sex, Store};

fn event(kind: &str, date: &str, place: &str, description: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        description: description.into(),
        ..Default::default()
    }
}

fn person(s: &mut Store, given: &str, events: Vec<EventData>) -> i64 {
    s.create_person(&PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            kind: NameKind::Primary,
            given: given.into(),
            surname: "Zkušební".into(),
            prefix_title: String::new(),
            suffix_title: String::new(),
        }],
        events,
        ..Default::default()
    })
    .unwrap()
}

fn biography(s: &Store, id: i64) -> String {
    s.biography(id, &BiographyOptions::default())
        .unwrap()
        .unwrap()
        .paragraphs
        .join("\n")
}

#[test]
fn suggestions_offer_only_the_title() {
    let mut s = Store::in_memory().unwrap();
    person(
        &mut s,
        "Jan",
        vec![
            event("occupation", "", "", "kovář\nvyučen u otce"),
            event("occupation", "", "", "mlynář"),
            event("education", "", "", "gymnázium\nbez maturity"),
        ],
    );
    person(&mut s, "Petr", vec![event("occupation", "", "", "kovář")]);
    let d = s.suggestions().unwrap().descriptions;
    assert_eq!(d["occupation"], ["kovář", "mlynář"]);
    assert_eq!(d["education"], ["gymnázium"]);
}

#[test]
fn biography_keeps_note_out_of_occupation() {
    let mut s = Store::in_memory().unwrap();
    let one = person(
        &mut s,
        "Jan",
        vec![
            event(
                "occupation",
                "1890",
                "Lhota",
                "kovář\nvyučen u otce\nMistr od 1895.",
            ),
            event("residence", "", "Lhota", "č. p. 5\nchalupa po dědovi"),
            event(
                "emigration",
                "1900",
                "",
                "odplul z Hamburku\nvrátil se 1910",
            ),
        ],
    );
    let text = biography(&s, one);
    assert!(
        text.contains("Povoláním byl kovář. Vyučen u otce. Mistr od 1895."),
        "{text}"
    );
    assert!(
        text.contains("Lhota, č. p. 5. Chalupa po dědovi."),
        "{text}"
    );
    assert!(
        text.contains(". Odplul z Hamburku. Vrátil se 1910."),
        "{text}"
    );

    let two = person(
        &mut s,
        "Petr",
        vec![
            event("occupation", "", "", "kovář"),
            event("occupation", "", "", "mlynář\nnajatý mlýn"),
        ],
    );
    let text = biography(&s, two);
    assert!(
        text.contains("Povoláním byl kovář a mlynář. Mlynář: Najatý mlýn."),
        "{text}"
    );
}

#[test]
fn web_keeps_lines_of_notes() {
    let mut s = Store::in_memory().unwrap();
    let id = person(
        &mut s,
        "Jan",
        vec![
            event("birth", "1850", "Lhota", "dvojče\npředčasně <doma>"),
            event("baptism", "1850", "Lhota", "jeden řádek"),
            event("occupation", "1890", "Lhota", "kovář\nvyučen u otce\nmistr"),
            event("death", "1920", "Lhota", ""),
        ],
    );
    let site = generate(&s, &SiteOptions::default()).unwrap();
    let page = site
        .files
        .iter()
        .filter_map(|f| std::str::from_utf8(&f.data).ok().map(|t| (&f.path, t)))
        .find(|(path, _)| path.ends_with(&format!("{id}.html")) && path.contains("osob"))
        .unwrap()
        .1;
    assert!(
        page.contains("dvojče<br>předčasně &lt;doma&gt;</div>"),
        "{page}"
    );
    assert!(
        page.contains(r#"<div class="event-note">vyučen u otce<br>mistr</div>"#),
        "{page}"
    );
    assert!(
        page.contains("<td>jeden řádek, ") || page.contains(">jeden řádek, "),
        "{page}"
    );
}
