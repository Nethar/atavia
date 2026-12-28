//! Co přibylo: porovnání rodokmenu se starším stavem a výběr větví, kde se něco našlo.

use atavia_core::research::news::{Gain, NewsStatus, steps};
use atavia_core::research::{EvidenceState, News, Snapshot};
use atavia_core::safety::Backups;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, Name, PersonData, Relative, RelativeSource, Sex, Store, UnionKind};

fn person(given: &str, sex: Sex, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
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

fn cited(kind: &str, date: &str, source: i64) -> EventData {
    EventData {
        citations: Some(vec![Citation {
            source,
            page: "fol. 7".into(),
            ..Default::default()
        }]),
        ..event(kind, date)
    }
}

fn unsure(kind: &str, date: &str) -> EventData {
    EventData {
        unverified: true,
        ..event(kind, date)
    }
}

fn relative(s: &mut Store, of: i64, rel: Relative, data: PersonData) -> i64 {
    s.add_relative(of, rel, &RelativeSource::New(data)).unwrap()
}

/// Jan – Josef a Marie – (rodiče Josefa) Karel a Anna; Josef má bratra Petra.
struct Family {
    s: Store,
    source: i64,
    jan: i64,
    josef: i64,
    marie: i64,
    karel: i64,
    petr: i64,
}

fn family() -> Family {
    use Sex::{Female, Male};
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika".into(),
            ..Default::default()
        })
        .unwrap();
    let jan = s.create_person(&person("Jan", Male, vec![])).unwrap();
    let josef = relative(&mut s, jan, Relative::Parent, person("Josef", Male, vec![]));
    let marie = relative(
        &mut s,
        jan,
        Relative::Parent,
        person("Marie", Female, vec![]),
    );
    let karel = person("Karel", Male, vec![unsure("birth", "okolo 1850")]);
    let karel = relative(&mut s, josef, Relative::Parent, karel);
    relative(
        &mut s,
        josef,
        Relative::Parent,
        person("Anna", Female, vec![]),
    );
    let petr = relative(
        &mut s,
        josef,
        Relative::Sibling,
        person("Petr", Male, vec![]),
    );
    Family {
        s,
        source,
        jan,
        josef,
        marie,
        karel,
        petr,
    }
}

impl Family {
    fn snapshot(&self) -> Snapshot {
        Snapshot::new(&self.s, self.jan).unwrap()
    }
    fn since(&self, old: &Snapshot) -> News {
        self.s.news(old, &self.snapshot()).unwrap()
    }
}

fn names(news: &News) -> Vec<&str> {
    news.nodes.iter().map(|n| n.person.name.as_str()).collect()
}

#[test]
fn nothing_new_shows_only_the_person() {
    let mut f = family();
    let old = f.snapshot();
    // oprava jména ani poznámka nejsou novinka
    f.s.update_person(f.petr, &person("Petr Pavel", Sex::Male, vec![]))
        .unwrap();
    let news = f.since(&old);
    assert_eq!(news.summary, Default::default());
    assert_eq!(names(&news), ["Jan"]);
    assert!(news.others.is_empty());
}

#[test]
fn new_ancestor_brings_the_path_and_the_other_parent() {
    let mut f = family();
    let old = f.snapshot();
    let vaclav = person("Václav", Sex::Male, vec![cited("birth", "1820", f.source)]);
    let vaclav = relative(&mut f.s, f.karel, Relative::Parent, vaclav);
    relative(
        &mut f.s,
        f.petr,
        Relative::Child { family: None },
        person("Cyril", Sex::Male, vec![]),
    );
    let news = f.since(&old);
    // větev matky ani Karlova žena v obrázku nejsou
    assert_eq!(names(&news), ["Jan", "Josef", "Karel", "Václav"]);
    let top = &news.nodes[3];
    assert_eq!((top.person.id, top.child), (vaclav, Some(f.karel)));
    assert_eq!(top.status, NewsStatus::New);
    assert_eq!(top.birth.gain, Some(Gain::Record));
    assert_eq!(news.nodes[2].status, NewsStatus::Known);
    let s = news.summary;
    assert_eq!((s.ancestors, s.people, s.records, s.facts), (1, 2, 1, 0));
    assert_eq!(news.others.len(), 1);
    assert_eq!(news.others[0].person.name, "Cyril");

    // k nové matce patří i dřív známý otec
    let old = f.snapshot();
    relative(
        &mut f.s,
        f.karel,
        Relative::Parent,
        person("Eva", Sex::Female, vec![]),
    );
    assert_eq!(
        names(&f.since(&old)),
        ["Jan", "Josef", "Karel", "Václav", "Eva"]
    );
}

