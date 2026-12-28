use super::*;
use crate::edit::{EventData, PersonData, Relative, RelativeSource};
use crate::model::{Name, NameKind, UnionKind};

fn person(
    sex: Sex,
    given: &str,
    surname: &str,
    living: bool,
    events: &[(&str, &str, &str)],
) -> PersonData {
    PersonData {
        sex: Some(sex),
        living,
        names: vec![Name {
            kind: NameKind::Primary,
            given: given.into(),
            surname: surname.into(),
            prefix_title: String::new(),
            suffix_title: String::new(),
        }],
        events: events
            .iter()
            .map(|(kind, date, place)| EventData {
                kind: (*kind).into(),
                date: (*date).into(),
                place: (*place).into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn today() -> Ymd {
    Ymd::new(2026, 12, 18).unwrap()
}

/// Jan (1898–1971, Telč → Brno) s rodiči a ženou Marií; dcera Věra (zemřelá)
/// a vnučka Anna (žijící).
fn family() -> (Store, PersonId, PersonId) {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person(
            Sex::Male,
            "Jan Karel",
            "Novák",
            false,
            &[("birth", "1898", "Telč"), ("death", "1971", "Brno")],
        ))
        .unwrap();
    s.add_relative(
        jan,
        Relative::Parent,
        &RelativeSource::New(person(
            Sex::Male,
            "Václav",
            "Novák",
            false,
            &[("birth", "1860", "Jihlava")],
        )),
    )
    .unwrap();
    s.add_relative(
        jan,
        Relative::Parent,
        &RelativeSource::New(person(
            Sex::Female,
            "Ludmila",
            "Horáková",
            false,
            &[("birth", "1865", "")],
        )),
    )
    .unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person(
                Sex::Female,
                "Marie",
                "Dvořáková",
                false,
                &[("birth", "1900", "")],
            )),
        )
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            date: "1921".into(),
            place: "Brno".into(),
            ..Default::default()
        }],
    )
    .unwrap();
    let vera = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person(
                Sex::Female,
                "Věra",
                "Nováková",
                false,
                &[("birth", "1925", "Brno"), ("death", "1990", "")],
            )),
        )
        .unwrap();
    let anna = s
        .add_relative(
            vera,
            Relative::Child { family: None },
            &RelativeSource::New(person(
                Sex::Female,
                "Anna Marie",
                "Svobodová",
                true,
                &[("birth", "1952", "Praha")],
            )),
        )
        .unwrap();
    for (name, lat, lon) in [
        ("Telč", 49.18, 15.45),
        ("Brno", 49.19, 16.61),
        ("Jihlava", 49.4, 15.59),
        ("Praha", 50.08, 14.42),
    ] {
        s.conn
            .execute(
                "UPDATE place SET lat = ?1, lon = ?2 WHERE name = ?3",
                rusqlite::params![lat, lon, name],
            )
            .unwrap();
    }
    let _ = marie;
    (s, jan, anna)
}

