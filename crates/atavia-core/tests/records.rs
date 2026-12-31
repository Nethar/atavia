//! Zápis z pramene: rámeček na snímku, zápis bez knihy a co všechno zápis dokládá.

use atavia_core::biography::BookOptions;
use atavia_core::calendar::doc::Block;
use atavia_core::edit::{EventData, PersonData, Relative, RelativeSource};
use atavia_core::gedcom::{
    GedcomExportOptions, GedcomImportOptions, GedcomVersion, MediaSource, parse::parse,
};
use atavia_core::model::{Name, NameKind, Sex};
use atavia_core::sources::{Citation, ImageFrame, RecordTarget, SourceData};
use atavia_core::store::Store;
use atavia_core::web::SiteOptions;
use atavia_core::web::site::{Privacy, Profile, generate, summary};

fn png(w: u32, h: u32, shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.write_header()
        .unwrap()
        .write_image_data(&vec![shade; (w * h) as usize])
        .unwrap();
    out
}

fn person(given: &str, sex: Sex, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Novák".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn event(kind: &str, date: &str, citations: Vec<Citation>) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        citations: Some(citations),
        ..Default::default()
    }
}

struct Sample {
    s: Store,
    source: i64,
    page: i64,
    jan: i64,
    father: i64,
}

/// Jan s narozením a křtem, otec Josef s povoláním; pramen a snímek celé stránky.
fn sample() -> Sample {
    sample_with(false)
}

fn sample_with(jan_living: bool) -> Sample {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika N 1880–1890".into(),
            ..Default::default()
        })
        .unwrap();
    let page = s
        .add_citation_image("stránka", "png", &png(400, 200, 210))
        .unwrap();
    let jan = s
        .create_person(&PersonData {
            living: jan_living,
            ..person(
                "Jan",
                Sex::Male,
                vec![
                    event("birth", "3.3.1885", vec![]),
                    event("baptism", "4.3.1885", vec![]),
                ],
            )
        })
        .unwrap();
    let mut work = event("occupation", "1885", vec![]);
    work.description = "tkadlec".into();
    let father = s
        .add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person("Josef", Sex::Male, vec![work])),
        )
        .unwrap();
    Sample {
        s,
        source,
        page,
        jan,
        father,
    }
}

fn frame(media: i64) -> ImageFrame {
    ImageFrame {
        media,
        left: 100_000,
        top: 500_000,
        width: 800_000,
        height: 250_000,
    }
}

fn citations(s: &Store, person: i64, kind: &str) -> Vec<Citation> {
    let card = s.person_card(person).unwrap().unwrap();
    card.events
        .iter()
        .find(|e| e.kind == kind)
        .unwrap()
        .citations
        .clone()
}

fn event_id(s: &Store, person: i64, kind: &str) -> i64 {
    let card = s.person_card(person).unwrap().unwrap();
    card.events.iter().find(|e| e.kind == kind).unwrap().id
}

fn at(event: i64) -> RecordTarget {
    RecordTarget {
        event: Some(event),
        person: None,
    }
}

