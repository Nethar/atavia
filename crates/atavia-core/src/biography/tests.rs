use super::*;
use crate::edit::{EventData, PersonData, Relative, RelativeSource};
use crate::model::{Name, NameKind, UnionKind};

fn name(given: &str, surname: &str) -> Name {
    Name {
        kind: NameKind::Primary,
        given: given.into(),
        surname: surname.into(),
        prefix_title: String::new(),
        suffix_title: String::new(),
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

fn person(sex: Sex, given: &str, surname: &str, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: false,
        names: vec![name(given, surname)],
        events,
        ..Default::default()
    }
}

/// Jan (1850–1922) s manželkou Marií, dvěma dětmi a vnukem; kmotr u křtu
/// je propojený s osobou, sňatek má citaci pramene.
fn family() -> (Store, PersonId, PersonId, PersonId) {
    let mut s = Store::in_memory().unwrap();
    let mut jan = person(
        Sex::Male,
        "Jan",
        "Novák",
        vec![
            event("birth", "3.3.1850", "Mirotice"),
            event("baptism", "4.3.1850", "Mirotice"),
            event("occupation", "", ""),
            event("death", "10.5.1922", "Písek"),
            event("burial", "13.5.1922", "Písek"),
        ],
    );
    jan.events[2].description = "truhlář".into();
    jan.events[3].details = vec![crate::card::EventDetail {
        kind: "cause".into(),
        value: "stáří".into(),
        person: None,
    }];
    let jan = s.create_person(&jan).unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person(
                Sex::Female,
                "Marie",
                "Dvořáková",
                vec![event("birth", "1855", "")],
            )),
        )
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[event("marriage", "5.6.1875", "Mirotice")],
    )
    .unwrap();
    let anna = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person(
                Sex::Female,
                "Anna",
                "Nováková",
                vec![event("birth", "1876", "Mirotice")],
            )),
        )
        .unwrap();
    let josef = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person(
                Sex::Male,
                "Josef",
                "Novák",
                vec![
                    event("birth", "okolo 1878", ""),
                    event("death", "1900", "Písek"),
                ],
            )),
        )
        .unwrap();
    s.add_relative(
        anna,
        Relative::Child { family: None },
        &RelativeSource::New(person(Sex::Male, "Karel", "Novák", vec![])),
    )
    .unwrap();
    // kmotr Josef stál u Janova křtu (jen pro test, roky nesedí)
    let baptism: i64 = s
        .conn
        .query_row(
            "SELECT id FROM event WHERE person_id = ?1 AND kind = 'baptism'",
            [jan],
            |r| r.get(0),
        )
        .unwrap();
    s.conn
        .execute(
            "INSERT INTO event_detail (event_id, kind, value, person_id) VALUES (?1, 'godparent', 'Josef Novák', ?2)",
            [baptism, josef],
        )
        .unwrap();
    let marriage: i64 = s
        .conn
        .query_row(
            "SELECT id FROM event WHERE family_id = ?1 AND kind = 'marriage'",
            [family],
            |r| r.get(0),
        )
        .unwrap();
    s.conn
        .execute_batch(&format!(
            "INSERT INTO source (id, title, repository) VALUES (1, 'Matrika O 1870–1890', 'SOA Třeboň');
             INSERT INTO citation (source_id, event_id, page, url) VALUES (1, {marriage}, 'fol. 12', 'https://example.org/sken');
             INSERT INTO event_detail (event_id, kind, value) VALUES ({marriage}, 'witnesses', 'Petr Malý, Pavel Velký');"
        ))
        .unwrap();
    let _ = marie;
    (s, jan, anna, josef)
}

