//! Export tabulky (CSV, XLSX) na vymyšlené rodině.

use std::io::Read;

use atavia_core::card::{CardNote, EventDetail};
use atavia_core::places::PlaceData;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::web::{
    Column, Delimiter, Selection, TableOptions, build_table, columns, table_preview,
};
use atavia_core::{
    AttributeData, EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
    UnionKind,
};

fn person(given: &str, surname: &str, sex: Sex, living: bool) -> PersonData {
    PersonData {
        sex: Some(sex),
        living,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn event(kind: &str, date: &str, place: &str, description: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        description: description.into(),
        ..Default::default()
    }
}

fn family() -> Store {
    let mut s = Store::in_memory().unwrap();
    let mut father = person("Josef", "Zkušební", Sex::Male, false);
    father.events = vec![
        event("birth", "3.4.1900", "Tábor", ""),
        EventData {
            details: vec![EventDetail {
                kind: "cause".into(),
                value: "zápal plic".into(),
                person: None,
            }],
            ..event("death", "1.1.1970", "Praha", "")
        },
        event("occupation", "1920–1960", "Praha", "učitel"),
        event("occupation", "", "", "včelař"),
    ];
    father.attributes = vec![AttributeData {
        kind: "religion".into(),
        value: "římskokatolické".into(),
    }];
    let f = s.create_person(&father).unwrap();
    let mut mother = person("Marie", "Zkušební", Sex::Female, false);
    mother.names.push(Name {
        surname: "Rodná; \"Malá\"".into(),
        kind: NameKind::Birth,
        ..Default::default()
    });
    s.add_relative(f, Relative::Partner, &RelativeSource::New(mother))
        .unwrap();
    s.add_relative(
        f,
        Relative::Child { family: None },
        &RelativeSource::New(person("Čeněk", "Zkušební", Sex::Male, true)),
    )
    .unwrap();
    s
}

#[test]
fn table_columns_and_csv() {
    let s = family();
    let all = columns(&s).unwrap();
    assert!(all.iter().any(|c| c.column == Column::Ident && c.default));
    // nepojmenovaná a nevyplněná uživatelská pole se nenabízejí
    assert!(!all.iter().any(|c| c.column == Column::Custom1));

    let options = TableOptions {
        columns: vec![
            Column::Given,
            Column::BirthSurname,
            Column::DeathDate,
            Column::DeathCause,
            Column::Occupation,
            Column::FatherName,
            Column::Religion,
            Column::Children,
        ],
        header: true,
        ..Default::default()
    };
    let t = build_table(&s, &options, None).unwrap();
    assert_eq!(t.header[0], "Jméno");
    assert_eq!(t.rows.len(), 3);
    let row = |given: &str| t.rows.iter().find(|r| r[0] == given).unwrap().clone();
    let josef = row("Josef");
    assert_eq!(josef[2], "1.1.1970");
    assert_eq!(josef[3], "zápal plic");
    assert_eq!(josef[4], "učitel, Praha (1920–1960); včelař");
    assert_eq!(josef[6], "římskokatolické");
    assert_eq!(josef[7], "1");
    let cenek = row("Čeněk");
    assert_eq!(cenek[2], "", "žijící nemá datum úmrtí");
    assert_eq!(cenek[5], "Josef Zkušební");
    // zemřelá bez data úmrtí má otazník (jako v Ancestry 1)
    assert_eq!(row("Marie")[2], "?");

    // stejné příjmení, řadí se podle jména v české abecedě
    assert_eq!(
        t.rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(),
        ["Čeněk", "Josef", "Marie"]
    );

    let csv = String::from_utf8(t.to_csv(Delimiter::Semicolon, true)).unwrap();
    assert!(csv.starts_with("\u{feff}Jméno;Rodné příjmení;"));
    assert!(csv.contains("\"Rodná; \"\"Malá\"\"\""));

    let preview = build_table(&s, &options, Some(1)).unwrap();
    assert_eq!(preview.rows.len(), 1);

    // náhled: první řádky shodné s celou tabulkou a počet všech vybraných osob
    let (head, total) = table_preview(&s, &options, Some(2)).unwrap();
    assert_eq!(total, t.rows.len());
    assert_eq!(head.header, t.header);
    assert_eq!(head.rows[..], t.rows[..2]);

    // data pro řazení v Excelu: 1970-01-01, ostatní sloupce beze změny
    let iso = build_table(
        &s,
        &TableOptions {
            iso_dates: true,
            ..options.clone()
        },
        None,
    )
    .unwrap();
    let josef = iso.rows.iter().find(|r| r[0] == "Josef").unwrap();
    assert_eq!(josef[2], "1970-01-01");
    assert_eq!(josef[4], "učitel, Praha (1920–1960); včelař");
}

#[test]
fn iso_dates_keep_words_and_partial_dates() {
    use atavia_core::web::table::iso_dates;
    assert_eq!(iso_dates("12.3.1885"), "1885-03-12");
    assert_eq!(iso_dates("3.1885"), "1885-03");
    assert_eq!(iso_dates("2.4.748"), "0748-04-02");
    assert_eq!(iso_dates("4.748"), "0748-04");
    assert_eq!(iso_dates("1885"), "1885");
    assert_eq!(iso_dates("okolo 12.3.1885"), "okolo 1885-03-12");
    assert_eq!(
        iso_dates("mezi 1.1.1880 a 5.1882"),
        "mezi 1880-01-01 a 1882-05"
    );
    assert_eq!(iso_dates("5.6.1820, 1.2.1850"), "1820-06-05, 1850-02-01");
    assert_eq!(iso_dates("?"), "?");
    assert_eq!(iso_dates("1.1.850"), "0850-01-01");
}

#[test]
fn table_coordinates_age_and_marriage() {
    let mut s = family();
    let josef = s
        .person_summaries()
        .unwrap()
        .into_iter()
        .find(|p| p.given == "Josef")
        .unwrap()
        .id;
    let union = s.person_card(josef).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        union,
        UnionKind::Married,
        &[event("marriage", "12.6.1925", "Klokoty", "")],
    )
    .unwrap();
    // Tábor má souřadnice, Klokoty je převezmou od nadřazeného Tábora, Praha žádné nemá
    let places = s.places_overview().unwrap();
    let id = |name: &str| places.iter().find(|p| p.data.name == name).unwrap();
    let tabor = id("Tábor");
    s.update_place(
        tabor.id,
        &PlaceData {
            lat: Some(49.414_44),
            lon: Some(14.677_78),
            ..tabor.data.clone()
        },
    )
    .unwrap();
    let klokoty = id("Klokoty");
    s.update_place(
        klokoty.id,
        &PlaceData {
            parent: Some(tabor.id),
            ..klokoty.data.clone()
        },
    )
    .unwrap();

    let options = TableOptions {
        columns: vec![
            Column::Given,
            Column::BirthCoords,
            Column::DeathCoords,
            Column::Age,
            Column::MarriageDate,
            Column::MarriagePlace,
            Column::MarriageCoords,
        ],
        header: true,
        ..Default::default()
    };
    let t = build_table(&s, &options, None).unwrap();
    assert_eq!(t.header[1], "Souřadnice místa narození");
    assert_eq!(t.header[3], "Věk (při úmrtí)");
    let row = |given: &str| t.rows.iter().find(|r| r[0] == given).unwrap().clone();
    assert_eq!(
        row("Josef"),
        [
            "Josef",
            "49.41444, 14.67778",
            "",
            "69",
            "12.6.1925",
            "Klokoty",
            "49.41444, 14.67778"
        ]
    );
    // sňatek je u obou partnerů, věk bez data narození chybí
    assert_eq!(row("Marie")[4], "12.6.1925");
    assert_eq!(row("Marie")[3], "");
    assert_eq!(row("Čeněk")[4], "");
}