#[test]
fn record_found_for_a_known_ancestor() {
    let mut f = family();
    let old = f.snapshot();
    let karel = |events| person("Karel", Sex::Male, events);
    let gain = |f: &Family, old: &Snapshot| {
        let news = f.since(old);
        let node = news.nodes.iter().find(|n| n.person.id == f.karel).cloned();
        node.map(|n| (n.status, n.birth.gain))
    };
    // údaj přestal být neověřený
    f.s.update_person(f.karel, &karel(vec![event("birth", "1850")]))
        .unwrap();
    assert_eq!(
        gain(&f, &old),
        Some((NewsStatus::Known, Some(Gain::Verified)))
    );
    assert_eq!(f.since(&old).summary.facts, 1);
    // narození doložené (třeba z oddacího zápisu)
    let birth = cited("birth", "1850", f.source);
    f.s.update_person(f.karel, &karel(vec![birth.clone()]))
        .unwrap();
    assert_eq!(
        gain(&f, &old),
        Some((NewsStatus::Known, Some(Gain::Record)))
    );
    let old = f.snapshot();
    assert_eq!(gain(&f, &old), None);
    // k doloženému narození se našel i křest
    f.s.update_person(
        f.karel,
        &karel(vec![birth, cited("baptism", "3.2.1850", f.source)]),
    )
    .unwrap();
    assert_eq!(
        gain(&f, &old),
        Some((NewsStatus::Known, Some(Gain::Record)))
    );
    // dosud neznámé úmrtí
    let old = f.snapshot();
    f.s.update_person(f.marie, &{
        person("Marie", Sex::Female, vec![unsure("death", "1920")])
    })
    .unwrap();
    let news = f.since(&old);
    assert_eq!(names(&news), ["Jan", "Marie"]);
    assert_eq!(news.nodes[1].death.gain, Some(Gain::Filled));
    assert_eq!(news.nodes[1].death.fact.state, EvidenceState::Known);
}

#[test]
fn wedding_shows_both_parents() {
    let mut f = family();
    let old = f.snapshot();
    let union = f.s.person_card(f.josef).unwrap().unwrap().unions[0].family_id;
    let wedding = cited("marriage", "1900", f.source);
    f.s.update_family(union, UnionKind::Married, &[wedding])
        .unwrap();
    let news = f.since(&old);
    assert_eq!(names(&news), ["Jan", "Josef", "Marie"]);
    let shown: Vec<_> = news.unions.iter().map(|u| u.marriage.gain).collect();
    assert_eq!(shown[0], Some(Gain::Record));
    assert_eq!(news.summary.records, 1);
    assert!(news.others.is_empty());

    // svatba mimo předky je v seznamu jednou
    let old = f.snapshot();
    relative(
        &mut f.s,
        f.petr,
        Relative::Partner,
        person("Olga", Sex::Female, vec![]),
    );
    let old_with_olga = f.snapshot();
    let union = f.s.person_card(f.petr).unwrap().unwrap().unions[0].family_id;
    let wedding = event("marriage", "1905");
    f.s.update_family(union, UnionKind::Married, &[wedding])
        .unwrap();
    let news = f.since(&old_with_olga);
    assert_eq!(news.others.len(), 1);
    assert_eq!(news.others[0].marriage, Some(Gain::Filled));
    assert_eq!(f.since(&old).others.len(), 2);
}

#[test]
fn joined_branch_and_ancestor_by_two_ways() {
    let mut f = family();
    // Karel je i otcem Marie: přes ni a přes Josefa
    let old = f.snapshot();
    f.s.add_relative(
        f.marie,
        Relative::Parent,
        &RelativeSource::Existing(f.karel),
    )
    .unwrap();
    f.s.update_person(
        f.karel,
        &person("Karel", Sex::Male, vec![cited("birth", "1850", f.source)]),
    )
    .unwrap();
    let news = f.since(&old);
    let karel = news
        .nodes
        .iter()
        .find(|n| n.person.id == f.karel)
        .cloned()
        .unwrap();
    assert_eq!(karel.through, ["Josef", "Marie"]);
    assert_eq!(names(&news), ["Jan", "Josef", "Karel"]);

    // osoba, která v rodokmenu byla, se stala předkem
    let mut f = family();
    let loose =
        f.s.create_person(&person("Matěj", Sex::Male, vec![]))
            .unwrap();
    let old = f.snapshot();
    f.s.add_relative(f.marie, Relative::Parent, &RelativeSource::Existing(loose))
        .unwrap();
    let news = f.since(&old);
    assert_eq!(names(&news), ["Jan", "Marie", "Matěj"]);
    assert_eq!(news.nodes[2].status, NewsStatus::Joined);
    assert_eq!((news.summary.ancestors, news.summary.people), (1, 0));
}