#[test]
fn record_documents_several_facts() {
    let Sample {
        mut s,
        source,
        page,
        jan,
        father,
    } = sample();
    let (birth, baptism) = (event_id(&s, jan, "birth"), event_id(&s, jan, "baptism"));
    let work = event_id(&s, father, "occupation");
    let general = RecordTarget {
        event: None,
        person: Some(father),
    };
    s.save_record(&Citation {
        source,
        page: "12".into(),
        images: vec![page],
        frames: vec![frame(page)],
        link: vec![at(birth), at(baptism), at(work), general],
        ..Default::default()
    })
    .unwrap();
    let c = citations(&s, jan, "birth")[0].clone();
    assert_eq!((c.shared, c.frames.as_slice()), (3, &[frame(page)][..]));
    assert_eq!(citations(&s, father, "occupation")[0].frames, c.frames);
    assert_eq!(s.person_card(father).unwrap().unwrap().citations.len(), 1);
    // je to jeden zápis a jeden krok zpět
    assert_eq!(s.sources().unwrap()[0].records, 1);

    // nabídka údajů: osoba, otec; zaškrtnuté jsou ty, u kterých zápis je
    let groups = s.record_targets(&[jan], None, &[], c.id, c.share).unwrap();
    let shape: Vec<(&str, usize, usize)> = groups
        .iter()
        .map(|g| {
            let checked = g.items.iter().filter(|i| i.checked).count();
            (g.relation.as_str(), g.items.len(), checked)
        })
        .collect();
    assert_eq!(shape, [("self", 3, 2), ("father", 2, 2)]);

    // oprava odjinud: změní se všude, od křtu se odpojí
    s.save_record(&Citation {
        page: "13".into(),
        frames: vec![],
        unlink: vec![at(baptism)],
        ..c.clone()
    })
    .unwrap();
    assert!(citations(&s, jan, "baptism").is_empty());
    let changed = &citations(&s, father, "occupation")[0];
    assert_eq!((changed.page.as_str(), changed.shared), ("13", 2));
    assert!(changed.frames.is_empty());
    s.undo().unwrap();
    assert_eq!(citations(&s, jan, "baptism")[0].page, "12");

    // i údaj, ze kterého se zápis otevřel, jde vyměnit za jiný
    s.save_record(&Citation {
        unlink: vec![at(birth)],
        ..c
    })
    .unwrap();
    assert!(citations(&s, jan, "birth").is_empty());
    assert_eq!(citations(&s, jan, "baptism").len(), 1);
}

#[test]
fn links_from_card_are_applied_once() {
    let Sample {
        mut s,
        source,
        jan,
        father,
        ..
    } = sample();
    let work = event_id(&s, father, "occupation");
    let mut data = person("Jan", Sex::Male, vec![]);
    let record = Citation {
        source,
        page: "7".into(),
        share: Some(1_766_000_000_000_123),
        link: vec![at(work), at(999_999)],
        ..Default::default()
    };
    data.events = vec![
        EventData {
            id: Some(event_id(&s, jan, "birth")),
            ..event("birth", "3.3.1885", vec![record.clone()])
        },
        EventData {
            id: Some(event_id(&s, jan, "baptism")),
            ..event(
                "baptism",
                "4.3.1885",
                vec![Citation {
                    link: vec![],
                    ..record
                }],
            )
        },
    ];
    // rozepsaný formulář se může uložit dvakrát, než se načte znovu
    s.update_person(jan, &data).unwrap();
    s.update_person(jan, &data).unwrap();
    let c = citations(&s, father, "occupation");
    assert_eq!((c.len(), c[0].shared), (1, 2));

    // stejná citace zadaná dřív zvlášť se jen přidá ke skupině
    let single = Citation {
        source,
        page: "7".into(),
        ..Default::default()
    };
    let mother = s
        .add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person(
                "Anna",
                Sex::Female,
                vec![event("birth", "1860", vec![single])],
            )),
        )
        .unwrap();
    let own = citations(&s, jan, "birth")[0].clone();
    s.save_record(&Citation {
        link: vec![at(event_id(&s, mother, "birth"))],
        ..own
    })
    .unwrap();
    let c = citations(&s, mother, "birth");
    assert_eq!((c.len(), c[0].shared), (1, 3));
}

