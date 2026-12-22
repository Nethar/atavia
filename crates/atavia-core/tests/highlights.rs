//! Kalendář roku, žebříčky a krajní místa: v programu i na webu, na vymyšlené rodině.

use atavia_core::calendar::highlights::{ExtremePlace, Side};
use atavia_core::calendar::{Highlights, Ymd};
use atavia_core::places::PlaceData;
use atavia_core::web::site::{Field, FieldRule, Hide, Profile};
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{
    EventData, Name, NameKind, PersonData, PersonId, Relative, RelativeSource, Sex, Store,
};

fn event(kind: &str, date: &str, place: &str, description: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        description: description.into(),
        ..Default::default()
    }
}

fn person(given: &str, sex: Sex, living: bool, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
        living,
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn highlights(s: &Store) -> Highlights {
    let today = Ymd::new(2026, 12, 21).unwrap();
    s.tree_statistics(today).unwrap().highlights
}

/// Doplní místu z událostí druh, souřadnice a nadřazené místo.
fn set_place(
    s: &mut Store,
    name: &str,
    kind: &str,
    at: Option<(f64, f64)>,
    parent: Option<i64>,
) -> i64 {
    let data = PlaceData {
        name: name.into(),
        kind: kind.into(),
        lat: at.map(|a| a.0),
        lon: at.map(|a| a.1),
        parent,
        ..Default::default()
    };
    let known = s.places_overview().unwrap();
    match known.iter().find(|p| p.data.name == name) {
        Some(p) => {
            s.update_place(p.id, &data).unwrap();
            p.id
        }
        None => s.add_place(&data).unwrap(),
    }
}

struct Tree {
    store: Store,
    father: PersonId,
}

/// Otec s matkou, tři děti; nejmladší dcera žije.
fn tree() -> Tree {
    let mut s = Store::in_memory().unwrap();
    let father = s
        .create_person(&person(
            "Jan",
            Sex::Male,
            false,
            vec![
                // bez data narození: počítá se křest
                event("birth", "", "Severní Samota 5", ""),
                event("baptism", "9.4.1855", "", ""),
                event("death", "1.2.1920", "Jižní Lhotka", ""),
                event("burial", "4.2.1920", "", ""),
                event("occupation", "1880", "", "rolník"),
                event("occupation", "1890", "", "Rolník"),
            ],
        ))
        .unwrap();
    let child = |s: &mut Store, data: PersonData| {
        // všechny děti do jedné rodiny
        let unions = s.person_card(father).unwrap().unwrap().unions;
        let family = unions.first().map(|u| u.family_id);
        s.add_relative(
            father,
            Relative::Child { family },
            &RelativeSource::New(data),
        )
        .unwrap()
    };
    child(
        &mut s,
        person(
            "Jan",
            Sex::Male,
            false,
            vec![
                // jen rok narození: křest se nepočítá, den narození není známý
                event("birth", "1880", "Česká Země", ""),
                event("baptism", "9.4.1880", "", ""),
                // bez úmrtí: počítá se pohřeb
                event("burial", "29.2.1940", "Východní Ves", ""),
                event("occupation", "", "", "rolník"),
            ],
        ),
    );
    child(
        &mut s,
        person(
            "Eva",
            Sex::Female,
            false,
            vec![event("birth", "asi 9.4.1882", "Bez Souřadnic", "")],
        ),
    );
    child(
        &mut s,
        person(
            "Žofie",
            Sex::Female,
            true,
            vec![event("birth", "9.4.1990", "Tajná Západní", "")],
        ),
    );
    s.add_relative(
        father,
        Relative::Parent,
        &RelativeSource::New(person("Jan", Sex::Male, false, vec![])),
    )
    .unwrap();
    // samota bez vlastních souřadnic leží v obci, která je má, a ta v okrese a kraji
    let region = set_place(&mut s, "Horní kraj", "region", Some((60.0, 1.0)), None);
    let district = set_place(&mut s, "okres Vzorov", "district", None, Some(region));
    let north = set_place(
        &mut s,
        "Severní Obec",
        "village",
        Some((50.9, 15.0)),
        Some(district),
    );
    set_place(&mut s, "Severní Samota 5", "address", None, Some(north));
    set_place(&mut s, "Jižní Lhotka", "village", Some((48.6, 14.5)), None);
    set_place(&mut s, "Východní Ves", "village", Some((49.5, 18.7)), None);
    set_place(&mut s, "Tajná Západní", "village", Some((50.1, 12.2)), None);
    // střed země není místo: jinak by byl nejsevernější
    set_place(&mut s, "Česká Země", "country", Some((70.0, 16.0)), None);
    Tree { store: s, father }
}

fn side(h: &Highlights, side: Side) -> &ExtremePlace {
    h.extremes.iter().find(|e| e.side == side).unwrap()
}

#[test]
fn calendar_uses_baptism_and_burial() {
    let t = tree();
    let h = highlights(&t.store);
    // 9. 4.: křest otce a narození nejmladší dcery; „asi“ a samotný rok ne
    assert_eq!(h.births.total, 2);
    let day = h.births.day(4, 9).unwrap();
    assert_eq!(day.count, 2);
    assert_eq!(day.level, 2);
    let years: Vec<i32> = day.entries.iter().map(|e| e.year).collect();
    assert_eq!(years, [1855, 1990]);
    assert_eq!(day.entries[0].persons[0].id, t.father);
    assert_eq!(h.births.months[3], 2);
    assert_eq!(h.births.month_days[8], 2);
    // úmrtí má přednost před pohřbem, pohřeb 29. 2. zastoupí chybějící úmrtí
    assert_eq!(h.deaths.total, 2);
    assert!(h.deaths.day(2, 1).is_some() && h.deaths.day(2, 4).is_none());
    assert_eq!(h.deaths.day(2, 29).unwrap().entries[0].year, 1940);
    assert_eq!(h.weddings.total, 0);
}

#[test]
fn wedding_names_both_partners() {
    let mut s = Store::in_memory().unwrap();
    let man = s
        .create_person(&person("Petr", Sex::Male, false, vec![]))
        .unwrap();
    s.add_relative(
        man,
        Relative::Partner,
        &RelativeSource::New(person("Pavla", Sex::Female, false, vec![])),
    )
    .unwrap();
    let family = s.person_card(man).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        atavia_core::UnionKind::Married,
        &[event("marriage", "14.2.1901", "", "")],
    )
    .unwrap();
    let h = highlights(&s);
    let day = h.weddings.day(2, 14).unwrap();
    assert_eq!(day.entries.len(), 1);
    assert_eq!(day.entries[0].persons.len(), 2);
    assert!(h.extremes.is_empty());
}

