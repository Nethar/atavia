//! Podrobnosti v deníku změn: které údaje úprava změnila a jak.

use atavia_core::card::{CardNote, EventDetail};
use atavia_core::changelog::{
    ChangeDetail, ChangeItem,
    detail::{ITEM_LIMIT, PeopleCount},
};
use atavia_core::media::merge::MergeChoices;
use atavia_core::{
    AttributeData, EventData, Name, NameKind, PersonData, PersonId, Relative, RelativeSource, Sex,
    Store, UnionKind,
};

fn event(id: Option<i64>, kind: &str, date: &str, place: &str) -> EventData {
    EventData {
        id,
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        ..Default::default()
    }
}

fn person(given: &str, surname: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Podrobnosti poslední úpravy.
fn last(s: &Store) -> ChangeDetail {
    s.history_list()
        .done
        .last()
        .unwrap()
        .detail
        .clone()
        .unwrap()
}

/// „oblast druh pole: stará → nová“ po řádcích.
fn lines(d: &ChangeDetail) -> Vec<String> {
    let line = |i: &ChangeItem| {
        let what = [&i.what, &i.kind, &i.field]
            .into_iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        let value = |v: &Option<String>| v.clone().unwrap_or("-".into());
        format!("{what}: {} → {}", value(&i.old), value(&i.new))
    };
    d.items.iter().map(line).collect()
}

fn birth_id(s: &Store, id: PersonId) -> Option<i64> {
    s.person_card(id).unwrap().unwrap().events[0].id.into()
}

#[test]
fn only_changed_values_are_listed() {
    let mut s = Store::in_memory().unwrap();
    let mut jan = person("Jan", "Novák", Sex::Male);
    jan.events = vec![event(None, "birth", "1850", "Brno")];
    jan.attributes = vec![AttributeData {
        kind: "religion".into(),
        value: "katolické".into(),
    }];
    jan.notes = vec![CardNote {
        kind: "note".into(),
        text: "první".into(),
    }];
    let id = s.create_person(&jan).unwrap();
    assert_eq!(
        lines(&last(&s)),
        [
            "name primary given: - → Jan",
            "name primary surname: - → Novák",
            "person sex: - → M",
            "event birth date: - → 1850",
            "event birth place: - → Brno",
            "attribute religion: - → katolické",
            "note note: - → první",
        ]
    );
    // jiná osoba mezitím, aby se řádky jmen zapsaly pod novými čísly
    s.create_person(&person("Eva", "Malá", Sex::Female))
        .unwrap();

    jan.events[0] = EventData {
        id: birth_id(&s, id),
        date: "12.3.1851".into(),
        details: vec![EventDetail {
            kind: "midwife".into(),
            value: "Anna Bílá".into(),
            ..Default::default()
        }],
        ..jan.events[0].clone()
    };
    s.update_person(id, &jan).unwrap();
    let d = last(&s);
    assert_eq!(
        lines(&d),
        [
            "event birth date: 1850 → 12.3.1851",
            "detail birth midwife: - → Anna Bílá"
        ]
    );
    assert_eq!(
        (d.items[0].who.as_str(), d.items[0].person),
        ("Jan Novák", Some(id))
    );

    jan.events[0].place = "Praha".into();
    jan.names[0].given = "Josef".into();
    jan.notes.clear();
    s.update_person(id, &jan).unwrap();
    assert_eq!(
        lines(&last(&s)),
        [
            "name primary given: Jan → Josef",
            "event birth place: Brno → Praha",
            "note note: první → -"
        ]
    );
}

#[test]
fn links_between_people_are_named() {
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    let add = |s: &mut Store, to, how, p| s.add_relative(to, how, &RelativeSource::New(p)).unwrap();
    let eva = add(
        &mut s,
        jan,
        Relative::Partner,
        person("Eva", "Malá", Sex::Female),
    );
    assert!(
        lines(&last(&s)).contains(&"partner: - → Jan Novák".to_string()),
        "{:?}",
        last(&s)
    );
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    for given in ["Petr", "Pavel"] {
        add(
            &mut s,
            jan,
            Relative::Child {
                family: Some(family),
            },
            person(given, "Novák", Sex::Male),
        );
        let l = lines(&last(&s));
        assert!(
            l.contains(&"parents: - → Jan Novák, Eva Malá".to_string()),
            "{l:?}"
        );
        // starší sourozenec ani rodiče se nezměnili
        assert!(
            last(&s)
                .items
                .iter()
                .all(|i| i.who == format!("{given} Novák")),
            "{l:?}"
        );
    }
    // smazaná osoba: údaje i jméno zůstanou v podrobnostech
    s.delete_person(eva).unwrap();
    let d = last(&s);
    let l = lines(&d);
    assert!(
        l.contains(&"name primary given: Eva → -".to_string()),
        "{l:?}"
    );
    assert!(
        l.contains(&"parents: Jan Novák, Eva Malá → Jan Novák".to_string()),
        "{l:?}"
    );
    assert!(d.items.iter().any(|i| i.who == "Eva Malá"));
}

/// Podrobnosti se uloží do souboru a vrátí se i po Zpět a Znovu.
#[test]
fn detail_is_stored_in_the_file() {
    let dir = std::env::temp_dir().join(format!("atavia-detail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strom.atavia");
    let mut s = Store::open(&path).unwrap();
    let id = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    s.update_person(id, &person("Jan", "Dvořák", Sex::Male))
        .unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    drop(s);
    let s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert_eq!(
        lines(h.earlier[0].detail.as_ref().unwrap()),
        ["name primary surname: Novák → Dvořák"]
    );
    drop(s);

    // deník ze starší verze sloupec nemá, doplní se a číslo schématu zůstane
    let conn = rusqlite::Connection::open(&path).unwrap();
    let version = |c: &rusqlite::Connection| -> i64 {
        c.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    let before = version(&conn);
    conn.execute_batch("ALTER TABLE change_log DROP COLUMN detail")
        .unwrap();
    drop(conn);
    let s = Store::open(&path).unwrap();
    assert!(s.history_list().earlier.iter().all(|e| e.detail.is_none()));
    drop(s);
    assert_eq!(version(&rusqlite::Connection::open(&path).unwrap()), before);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn long_lists_are_cut() {
    let mut s = Store::in_memory().unwrap();
    let mut jan = person("Jan", "Novák", Sex::Male);
    let id = s.create_person(&jan).unwrap();
    jan.events = (0..80)
        .map(|i| event(None, "residence", &format!("{}", 1800 + i), ""))
        .collect();
    s.update_person(id, &jan).unwrap();
    let d = last(&s);
    assert_eq!((d.items.len(), d.more), (ITEM_LIMIT, 80 - ITEM_LIMIT));
}

/// Velké spojení rodokmenů se nevypisuje, ukáže ale, kolika osob se týkalo.
#[test]
fn large_changes_have_people_counts() {
    // Jan a Eva jsou svoji v obou rodokmenech, svatbu a nové příbuzné zná jen druhý
    let couple = |more: usize| {
        let mut s = Store::in_memory().unwrap();
        let jan = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
        let eva = RelativeSource::New(person("Eva", "Malá", Sex::Female));
        let eva = s.add_relative(jan, Relative::Partner, &eva).unwrap();
        let petr = s
            .create_person(&person("Petr", "Veselý", Sex::Male))
            .unwrap();
        if more > 0 {
            let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
            s.update_family(
                family,
                UnionKind::Married,
                &[event(None, "marriage", "5.5.1880", "Lhota")],
            )
            .unwrap();
        }
        for i in 0..more {
            let mut p = person(&format!("Osoba{i}"), "Nová", Sex::Female);
            p.events = vec![event(None, "birth", "1850", "Lhota")];
            s.create_person(&p).unwrap();
        }
        (s, [jan, eva, petr])
    };
    let (mut this, mine) = couple(0);
    let (other, theirs) = couple(900);
    let pairs = theirs.into_iter().zip(mine).collect();
    this.merge_from(&other, &pairs, &MergeChoices::new(), "Druhý")
        .unwrap();
    let d = last(&this);
    assert!(d.large && d.items.is_empty());
    let count = |added, changed, removed| PeopleCount {
        added,
        changed,
        removed,
    };
    assert_eq!(d.people, Some(count(900, 2, 0)));
}