#[test]
fn record_without_book_waits_aside() {
    let Sample {
        mut s, source, jan, ..
    } = sample();
    let birth = event_id(&s, jan, "birth");
    for text in ["podle vyprávění babičky", "z náhrobku"] {
        s.save_record(&Citation {
            note: text.into(),
            link: vec![at(birth)],
            ..Default::default()
        })
        .unwrap();
    }
    let list = s.sources().unwrap();
    let unsorted: Vec<_> = list.iter().filter(|x| x.unsorted).collect();
    assert_eq!((unsorted.len(), unsorted[0].records), (1, 2));
    // k událostem se nenabízí
    let q = atavia_core::sources::EventQuery::default();
    let hints = s.suggest_sources(&[q]).unwrap();
    assert!(hints[0].fits.is_empty() && hints[0].recent.is_empty());

    // doplněná kniha
    let c = citations(&s, jan, "birth");
    s.save_record(&Citation {
        source,
        ..c[0].clone()
    })
    .unwrap();
    let list = s.sources().unwrap();
    let of = |id: i64| list.iter().find(|x| x.id == id).unwrap().records;
    assert_eq!((of(source), of(c[1].source)), (1, 1));

    // v životopise je místo názvu knihy začátek textu
    let bio = s.biography(jan, &Default::default()).unwrap().unwrap();
    assert!(bio.sources.iter().any(|x| x.text == "z náhrobku"));
}

#[test]
fn frame_and_missing_book_survive_gedcom() {
    let Sample {
        mut s,
        page,
        jan,
        source,
        ..
    } = sample();
    let birth = event_id(&s, jan, "birth");
    let baptism = event_id(&s, jan, "baptism");
    s.save_record(&Citation {
        source,
        images: vec![page],
        frames: vec![frame(page)],
        link: vec![at(birth)],
        ..Default::default()
    })
    .unwrap();
    for text in ["první", "druhý"] {
        s.save_record(&Citation {
            note: text.into(),
            link: vec![at(baptism)],
            ..Default::default()
        })
        .unwrap();
    }
    for (version, tag) in [
        (GedcomVersion::V70, "4 CROP"),
        (GedcomVersion::V551, "4 _CROP"),
    ] {
        let export = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let text = export.text.replace('\r', "");
        assert!(
            text.contains(&format!(
                "{tag}\n5 TOP 100\n5 LEFT 40\n5 HEIGHT 50\n5 WIDTH 320"
            )),
            "{text}"
        );
        let files = export.files.into_iter().collect();
        let mut back = Store::in_memory().unwrap();
        back.import_gedcom(
            &parse(export.text.as_bytes()),
            "strom",
            MediaSource::Files(&files),
            &GedcomImportOptions::default(),
        )
        .unwrap();
        let jan = back
            .person_summaries()
            .unwrap()
            .into_iter()
            .find(|p| p.given == "Jan")
            .unwrap()
            .id;
        let c = &citations(&back, jan, "birth")[0];
        assert_eq!(c.frames, [frame(c.images[0])]);
        assert_eq!(citations(&back, jan, "baptism").len(), 2);
        let unsorted = back.sources().unwrap();
        assert_eq!(unsorted.iter().filter(|x| x.unsorted).count(), 1);
    }
}

#[test]
fn book_prints_marked_part_or_framed_page() {
    let Sample {
        mut s,
        source,
        page,
        jan,
        ..
    } = sample();
    let other = ImageFrame {
        top: 0,
        ..frame(page)
    };
    for (kind, f) in [("birth", vec![frame(page)]), ("baptism", vec![other])] {
        let target = at(event_id(&s, jan, kind));
        s.save_record(&Citation {
            source,
            images: vec![page],
            frames: f,
            link: vec![target],
            ..Default::default()
        })
        .unwrap();
    }
    let sizes = |s: &Store, scan_crop: bool| {
        let options = BookOptions {
            generations: 1,
            scans: true,
            scan_crop,
            ..Default::default()
        };
        let doc = s.family_book(jan, &options).unwrap().unwrap();
        let scans: Vec<(u32, u32, bool)> = doc
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Scan {
                    media,
                    width,
                    height,
                    frame,
                    ..
                } => {
                    let crop = doc.crops.iter().find(|c| c.key == *media).unwrap();
                    assert_eq!((crop.media, crop.frame.is_some()), (page, scan_crop));
                    Some((*width, *height, frame.is_some()))
                }
                _ => None,
            })
            .collect();
        scans
    };
    // dva zápisy na jedné stránce: dva výřezy, nebo dvakrát stránka s jiným rámečkem
    assert_eq!(sizes(&s, true), [(320, 50, false); 2]);
    assert_eq!(sizes(&s, false), [(400, 200, true); 2]);
}