#[test]
fn ancestors_by_generation() {
    let (s, _, anna) = family();
    let d = s
        .video_data(anna, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    // Anna žije: jen křestní jméno, bez roku
    assert_eq!(d.person.name, "Anna");
    assert!(d.person.hidden);
    assert_eq!(d.person.birth, None);
    // matka Věra (otec chybí), pak Jan a Marie, pak Václav a Ludmila
    assert_eq!(d.ancestors.len(), 3);
    assert!(d.ancestors[0][0].is_none());
    assert_eq!(d.ancestors[0][1].as_ref().unwrap().name, "Věra Nováková");
    let g2: Vec<_> = d.ancestors[1]
        .iter()
        .map(|p| p.as_ref().map(|p| p.name.as_str()))
        .collect();
    assert_eq!(
        g2,
        [None, None, Some("Jan Karel Novák"), Some("Marie Dvořáková")]
    );
    assert_eq!(d.ancestors[2].len(), 8);
    assert_eq!(d.ancestors[2][4].as_ref().unwrap().birth, Some(1860));
    assert_eq!(d.ancestor_count, 5);
    // žijící osoba se nezobrazí v životě ani na mapě
    assert!(d.life.is_empty());
    assert!(d.journey.iter().all(|j| j.person != anna));
}

#[test]
fn living_modes() {
    let (s, jan, anna) = family();
    let hide = VideoOptions {
        living: LivingMode::Hide,
        ..Default::default()
    };
    let d = s.video_data(jan, &hide, today()).unwrap().unwrap();
    assert!(d.life.iter().all(|l| !l.text.contains("Anna")));
    let show = VideoOptions {
        living: LivingMode::Show,
        ..Default::default()
    };
    let d = s.video_data(anna, &show, today()).unwrap().unwrap();
    assert_eq!(d.person.name, "Anna Marie Svobodová");
    assert_eq!(d.person.birth, Some(1952));
    assert!(
        d.journey
            .iter()
            .any(|j| j.person == anna && j.place == "Praha")
    );
}

#[test]
fn life_of_person() {
    let (s, jan, _) = family();
    let d = s
        .video_data(jan, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    let years: Vec<_> = d.life.iter().map(|l| (l.year, l.kind.as_str())).collect();
    assert_eq!(
        years,
        [
            (1898, "birth"),
            (1921, "marriage"),
            (1925, "child"),
            (1971, "death")
        ]
    );
    assert!(d.life[1].detail.contains("Marie Dvořáková"));
    assert!(d.life[2].text.contains("Věra"));
}

#[test]
fn journey_follows_family() {
    let (s, _, anna) = family();
    let d = s
        .video_data(anna, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    let stops: Vec<_> = d
        .journey
        .iter()
        .map(|j| (j.year, j.place.as_str()))
        .collect();
    assert_eq!(
        stops,
        [
            (1860, "Jihlava"),
            (1898, "Telč"),
            (1921, "Brno"),
            (1925, "Brno"),
            (1971, "Brno")
        ]
    );
    // Jan v Telči přišel od otce z Jihlavy, svatba v Brně od jeho narození v Telči
    assert_eq!(d.journey[1].from, Some(0));
    assert_eq!(d.journey[2].from, Some(1));
    // Věra se narodila v Brně, kde už rodiče byli: bez oblouku
    assert_eq!(d.journey[3].from, None);
    assert_eq!(d.journey_missing, 0);
}

#[test]
fn journey_counts_places_without_coords() {
    let (s, _, anna) = family();
    s.conn
        .execute(
            "UPDATE place SET lat = NULL, lon = NULL WHERE name = 'Telč'",
            [],
        )
        .unwrap();
    let d = s
        .video_data(anna, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    assert_eq!(d.journey_missing, 1);
    assert!(d.journey.iter().all(|j| j.place != "Telč"));
}

#[test]
fn facts_of_tree() {
    let (s, jan, _) = family();
    let d = s
        .video_data(jan, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    let f = &d.facts;
    assert_eq!(f.people, 6);
    assert_eq!(f.generations, 4);
    assert_eq!(
        f.earliest.as_ref().map(|e| (e.name.as_str(), e.value)),
        Some(("Václav Novák", 1860))
    );
    assert_eq!(f.longest.as_ref().map(|e| e.value), Some(73));
    assert_eq!(f.surnames, 5);
}

#[test]
fn descendants_by_generation() {
    let (s, jan, _) = family();
    let father = s.person_card(jan).unwrap().unwrap().parents[0]
        .father
        .clone()
        .unwrap()
        .id;
    let opts = VideoOptions {
        descendants: true,
        ..Default::default()
    };
    let d = s.video_data(father, &opts, today()).unwrap().unwrap();
    // Václav → Jan → Věra → Anna (žijící jen křestním jménem)
    assert_eq!(d.descendants.len(), 3);
    assert_eq!(d.descendant_count, 3);
    assert!(d.descendants[0][0].person.name.contains("Jan"));
    assert_eq!(d.descendants[1][0].parent, 0);
    assert_eq!(d.descendants[2][0].person.name, "Anna");
    assert!(d.descendants[2][0].person.hidden);

    // skrytí žijících vynechá i jejich větev
    let hide = VideoOptions {
        living: LivingMode::Hide,
        ..opts.clone()
    };
    let d = s.video_data(father, &hide, today()).unwrap().unwrap();
    assert_eq!(d.descendant_count, 2);

    // bez volby se potomci nepočítají, počet generací platí i pro ně
    let d = s
        .video_data(father, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    assert!(d.descendants.is_empty());
    let two = VideoOptions {
        generations: 2,
        ..opts
    };
    assert_eq!(
        s.video_data(father, &two, today())
            .unwrap()
            .unwrap()
            .descendants
            .len(),
        2
    );
}

#[test]
fn photos_carry_year_and_title() {
    let (mut s, jan, _) = family();
    let path = std::env::temp_dir().join(format!("atavia-video-{}.png", std::process::id()));
    std::fs::write(&path, [0x89, b'P', b'N', b'G', 1]).unwrap();
    let ids = s
        .add_media(
            Some(jan),
            &[crate::media::NewMedia {
                path: path.to_string_lossy().into(),
                kind: "photo".into(),
                title: "Na vojně".into(),
                year: "asi 1919".into(),
                comment: String::new(),
                link: false,
                shrink: false,
                fit: false,
            }],
        )
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    let d = s
        .video_data(jan, &VideoOptions::default(), today())
        .unwrap()
        .unwrap();
    assert_eq!(
        d.photos,
        [LifePhoto {
            id: ids[0],
            year: Some(1919),
            title: "Na vojně".into()
        }]
    );
}