#[test]
fn table_xlsx_is_valid_zip() {
    let s = family();
    let options = TableOptions {
        columns: Column::DEFAULT.to_vec(),
        header: true,
        ..Default::default()
    };
    let t = build_table(&s, &options, None).unwrap();
    let bytes = t.to_xlsx(true, "Rodokmen").unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/styles.xml",
    ] {
        assert!(zip.by_name(name).is_ok(), "chybí {name}");
    }
    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("Čeněk"));
    assert!(sheet.contains("Rodná; &quot;Malá&quot;"));
    assert!(sheet.contains(r#"<autoFilter ref="A1:J4"/>"#));
    assert!(sheet.contains("state=\"frozen\""));
}

/// Ruční kontrola: `XLSX_OUT=/tmp/x.xlsx cargo test --test web_table write_sample`.
#[test]
fn write_sample() {
    if let Ok(path) = std::env::var("XLSX_OUT") {
        let s = family();
        let options = TableOptions {
            columns: Column::ALL.to_vec(),
            header: true,
            ..Default::default()
        };
        let t = build_table(&s, &options, None).unwrap();
        std::fs::write(path, t.to_xlsx(true, "Rodokmen").unwrap()).unwrap();
    }
}

/// Výběr podle skupin platí i pro náhled: počet i řádky jen z vybraných osob.
#[test]
fn preview_respects_groups() {
    let mut s = family();
    let marie = s
        .person_summaries()
        .unwrap()
        .into_iter()
        .find(|p| p.given == "Marie")
        .unwrap()
        .id;
    let g = s.create_group("Výběr").unwrap();
    s.set_group_member(g, marie, true).unwrap();
    let only = TableOptions {
        columns: vec![Column::Given],
        selection: Selection {
            groups_only: vec!["Výběr".into()],
            groups_hide: vec![],
        },
        ..Default::default()
    };
    let (t, total) = table_preview(&s, &only, Some(30)).unwrap();
    assert_eq!(total, 1);
    assert_eq!(t.rows, [vec!["Marie".to_string()]]);

    let hide = TableOptions {
        selection: Selection {
            groups_only: vec![],
            groups_hide: vec!["Výběr".into()],
        },
        ..only
    };
    let (t, total) = table_preview(&s, &hide, Some(1)).unwrap();
    assert_eq!(total, 2);
    assert_eq!(t.rows, [vec!["Čeněk".to_string()]]);
}

/// Sloupce pro všechno ostatní, co se o osobě zapisuje: lidé u událostí, popisy, další
/// jména, děti, jiné události, matriky a prameny.
#[test]
fn table_covers_people_at_events_notes_and_sources() {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika Zkušebního".into(),
            ..Default::default()
        })
        .unwrap();
    let with = |mut e: EventData, details: &[(&str, &str)]| {
        e.details = details
            .iter()
            .map(|(k, v)| EventDetail {
                kind: (*k).into(),
                value: (*v).into(),
                person: None,
            })
            .collect();
        e
    };
    let mut p = person("Josef", "Zkušební", Sex::Male, false);
    p.names.push(Name {
        given: "Pepa".into(),
        kind: NameKind::Nickname,
        ..Default::default()
    });
    p.notes = vec![CardNote {
        kind: "registry".into(),
        text: "kniha 5".into(),
    }];
    let mut birth = with(
        event("birth", "1.2.1850", "Tábor", "doma"),
        &[("midwife", "Anna")],
    );
    birth.citations = Some(vec![Citation {
        source,
        page: "s. 12".into(),
        ..Default::default()
    }]);
    p.events = vec![
        birth,
        with(
            event("baptism", "2.2.1850", "Tábor", "Josef Jan"),
            &[
                ("officiant", "P. Hála"),
                ("godparent", "Eva"),
                ("godparent", "Petr"),
            ],
        ),
        with(
            event("confirmation", "3.5.1864", "Praha", "Václav"),
            &[("officiant", "biskup Vlk"), ("godparent", "Karel")],
        ),
        with(
            event("death", "1.1.1910", "", "náhle"),
            &[("last_rites", "P. Bílek")],
        ),
        with(
            event("burial", "4.1.1910", "", "hrob 7"),
            &[("officiant", "P. Kubát")],
        ),
        event("Emigrace", "1905", "Vídeň", ""),
    ];
    let id = s.create_person(&p).unwrap();
    s.add_relative(
        id,
        Relative::Partner,
        &RelativeSource::New(person("Marie", "Zkušební", Sex::Female, false)),
    )
    .unwrap();
    let family = s.person_card(id).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Divorced,
        &[
            with(
                event("marriage", "5.6.1875", "Praha", "tichá svatba"),
                &[
                    ("officiant", "P. Mareš"),
                    ("witness", "Jan"),
                    ("witness", "Ota"),
                ],
            ),
            event("divorce", "7.8.1880", "Brno", "u soudu"),
        ],
    )
    .unwrap();
    s.add_relative(
        id,
        Relative::Child {
            family: Some(family),
        },
        &RelativeSource::New(person("Čeněk", "Zkušební", Sex::Male, false)),
    )
    .unwrap();

    let expected = [
        (Column::Nickname, "Pepa"),
        (Column::BirthNote, "doma"),
        (Column::Midwife, "Anna"),
        (Column::BaptismNote, "Josef Jan"),
        (Column::BaptizedBy, "P. Hála"),
        (Column::Godparents, "Eva, Petr"),
        (Column::ConfirmationDate, "1864-05-03"),
        (Column::ConfirmationPlace, "Praha"),
        (Column::ConfirmationNote, "Václav"),
        (Column::ConfirmedBy, "biskup Vlk"),
        (Column::ConfirmationGodparents, "Karel"),
        (Column::DeathNote, "náhle"),
        (Column::LastRites, "P. Bílek"),
        (Column::BurialNote, "hrob 7"),
        (Column::BuriedBy, "P. Kubát"),
        (Column::MarriageNote, "tichá svatba"),
        (Column::Officiant, "P. Mareš"),
        (Column::Witnesses, "Jan, Ota"),
        (Column::UnionKinds, "Rozvedené manželství"),
        (Column::DivorceDate, "1880-08-07"),
        (Column::DivorcePlace, "Brno"),
        (Column::DivorceNote, "u soudu"),
        (Column::ChildrenNames, "Čeněk Zkušební"),
        (Column::OtherEvents, "Emigrace: Vídeň (1905)"),
        (Column::Registry, "kniha 5"),
        (Column::Sources, "Narození: Matrika Zkušebního, s. 12"),
    ];
    let options = TableOptions {
        columns: expected.iter().map(|(c, _)| *c).collect(),
        header: true,
        iso_dates: true,
        ..Default::default()
    };
    let t = build_table(&s, &options, None).unwrap();
    let row = t.rows.iter().find(|r| r[0] == "Pepa").unwrap();
    for (i, (column, value)) in expected.iter().enumerate() {
        assert_eq!(row[i], *value, "{column:?}");
    }
    // nové sloupce jsou v nabídce, ale výchozí tabulku nemění
    let all = columns(&s).unwrap();
    for (column, _) in expected {
        assert!(all.iter().any(|c| c.column == column && !c.default));
    }
}
