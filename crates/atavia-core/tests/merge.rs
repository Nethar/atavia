//! Spojování dvou rodokmenů na syntetických datech.

use std::collections::BTreeMap;

use atavia_core::media::NewMedia;
use atavia_core::media::merge::{MatchOptions, MergeChoices, load_other};
use atavia_core::{EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store};

fn person(given: &str, surname: &str, sex: Sex, birth: &str, place: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: false,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: if birth.is_empty() {
            vec![]
        } else {
            vec![EventData {
                kind: "birth".into(),
                date: birth.into(),
                place: place.into(),
                ..Default::default()
            }]
        },
        ..Default::default()
    }
}

fn event(kind: &str, date: &str, place: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        ..Default::default()
    }
}

struct Ids {
    jan: i64,
    marie: i64,
    petr: i64,
}

fn photo(name: &str, content: &[u8]) -> NewMedia {
    // každé volání vlastní složka: testy běží souběžně a přepis téhož souboru
    // by jinému testu podstrčil rozepsaný (prázdný) obsah
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("atavia-merge-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    NewMedia {
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    }
}

/// Tento rodokmen: Jan, Marie a syn Petr.
fn this_tree() -> (Store, Ids) {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, "12.3.1890", "Brno"))
        .unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1895", "")),
        )
        .unwrap();
    let fam = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    let petr = s
        .add_relative(
            jan,
            Relative::Child { family: Some(fam) },
            &RelativeSource::New(person("Petr", "Novák", Sex::Male, "", "")),
        )
        .unwrap();
    s.add_media(Some(jan), &[photo("svatba.jpg", b"SVATBA")])
        .unwrap();
    s.create_person(&person("Josef", "Novák", Sex::Male, "", ""))
        .unwrap();
    (s, Ids { jan, marie, petr })
}

/// Druhý rodokmen: tytéž osoby s jinými a dalšími údaji, nové děti a partnerka.
fn other_tree() -> Store {
    let mut s = Store::in_memory().unwrap();
    let mut jan_data = person("Jan", "Novák", Sex::Male, "12.3.1890", "Brno-město");
    jan_data.events.push(event("death", "1960", "Praha"));
    jan_data.events.push(event("occupation", "", "kovář"));
    let jan = s.create_person(&jan_data).unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1895", "Jihlava")),
        )
        .unwrap();
    let fam = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    let petr = s
        .add_relative(
            jan,
            Relative::Child { family: Some(fam) },
            &RelativeSource::New(person("Petr", "Novák", Sex::Male, "1920", "")),
        )
        .unwrap();
    s.add_relative(
        marie,
        Relative::Child { family: Some(fam) },
        &RelativeSource::New(person("Anna", "Nováková", Sex::Female, "1925", "")),
    )
    .unwrap();
    s.add_relative(
        petr,
        Relative::Partner,
        &RelativeSource::New(person("Eva", "Svobodová", Sex::Female, "1922", "")),
    )
    .unwrap();
    s.create_person(&person("Karel", "Dvořák", Sex::Male, "1900", ""))
        .unwrap();
    // dva Josefové bez data: nejednoznačné, nespojí se samo
    s.create_person(&person("Josef", "Novák", Sex::Male, "", ""))
        .unwrap();
    s.create_person(&person("Josef", "Novák", Sex::Male, "", ""))
        .unwrap();
    s.add_media(
        Some(jan),
        &[
            photo("svatba-kopie.jpg", b"SVATBA"),
            photo("dum.jpg", b"DUM"),
        ],
    )
    .unwrap();
    s
}