#[test]
fn czech_biography_reads_naturally() {
    let (s, jan, _, josef) = family();
    let bio = s
        .biography(jan, &BiographyOptions::default())
        .unwrap()
        .unwrap();
    let text = bio.paragraphs.join("\n");
    assert_eq!(bio.title, "Jan Novák (1850–1922)");
    assert!(
        text.contains("Jan Novák se narodil 3. března 1850 v místě Mirotice."),
        "{text}"
    );
    assert!(text.contains("Pokřtěn byl 4. března 1850 v místě Mirotice."));
    assert!(
        text.contains("Za kmotra stál Josef Novák (1878–1900)."),
        "{text}"
    );
    assert!(text.contains("Povoláním byl truhlář."));
    assert!(
        text.contains("Oženil se 5. června 1875 v místě Mirotice, jeho manželkou se stala Marie Dvořáková (*\u{a0}1855) [1]."),
        "{text}"
    );
    assert!(
        text.contains("Svědky byli Petr Malý a Pavel Velký."),
        "{text}"
    );
    assert!(
        text.contains("Měli spolu 2 děti: Anna Nováková (*\u{a0}1876) a Josef Novák (1878–1900)."),
        "{text}"
    );
    assert!(
        text.contains("Zemřel 10. května 1922 v místě Písek ve věku 72 let."),
        "{text}"
    );
    assert!(text.contains("Příčina úmrtí: stáří."));
    assert!(text.contains("Pohřben byl 13. května 1922 v místě Písek."));
    assert_eq!(bio.sources.len(), 1);
    assert_eq!(
        bio.sources[0].text,
        "Matrika O 1870–1890, SOA Třeboň, fol. 12"
    );
    assert_eq!(bio.sources[0].url, "https://example.org/sken");

    // kmotr vidí, u čí události stál
    let godparent = s
        .biography(josef, &BiographyOptions::default())
        .unwrap()
        .unwrap();
    let text = godparent.paragraphs.join("\n");
    assert!(
        text.contains("Za kmotra stál: Jan Novák (křest 1850)."),
        "{text}"
    );
    assert!(text.contains("se narodil přibližně roku 1878"), "{text}");
}

#[test]
fn timeline_has_family_events_in_order() {
    let (s, jan, _, _) = family();
    let bio = s
        .biography(jan, &BiographyOptions::default())
        .unwrap()
        .unwrap();
    let rows: Vec<(String, Option<&str>, String)> = bio
        .timeline
        .iter()
        .map(|t| (t.date.clone(), t.age.as_deref(), t.text.clone()))
        .collect();
    let pos = |text: &str| rows.iter().position(|r| r.2 == text).expect(text);
    assert_eq!(rows[0], ("3.3.1850".into(), Some("0"), "Narození".into()));
    assert!(pos("Sňatek") < pos("Narodila se dcera Anna Nováková"));
    assert!(pos("Narodila se dcera Anna Nováková") < pos("Zemřel syn Josef Novák"));
    assert_eq!(rows[pos("Zemřel syn Josef Novák")].1, Some("50"));
    assert_eq!(rows.last().unwrap().2, "Pohřeb");
    // u narození dítěte místo narození, u úmrtí příbuzného místo úmrtí
    let detail = |text: &str| {
        bio.timeline
            .iter()
            .find(|t| t.text == text)
            .unwrap()
            .detail
            .clone()
    };
    assert_eq!(detail("Narodila se dcera Anna Nováková"), "Mirotice");
    assert_eq!(detail("Zemřel syn Josef Novák"), "Písek");
    assert_eq!(detail("Narodil se syn Josef Novák"), "");
}