#[test]
fn older_state_comes_from_backups_and_stays_untouched() {
    let dir = std::env::temp_dir().join(format!("atavia-news-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let tree = dir.join("Strom.atavia");
    let mut s = Store::open(&tree).unwrap();
    let add = |s: &mut Store, name: &str| s.create_person(&person(name, Sex::Male, vec![]));
    let backups = Backups::new(&dir.join("Zálohy"), &tree);
    assert!(backups.state_at("2020-01-08 00:00:00", None).is_none());

    // zálohy s 1, 2 a 3 osobami
    std::fs::create_dir_all(backups.dir()).unwrap();
    let file = |stamp: &str| backups.dir().join(format!("Strom {stamp}.atavia"));
    for (name, stamp) in [
        ("Jan", "2020-01-01 10-00-00"),
        ("Karel", "2020-01-03 10-00-00"),
        ("Petr", "2020-01-05 10-00-00"),
    ] {
        add(&mut s, name).unwrap();
        s.save_as(file(stamp)).unwrap();
    }
    let people = |cutoff: &str| {
        let (info, old) = backups.state_at(cutoff, None).unwrap();
        (info.created, old.person_count().unwrap())
    };
    let bytes = std::fs::read(file("2020-01-03 10-00-00")).unwrap();
    assert_eq!(
        people("2020-01-04 12:00:00"),
        ("2020-01-03 10:00:00".into(), 2)
    );
    assert_eq!(people("2020-01-05 10:00:00").1, 3);
    // tak stará záloha není, vezme se nejstarší
    assert_eq!(people("2019-12-01 00:00:00").1, 1);
    assert_eq!(
        std::fs::read(file("2020-01-03 10-00-00")).unwrap(),
        bytes,
        "záloha se nesmí změnit"
    );
    // poškozenou nahradí starší
    std::fs::write(file("2020-01-03 10-00-00"), b"konec").unwrap();
    assert_eq!(people("2020-01-04 12:00:00").1, 1);
    let files = std::fs::read_dir(backups.dir()).unwrap().count();
    assert_eq!(files, 3, "vedle záloh nesmí nic přibýt");

    // rodokmen s heslem má zálohy zašifrované
    s.set_password(Some(&tree), Some("tajné")).unwrap();
    add(&mut s, "Olga").unwrap();
    s.save_as(file("2020-01-07 10-00-00")).unwrap();
    let (_, old) = backups
        .state_at("2020-01-08 00:00:00", Some("tajné"))
        .unwrap();
    assert_eq!(old.person_count().unwrap(), 4);
    // bez hesla se vezme starší nezašifrovaná
    assert_eq!(people("2020-01-08 00:00:00").1, 3);
    drop(old);
    drop(s);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn only_backups_with_a_different_tree_are_offered() {
    let dir = std::env::temp_dir().join(format!("atavia-news-steps-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let mut s = Store::in_memory().unwrap();
    let backups = Backups::new(&dir, &dir.join("Strom.atavia"));
    std::fs::create_dir_all(backups.dir()).unwrap();
    let save = |s: &mut Store, day: u32| {
        let file = format!("Strom 2020-01-0{day} 10-00-00.atavia");
        s.save_as(backups.dir().join(file)).unwrap();
    };
    let offered = |s: &Store, root| -> Vec<String> {
        let list = steps(
            &Snapshot::new(s, root).unwrap(),
            root,
            &backups.list(),
            None,
        );
        list.iter().map(|x| x[8..10].to_string()).collect()
    };
    let jan = s.create_person(&person("Jan", Sex::Male, vec![])).unwrap();
    save(&mut s, 1);
    save(&mut s, 2);
    assert!(offered(&s, jan).is_empty(), "nic nepřibylo");
    s.create_person(&person("Cizí", Sex::Male, vec![])).unwrap();
    save(&mut s, 3);
    assert_eq!(offered(&s, jan), ["02"], "bez předků rozhodují ostatní");

    let karel = relative(
        &mut s,
        jan,
        Relative::Parent,
        person("Karel", Sex::Male, vec![]),
    );
    save(&mut s, 4);
    // cizí člověk strom předků nemění, proto jen nejnovější ze stejných
    assert_eq!(offered(&s, jan), ["03"]);
    s.update_person(
        karel,
        &person("Karel", Sex::Male, vec![event("birth", "1850")]),
    )
    .unwrap();
    std::fs::write(
        backups.dir().join("Strom 2020-01-05 10-00-00.atavia"),
        b"konec",
    )
    .unwrap();
    assert_eq!(offered(&s, jan), ["03", "04"]);
    std::fs::remove_dir_all(&dir).ok();
}