#[test]
fn rankings() {
    let h = highlights(&tree().store);
    assert_eq!(
        (h.male_names[0].name.as_str(), h.male_names[0].count),
        ("Jan", 3)
    );
    // jména, která se neopakují, v žebříčku nejsou
    assert!(h.female_names.is_empty());
    // povolání zapsané u osoby dvakrát se počítá jednou
    assert_eq!(h.occupations.len(), 1);
    assert_eq!(
        (h.occupations[0].name.as_str(), h.occupations[0].count),
        ("rolník", 2)
    );
    assert_eq!(h.large_families.len(), 1);
    assert_eq!(h.large_families[0].children, 3);
}

#[test]
fn extreme_places() {
    let t = tree();
    let h = highlights(&t.store);
    let north = side(&h, Side::North);
    assert_eq!(north.place, "Severní Obec");
    assert_eq!(north.area, ["okres Vzorov", "Horní kraj"]);
    assert_eq!(north.persons[0].id, t.father);
    assert_eq!(side(&h, Side::South).place, "Jižní Lhotka");
    assert_eq!(side(&h, Side::East).place, "Východní Ves");
    assert_eq!(side(&h, Side::West).place, "Tajná Západní");
}

#[test]
fn area_from_the_list_of_towns() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person(
        "Petr",
        Sex::Male,
        false,
        vec![
            event("birth", "", "Telč", ""),
            event("death", "", "Husova 5, Brno", ""),
        ],
    ))
    .unwrap();
    set_place(&mut s, "Telč", "town", Some((49.184, 15.453)), None);
    set_place(
        &mut s,
        "Husova 5, Brno",
        "address",
        Some((49.192, 16.605)),
        None,
    );
    let h = highlights(&s);
    let west = side(&h, Side::West);
    assert_eq!(west.place, "Telč");
    assert!(west.area[0].starts_with("okres "), "{:?}", west.area);
    assert!(west.area[1].contains("Vysočina"), "{:?}", west.area);
    let east = side(&h, Side::East);
    assert!(
        east.area.iter().any(|a| a.contains("Jihomoravský")),
        "{:?}",
        east.area
    );
}

