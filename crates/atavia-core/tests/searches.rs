//! „Kde už jsem hledal“: knihy prohledané u osoby bez výsledku a knihy, které zbývá projít.
//! Data jsou syntetická.

use atavia_core::card::CardNote;
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::{MergeChoices, MergePairs, load_other};
use atavia_core::research::EvidenceState;
use atavia_core::sources::{Citation, SearchState, SourceData, SourceSearch};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn person(given: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![EventData {
            kind: "birth".into(),
            date: "1790".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn book(s: &mut Store, title: &str) -> i64 {
    s.create_source(&SourceData {
        title: title.into(),
        ..Default::default()
    })
    .unwrap()
}

fn search(source: i64, extent: &str, state: SearchState) -> SourceSearch {
    SourceSearch {
        source,
        extent: extent.into(),
        state,
    }
}

/// Seznam osoby s názvy knih místo čísel.
fn listed(s: &Store, id: i64) -> Vec<(String, String, SearchState)> {
    let sources = s.sources().unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    card.searches
        .into_iter()
        .map(|x| {
            let book = sources.iter().find(|b| b.id == x.source).unwrap();
            (book.data.title.clone(), x.extent, x.state)
        })
        .collect()
}

/// Jan s jednou prohledanou knihou a jednou, kterou zbývá projít, a s vlastní poznámkou.
fn sample() -> (Store, i64, i64, i64) {
    let mut s = Store::in_memory().unwrap();
    let (a, b) = (
        book(&mut s, "Matrika N Lhota"),
        book(&mut s, "Matrika N Ves"),
    );
    let mut data = person("Jan");
    data.notes = vec![CardNote {
        kind: "note".into(),
        text: "Vlastní poznámka".into(),
    }];
    data.searches = Some(vec![
        search(a, " 1780–1800 ", SearchState::NotFound),
        search(b, "", SearchState::Todo),
    ]);
    let jan = s.create_person(&data).unwrap();
    (s, jan, a, b)
}

fn expected() -> Vec<(String, String, SearchState)> {
    vec![
        (
            "Matrika N Lhota".into(),
            "1780–1800".into(),
            SearchState::NotFound,
        ),
        ("Matrika N Ves".into(), String::new(), SearchState::Todo),
    ]
}

#[test]
fn saved_and_undone_and_not_a_source_of_the_person() {
    let (mut s, jan, a, _) = sample();
    assert_eq!(listed(&s, jan), expected());

    // kniha není pramenem osoby
    let gaps = s.tree_gaps(jan).unwrap().unwrap();
    assert_eq!(gaps.no_sources.len(), 1);
    assert_eq!((gaps.searches[&jan].done, gaps.searches[&jan].todo), (1, 1));
    let evidence = s.evidence(&[jan], &[]).unwrap();
    assert_eq!(evidence.people[0].birth.state, EvidenceState::Known);
    assert!(s.sources().unwrap().iter().all(|b| b.citations == 0));
    let uses = s.source_searches(a).unwrap();
    assert_eq!(uses.len(), 1);
    assert_eq!(
        (uses[0].person.id, uses[0].extent.as_str()),
        (jan, "1780–1800")
    );

    // uložení bez seznamu ho nemění, prázdný seznam ho smaže a Zpět vrátí
    s.update_person(jan, &person("Jan")).unwrap();
    assert_eq!(listed(&s, jan), expected());
    let empty = PersonData {
        searches: Some(Vec::new()),
        ..person("Jan")
    };
    s.update_person(jan, &empty).unwrap();
    assert!(listed(&s, jan).is_empty());
    assert!(s.tree_gaps(jan).unwrap().unwrap().searches.is_empty());
    s.undo().unwrap();
    assert_eq!(listed(&s, jan), expected());

    s.delete_source(a).unwrap();
    assert_eq!(listed(&s, jan), expected()[1..]);
    s.undo().unwrap();
    assert_eq!(listed(&s, jan), expected());
}

#[test]
fn merged_books_and_people_keep_one_entry() {
    let (mut s, jan, a, b) = sample();
    let mut other = person("Johann");
    other.searches = Some(vec![
        search(a, "1780–1800", SearchState::Todo),
        search(b, "", SearchState::NotFound),
        search(b, "1801", SearchState::Todo),
    ]);
    let other = s.create_person(&other).unwrap();
    s.merge_persons(jan, other, &Default::default()).unwrap();
    let mut merged = expected();
    merged[1].2 = SearchState::NotFound;
    merged.push(("Matrika N Ves".into(), "1801".into(), SearchState::Todo));
    let mut got = listed(&s, jan);
    got.sort_by(|x, y| (&x.0, &x.1).cmp(&(&y.0, &y.1)));
    assert_eq!(got, merged);

    // sloučení knih
    let c = book(&mut s, "Matrika N Ves (podruhé)");
    let mut data = person("Karel");
    data.searches = Some(vec![
        search(b, "", SearchState::Todo),
        search(c, "", SearchState::NotFound),
    ]);
    let karel = s.create_person(&data).unwrap();
    s.merge_sources(b, c).unwrap();
    assert_eq!(
        listed(&s, karel),
        [("Matrika N Ves".into(), String::new(), SearchState::NotFound)]
    );
}

fn file(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("atavia-hledani-{}-{name}", std::process::id()))
}

fn import(bytes: &[u8]) -> Store {
    let path = file("import.ged");
    std::fs::write(&path, bytes).unwrap();
    let s = gedcom::import_file(&path, &GedcomImportOptions::default())
        .unwrap()
        .0;
    std::fs::remove_file(path).ok();
    s
}

/// GEDCOM: jiné programy ukážou poznámku, Atavia načte seznam a nic nezdvojí.
#[test]
fn gedcom_round_trip_and_merge_back() {
    let (mut s, jan, _, _) = sample();
    let note = "1 NOTE Kde už jsem hledal:\n2 CONT Matrika N Lhota, 1780–1800: nenalezeno\n2 CONT Matrika N Ves: ještě projít\n";
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        assert!(
            export.text.replace("\r\n", "\n").contains(note),
            "{}",
            export.text
        );
        let back = import(&export.bytes());
        let id = back.person_ids().unwrap()[0];
        assert_eq!(listed(&back, id), expected());
        let card = back.person_card(id).unwrap().unwrap();
        let notes: Vec<_> = card.notes.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(notes, ["Vlastní poznámka"]);
        assert!(card.citations.is_empty());

        // načtení téhož souboru do otevřeného rodokmenu nic nezmění
        let path = file("spojit.ged");
        std::fs::write(&path, export.bytes()).unwrap();
        let other = load_other(&path, None, true).unwrap();
        std::fs::remove_file(&path).ok();
        let pairs = MergePairs::from([(other.store.person_ids().unwrap()[0], jan)]);
        let report = s
            .merge_from(&other.store, &pairs, &MergeChoices::new(), "x")
            .unwrap();
        assert!(!report.changed);
        assert_eq!(listed(&s, jan), expected());
    }

    // soubor z programu v jiném jazyce; poznámka, kterou někdo upravil, zůstane
    let text = s
        .export_gedcom(&GedcomExportOptions::default())
        .unwrap()
        .text;
    let english = text
        .replace("Kde už jsem hledal:", "Where I have searched:")
        .replace("nenalezeno", "not found")
        .replace("ještě projít", "still to search");
    let notes = |s: &Store| {
        s.person_card(s.person_ids().unwrap()[0])
            .unwrap()
            .unwrap()
            .notes[0]
            .text
            .clone()
    };
    assert_eq!(notes(&import(english.as_bytes())), "Vlastní poznámka");
    let edited = text.replace(": nenalezeno", ": nenalezeno, zkusit indexy");
    assert!(notes(&import(edited.as_bytes())).contains("zkusit indexy"));
}

#[test]
fn list_is_taken_over_from_another_tree() {
    let (other, theirs, _, _) = sample();
    let mut s = Store::in_memory().unwrap();
    let mine = s.create_person(&person("Jan")).unwrap();
    // jednou ke shodné osobě, podruhé jako nová osoba
    let pairs = MergePairs::from([(theirs, mine)]);
    s.merge_from(&other, &pairs, &MergeChoices::new(), "x")
        .unwrap();
    assert_eq!(listed(&s, mine), expected());
    s.merge_from(&other, &MergePairs::new(), &MergeChoices::new(), "x")
        .unwrap();
    let new = s.person_ids().unwrap().into_iter().find(|&p| p != mine);
    assert_eq!(listed(&s, new.unwrap()), expected());
    assert_eq!(s.sources().unwrap().len(), 2);
}

/// Tabulka verzi souboru nezvyšuje, takže ho otevře i starší program, a starší soubor se doplní.
#[test]
fn file_stays_readable_by_older_versions() {
    let path = file("strom.atavia");
    let (s, jan, _, _) = sample();
    s.save_as(&path).unwrap();
    drop(s);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, 7);
        conn.execute_batch("DROP TABLE source_search").unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert!(listed(&s, jan).is_empty());
    drop(s);
    std::fs::remove_file(path).ok();
}

/// Export bez pracovních údajů: seznam ani knihy, které jsou jen v něm, v souboru nejsou.
#[test]
fn gedcom_without_research() {
    let (mut s, _, a, _) = sample();
    // první kniha je zároveň pramenem jiné osoby, takže v souboru zůstane
    let mut other = person("Karel");
    other.events[0].unverified = true;
    other.events[0].verify_note = "jen podle tety".into();
    other.events[0].citations = Some(vec![Citation {
        source: a,
        ..Default::default()
    }]);
    s.create_person(&other).unwrap();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let mut options = GedcomExportOptions {
            version,
            ..Default::default()
        };
        let full = s.export_gedcom(&options).unwrap().text;
        for text in [
            "1 _SEARCH ",
            "Kde už jsem hledal",
            "jen podle tety",
            "N Ves",
        ] {
            assert!(full.contains(text), "{text}: {full}");
        }
        options.without_research = true;
        let text = s.export_gedcom(&options).unwrap().text;
        for gone in [
            "1 _SEARCH ",
            "Kde už jsem hledal",
            "jen podle tety",
            "N Ves",
        ] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        for kept in ["Vlastní poznámka", "2 _UNVERIFIED Y", "3 QUAY 1", "N Lhota"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
    }
}