#[test]
fn living_people_can_be_hidden_and_dates_have_qualifiers() {
    let mut s = Store::in_memory().unwrap();
    let mut data = person(
        Sex::Female,
        "Eva",
        "Malá",
        vec![event("birth", "před 1990", "Brno")],
    );
    data.living = true;
    let eva = s.create_person(&data).unwrap();
    let shown = s
        .biography(eva, &BiographyOptions::default())
        .unwrap()
        .unwrap();
    assert!(
        shown.paragraphs[0].contains("Eva Malá se narodila před rokem 1990 v místě Brno."),
        "{:?}",
        shown.paragraphs
    );
    let hidden = s
        .biography(
            eva,
            &BiographyOptions {
                hide_living: true,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
    assert!(hidden.hidden);
    assert!(!hidden.paragraphs.join(" ").contains("Brno"));
    assert_eq!(date_phrase("3.1850"), "v březnu 1850");
    assert_eq!(date_phrase("mezi 1850 a 1860"), "mezi 1850 a 1860");
    assert_eq!(date_phrase("od 1850 do 1860"), "od 1850 do 1860");
}

#[test]
fn family_book_numbers_descendants_and_links_children() {
    let (s, jan, anna, _) = family();
    let people = s.book_people(jan, 10, false).unwrap();
    let numbers: Vec<Vec<String>> = people
        .iter()
        .map(|l| l.iter().map(|(_, n)| n.clone()).collect())
        .collect();
    assert_eq!(numbers, vec![vec!["1"], vec!["1.1", "1.2"], vec!["1.1.1"]]);
    assert_eq!(
        s.book_estimate(
            Some(jan),
            &BookOptions {
                generations: 2,
                ..Default::default()
            }
        )
        .unwrap()
        .people,
        3
    );
    let doc = s
        .family_book(jan, &BookOptions::default())
        .unwrap()
        .unwrap();
    assert_eq!(doc.title, "Kniha rodu – Jan Novák");
    let texts: Vec<String> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading { text } | Block::Text { text } | Block::Note { text } => {
                Some(text.clone())
            }
            _ => None,
        })
        .collect();
    let all = texts.join("\n");
    assert!(all.contains("1. generace"));
    assert!(all.contains("3. generace"));
    assert!(all.contains("1.1  Anna Nováková (*\u{a0}1876)"), "{all}");
    assert!(
        all.contains("Anna Nováková (*\u{a0}1876), viz 1.1"),
        "{all}"
    );
    assert!(all.contains("[1] Matrika O 1870–1890"), "{all}");
    let pages = crate::calendar::doc::layout_pages(&doc);
    assert!(pages.len() >= 3);
    assert!(pages[0].contains("Strana 1 z"));
    let pdf = crate::render::svgs_to_pdf(&pages, &doc.title, &|_| None).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // jen jedna osoba: bez čísel a generací, název podle osoby
    let single = s
        .family_book(
            anna,
            &BookOptions {
                generations: 1,
                timeline: true,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(single.title, "Anna Nováková (*\u{a0}1876)");
    assert!(
        single
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Table { .. }))
    );
    assert!(
        !single
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Heading { .. }))
    );
}

use crate::calendar::doc::Block;

#[test]
fn notes_keep_their_lines() {
    let (s, jan, _, _) = family();
    s.conn
        .execute(
            "INSERT INTO note (person_id, kind, text) VALUES (?1, 'note', 'První řádek\r\nDruhý řádek\n\nNový odstavec')",
            [jan],
        )
        .unwrap();
    let bio = s
        .biography(jan, &BiographyOptions::default())
        .unwrap()
        .unwrap();
    assert!(
        bio.paragraphs
            .contains(&"První řádek\nDruhý řádek\n\nNový odstavec".to_string()),
        "{:?}",
        bio.paragraphs
    );
    // v PDF se řádky zalomí stejně
    let lines = crate::calendar::doc::wrap("První řádek\nDruhý řádek", 1000.0, 10.0, false);
    assert_eq!(lines, vec!["První řádek", "Druhý řádek"]);
}

/// Prázdný obrázek PNG daných rozměrů; `shade` rozliší obsah.
fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Grayscale);
    let pixels = vec![shade; (width * height) as usize];
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