#[test]
fn web_page_follows_privacy() {
    let t = tree();
    let page = |options: &SiteOptions| {
        let site = generate(&t.store, options).unwrap();
        let f = site
            .files
            .iter()
            .find(|f| f.path == "statistika.html")
            .unwrap();
        String::from_utf8(f.data.clone()).unwrap()
    };
    let open = page(&SiteOptions::default());
    assert!(open.contains("Kalendář roku"));
    assert!(open.contains("Tajná Západní"));
    assert!(open.contains("(1990)"));
    assert!(open.contains("Nejsevernější"));
    assert!(open.contains("Vyplněn 1 den z 366"));

    let public = page(&SiteOptions {
        privacy: Profile::Public.privacy(),
        ..Default::default()
    });
    assert!(public.contains("(1855)"));
    assert!(!public.contains("(1990)"));
    assert!(!public.contains("Tajná Západní"));
    // nejzápadnější místo se vybere z toho, co na web smí
    assert!(public.contains("Nejzápadnější"));
}

#[test]
fn single_file_keeps_the_calendar() {
    let t = tree();
    let options = SiteOptions::default();
    let site = generate(&t.store, &options).unwrap();
    let html = String::from_utf8(site.to_single_html(&options)).unwrap();
    assert!(html.contains(r#"<table class="year">"#));
    assert!(html.contains(&format!(r##"href="#osoba-{}""##, t.father)));
}

#[test]
fn empty_tree() {
    let h = highlights(&Store::in_memory().unwrap());
    assert_eq!(h.births.total, 0);
    assert_eq!(h.births.months.len(), 12);
    assert!(h.extremes.is_empty() && h.male_names.is_empty());
}

#[test]
fn child_mortality_in_app_and_on_web() {
    let mut s = Store::in_memory().unwrap();
    let mut add = |given: &str, events: &[(&str, &str)]| {
        let events = events.iter().map(|(k, d)| event(k, d, "", "")).collect();
        s.create_person(&person(given, Sex::Female, false, events))
            .unwrap()
    };
    let infant = add("Anna", &[("birth", "5.3.1850"), ("death", "10.6.1850")]);
    let child = add("Berta", &[("birth", "1.1.1840"), ("death", "2.1.1849")]);
    add("Cecílie", &[("birth", "1.1.1840"), ("death", "1.1.1850")]);
    add("Dora", &[("birth", "1.1.1840"), ("death", "1.1.1910")]);
    // neúplná a přibližná data, křest a pohřeb se nepočítají
    add("Eva", &[("birth", "1850"), ("death", "1850")]);
    add(
        "Františka",
        &[("birth", "asi 1.1.1850"), ("death", "3.1.1850")],
    );
    add("Gita", &[("baptism", "1.1.1850"), ("burial", "3.1.1850")]);

    let m = highlights(&s).child_mortality;
    assert_eq!(m.total, 4);
    assert_eq!(m.infants.len(), 1);
    assert_eq!(m.infants[0].person.id, infant);
    assert_eq!(m.infants[0].age, "3 měsíce a 5 dní");
    assert_eq!(m.children.len(), 1);
    assert_eq!(m.children[0].person.id, child);

    let page = |options: &SiteOptions| {
        let site = generate(&s, options).unwrap();
        let file = site.files.iter().find(|f| f.path == "statistika.html");
        String::from_utf8(file.unwrap().data.clone()).unwrap()
    };
    let html = page(&SiteOptions::default());
    assert!(html.contains("Zemřelí do 1 roku: <strong>1</strong> (25 %)"));
    assert!(html.contains("Zemřelí od 1 do 10 let: <strong>1</strong> (25 %)"));
    let section = html.split("child-mortality").nth(1).unwrap();
    let section = section.split("</section>").next().unwrap();
    assert!(section.contains(&format!(r#"href="osoba-{infant}.html""#)));
    assert!(section.contains("3 měsíce a 5 dní"));
    assert!(!section.contains("Dora"));

    // skrytá data úmrtí a narození se na web nedostanou ani tudy
    let mut privacy = Profile::Public.privacy();
    privacy.rules.retain(|r| r.field != Field::Death);
    privacy.rules.push(FieldRule {
        field: Field::Death,
        hide: Hide::Always,
    });
    let html = page(&SiteOptions {
        privacy,
        ..Default::default()
    });
    assert!(!html.contains("child-mortality"));
}
