//! Web rodokmenu v jiném jazyce: na stránce Rody nezůstane český text.
//! Vlastní soubor, protože jazyk je společný pro celý proces.

use atavia_core::i18n::{Lang, set_language};
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{Name, NameKind, PersonData, Relative, Sex, Store};

fn person(given: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: given.into(),
            surname: "Testowski".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn lineages_page_is_translated() {
    set_language(Lang::Pl);
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Adam")).unwrap();
    s.add_relative(
        me,
        Relative::Child { family: None },
        &atavia_core::RelativeSource::New(person("Jan")),
    )
    .unwrap();
    let options = SiteOptions {
        main_person: Some(me),
        ..Default::default()
    };
    let files = generate(&s, &options).unwrap();
    let page = files.files.iter().find(|f| f.path == "rody.html").unwrap();
    let page = String::from_utf8(page.data.to_vec()).unwrap();
    for t in [
        "Według rodów",
        "Według pokoleń",
        "Rozwiń wszystko",
        "1. pokolenie",
        "1. pokolenie potomków",
    ] {
        assert!(page.contains(t), "{t} chybí: {page}");
    }
    // jméno hlavní osoby je v poznámce odkazem, ne zabezpečeným textem
    assert!(
        page.contains(r#"względem osoby <a class="person"#),
        "{page}"
    );
    assert!(!page.contains(['ě', 'ř', 'ů']), "zůstal český text: {page}");
}