#[test]
fn proposes_matches_merges_and_undoes() {
    let (mut this, ids) = this_tree();
    let other = other_tree();

    let proposal = this
        .merge_proposal(&other, MatchOptions::default())
        .unwrap();
    let find = |name: &str| {
        proposal
            .persons
            .iter()
            .filter(|p| p.name == name)
            .collect::<Vec<_>>()
    };
    assert_eq!(find("Jan Novák")[0].matched, Some(ids.jan));
    assert_eq!(find("Jan Novák")[0].reason, "stejné jméno a datum narození");
    assert_eq!(find("Marie Nováková")[0].matched, Some(ids.marie));
    assert_eq!(
        find("Petr Novák")[0].matched,
        Some(ids.petr),
        "dítě shodných rodičů"
    );
    assert_eq!(find("Anna Nováková")[0].matched, None);
    assert_eq!(find("Eva Svobodová")[0].matched, None);
    assert!(
        find("Josef Novák").iter().all(|p| p.matched.is_none()),
        "nejednoznačná shoda"
    );

    let pairs: BTreeMap<i64, i64> = proposal
        .persons
        .iter()
        .filter_map(|p| p.matched.map(|m| (p.id, m)))
        .collect();
    let conflicts = this.merge_conflicts(&other, &pairs).unwrap();
    let labels: Vec<_> = conflicts
        .iter()
        .map(|c| (c.subject.as_str(), c.label.as_str()))
        .collect();
    assert!(
        labels.contains(&("Jan Novák", "Místo narození")),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l.1 == "Datum úmrtí"),
        "chybějící údaj se doplní sám"
    );
    assert_eq!(conflicts.len(), 1, "{labels:?}");
    let place = &conflicts[0];
    assert_eq!(
        (place.this_value.as_str(), place.other_value.as_str()),
        ("Brno", "Brno-město")
    );

    let mut choices = MergeChoices::new();
    choices.insert(place.key.clone(), true.into());
    let report = this.merge_from(&other, &pairs, &choices, "Druhý").unwrap();
    assert_eq!(report.merged_persons, 3);
    assert_eq!(report.added_persons, 5, "Anna, Eva, Karel a dva Josefové");
    assert_eq!(report.merged_families, 1);
    assert_eq!(report.added_families, 1, "Petr a Eva");
    assert_eq!(report.same_media, 1, "stejná fotka se nevloží dvakrát");
    assert_eq!(report.added_media, 1);
    assert_eq!(
        this.history_state().undo.as_deref(),
        Some("spojení s rodokmenem Druhý")
    );

    let jan = Store::person_card(&this, ids.jan).unwrap().unwrap();
    let birth = jan.events.iter().find(|e| e.kind == "birth").unwrap();
    assert_eq!(birth.place, "Brno-město");
    assert!(
        jan.events
            .iter()
            .any(|e| e.kind == "death" && e.date == "1960")
    );
    assert!(jan.events.iter().any(|e| e.kind == "occupation"));
    assert_eq!(jan.unions.len(), 1, "svazek se nezdvojí");
    let children: Vec<_> = jan.unions[0]
        .children
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(children, vec!["Petr Novák", "Anna Nováková"]);
    assert_eq!(this.person_media(ids.jan).unwrap().len(), 2);
    let petr = Store::person_card(&this, ids.petr).unwrap().unwrap();
    assert_eq!(
        petr.unions[0].partner.as_ref().unwrap().name,
        "Eva Svobodová"
    );
    assert!(
        petr.events
            .iter()
            .any(|e| e.kind == "birth" && e.date == "1920")
    );
    assert_eq!(this.stats().unwrap().people, 9);

    // celé spojení jde vrátit jedním krokem
    this.undo().unwrap();
    assert_eq!(this.stats().unwrap().people, 4);
    let jan = Store::person_card(&this, ids.jan).unwrap().unwrap();
    assert_eq!(
        jan.events.iter().find(|e| e.kind == "birth").unwrap().place,
        "Brno"
    );
    assert_eq!(this.all_media().unwrap().len(), 1);
    this.redo().unwrap();
    assert_eq!(this.stats().unwrap().people, 9);
}