fn add_image(s: &mut Store, name: &str, data: &[u8]) -> MediaId {
    let dir = std::env::temp_dir().join(format!("atavia-kniha-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, data).unwrap();
    s.add_media(
        None,
        &[crate::media::NewMedia {
            path: path.to_string_lossy().into(),
            kind: "document".into(),
            title: String::new(),
            year: String::new(),
            comment: String::new(),
            link: false,
            shrink: false,
        }],
    )
    .unwrap()[0]
}

/// Jan s manželkou a synem. Narození a křest dokládá týž zápis přes dva snímky, svatba
/// má jeden společný a obrázek u úmrtí se vytisknout nedá.
fn cited_family() -> (Store, PersonId) {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&crate::sources::SourceData {
            title: "Matrika Mirotice 12".into(),
            ..Default::default()
        })
        .unwrap();
    let birth = add_image(&mut s, "narozeni.png", &png(1400, 700, 200));
    let birth2 = add_image(&mut s, "narozeni2.png", &png(1400, 600, 210));
    let wedding = add_image(&mut s, "svatba.png", &png(1200, 900, 220));
    let death = add_image(&mut s, "umrti.tif", b"II*\0neni k vytisteni");
    let cite = |page: &str, note: &str, images: Vec<MediaId>| crate::sources::Citation {
        source,
        page: page.into(),
        url: format!("https://archiv.example/{page}"),
        note: note.into(),
        images,
        ..Default::default()
    };
    let cited = |mut e: EventData, c: crate::sources::Citation| {
        e.citations = Some(vec![c]);
        e
    };
    let born = cite("5", "Jan, syn Josefa", vec![birth, birth2]);
    let jan = s
        .create_person(&person(
            Sex::Male,
            "Jan",
            "Novák",
            vec![
                cited(event("death", "1922", ""), cite("90", "", vec![death])),
                cited(event("baptism", "4.3.1850", ""), born.clone()),
                cited(event("birth", "3.3.1850", ""), born),
            ],
        ))
        .unwrap();
    s.add_relative(
        jan,
        Relative::Partner,
        &RelativeSource::New(person(Sex::Female, "Marie", "Malá", vec![])),
    )
    .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[cited(
            event("marriage", "5.6.1875", ""),
            cite("33", "Ženich a nevěsta", vec![wedding]),
        )],
    )
    .unwrap();
    let josef = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person(Sex::Male, "Josef", "Novák", vec![])),
        )
        .unwrap();
    (s, josef)
}

#[test]
fn book_prints_source_scans_once() {
    let (s, josef) = cited_family();
    let ancestors = |scans| BookOptions {
        direction: BookDirection::Ancestors,
        scans,
        scan_all: true,
        ..Default::default()
    };
    let plain = s.family_book(josef, &ancestors(false)).unwrap().unwrap();
    assert!(
        !plain
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Scan { .. } | Block::ScanRef { .. }))
    );

    let doc = s.family_book(josef, &ancestors(true)).unwrap().unwrap();
    let titles: Vec<String> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Scan { title, .. } => Some(format!("snímek {title}")),
            Block::ScanRef { title, .. } => Some(format!("odkaz {title}")),
            Block::Subheading { text } => Some(format!("nadpis {text}")),
            _ => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            "snímek Narození 3.3.1850 · Křest 4.3.1850",
            "snímek ",
            "snímek Sňatek 5.6.1875 – Marie Malá",
            "nadpis Úmrtí 1922",
            "odkaz Sňatek 5.6.1875 – Jan Novák (1850–1922)",
        ]
    );
    // popis je až pod druhým obrázkem zápisu, přepis jen jednou
    let captions: Vec<usize> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Scan { caption, .. } => Some(caption.len()),
            _ => None,
        })
        .collect();
    assert_eq!(captions, [0, 2, 2]);

    let pages = crate::calendar::doc::layout_pages(&doc);
    let page_of = |text: &str| -> Vec<usize> {
        (0..pages.len())
            .filter(|&i| pages[i].contains(text))
            .map(|i| i + 1)
            .collect()
    };
    // u odkazu se popis ani přepis neopakují, i když má pramen u druhé osoby jiné číslo
    let transcript = "Přepis zápisu: Ženich a nevěsta";
    assert_eq!(pages.concat().matches(transcript).count(), 1);
    assert_eq!(page_of("Snímek se nepodařilo vytisknout").len(), 1);
    let wedding = page_of(">Sňatek 5.6.1875 – Marie Malá<");
    assert_eq!(wedding.len(), 1);
    assert_eq!(
        page_of(&format!("Snímek je na straně {}.", wedding[0])).len(),
        1
    );
    // každý obrázek je v knize jednou
    assert_eq!(pages.concat().matches("<image").count(), 3);
}