#[test]
fn older_file_gets_new_columns() {
    let dir = std::env::temp_dir().join(format!("atavia-records-old-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("starsi.atavia");
    drop(Store::open(&path).unwrap());
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "ALTER TABLE citation_image DROP COLUMN frame;
             ALTER TABLE source DROP COLUMN unsorted;
             INSERT INTO person (id, sex) VALUES (1, 'M');
             INSERT INTO source (id, title) VALUES (1, 'Matrika');
             INSERT INTO media (id, kind, title) VALUES (5, 'document', 'stránka');
             INSERT INTO citation (id, source_id, person_id, media_id) VALUES (1, 1, 1, 5);
             INSERT INTO citation_image (citation_id, media_id, position) VALUES (1, 5, 0);",
        )
        .unwrap();
    }
    let s = Store::open(&path).unwrap();
    let c = &s.person_card(1).unwrap().unwrap().citations[0];
    assert_eq!((c.images.as_slice(), c.frames.len()), (&[5][..], 0));
    assert!(!s.sources().unwrap()[0].unsorted);
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// K zápisu patří dvoustrana i výřez: v knize i na webu se ukáže jen výřez.
#[test]
fn one_image_per_record() {
    let Sample {
        mut s,
        source,
        page,
        jan,
        father,
    } = sample_with(true);
    let strip = s
        .add_citation_image("výřez", "png", &png(600, 100, 190))
        .unwrap();
    let birth = event_id(&s, jan, "birth");
    s.save_record(&Citation {
        source,
        page: "12".into(),
        note: "Jan, syn Josefa".into(),
        images: vec![page, strip],
        // rodiče mají tentýž zápis u sebe
        link: vec![
            at(birth),
            RecordTarget {
                person: Some(father),
                ..Default::default()
            },
        ],
        ..Default::default()
    })
    .unwrap();

    let book = |scan_all: bool| -> Vec<i64> {
        let options = BookOptions {
            generations: 1,
            scans: true,
            scan_all,
            ..Default::default()
        };
        let doc = s.family_book(jan, &options).unwrap().unwrap();
        doc.blocks
            .iter()
            .filter_map(|b| match b {
                Block::Scan { media, .. } => Some(*media),
                _ => None,
            })
            .collect()
    };
    assert_eq!(book(false), [strip]);
    assert_eq!(book(true), [page, strip]);

    let web = |s: &Store, o: &SiteOptions| {
        let site = generate(s, o).unwrap();
        let text = |path: String| {
            let f = site.files.iter().find(|f| f.path == path);
            f.map(|f| String::from_utf8(f.data.clone()).unwrap())
                .unwrap_or_default()
        };
        let images: Vec<String> = site
            .files
            .iter()
            .filter(|f| f.path.starts_with("media/zapis-"))
            .map(|f| f.path.clone())
            .collect();
        (
            text(format!("osoba-{jan}.html")),
            text(format!("osoba-{father}.html")),
            images,
        )
    };
    let mut options = SiteOptions::default();
    let (html, _, images) = web(&s, &options);
    assert!(images.is_empty() && !html.contains("syn Josefa") && !html.contains("prameny"));

    options.source_scans = true;
    let (html, parent, images) = web(&s, &options);
    assert_eq!(images.len(), 1);
    assert!(html.contains(r#"width="600" height="100""#), "{html}");
    assert!(html.contains("Jan, syn Josefa") && html.contains("Matrika N 1880–1890"));
    assert!(parent.contains(&images[0]) && parent.contains("Prameny k osobě"));
    assert_eq!(summary(&s, &options).unwrap().scans, 2);

    // v jednom souboru je obrázek vložený a odkazy vedou na oddíly
    let single = generate(&s, &options).unwrap().to_single_html(&options);
    let single = String::from_utf8(single).unwrap();
    assert!(single.contains(&format!(r#"id="osoba-{jan}--prameny""#)));
    assert!(!single.contains("media/zapis-"));

    // označená část má přednost před výřezem
    let c = citations(&s, jan, "birth").remove(0);
    s.save_record(&Citation {
        frames: vec![frame(page)],
        link: vec![at(birth)],
        ..c
    })
    .unwrap();
    let (html, _, _) = web(&s, &options);
    assert!(html.contains(r#"width="320" height="50""#), "{html}");

    // zápis přes dvě stránky má označené obě fotky a ukážou se obě
    let c = citations(&s, jan, "birth").remove(0);
    s.save_record(&Citation {
        frames: vec![frame(page), frame(strip)],
        link: vec![at(birth)],
        ..c
    })
    .unwrap();
    assert_eq!(web(&s, &options).2.len(), 2);

    // bez pravidla sta let je Jan žijící; jeho rodný zápis se neukáže
    // ani u zemřelého otce, ať je Jan na webu, nebo ne
    options.assume_dead_after_100 = false;
    for (profile, omit_living) in [(Profile::Public, false), (Profile::Relatives, true)] {
        options.privacy = Privacy {
            omit_living,
            ..profile.privacy()
        };
        let (_, parent, images) = web(&s, &options);
        assert!(parent.contains("Josef") && images.is_empty());
        assert!(!parent.contains("syn Josefa"), "{profile:?}");
        assert_eq!(summary(&s, &options).unwrap().scans, 0);
    }
    options.privacy = Profile::Relatives.privacy();
    assert_eq!(web(&s, &options).2.len(), 2);
}

/// Hlavní je událost, u které zápis vznikl; jde zvolit jiná a připojení dalších ji nezmění.
#[test]
fn record_has_a_main_event() {
    let Sample {
        mut s,
        source,
        jan,
        father,
        ..
    } = sample();
    let (birth, baptism) = (event_id(&s, jan, "birth"), event_id(&s, jan, "baptism"));
    let work = event_id(&s, father, "occupation");
    let mains = |s: &Store| {
        let main = |person, kind| citations(s, person, kind).first().map(|c| c.main);
        [
            main(jan, "birth"),
            main(jan, "baptism"),
            main(father, "occupation"),
        ]
    };
    s.save_record(&Citation {
        source,
        page: "12".into(),
        link: vec![at(baptism)],
        ..Default::default()
    })
    .unwrap();
    let c = citations(&s, jan, "baptism")[0].clone();
    s.save_record(&Citation {
        link: vec![at(birth), at(work)],
        ..c
    })
    .unwrap();
    assert_eq!(mains(&s), [Some(false), Some(true), Some(false)]);

    // volba u jiné osoby; oprava textu odjinud ji nechá
    let c = citations(&s, jan, "birth")[0].clone();
    s.save_record(&Citation {
        main_at: Some(work),
        ..c.clone()
    })
    .unwrap();
    assert_eq!(mains(&s), [Some(false), Some(false), Some(true)]);
    s.save_record(&Citation {
        page: "13".into(),
        ..c.clone()
    })
    .unwrap();
    assert_eq!(mains(&s), [Some(false), Some(false), Some(true)]);
    let groups = s.record_targets(&[jan], None, &[], c.id, c.share).unwrap();
    let main: Vec<_> = groups
        .iter()
        .flat_map(|g| &g.items)
        .filter(|i| i.main)
        .map(|i| i.event)
        .collect();
    assert_eq!(main, [Some(work)]);

    // údaj bez zápisu hlavní být nemůže; odpojením hlavního platí zase první
    s.save_record(&Citation {
        main_at: Some(999_999),
        ..c.clone()
    })
    .unwrap();
    assert_eq!(mains(&s), [Some(false), Some(false), Some(true)]);
    s.save_record(&Citation {
        unlink: vec![at(work)],
        ..c
    })
    .unwrap();
    assert_eq!(mains(&s), [Some(false), Some(true), None]);
    s.undo().unwrap();
    assert_eq!(mains(&s), [Some(false), Some(false), Some(true)]);
}

/// Seznam pramenů na webu je na přání a obsahuje i prameny bez snímků; co skrývá soukromí, v něm není.
#[test]
fn web_lists_sources_without_images() {
    let Sample {
        mut s,
        source,
        jan,
        father,
        page,
    } = sample_with(true);
    let mut new_source = |title: &str| {
        s.create_source(&SourceData {
            title: title.into(),
            ..Default::default()
        })
        .unwrap()
    };
    let certificate = new_source("Rodný list Jana Nováka");
    let chronicle = new_source("Kronika obce");
    let (birth, baptism) = (event_id(&s, jan, "birth"), event_id(&s, jan, "baptism"));
    let work = event_id(&s, father, "occupation");
    let of_father = || RecordTarget {
        person: Some(father),
        ..Default::default()
    };
    let mut save = |source, page: &str, url: &str, images: Vec<i64>, link: Vec<RecordTarget>| {
        s.save_record(&Citation {
            source,
            page: page.into(),
            url: url.into(),
            images,
            link,
            ..Default::default()
        })
        .unwrap();
    };
    let scan = "https://example.org/snimek?a=1&b=2";
    save(source, "12", scan, vec![], vec![at(birth), at(baptism)]);
    // tentýž zápis opsaný k otci zvlášť, bez sdílení
    save(source, "12", scan, vec![], vec![of_father()]);
    // listina bez strany u syna i u otce, každá citace zvlášť
    save(certificate, "", "", vec![], vec![at(birth)]);
    save(certificate, "", "", vec![], vec![of_father()]);
    save(
        chronicle,
        "7",
        "javascript:alert(1)",
        vec![page],
        vec![at(work)],
    );

    let pages = |o: &SiteOptions| {
        let site = generate(&s, o).unwrap();
        [jan, father].map(|id| {
            let path = format!("osoba-{id}.html");
            let f = site.files.iter().find(|f| f.path == path);
            f.map(|f| String::from_utf8(f.data.clone()).unwrap())
                .unwrap_or_default()
        })
    };
    let mut options = SiteOptions {
        assume_dead_after_100: false,
        ..Default::default()
    };
    let html = pages(&options);
    assert!(!html.concat().contains("seznam-pramenu") && !html.concat().contains("Matrika N"));
    assert_eq!(summary(&s, &options).unwrap().sourced, 0);

    options.source_list = true;
    let [son, dad] = pages(&options);
    // jeden zápis u dvou událostí je v seznamu jednou, s oběma údaji a s odkazem
    assert_eq!(son.matches("Matrika N 1880–1890").count(), 1);
    assert!(son.contains("Narození 3.3.1885 · Křest 4.3.1885"), "{son}");
    assert!(son.contains(r#"href="https://example.org/snimek?a=1&amp;b=2""#));
    assert!(son.contains("Rodný list Jana Nováka"));
    assert!(dad.contains("Kronika obce") && dad.contains("Rodný list Jana Nováka"));
    // nebezpečná adresa není odkaz a snímky bez své volby na webu nejsou
    assert!(!dad.contains("javascript:") && !dad.contains("zapis-"));
    assert_eq!(summary(&s, &options).unwrap().sourced, 2);
    let single = generate(&s, &options).unwrap().to_single_html(&options);
    let single = String::from_utf8(single).unwrap();
    assert!(single.contains(&format!(r##"href="#osoba-{jan}--seznam-pramenu""##)));

    // zápis a listina žijícího syna nejsou ani u otce, ať je syn na webu, nebo ne
    for (profile, omit_living) in [(Profile::Public, false), (Profile::Relatives, true)] {
        options.privacy = Privacy {
            omit_living,
            ..profile.privacy()
        };
        let [son, dad] = pages(&options);
        assert!(!son.contains("seznam-pramenu"), "{profile:?}");
        assert!(dad.contains("Kronika obce"), "{profile:?}");
        assert!(!dad.contains("Matrika N") && !dad.contains("Rodný list"));
    }
}