#[test]
fn manual_pairs_and_parent_conflict() {
    let (mut this, ids) = this_tree();
    // Druhý rodokmen má Petra s jinými rodiči.
    let mut other = Store::in_memory().unwrap();
    let petr = other
        .create_person(&person("Petr", "Novák", Sex::Male, "1920", ""))
        .unwrap();
    other
        .add_relative(
            petr,
            Relative::Parent,
            &RelativeSource::New(person("Karel", "Novák", Sex::Male, "1885", "")),
        )
        .unwrap();
    // ruční označení shodné osoby
    let pairs: BTreeMap<i64, i64> = [(petr, ids.petr)].into();
    let conflicts = this.merge_conflicts(&other, &pairs).unwrap();
    let parents = conflicts.iter().find(|c| c.label == "Rodiče").unwrap();
    assert_eq!(parents.this_value, "Jan Novák a Marie Nováková");
    assert_eq!(parents.other_value, "Karel Novák");

    // výchozí volba: Petr zůstane u svých rodičů, Karel přibude bez dítěte
    let mut a = this_tree().0;
    a.merge_from(&other, &pairs, &MergeChoices::new(), "x")
        .unwrap();
    let card = Store::person_card(&a, ids.petr).unwrap().unwrap();
    assert_eq!(card.parents.len(), 1);
    assert_eq!(card.parents[0].father.as_ref().unwrap().name, "Jan Novák");

    // volba druhého rodokmenu: Petr přejde ke Karlovi
    let mut choices = MergeChoices::new();
    choices.insert(parents.key.clone(), true.into());
    this.merge_from(&other, &pairs, &choices, "x").unwrap();
    let card = Store::person_card(&this, ids.petr).unwrap().unwrap();
    assert_eq!(card.parents.len(), 1);
    assert_eq!(card.parents[0].father.as_ref().unwrap().name, "Karel Novák");
    // Jan a Marie zůstali partnery bez dětí
    assert_eq!(
        Store::person_card(&this, ids.jan)
            .unwrap()
            .unwrap()
            .unions
            .len(),
        1
    );
}

#[test]
fn same_ident_option_and_identifier_clash() {
    let (this, ids) = this_tree();
    let mut other = Store::in_memory().unwrap();
    let a = other
        .create_person(&person("Honza", "Novák", Sex::Male, "", ""))
        .unwrap();
    other.set_identifier(a, &ids.jan.to_string()).unwrap();
    let p = this
        .merge_proposal(&other, MatchOptions::default())
        .unwrap();
    assert_eq!(p.persons[0].matched, None);
    let p = this
        .merge_proposal(&other, MatchOptions { same_ident: true })
        .unwrap();
    assert_eq!(p.persons[0].matched, Some(ids.jan));
    assert_eq!(p.persons[0].reason, "stejné ID");

    // bez spojení dostane nová osoba jiné, volné ID
    let mut this = this;
    this.merge_from(&other, &BTreeMap::new(), &MergeChoices::new(), "x")
        .unwrap();
    let idents: Vec<String> = this
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| p.ident)
        .collect();
    let mut unique = idents.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), idents.len(), "{idents:?}");
}