#[test]
fn hidden_living_person_has_no_scans() {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&crate::sources::SourceData {
            title: "Matrika".into(),
            ..Default::default()
        })
        .unwrap();
    let image = add_image(&mut s, "zijici.png", &png(300, 200, 190));
    let mut birth = event("birth", "1990", "");
    birth.citations = Some(vec![crate::sources::Citation {
        source,
        images: vec![image],
        ..Default::default()
    }]);
    let mut data = person(Sex::Female, "Eva", "Malá", vec![birth]);
    data.living = true;
    let eva = s.create_person(&data).unwrap();
    let mut options = BookOptions {
        scans: true,
        ..Default::default()
    };
    let scans = |o: &BookOptions| {
        let doc = s.family_book(eva, o).unwrap().unwrap();
        doc.blocks
            .iter()
            .filter(|b| matches!(b, Block::Scan { .. }))
            .count()
    };
    assert_eq!(scans(&options), 1);
    options.biography.hide_living = true;
    assert_eq!(scans(&options), 0);
}

#[test]
fn alphabetical_book_refers_to_pages() {
    let (mut s, jan, anna, _) = family();
    // tolik lidí, aby kniha měla víc stránek a přišly na řadu i zvláštní případy abecedy
    for surname in ["Chalupa", "Čermák", "Cibulka", "", "Šimek"] {
        for i in 0..12 {
            let given = format!("Osoba{i:02}");
            s.create_person(&person(Sex::Male, &given, surname, vec![]))
                .unwrap();
        }
    }
    let options = BookOptions {
        direction: BookDirection::Everyone,
        ..Default::default()
    };
    let doc = s
        .family_book_with(None, &options, &crate::progress::Progress::none())
        .unwrap()
        .unwrap();
    assert_eq!(doc.title, "Kniha rodu");
    let letters: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Section { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let mut expected = vec!["C", "Č", "D", "Ch", "N", "Š"];
    expected.push("(bez příjmení)");
    assert_eq!(letters, expected);

    let pages = crate::calendar::doc::layout_pages(&doc);
    assert!(pages.len() > 2);
    let page_of = |text: &str| 1 + pages.iter().position(|p| p.contains(text)).unwrap();
    let all = pages.concat();
    // nadpis příjmením napřed, bez čísel; všechny značky jsou nahrazené
    let head = page_of(">Nováková Anna (*\u{a0}1876)<");
    assert!(!all.contains('\u{FDD0}') && !all.contains("s. ?"), "{all}");
    let plain = all.replace("</text>", " ").replace("  ", " ");
    assert!(
        plain.contains(&format!(
            "(s. {})",
            page_of(">Dvořáková Marie (*\u{a0}1855)<")
        )),
        "partnerka"
    );
    assert!(plain.contains(&format!("Anna Nováková (*\u{a0}1876) (s. {head})")));
    assert!(plain.contains(&format!(
        "Jan Novák (1850–1922) (s. {})",
        page_of(">Novák Jan (1850–1922)<")
    )));

    let estimate = s.book_estimate(None, &options).unwrap();
    assert_eq!((estimate.people, estimate.pages), (65, pages.len()));
    // z rodokmenu bez lidí knihu udělat nejde
    let empty = Store::in_memory().unwrap();
    assert_eq!(
        empty.book_estimate(None, &options).unwrap(),
        BookEstimate::default()
    );
    let _ = (jan, anna);
}

#[test]
fn large_book_is_estimated_from_a_sample() {
    let (mut s, ..) = family();
    for i in 0..600 {
        let surname = format!("{}ovák", ["N", "B", "K", "Z"][i % 4]);
        let events = vec![event("birth", "1850", "Mirotice"); 1 + i % 2];
        s.create_person(&person(Sex::Male, &format!("Jan{i}"), &surname, events))
            .unwrap();
    }
    let options = BookOptions {
        direction: BookDirection::Everyone,
        ..Default::default()
    };
    let doc = s
        .family_book_with(None, &options, &crate::progress::Progress::none())
        .unwrap()
        .unwrap();
    let real = crate::calendar::doc::layout_pages(&doc).len() as f64;
    let estimate = s.book_estimate(None, &options).unwrap();
    assert_eq!(estimate.people, 605);
    assert!(
        (estimate.pages as f64 / real - 1.0).abs() < 0.15,
        "{} {real}",
        estimate.pages
    );
}

#[test]
fn beginning_matches_the_whole_book() {
    let (mut s, jan, ..) = family();
    for i in 0..300 {
        let events = vec![event("birth", "1850", "Mirotice"); 1 + i % 2];
        s.create_person(&person(Sex::Male, &format!("Jan{i}"), "Novák", events))
            .unwrap();
    }
    let options = BookOptions {
        direction: BookDirection::Everyone,
        ..Default::default()
    };
    let none = crate::progress::Progress::none();
    let doc = s.family_book_with(None, &options, &none).unwrap().unwrap();
    let whole = crate::calendar::doc::layout_pages(&doc);
    let start = s.book_beginning(None, &options, 3).unwrap();
    assert_eq!((start.pages.len(), start.more), (3, true));
    // stejné texty na stejných místech, liší se jen zápatí a čísla stránek u odkazů
    let lines = |page: &str| page.matches("<text ").count();
    for (a, b) in start.pages.iter().zip(&whole) {
        assert_eq!(lines(a), lines(b));
    }
    let footer = tr!("pdf.page_of", page = 1, total = whole.len());
    assert!(whole[0].contains(&footer) && !start.pages[0].contains(&footer));

    // krátká kniha je v náhledu celá a shodná s PDF
    let options = BookOptions::default();
    let doc = s.family_book(jan, &options).unwrap().unwrap();
    let start = s.book_beginning(Some(jan), &options, 30).unwrap();
    assert_eq!(start.pages, crate::calendar::doc::layout_pages(&doc));
    assert!(!start.more);
}

#[test]
fn book_can_be_cancelled() {
    let (s, jan, ..) = family();
    let steps = [BookStep::People, BookStep::Pages];
    let calls = std::cell::Cell::new(0);
    let report = |_: BookStep, _: f64| {
        calls.set(calls.get() + 1);
        calls.get() < 3
    };
    let progress = BookProgress::new(&steps, &report);
    let done = s.family_book_with(Some(jan), &BookOptions::default(), &progress);
    assert!(done.is_err());
    assert_eq!(calls.get(), 3);
}

/// Marie (narozená 5. 9. 1867) se dvěma vlastními a dvěma nevlastními sourozenci.
fn with_siblings(death: &str) -> (Store, PersonId) {
    let mut s = Store::in_memory().unwrap();
    let marie = person(
        Sex::Female,
        "Marie",
        "Malá",
        vec![
            event("birth", "5.9.1867", "Písek"),
            event("death", death, ""),
        ],
    );
    let marie = s.create_person(&marie).unwrap();
    let mut add = |of, how, sex, given: &str, events| {
        let data = RelativeSource::New(person(sex, given, "Malý", events));
        s.add_relative(of, how, &data).unwrap()
    };
    let died = |date| vec![event("death", date, "Tábor")];
    let father = add(marie, Relative::Parent, Sex::Male, "Petr", died("1882"));
    add(marie, Relative::Parent, Sex::Female, "Jana", vec![]);
    let life = |b, d| vec![event("birth", b, "Tábor"), event("death", d, "Praha")];
    let sibling = Relative::Sibling;
    add(marie, sibling, Sex::Male, "Karel", life("1860", "1908"));
    add(marie, sibling, Sex::Male, "Josef", life("1872", "1910"));
    let half = Relative::HalfSibling { parent: father };
    add(marie, half, Sex::Female, "Anna", life("1880", "1881"));
    add(marie, half, Sex::Male, "Emil", life("1850", "1866"));
    (s, marie)
}

fn rows(s: &Store, id: PersonId) -> Vec<String> {
    let bio = s.biography(id, &BiographyOptions::default());
    let line = |t: &TimelineItem| {
        let age = t.age.clone().unwrap_or_default();
        format!("{} | {age} | {} | {} | {}", t.date, t.text, t.detail, t.own)
    };
    bio.unwrap().unwrap().timeline.iter().map(line).collect()
}

#[test]
fn timeline_has_siblings_and_unclear_death() {
    let (s, marie) = with_siblings("po 1908");
    assert_eq!(
        rows(&s, marie),
        [
            "5.9.1867 | 0 | Narození | Písek | true",
            "1872 | 5 | Narodil se bratr Josef Malý | Tábor | false",
            "1880 | 13 | Narodila se nevlastní sestra Anna Malý | Tábor | false",
            "1881 | 14 | Zemřela nevlastní sestra Anna Malý | Praha | false",
            "1882 | 15 | Zemřel otec Petr Malý | Tábor | false",
            "1908 | 41 | Zemřel bratr Karel Malý | Praha | false",
            "po 1908 | nejméně 41 | Úmrtí |  | true",
        ]
    );
}

#[test]
fn unclear_death_gives_one_limit_of_age() {
    let last = |death: &str| {
        let (s, marie) = with_siblings(death);
        let bio = s.biography(marie, &BiographyOptions::default());
        bio.unwrap().unwrap().paragraphs.pop().unwrap()
    };
    for (death, text) in [
        ("po 1908", "Zemřela po roce 1908 ve věku nejméně 41 let."),
        (
            "před 1908",
            "Zemřela před rokem 1908 ve věku nejvýš 40 let.",
        ),
        (
            "po 3.3.1908",
            "Zemřela po 3. 3. 1908 ve věku nejméně 40 let.",
        ),
        ("1908", "Zemřela roku 1908 ve věku 41 let."),
        ("po 1867", "Zemřela po roce 1867."),
    ] {
        assert_eq!(last(death).replace('\u{a0}', " "), text);
    }
}

#[test]
fn star_stays_with_the_year() {
    let text = "Její matka byla Johana Malá (*\u{a0}1839).";
    for width in 60..300 {
        for line in crate::calendar::doc::wrap(text, width as f32, 10.0, false) {
            assert!(!line.ends_with("(*"), "{width}: {line}");
        }
    }
}

#[test]
fn residence_has_street_and_years() {
    let mut s = Store::in_memory().unwrap();
    let residence = |date: &str, place: &str, note: &str| EventData {
        description: note.into(),
        ..event("residence", date, place)
    };
    let events = vec![
        residence("od 1942", "Lhota 31", ""),
        residence("", "Brno", "Dlouhá"),
        residence("1960", "Brno", "Krátká 70"),
        residence("od 1971 do 5.1980", "Písek", "Nová 21"),
        residence("", "", "u rodičů"),
    ];
    let id = s
        .create_person(&person(Sex::Male, "Jan", "Malý", events))
        .unwrap();
    let bio = s.biography(id, &BiographyOptions::default());
    let text = bio.unwrap().unwrap().paragraphs.join("\n");
    let expected = "Bydliště: Lhota 31 (od 1942), Brno, Dlouhá, Brno, Krátká 70 (1960), \
                    Písek, Nová 21 (od 1971 do 5/1980) a u rodičů.";
    assert!(text.contains(expected), "{text}");
    let row = "1960 |  | Bydliště | Brno, Krátká 70 | true".to_string();
    assert!(rows(&s, id).contains(&row), "{:?}", rows(&s, id));
}

#[test]
fn timeline_keeps_lines_of_notes_after_place() {
    let mut s = Store::in_memory().unwrap();
    let noted = |kind: &str, place: &str, note: &str| EventData {
        description: note.into(),
        ..event(kind, "1900", place)
    };
    let events = vec![
        noted("birth", "Písek", "první řádek\ndruhý řádek"),
        noted("occupation", "Praha", "kovář\nvyučen\nu otce"),
        noted("residence", "Brno", "Krátká 70\nu tety\nv podkroví"),
    ];
    let id = s
        .create_person(&person(Sex::Male, "Jan", "Malý", events))
        .unwrap();
    let rows = rows(&s, id);
    for detail in [
        "Písek\nprvní řádek\ndruhý řádek",
        "kovář, Praha\nvyučen\nu otce",
        "Brno, Krátká 70\nu tety\nv podkroví",
    ] {
        let cell = format!(" | {detail} | ");
        assert!(rows.iter().any(|r| r.contains(&cell)), "{detail}: {rows:?}");
    }
}

#[test]
fn page_abbreviation_is_not_doubled() {
    assert_eq!(page_label("12"), "str. 12");
    assert_eq!(page_label("12r"), "str. 12r");
    for own in ["str. 12", "fol. 12", "č. 87", "Gunnerside, arch 31"] {
        assert_eq!(page_label(own), own);
    }
}