#[test]
fn other_atavia_file_is_not_modified() {
    let dir = std::env::temp_dir().join(format!("atavia-merge-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("druhy.atavia");
    let _ = std::fs::remove_file(&path);
    {
        let mut s = Store::open(&path).unwrap();
        s.create_person(&person("Karel", "Dvořák", Sex::Male, "1900", ""))
            .unwrap();
    }
    let before = std::fs::read(&path).unwrap();
    {
        let other = load_other(&path, None, false).unwrap();
        let (mut this, _) = this_tree();
        this.merge_from(
            &other.store,
            &BTreeMap::new(),
            &MergeChoices::new(),
            "druhy",
        )
        .unwrap();
        assert_eq!(this.stats().unwrap().people, 5);
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Údaje míst druhého rodokmenu doplní stejnojmenná místa, ale nic nepřepíšou.
#[test]
fn place_details_are_added_not_overwritten() {
    use atavia_core::places::{PlaceData, PlaceName};
    let mut this = Store::in_memory().unwrap();
    this.create_person(&person("Jan", "Novák", Sex::Male, "1900", "Brno"))
        .unwrap();
    this.create_person(&person("Eva", "Nová", Sex::Female, "1901", "Tábor"))
        .unwrap();
    let id = |s: &Store, n: &str| {
        s.places_overview()
            .unwrap()
            .into_iter()
            .find(|p| p.data.name == n)
            .unwrap()
    };
    // tady má Tábor vlastní souřadnice
    let mut tabor = id(&this, "Tábor").data;
    tabor.lat = Some(1.0);
    tabor.lon = Some(2.0);
    this.update_place(id(&this, "Tábor").id, &tabor).unwrap();

    let mut other = Store::in_memory().unwrap();
    other
        .create_person(&person("Karel", "Dvořák", Sex::Male, "1920", "Brno"))
        .unwrap();
    other
        .create_person(&person("Pavel", "Dvořák", Sex::Male, "1921", "Tábor"))
        .unwrap();
    let morava = other
        .add_place(&PlaceData {
            name: "Morava".into(),
            kind: "region".into(),
            ..Default::default()
        })
        .unwrap();
    let mut brno = id(&other, "Brno").data;
    brno.kind = "town".into();
    brno.lat = Some(49.195);
    brno.lon = Some(16.6068);
    brno.parent = Some(morava);
    brno.names.push(PlaceName {
        name: "Brünn".into(),
        lang: "de".into(),
        ..Default::default()
    });
    other.update_place(id(&other, "Brno").id, &brno).unwrap();
    let mut t = id(&other, "Tábor").data;
    t.lat = Some(49.41);
    t.lon = Some(14.67);
    other.update_place(id(&other, "Tábor").id, &t).unwrap();
    // místo, které se do tohoto rodokmenu nepřenáší
    other
        .add_place(&PlaceData {
            name: "Jinde".into(),
            lat: Some(5.0),
            lon: Some(5.0),
            ..Default::default()
        })
        .unwrap();

    this.merge_from(&other, &BTreeMap::new(), &MergeChoices::new(), "x")
        .unwrap();
    let info = id(&this, "Brno");
    assert_eq!(
        (info.data.lat, info.data.lon),
        (Some(49.195), Some(16.6068))
    );
    assert_eq!(info.data.kind, "town");
    assert_eq!(info.data.names[0].name, "Brünn");
    assert_eq!(info.parents, ["Morava"]);
    assert_eq!(id(&this, "Morava").data.kind, "region");
    // vlastní souřadnice zůstaly
    assert_eq!(id(&this, "Tábor").data.lat, Some(1.0));
    assert!(
        this.places_overview()
            .unwrap()
            .iter()
            .all(|p| p.data.name != "Jinde")
    );
    // celé spojení jde vrátit
    this.undo().unwrap();
    assert_eq!(id(&this, "Brno").data.lat, None);
}

#[test]
fn two_wives_from_another_atavia_file_do_not_share_one_union() {
    let vit = || person("Vít", "Vdovec", Sex::Male, "1750", "");
    let dora = || person("Dora", "Vdovcová", Sex::Female, "1799", "");
    let mut this = Store::in_memory().unwrap();
    let father = this.create_person(&vit()).unwrap();
    this.add_relative(
        father,
        Relative::Child { family: None },
        &RelativeSource::New(dora()),
    )
    .unwrap();
    let family = this.person_card(father).unwrap().unwrap().unions[0].family_id;
    this.update_family(family, atavia_core::UnionKind::Partners, &[])
        .unwrap();

    let mut other = Store::in_memory().unwrap();
    let man = other.create_person(&vit()).unwrap();
    for (name, date) in [("Alena", "1777"), ("Běta", "1796")] {
        let wife = other
            .add_relative(
                man,
                Relative::Partner,
                &RelativeSource::New(person(name, "Nová", Sex::Female, "", "")),
            )
            .unwrap();
        let family = other.person_card(wife).unwrap().unwrap().unions[0].family_id;
        other
            .update_family(
                family,
                atavia_core::UnionKind::Married,
                &[event("marriage", date, "")],
            )
            .unwrap();
        if name == "Běta" {
            other
                .add_relative(
                    man,
                    Relative::Child {
                        family: Some(family),
                    },
                    &RelativeSource::New(dora()),
                )
                .unwrap();
        }
    }
    let dir = std::env::temp_dir().join(format!("atavia-dve-manzelky-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("druhy.atavia");
    other.save_as(&path).unwrap();
    let loaded = load_other(&path, None, false).unwrap();

    let pairs: BTreeMap<i64, i64> = this
        .merge_proposal(&loaded.store, MatchOptions::default())
        .unwrap()
        .persons
        .iter()
        .filter_map(|p| Some((p.id, p.matched?)))
        .collect();
    assert_eq!(pairs.len(), 2);
    let conflicts = this.merge_conflicts(&loaded.store, &pairs).unwrap();
    assert_eq!(conflicts.len(), 1, "jen druh svazku: {conflicts:?}");
    this.merge_from(&loaded.store, &pairs, &MergeChoices::new(), "druhy")
        .unwrap();
    let mut unions: Vec<_> = this
        .person_card(father)
        .unwrap()
        .unwrap()
        .unions
        .iter()
        .map(|u| (u.partner.as_ref().unwrap().given.clone(), u.children.len()))
        .collect();
    unions.sort();
    assert_eq!(unions, [("Alena".to_string(), 0), ("Běta".to_string(), 1)]);
    let _ = std::fs::remove_dir_all(&dir);
}
