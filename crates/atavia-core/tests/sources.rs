//! Prameny, citace a osoby v roli u události.

use std::collections::BTreeMap;

use atavia_core::card::EventDetail;
use atavia_core::gedcom::{GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::MergeChoices;
use atavia_core::media::{MediaEdit, NewMedia};
use atavia_core::sources::{Citation, EventQuery, SourceData, SourceScope};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-sources-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn name(given: &str, surname: &str) -> Name {
    Name {
        kind: NameKind::Primary,
        given: given.into(),
        surname: surname.into(),
        prefix_title: String::new(),
        suffix_title: String::new(),
    }
}

fn tables(path: &std::path::Path) -> (i64, bool, bool, bool) {
    let conn = rusqlite::Connection::open(path).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    let has = |t: &str| -> bool {
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [t],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            > 0
    };
    let person_col = conn
        .prepare("SELECT person_id FROM event_detail LIMIT 0")
        .is_ok();
    (version, has("source"), has("citation"), person_col)
}

/// Soubor verze 3 se při otevření převede: přibudou prameny, citace
/// a odkaz na osobu u doplňujících údajů události. Údaje zůstanou.
#[test]
fn version_3_file_gets_sources() {
    let dir = temp_dir("migrate");
    let path = dir.join("v3.atavia");
    let id = {
        let mut s = Store::open(&path).unwrap();
        let id = s
            .add_person(Sex::Male, &[name("Jan", "Novák")], false)
            .unwrap();
        s.save_as(&path).unwrap();
        id
    };
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP TABLE citation; DROP TABLE source;
             DROP INDEX event_detail_person;
             ALTER TABLE event_detail DROP COLUMN person_id;",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
    }
    assert_eq!(tables(&path), (3, false, false, false));
    let s = Store::open(&path).unwrap();
    assert_eq!(s.person(id).unwrap().unwrap().names[0].given, "Jan");
    drop(s);
    assert_eq!(
        tables(&path),
        (atavia_core::store::SCHEMA_VERSION, true, true, true)
    );
    std::fs::remove_dir_all(dir).ok();
}

fn person(given: &str, surname: &str, sex: Sex, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: false,
        names: vec![name(given, surname)],
        events,
        ..Default::default()
    }
}

fn matrika() -> SourceData {
    SourceData {
        title: "Matrika N 1784–1830".into(),
        author: "Fara Mirotice".into(),
        repository: "SOA Třeboň".into(),
        call_number: "Mirotice 12".into(),
        url: "https://example.org/matrika/12".into(),
        note: "Latinsky".into(),
        scope: SourceScope {
            kinds: vec!["birth".into()],
            from: Some(1784),
            to: Some(1830),
            places: vec!["Mirotice".into(), "Obory".into()],
            volume: "XIX".into(),
        },
        document: String::new(),
    }
}

fn citation(source: i64, page: &str) -> Citation {
    Citation {
        source,
        page: page.into(),
        url: format!("https://example.org/snimek/{page}"),
        note: "zápis č. 3".into(),
        ..Default::default()
    }
}

/// Jan (pokřtěný, kmotr Karel propojený s osobou), pramen u křtu i u osoby.
fn sample() -> (Store, i64, i64, i64) {
    let mut s = Store::in_memory().unwrap();
    let karel = s
        .create_person(&person("Karel", "Kmotr", Sex::Male, vec![]))
        .unwrap();
    let src = s.create_source(&matrika()).unwrap();
    let mut jan = person(
        "Jan",
        "Novák",
        Sex::Male,
        vec![EventData {
            kind: "baptism".into(),
            date: "3.3.1800".into(),
            place: "Mirotice".into(),
            details: vec![
                EventDetail {
                    kind: "godparent".into(),
                    value: "Carolus Kmotr".into(),
                    person: Some(karel),
                },
                EventDetail {
                    kind: "witness".into(),
                    value: "Josef Svědek".into(),
                    person: None,
                },
            ],
            citations: Some(vec![citation(src, "fol. 12")]),
            ..Default::default()
        }],
    );
    jan.citations = Some(vec![citation(src, "fol. 40")]);
    let jan = s.create_person(&jan).unwrap();
    (s, jan, karel, src)
}

#[test]
fn sources_citations_and_roles() {
    let (mut s, jan, karel, src) = sample();
    let card = s.person_card(jan).unwrap().unwrap();
    let ev = &card.events[0];
    assert_eq!(ev.citations.len(), 1);
    assert_eq!(ev.citations[0].page, "fol. 12");
    assert_eq!(ev.details[0].person, Some(karel));
    assert_eq!(card.citations[0].page, "fol. 40");

    // Karel vidí, kde byl kmotrem
    let roles = s.person_card(karel).unwrap().unwrap().roles;
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0].role, "godparent");
    assert_eq!(roles[0].event_kind, "baptism");
    assert_eq!(roles[0].people[0].id, jan);

    let list = s.sources().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].citations, 2);
    assert_eq!(list[0].data, matrika());
    let uses = s.source_uses(src).unwrap();
    assert_eq!(uses.len(), 2);
    assert!(
        uses.iter()
            .any(|u| u.event_kind.as_deref() == Some("baptism"))
    );
    assert!(uses.iter().all(|u| u.people[0].id == jan));

    // uložení formuláře bez citací (None) je ponechá
    let mut data = person("Jan", "Novák", Sex::Male, vec![]);
    data.events = card
        .events
        .iter()
        .map(|e| EventData {
            id: Some(e.id),
            kind: e.kind.clone(),
            date: e.date.clone(),
            place: e.place.clone(),
            details: e.details.clone(),
            ..Default::default()
        })
        .collect();
    s.update_person(jan, &data).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations.len(), 1);
    assert_eq!(card.citations.len(), 1);
    assert_eq!(card.events[0].details[0].person, Some(karel));

    // smazání kmotra: jméno zůstane, odkaz zmizí
    s.delete_person(karel).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].details[0].value, "Carolus Kmotr");
    assert_eq!(card.events[0].details[0].person, None);
    s.undo().unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].details[0].person, Some(karel));

    // úprava a smazání pramene, Zpět vše vrátí
    let mut d = matrika();
    d.title = "Matrika N 1784–1831".into();
    s.update_source(src, &d).unwrap();
    assert_eq!(s.sources().unwrap()[0].data.title, "Matrika N 1784–1831");
    assert!(s.update_source(src, &SourceData::default()).is_err());
    s.delete_source(src).unwrap();
    assert!(s.sources().unwrap().is_empty());
    assert!(
        s.person_card(jan).unwrap().unwrap().events[0]
            .citations
            .is_empty()
    );
    s.undo().unwrap();
    assert_eq!(
        s.person_card(jan).unwrap().unwrap().events[0]
            .citations
            .len(),
        1
    );
}

#[test]
fn merging_sources_moves_citations() {
    let (mut s, jan, _, src) = sample();
    let other = s
        .create_source(&SourceData {
            title: "Matrika N (duplicitní)".into(),
            ..Default::default()
        })
        .unwrap();
    let mut data = person("Petr", "Novák", Sex::Male, vec![]);
    data.citations = Some(vec![citation(other, "1")]);
    s.create_person(&data).unwrap();
    s.merge_sources(src, other).unwrap();
    let list = s.sources().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].citations, 3);
    assert_eq!(s.person_card(jan).unwrap().unwrap().citations.len(), 1);
}

/// Prameny, citace a propojené osoby projdou exportem a importem GEDCOM v obou verzích.
#[test]
fn gedcom_roundtrip_keeps_sources() {
    let (s, _, _, _) = sample();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap()
            .text;
        assert!(text.contains("SOA Třeboň"), "{text}");
        let mut copy = Store::in_memory().unwrap();
        copy.import_gedcom(
            &atavia_core::gedcom::parse::parse(text.as_bytes()),
            "x",
            atavia_core::gedcom::MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
        let sources = copy.sources().unwrap();
        assert_eq!(sources.len(), 1, "{version:?}");
        assert_eq!(sources[0].data, matrika(), "{version:?}");
        let people = copy.person_summaries().unwrap();
        let id = |g: &str| people.iter().find(|p| p.given == g).unwrap().id;
        let card = copy.person_card(id("Jan")).unwrap().unwrap();
        let ev = &card.events[0];
        assert_eq!(ev.citations.len(), 1, "{version:?}");
        assert_eq!(ev.citations[0].page, "fol. 12");
        assert_eq!(ev.citations[0].url, "https://example.org/snimek/fol. 12");
        assert_eq!(ev.citations[0].note, "zápis č. 3");
        assert_eq!(card.citations[0].page, "fol. 40", "{version:?}");
        let godparent = ev.details.iter().find(|d| d.kind == "godparent").unwrap();
        assert_eq!(godparent.value, "Carolus Kmotr", "{version:?}");
        assert_eq!(godparent.person, Some(id("Karel")), "{version:?}");
        // GEDCOM 5.5.1 zná jen svědky jako text (_WITN), proto „witnesses“
        let witness = ev
            .details
            .iter()
            .find(|d| d.kind.starts_with("witness"))
            .unwrap();
        assert_eq!(witness.value, "Josef Svědek", "{version:?}");
    }
}

/// Spojení rodokmenů převezme prameny, citace i propojené kmotry
/// a nezruší propojení v tomto rodokmenu.
#[test]
fn merging_trees_keeps_sources_and_links() {
    let (mut this, jan, karel, _) = sample();
    let (other, ojan, okarel, _) = sample();
    // druhý rodokmen má navíc Annu s vlastním pramenem a kmotrem Karlem
    let mut other = other;
    let src2 = other
        .create_source(&SourceData {
            title: "Sčítání lidu 1921".into(),
            ..Default::default()
        })
        .unwrap();
    other
        .create_person(&person(
            "Anna",
            "Nová",
            Sex::Female,
            vec![EventData {
                kind: "baptism".into(),
                date: "1.1.1801".into(),
                details: vec![EventDetail {
                    kind: "godparent".into(),
                    value: "Karel Kmotr".into(),
                    person: Some(okarel),
                }],
                citations: Some(vec![citation(src2, "8")]),
                ..Default::default()
            }],
        ))
        .unwrap();
    let pairs: BTreeMap<i64, i64> = [(ojan, jan), (okarel, karel)].into();
    this.merge_from(&other, &pairs, &MergeChoices::new(), "druhý")
        .unwrap();

    // stejná matrika se nezaložila dvakrát, sčítání přibylo
    let sources = this.sources().unwrap();
    assert_eq!(sources.len(), 2);
    // u Jana se citace nezdvojily a kmotr zůstal propojený
    let card = this.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations.len(), 1);
    assert_eq!(card.citations.len(), 1);
    assert_eq!(card.events[0].details[0].person, Some(karel));
    // Anna má citaci a kmotr je propojený s Karlem tohoto rodokmenu
    let anna = this
        .person_summaries()
        .unwrap()
        .into_iter()
        .find(|p| p.given == "Anna")
        .unwrap()
        .id;
    let card = this.person_card(anna).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].page, "8");
    let census = sources
        .iter()
        .find(|s| s.data.title == "Sčítání lidu 1921")
        .unwrap();
    assert_eq!(card.events[0].citations[0].source, census.id);
    assert_eq!(card.events[0].details[0].person, Some(karel));
    assert_eq!(this.person_card(karel).unwrap().unwrap().roles.len(), 2);
}

/// Obrázek z fotek (výřez z matriky) připojený jako pramen k události i k osobě:
/// je na kartě, jde vrátit, neduplikuje se a smazáním obrázku citace zůstane.
#[test]
fn citation_with_image_from_photos() {
    let dir = temp_dir("image");
    let file = dir.join("matrika-vyrez.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\nnot a real image").unwrap();
    let (mut s, jan, _, src) = sample();
    let media = s
        .add_media(
            Some(jan),
            &[atavia_core::media::NewMedia {
                path: file.to_string_lossy().into(),
                kind: "document".into(),
                title: "Křest Jana".into(),
                year: String::new(),
                comment: String::new(),
                link: false,
                shrink: false,
            }],
        )
        .unwrap()[0];
    let baptism = s.person_card(jan).unwrap().unwrap().events[0].id;

    s.cite_with_media(jan, Some(baptism), src, " fol. 99 ", media)
        .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    let cites = &card.events[0].citations;
    assert_eq!(cites.len(), 2);
    assert_eq!(cites[1].page, "fol. 99");
    assert_eq!(cites[1].images, vec![media]);
    assert_eq!(
        cites[0].images,
        Vec::<i64>::new(),
        "starší citace zůstane bez obrázku"
    );

    // ke stejné citaci (pramen a strana) se obrázek jen doplní
    s.cite_with_media(jan, Some(baptism), src, "fol. 12", media)
        .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations.len(), 2);
    assert_eq!(card.events[0].citations[0].images, vec![media]);

    // k osobě obecně
    s.cite_with_media(jan, None, src, "", media).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.citations.last().unwrap().images, vec![media]);

    // Zpět vrátí poslední krok
    s.undo().unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert!(card.citations.iter().all(|c| c.images.is_empty()));

    // citace z formuláře (osoba, události) obrázek uloží
    let mut cited = citation(src, "fol. 7");
    cited.images = vec![media];
    let mut petr = person(
        "Petr",
        "Novák",
        Sex::Male,
        vec![EventData {
            kind: "birth".into(),
            date: "1802".into(),
            citations: Some(vec![cited.clone()]),
            ..Default::default()
        }],
    );
    petr.citations = Some(vec![cited]);
    let petr = s.create_person(&petr).unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].images, vec![media]);
    assert_eq!(card.citations[0].images, vec![media]);

    // cizí událost ani neexistující obrázek nejdou
    let other = s
        .create_person(&person(
            "Eva",
            "Jiná",
            Sex::Female,
            vec![EventData {
                kind: "birth".into(),
                date: "1801".into(),
                ..Default::default()
            }],
        ))
        .unwrap();
    let eva_birth = s.person_card(other).unwrap().unwrap().events[0].id;
    assert!(
        s.cite_with_media(jan, Some(eva_birth), src, "", media)
            .is_err()
    );
    assert!(s.cite_with_media(jan, None, src, "", media + 100).is_err());

    // smazaný obrázek: citace zůstane, jen bez obrázku
    s.delete_media(&[media]).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations.len(), 2);
    assert!(card.events[0].citations.iter().all(|c| c.images.is_empty()));
}

/// Obrázek u citace přežije export a import GEDCOM (OBJE pod SOUR).
#[test]
fn gedcom_keeps_citation_image() {
    let dir = temp_dir("gedcom-image");
    let file = dir.join("rodny-list.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\nnot a real image").unwrap();
    let (mut s, jan, _, src) = sample();
    // obrázek není přiřazený k žádné osobě, je jen u pramene
    let media = s
        .add_media(
            None,
            &[atavia_core::media::NewMedia {
                path: file.to_string_lossy().into(),
                kind: "document".into(),
                title: "Rodný list".into(),
                year: String::new(),
                comment: String::new(),
                link: true,
                shrink: false,
            }],
        )
        .unwrap()[0];
    let baptism = s.person_card(jan).unwrap().unwrap().events[0].id;
    s.cite_with_media(jan, Some(baptism), src, "fol. 12", media)
        .unwrap();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap()
            .text;
        assert!(text.contains(&format!("3 OBJE @M{media}@")), "{text}");
        let mut copy = Store::in_memory().unwrap();
        copy.import_gedcom(
            &atavia_core::gedcom::parse::parse(text.as_bytes()),
            "x",
            atavia_core::gedcom::MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
        let people = copy.person_summaries().unwrap();
        let id = people.iter().find(|p| p.given == "Jan").unwrap().id;
        let card = copy.person_card(id).unwrap().unwrap();
        let m = card.events[0].citations[0].images.first().copied();
        assert!(m.is_some(), "{version:?}");
        let title: String = copy
            .all_media()
            .unwrap()
            .into_iter()
            .find(|x| Some(x.id) == m)
            .unwrap()
            .title;
        assert_eq!(title, "Rodný list", "{version:?}");
    }
}

/// Zpětná kompatibilita: obrázek u citace nezvýší verzi souboru, takže rodokmen
/// otevře i starší verze programu (soubor verze 7). Soubor ze starší verze
/// (citace bez obrázku) se otevře a citace zůstanou.
#[test]
fn citation_image_keeps_file_readable_by_older_versions() {
    let dir = temp_dir("compat");
    let path = dir.join("strom.atavia");
    let (s, jan, _, _) = sample();
    s.save_as(&path).unwrap();
    drop(s);
    {
        // soubor, jak ho uloží verze bez obrázků u citací
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE citation_image;
             ALTER TABLE citation RENAME TO citation_new;
             CREATE TABLE citation (
                 id        INTEGER PRIMARY KEY,
                 source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
                 event_id  INTEGER REFERENCES event(id) ON DELETE CASCADE,
                 person_id INTEGER REFERENCES person(id) ON DELETE CASCADE,
                 position  INTEGER NOT NULL DEFAULT 0,
                 page      TEXT NOT NULL DEFAULT '',
                 url       TEXT NOT NULL DEFAULT '',
                 note      TEXT NOT NULL DEFAULT ''
             );
             INSERT INTO citation SELECT id, source_id, event_id, person_id, position, page, url, note
               FROM citation_new;
             DROP TABLE citation_new;",
        )
        .unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, 7);
    }
    let mut s = Store::open(&path).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].page, "fol. 12");
    assert_eq!(card.citations[0].page, "fol. 40");
    let src = card.citations[0].source;
    let media = s
        .add_media(
            Some(jan),
            &[atavia_core::media::NewMedia {
                path: path.to_string_lossy().into(),
                kind: "file".into(),
                title: "x".into(),
                year: String::new(),
                comment: String::new(),
                link: true,
                shrink: false,
            }],
        )
        .unwrap()[0];
    s.cite_with_media(jan, None, src, "", media).unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    // verze 7 = poslední verze, kterou zná program bez obrázků u citací
    assert_eq!(v, 7, "obrázek u citace nesmí soubor označit za novější");
    // starší program čte a zapisuje citace s vyjmenovanými sloupci
    let pages: Vec<String> = conn
        .prepare("SELECT page FROM citation WHERE person_id = ?1 ORDER BY position")
        .unwrap()
        .query_map([jan], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(pages.len(), 2);
    conn.execute(
        "INSERT INTO citation (source_id, person_id, position, page, url, note) VALUES (?1, ?2, 5, 'p', '', '')",
        rusqlite::params![src, jan],
    )
    .unwrap();
}

fn query(kind: &str, date: &str, place: &str) -> EventQuery {
    EventQuery {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
    }
}

/// K události se nabídnou prameny, které sedí (druh, rok, obec), i podle rozsahu
/// odhadnutého z citací; ostatní citované prameny jako naposledy použité.
#[test]
fn suggests_fitting_and_recent_sources() {
    let (mut s, _, _, matrika) = sample();
    // pramen bez rozsahu, citovaný u úmrtí v Mirotících 1845
    let zemreli = s
        .create_source(&SourceData {
            title: "Kniha Z".into(),
            ..Default::default()
        })
        .unwrap();
    let mut petr = person(
        "Petr",
        "Novák",
        Sex::Male,
        vec![EventData {
            kind: "death".into(),
            date: "1845".into(),
            place: "Mirotice".into(),
            citations: Some(vec![citation(zemreli, "5")]),
            ..Default::default()
        }],
    );
    petr.living = false;
    s.create_person(&petr).unwrap();
    let out = s
        .suggest_sources(&[
            query("baptism", "1801", "Obory, Písek"),
            query("burial", "12. 1. 1848", "Mirotice"),
            query("residence", "1801", "Obory"),
        ])
        .unwrap();
    assert_eq!(out[0].fits, vec![matrika]);
    assert_eq!(out[0].recent, vec![zemreli]);
    assert_eq!(out[1].fits, vec![zemreli]);
    assert!(out[2].fits.is_empty());
    assert_eq!(out[2].recent, vec![zemreli, matrika]);
    let list = s.sources().unwrap();
    let z = list.iter().find(|x| x.id == zemreli).unwrap();
    assert_eq!(z.inferred.kinds, vec!["death".to_string()]);
    assert_eq!((z.inferred.from, z.inferred.to), (Some(1845), Some(1845)));
    assert_eq!(z.last_page, "5");
}

/// Rozsah pramene je v nových sloupcích bez zvýšení verze: soubor bez nich se otevře
/// (sloupce přibudou) a starší verze, která je nezná, soubor dál otevře a zapisuje.
#[test]
fn source_scope_keeps_file_readable_by_older_versions() {
    let dir = temp_dir("scope-compat");
    let path = dir.join("strom.atavia");
    let (s, _, _, src) = sample();
    s.save_as(&path).unwrap();
    drop(s);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "ALTER TABLE source DROP COLUMN scope_kinds;
             ALTER TABLE source DROP COLUMN scope_from;
             ALTER TABLE source DROP COLUMN scope_to;
             ALTER TABLE source DROP COLUMN scope_places;
             ALTER TABLE source DROP COLUMN volume;",
        )
        .unwrap();
        // starší verze zakládá pramen jen se svými sloupci
        conn.execute(
            "INSERT INTO source (title, author, repository, call_number, url, note)
             VALUES ('Sčítání 1921', '', '', '', '', '')",
            [],
        )
        .unwrap();
    }
    let s = Store::open(&path).unwrap();
    let list = s.sources().unwrap();
    assert_eq!(list.len(), 2);
    let m = list.iter().find(|x| x.id == src).unwrap();
    assert!(m.data.scope.is_empty());
    assert_eq!(m.inferred.kinds, vec!["birth".to_string()]);
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, atavia_core::store::SCHEMA_VERSION);
    // zápis, jak ho dělá starší verze (bez nových sloupců), projde
    conn.execute("UPDATE source SET title = 'Matrika N' WHERE id = ?1", [src])
        .unwrap();
    std::fs::remove_dir_all(dir).ok();
}

/// Archiv se přejmenuje u všech pramenů, které ho mají, jedním krokem historie.
#[test]
fn renames_repository_everywhere() {
    let mut s = Store::in_memory().unwrap();
    for (title, repository) in [("A", "SOA Třeboň"), ("B", "SOA Třeboň "), ("C", "Brno")] {
        s.create_source(&SourceData {
            title: title.into(),
            repository: repository.into(),
            ..Default::default()
        })
        .unwrap();
    }
    let all = |s: &Store| -> Vec<String> {
        s.sources()
            .unwrap()
            .into_iter()
            .map(|x| x.data.repository)
            .collect()
    };
    let new = "Státní oblastní archiv v Třeboni";
    assert_eq!(s.rename_repository("SOA Třeboň", new).unwrap(), 2);
    assert_eq!(all(&s), [new, new, "Brno"]);
    assert_eq!(s.rename_repository("", new).unwrap(), 0);
    s.undo().unwrap();
    assert_eq!(all(&s), ["SOA Třeboň", "SOA Třeboň", "Brno"]);
}

/// Zápis přes dvě stránky: citace má víc obrázků v pořadí; první zůstane i ve sloupci,
/// který čtou starší verze. Smazaný obrázek z citace zmizí, ostatní zůstanou.
#[test]
fn citation_keeps_several_images_in_order() {
    let (mut s, _, _, src) = sample();
    let a = s
        .add_citation_image("", "PNG", b"\x89PNG strana 1")
        .unwrap();
    let b = s
        .add_citation_image("Strana 2", "png", b"\x89PNG strana 2")
        .unwrap();
    assert!(s.add_citation_image("", "png", b"").is_err());
    let mut cited = citation(src, "pag. 75");
    cited.images = vec![b, a];
    let petr = s
        .create_person(&person(
            "Petr",
            "Novák",
            Sex::Male,
            vec![EventData {
                kind: "birth".into(),
                date: "1860".into(),
                citations: Some(vec![cited]),
                ..Default::default()
            }],
        ))
        .unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].images, vec![b, a]);
    let media = s.all_media().unwrap();
    let title = |id: i64| media.iter().find(|m| m.id == id).unwrap().title.clone();
    assert_eq!(title(a), "Výřez z pramene");
    assert_eq!(title(b), "Strana 2");
    // další obrázek ke stejné citaci (pramen a strana) se připojí na konec
    let c = s
        .add_citation_image("", "png", b"\x89PNG strana 3")
        .unwrap();
    s.cite_with_media(petr, Some(card.events[0].id), src, "pag. 75", c)
        .unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].images, vec![b, a, c]);
    // starší verze čte jen první obrázek
    let dir = temp_dir("images");
    let path = dir.join("strom.atavia");
    s.save_as(&path).unwrap();
    let first: Option<i64> = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT media_id FROM citation WHERE id = ?1",
            [card.events[0].citations[0].id.unwrap()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first, Some(b));
    s.delete_media(&[b]).unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].images, vec![a, c]);
    std::fs::remove_dir_all(dir).ok();
}

/// „Hledej v…“: pramen se přidá k události bez strany, podruhé se nezdvojí.
#[test]
fn cite_event_adds_source_once() {
    let (mut s, jan, _, src) = sample();
    let card = s.person_card(jan).unwrap().unwrap();
    let ev = card.events[0].id;
    let before = card.events[0].citations.len();
    s.cite_event(ev, src).unwrap();
    s.cite_event(ev, src).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.events[0].citations.len(), before + 1);
    assert!(s.cite_event(ev, src + 100).is_err());
    assert!(s.cite_event(ev + 1000, src).is_err());
}

/// Zápis z narození vnuka (s výřezem) se dědovi nabídne nahoře; stejný zápis
/// u dvou událostí je v nabídce jednou.
#[test]
fn citation_entries_prefer_relatives_and_merge_duplicates() {
    use atavia_core::edit::{Relative, RelativeSource};
    let (mut s, jan, _karel, src) = sample();
    let other = s
        .create_source(&SourceData {
            title: "Kniha Z".into(),
            ..Default::default()
        })
        .unwrap();
    // cizí osoba s novějším zápisem
    s.create_person(&person(
        "Petr",
        "Cizí",
        Sex::Male,
        vec![EventData {
            kind: "death".into(),
            date: "1845".into(),
            citations: Some(vec![citation(other, "5")]),
            ..Default::default()
        }],
    ))
    .unwrap();
    let otec = s
        .add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person("Josef", "Novák", Sex::Male, vec![])),
        )
        .unwrap();
    let ded = s
        .add_relative(
            otec,
            Relative::Parent,
            &RelativeSource::New(person("Václav", "Novák", Sex::Male, vec![])),
        )
        .unwrap();
    let img = s.add_citation_image("Výřez", "png", b"\x89PNG").unwrap();
    // otec: tentýž zápis jako Janův křest (bez výřezu) a bydliště ze zápisu s výřezem
    let mut od = person(
        "Josef",
        "Novák",
        Sex::Male,
        vec![EventData {
            kind: "residence".into(),
            place: "Zhoř 19".into(),
            citations: Some(vec![Citation {
                images: vec![img],
                ..citation(src, "pag. 75")
            }]),
            ..Default::default()
        }],
    );
    od.citations = Some(vec![citation(src, "fol. 12")]);
    s.update_person(otec, &od).unwrap();

    let entries = s.citation_entries(Some(ded)).unwrap();
    // otcovy zápisy (vzdálenost 1) jsou nahoře, cizí na konci
    assert!(entries[..2].iter().all(|e| e.distance == Some(1)));
    let bydliste = entries.iter().find(|e| e.page == "pag. 75").unwrap();
    assert_eq!(bydliste.images, vec![img]);
    assert_eq!(bydliste.event_kind.as_deref(), Some("residence"));
    assert_eq!(entries.last().unwrap().source, other);
    let fol12: Vec<_> = entries.iter().filter(|e| e.page == "fol. 12").collect();
    assert_eq!(fol12.len(), 1, "stejný zápis je v nabídce jednou");
    assert_eq!(fol12[0].distance, Some(1));
    // sdílený zápis zná všechny osoby i údaje, u kterých je
    let ids: Vec<_> = fol12[0].people.iter().map(|p| p.id).collect();
    assert!(ids.contains(&jan) && ids.contains(&otec));
    assert!(fol12[0].uses.iter().any(|u| u.people == [otec]));
    assert!(fol12[0].uses.iter().any(|u| u.people == [jan]));
    let cizi = entries.iter().find(|e| e.source == other).unwrap();
    assert_eq!(cizi.distance, None);
    // bez osoby: od naposledy přidaných
    let all = s.citation_entries(None).unwrap();
    assert!(all.iter().all(|e| e.distance.is_none()));
}

/// Výběr z rodokmenu se řadí podle lidí: rodiče před partnerem a dětmi, pak vzdálenější,
/// a ví, komu patří fotky bez pramene.
#[test]
fn pick_context_orders_relatives_and_knows_photo_owners() {
    use atavia_core::edit::{Relative, RelativeSource};
    let mut s = Store::in_memory().unwrap();
    let new = |given: &str, sex| RelativeSource::New(person(given, "Novák", sex, vec![]));
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, vec![]))
        .unwrap();
    let mut add = |of, rel, given: &str, sex| s.add_relative(of, rel, &new(given, sex)).unwrap();
    let zena = add(jan, Relative::Partner, "Anna", Sex::Female);
    let otec = add(jan, Relative::Parent, "Josef", Sex::Male);
    let ded = add(otec, Relative::Parent, "Václav", Sex::Male);
    let cizi = s
        .create_person(&person("Petr", "Cizí", Sex::Male, vec![]))
        .unwrap();

    // na rozměry stačí hlavička PNG
    let png = |w: u32, h: u32| {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        out.extend(w.to_be_bytes());
        out.extend(h.to_be_bytes());
        out.extend([8, 0, 0, 0, 0, 0, 0, 0, 0]);
        out
    };
    let page = s
        .add_citation_image("Stránka", "png", &png(300, 200))
        .unwrap();
    let strip = s.add_citation_image("Výřez", "png", &png(600, 60)).unwrap();
    s.assign_media(&[page], &[cizi]).unwrap();

    let ctx = s.pick_context(&[jan], None).unwrap();
    let near: Vec<_> = ctx.near.iter().map(|k| (k.id, k.distance)).collect();
    assert_eq!(near, [(otec, 1), (zena, 1), (ded, 2)]);
    assert_eq!(ctx.near[0].name, "otec");
    assert_eq!(ctx.near[2].name, "děd z otcovy strany");
    assert_eq!(ctx.owners, [(page, cizi)]);
    assert!(ctx.near.iter().all(|k| k.of.is_none()));
    assert!(s.pick_context(&[], None).unwrap().near.is_empty());

    // svatba: osoby se poznají ze svazku, příbuzní jsou obou a je u nich, čí jsou
    let tchan = s
        .add_relative(zena, Relative::Parent, &new("Karel", Sex::Male))
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    let syn = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &new("Petr", Sex::Male),
        )
        .unwrap();
    let ctx = s.pick_context(&[], Some(family)).unwrap();
    assert_eq!(ctx.current, [jan, zena]);
    let near: Vec<_> = ctx
        .near
        .iter()
        .map(|k| (k.id, k.name.as_str(), k.of))
        .collect();
    assert_eq!(
        near,
        [
            (otec, "otec", Some(jan)),
            (syn, "syn", None),
            (tchan, "otec", Some(zena)),
            (ded, "děd z otcovy strany", Some(jan)),
        ]
    );
    assert_eq!(s.clipping_images(&[page, strip]).unwrap(), [strip]);
}

/// Nabídka obsahuje všechny zápisy, i ty nejstarší ve velkém rodokmenu (hledá se v nich).
#[test]
fn citation_entries_return_every_record() {
    let mut s = Store::in_memory().unwrap();
    let src = s.create_source(&matrika()).unwrap();
    for i in 0..450 {
        let mut p = person("Jan", "Novák", Sex::Male, vec![]);
        p.citations = Some(vec![citation(src, &format!("fol. {i}"))]);
        s.create_person(&p).unwrap();
    }
    let all = s.citation_entries(None).unwrap();
    assert_eq!(all.len(), 450);
    assert_eq!(all.last().unwrap().page, "fol. 0");
}

/// Převzatý zápis se sdílí: oprava přepisu u jedné osoby platí i u druhé; po odpojení už ne.
/// Sdílení vydrží uložení a znovuotevření souboru.
#[test]
fn shared_citation_propagates_edits_until_detached() {
    let mut s = Store::in_memory().unwrap();
    let src = s.create_source(&matrika()).unwrap();
    let img = s.add_citation_image("Výřez", "png", b"\x89PNG").unwrap();
    let birth = |citations: Vec<Citation>| EventData {
        kind: "birth".into(),
        date: "3.2.1860".into(),
        citations: Some(citations),
        ..Default::default()
    };
    let jan = s
        .create_person(&person(
            "Jan",
            "Doležal",
            Sex::Male,
            vec![birth(vec![Citation {
                note: "chybný přepis".into(),
                images: vec![img],
                ..citation(src, "pag. 75")
            }])],
        ))
        .unwrap();
    let jan_cit = s.person_card(jan).unwrap().unwrap().events[0].citations[0].clone();
    let otec = s
        .create_person(&person("Josef", "Doležal", Sex::Male, vec![]))
        .unwrap();
    // otec: bydliště z téhož zápisu („Použít zápis, který už máte“)
    let residence = |c: Citation| EventData {
        kind: "residence".into(),
        place: "Zhoř 19".into(),
        citations: Some(vec![c]),
        ..Default::default()
    };
    let reused = Citation {
        id: None,
        share: None,
        shared: 0,
        share_with: jan_cit.id,
        ..jan_cit.clone()
    };
    s.update_person(
        otec,
        &person("Josef", "Doležal", Sex::Male, vec![residence(reused)]),
    )
    .unwrap();
    let otec_ev = s.person_card(otec).unwrap().unwrap().events[0].clone();
    let otec_cit = otec_ev.citations[0].clone();
    assert!(otec_cit.share.is_some());
    assert_eq!(otec_cit.shared, 1);
    let jan_card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(jan_card.events[0].citations[0].share, otec_cit.share);

    // oprava přepisu u otce se projeví i u Jana
    let edit_otec = |s: &mut Store, c: Citation| {
        let ev = EventData {
            id: Some(otec_ev.id),
            ..residence(c)
        };
        s.update_person(otec, &person("Josef", "Doležal", Sex::Male, vec![ev]))
            .unwrap();
    };
    edit_otec(
        &mut s,
        Citation {
            note: "opravený přepis".into(),
            ..otec_cit.clone()
        },
    );
    let jan_c = s.person_card(jan).unwrap().unwrap().events[0].citations[0].clone();
    assert_eq!(jan_c.note, "opravený přepis");
    assert_eq!(jan_c.images, vec![img]);
    assert_eq!(jan_c.page, "pag. 75");

    // sdílení vydrží uložení a otevření
    let dir = temp_dir("shared");
    let path = dir.join("strom.atavia");
    s.save_as(&path).unwrap();
    drop(s);
    let mut s = Store::open(&path).unwrap();
    let otec_cit = s.person_card(otec).unwrap().unwrap().events[0].citations[0].clone();
    assert_eq!(otec_cit.shared, 1);

    // po odpojení se oprava u otce Jana netýká
    edit_otec(
        &mut s,
        Citation {
            note: "jen u otce".into(),
            share: None,
            ..otec_cit
        },
    );
    let jan_c = s.person_card(jan).unwrap().unwrap().events[0].citations[0].clone();
    assert_eq!(jan_c.note, "opravený přepis");
    assert_eq!(jan_c.shared, 0);
}

/// Tentýž sdílený zápis u dvou událostí jedné osoby: oprava jedné v témže formuláři
/// se nepřepíše zpět původním obsahem druhé.
#[test]
fn shared_citation_edit_wins_within_one_form() {
    let mut s = Store::in_memory().unwrap();
    let src = s.create_source(&matrika()).unwrap();
    let ev = |kind: &str, c: Citation| EventData {
        kind: kind.into(),
        date: "1860".into(),
        citations: Some(vec![c]),
        ..Default::default()
    };
    let jan = s
        .create_person(&person(
            "Jan",
            "Doležal",
            Sex::Male,
            vec![ev("birth", citation(src, "pag. 75"))],
        ))
        .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    let first = card.events[0].citations[0].clone();
    let with_id = |e: &atavia_core::card::CardEvent, c: Citation| EventData {
        id: Some(e.id),
        ..ev(&e.kind, c)
    };
    // křest ze stejného zápisu
    let shared = Citation {
        id: None,
        share_with: first.id,
        ..first.clone()
    };
    s.update_person(
        jan,
        &person(
            "Jan",
            "Doležal",
            Sex::Male,
            vec![
                with_id(&card.events[0], first.clone()),
                ev("baptism", shared),
            ],
        ),
    )
    .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    let (b, k) = (&card.events[0], &card.events[1]);
    assert_eq!(b.citations[0].shared, 1);
    // oprava jen u narození; křest ve formuláři má původní text
    s.update_person(
        jan,
        &person(
            "Jan",
            "Doležal",
            Sex::Male,
            vec![
                with_id(
                    b,
                    Citation {
                        note: "opraveno".into(),
                        ..b.citations[0].clone()
                    },
                ),
                with_id(k, k.citations[0].clone()),
            ],
        ),
    )
    .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert!(
        card.events
            .iter()
            .all(|e| e.citations[0].note == "opraveno")
    );
}

#[test]
fn source_manager_counts_shared_record_once_and_detaches() {
    let mut s = Store::in_memory().unwrap();
    let src = s.create_source(&matrika()).unwrap();
    let birth = |citations: Vec<Citation>| EventData {
        kind: "birth".into(),
        date: "3.2.1860".into(),
        citations: Some(citations),
        ..Default::default()
    };
    let jan = s
        .create_person(&person(
            "Jan",
            "Doležal",
            Sex::Male,
            vec![birth(vec![citation(src, "pag. 75")])],
        ))
        .unwrap();
    let jan_cit = s.person_card(jan).unwrap().unwrap().events[0].citations[0].clone();
    let shared = |c: &Citation| Citation {
        id: None,
        share: None,
        shared: 0,
        share_with: c.id,
        ..c.clone()
    };
    for name in ["Josef", "Anna"] {
        s.create_person(&person(
            name,
            "Doležal",
            Sex::Unknown,
            vec![birth(vec![shared(&jan_cit)])],
        ))
        .unwrap();
    }
    // a jeden samostatný zápis
    s.create_person(&person(
        "Marie",
        "Doležalová",
        Sex::Female,
        vec![birth(vec![citation(src, "pag. 80")])],
    ))
    .unwrap();
    let info = |s: &Store| {
        s.sources()
            .unwrap()
            .into_iter()
            .find(|i| i.id == src)
            .unwrap()
    };
    assert_eq!((info(&s).records, info(&s).citations), (2, 4));
    let uses = s.source_uses(src).unwrap();
    let share = uses[0].share;
    assert!(share.is_some());
    assert_eq!(uses.iter().filter(|u| u.share == share).count(), 3);

    // odpojení ve správě pramenů: zápis se stane samostatným
    s.detach_citation(uses[0].citation).unwrap();
    assert_eq!(info(&s).records, 3);
    // po odpojení dalšího zbude ve skupině jediná citace, ani ta už není sdílená
    let still: Vec<_> = s
        .source_uses(src)
        .unwrap()
        .into_iter()
        .filter(|u| u.share.is_some())
        .collect();
    assert_eq!(still.len(), 2);
    s.detach_citation(still[0].citation).unwrap();
    assert!(
        s.source_uses(src)
            .unwrap()
            .iter()
            .all(|u| u.share.is_none())
    );
    assert_eq!(info(&s).records, 4);
    // krok jde vrátit
    s.undo().unwrap();
    assert_eq!(info(&s).records, 3);
}

#[test]
fn registry_notes_convert_to_one_source_per_book() {
    use atavia_core::card::CardNote;
    let mut s = Store::in_memory().unwrap();
    let birth = EventData {
        kind: "birth".into(),
        date: "3.2.1860".into(),
        ..Default::default()
    };
    let with_note = |given: &str, events: Vec<EventData>, text: &str| PersonData {
        notes: vec![CardNote {
            kind: "registry".into(),
            text: text.into(),
        }],
        ..person(given, "Doležal", Sex::Male, events)
    };
    let jan = s
        .create_person(&with_note(
            "Jan",
            vec![birth.clone()],
            "Narození: Matrika N Zhoř 1843–1890, fol. 75\nOtec: Josef, chalupník\n\nbratr dědečka",
        ))
        .unwrap();
    let josef = s
        .create_person(&with_note(
            "Josef",
            vec![],
            "N: matrika N Zhoř 1843-1890, fol. 12 https://example.org/sken/12",
        ))
        .unwrap();
    assert_eq!(s.registry_note_count().unwrap(), 2);
    let plan = s.registry_plan().unwrap();
    // jedna kniha pro oba, nepoznaný řádek zvlášť na konci
    assert_eq!(plan.len(), 2);
    assert!(plan[0].recognized && plan[0].source.is_none());
    assert_eq!(plan[0].lines.len(), 2);
    assert!(!plan[1].recognized);
    assert_eq!(plan[1].lines[0].text, "bratr dědečka");
    let jan_line = plan[0].lines.iter().find(|l| l.person == jan).unwrap();
    assert!(jan_line.event.is_some());

    // převede se jen poznaná kniha, převedené řádky z poznámky zmizí
    let n = s.apply_registry(&plan[..1], true).unwrap();
    assert_eq!(n, 2);
    let sources = s.sources().unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].data.title, "Matrika N Zhoř 1843–1890");
    let jan_card = s.person_card(jan).unwrap().unwrap();
    let c = &jan_card.events[0].citations[0];
    assert_eq!(c.page, "fol. 75");
    assert_eq!(
        c.note,
        "Narození: Matrika N Zhoř 1843–1890, fol. 75\nOtec: Josef, chalupník"
    );
    assert_eq!(
        jan_card
            .notes
            .iter()
            .find(|n| n.kind == "registry")
            .unwrap()
            .text,
        "bratr dědečka"
    );
    let josef_card = s.person_card(josef).unwrap().unwrap();
    assert_eq!(josef_card.citations[0].url, "https://example.org/sken/12");
    assert!(josef_card.notes.iter().all(|n| n.kind != "registry"));

    // druhý převod najde existující pramen; celý převod jde vrátit
    s.undo().unwrap();
    assert!(s.sources().unwrap().is_empty());
    assert_eq!(s.registry_note_count().unwrap(), 2);
}

#[test]
fn registry_notes_in_use_follow_edits() {
    use atavia_core::card::CardNote;
    let mut s = Store::in_memory().unwrap();
    let note = |kind: &str, text: &str| PersonData {
        notes: vec![CardNote {
            kind: kind.into(),
            text: text.into(),
        }],
        ..person("Jan", "Doležal", Sex::Male, vec![])
    };
    assert!(!s.uses_registry_notes().unwrap());
    let jan = s.create_person(&note("note", "chalupník")).unwrap();
    assert!(!s.uses_registry_notes().unwrap());
    s.update_person(jan, &note("registry", "N Zhoř, fol. 12"))
        .unwrap();
    assert!(s.uses_registry_notes().unwrap());
    // poslední vyplněné Matriky zmizí a krokem zpět se vrátí
    s.update_person(jan, &note("registry", "")).unwrap();
    assert!(!s.uses_registry_notes().unwrap());
    s.undo().unwrap();
    assert!(s.uses_registry_notes().unwrap());
    s.delete_person(jan).unwrap();
    assert!(!s.uses_registry_notes().unwrap());
}

/// Snímek u zápisu se nepočítá mezi nepoužité; tentýž snímek, který zůstal po zrušeném
/// vložení, se při dalším vložení použije znovu a nevznikne kopie.
#[test]
fn citation_images_are_counted_and_not_piled_up() {
    let (mut s, _, _, src) = sample();
    let first = s
        .add_citation_image("Kniha A", "png", b"\x89PNG snimek")
        .unwrap();
    // první vložení se k ničemu nepřipojilo: druhé vezme tentýž soubor s novým názvem
    let again = s
        .add_citation_image("Kniha B", "png", b"\x89PNG snimek")
        .unwrap();
    assert_eq!(again, first);
    let item = s.media_item(first).unwrap().unwrap();
    assert_eq!((item.title.as_str(), item.citations), ("Kniha B", 0));

    let petr = s
        .create_person(&person("Petr", "Novák", Sex::Male, vec![]))
        .unwrap();
    s.cite_with_media(petr, None, src, "pag. 1", first).unwrap();
    assert_eq!(s.media_item(first).unwrap().unwrap().citations, 1);
    // použitý snímek se použije znovu a název mu zůstane
    let other = s
        .add_citation_image("Kniha C", "png", b"\x89PNG snimek")
        .unwrap();
    assert_eq!(other, first);
    assert_eq!(s.all_media().unwrap().len(), 1);
    assert_eq!(s.media_item(first).unwrap().unwrap().title, "Kniha B");
}

/// Osoba s narozením doloženým snímkem.
fn born_with_image(s: &mut Store, src: i64, img: i64) -> i64 {
    let mut cited = citation(src, "pag. 1");
    cited.images = vec![img];
    let birth = EventData {
        kind: "birth".into(),
        date: "1860".into(),
        citations: Some(vec![cited]),
        ..Default::default()
    };
    s.create_person(&person("Petr", "Novák", Sex::Male, vec![birth]))
        .unwrap()
}

/// Snímek vložený u pramene zmizí s posledním zápisem (smazání osoby i pramene) a Zpět
/// ho vrátí i se zápisem.
#[test]
fn uploaded_image_goes_with_last_citation() {
    let (mut s, _, _, src) = sample();
    let img = s.add_citation_image("Výřez", "png", b"\x89PNG a").unwrap();
    let petr = born_with_image(&mut s, src, img);
    let pavel = born_with_image(&mut s, src, img);

    s.delete_person(petr).unwrap();
    assert!(
        s.media_item(img).unwrap().is_some(),
        "má ho ještě druhý zápis"
    );
    s.delete_person(pavel).unwrap();
    assert!(s.media_item(img).unwrap().is_none());
    s.undo().unwrap();
    assert_eq!(s.media_item(img).unwrap().unwrap().citations, 1);
    let card = s.person_card(pavel).unwrap().unwrap();
    assert_eq!(card.events[0].citations[0].images, vec![img]);
    s.redo().unwrap();
    assert!(s.media_item(img).unwrap().is_none());
    s.undo().unwrap();

    s.delete_source(src).unwrap();
    assert!(s.media_item(img).unwrap().is_none());
    s.undo().unwrap();
    assert!(s.media_item(img).unwrap().is_some());
    // po Zpět se dál uklízí
    s.delete_person(pavel).unwrap();
    assert!(s.media_item(img).unwrap().is_none());
}

/// Fotka osoby, soubor s komentářem ani fotka vložená jinde se s pramenem nesmažou.
#[test]
fn other_media_stay_after_citation_is_gone() {
    let (mut s, jan, _, src) = sample();
    let dir = temp_dir("uploads-keep");
    let path = dir.join("foto.png");
    std::fs::write(&path, b"\x89PNG foto").unwrap();
    let file = NewMedia {
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let gallery = s.add_media(None, &[file]).unwrap()[0];
    let assigned = s.add_citation_image("Osoba", "png", b"\x89PNG b").unwrap();
    s.assign_media(&[assigned], &[jan]).unwrap();
    let noted = s.add_citation_image("Pozn", "png", b"\x89PNG c").unwrap();
    let edit = MediaEdit {
        kind: "document".into(),
        title: "Pozn".into(),
        comment: "důležité".into(),
        ..Default::default()
    };
    s.update_media(noted, &edit).unwrap();
    for m in [gallery, assigned, noted] {
        let p = born_with_image(&mut s, src, m);
        s.delete_person(p).unwrap();
        assert!(s.media_item(m).unwrap().is_some());
    }
    // snímek, který osoba měla, je běžná fotka: nesmaže se ani po odebrání a otevření
    s.unassign_media(assigned, jan).unwrap();
    s.discard_pending_uploads().unwrap();
    assert!(s.media_item(assigned).unwrap().is_some());
}

/// Snímek z neuloženého zápisu zůstane během práce a uklidí se až po otevření.
#[test]
fn pending_upload_is_discarded_on_open_only() {
    let (mut s, jan, _, src) = sample();
    let used = s
        .add_citation_image("Použitý", "png", b"\x89PNG d")
        .unwrap();
    born_with_image(&mut s, src, used);
    let pending = s.add_citation_image("Čeká", "png", b"\x89PNG e").unwrap();
    // jiná úprava mezitím rozepsaný snímek nesmaže
    s.delete_person(jan).unwrap();
    assert!(s.media_item(pending).unwrap().is_some());
    assert_eq!(s.discard_pending_uploads().unwrap(), 1);
    assert!(s.media_item(pending).unwrap().is_none());
    assert!(s.media_item(used).unwrap().is_some());
}

/// Fotka z karty osoby vložená znovu u pramene je tatáž a s posledním zápisem se nesmaže.
/// Portrét, který je zároveň snímkem u pramene, změna portrétu nesmaže.
#[test]
fn photo_reused_at_source_is_kept() {
    use atavia_core::media::PortraitChange;
    let (mut s, jan, _, src) = sample();
    let dir = temp_dir("same-citation");
    let path = dir.join("foto.png");
    std::fs::write(&path, b"\x89PNG stejna").unwrap();
    let path = path.to_string_lossy().into_owned();
    s.set_portrait(
        jan,
        &PortraitChange::File {
            path,
            link: false,
            shrink: false,
        },
    )
    .unwrap();
    let photo = s.all_media().unwrap()[0].id;

    let known = s.check_citation_image(b"\x89PNG stejna").unwrap().unwrap();
    assert_eq!((known.item.id, known.portraits[0].id), (photo, jan));
    assert_eq!(
        s.add_citation_image("Kniha", "png", b"\x89PNG stejna")
            .unwrap(),
        photo
    );
    let petr = born_with_image(&mut s, src, photo);
    let known = s.check_citation_image(b"\x89PNG stejna").unwrap().unwrap();
    assert_eq!(known.sources.len(), 1);
    s.set_portrait(jan, &PortraitChange::Remove).unwrap();
    assert!(s.media_item(photo).unwrap().is_some());
    s.delete_person(petr).unwrap();
    assert!(s.media_item(photo).unwrap().is_some());
}

/// Zbytek po nedokončeném vložení se nehlásí jako fotka, která už v rodokmenu je; snímek
/// vložený i do rodokmenu se s posledním zápisem nesmaže.
#[test]
fn leftover_is_silent_and_gallery_insert_keeps_upload() {
    let (mut s, _, _, src) = sample();
    let img = s.add_citation_image("Výřez", "png", b"\x89PNG x").unwrap();
    assert!(s.check_citation_image(b"\x89PNG x").unwrap().is_none());
    let petr = born_with_image(&mut s, src, img);
    assert!(s.check_citation_image(b"\x89PNG x").unwrap().is_some());

    let dir = temp_dir("same-upload");
    let path = dir.join("jiny nazev.png");
    std::fs::write(&path, b"\x89PNG x").unwrap();
    let file = NewMedia {
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    assert_eq!(s.add_media(None, &[file]).unwrap(), vec![img]);
    s.delete_person(petr).unwrap();
    assert!(s.media_item(img).unwrap().is_some());
}

#[test]
fn merging_keeps_note_and_link_of_removed_source() {
    let mut s = Store::in_memory().unwrap();
    let book = |url: &str, note: &str| SourceData {
        title: "Matrika N Zhoř 1843–1890".into(),
        url: url.into(),
        note: note.into(),
        ..SourceData::default()
    };
    let into = s.create_source(&book("", "")).unwrap();
    let mut first = book("https://a.example/1", "291 snímků");
    first.call_number = "3095".into();
    let first = s.create_source(&first).unwrap();
    let second = s
        .create_source(&book("https://b.example/2", "chybí list 12"))
        .unwrap();
    let get = |s: &Store, id| s.sources().unwrap().into_iter().find(|x| x.id == id);

    // prázdná políčka se doplní
    s.merge_sources(into, first).unwrap();
    let d = get(&s, into).unwrap().data;
    assert_eq!(
        (d.url.as_str(), d.note.as_str(), d.call_number.as_str()),
        ("https://a.example/1", "291 snímků", "3095")
    );
    // odlišná poznámka a odkaz se připíšou
    s.merge_sources(into, second).unwrap();
    let d2 = get(&s, into).unwrap().data;
    assert_eq!(d2.url, "https://a.example/1");
    assert_eq!(d2.note, "291 snímků\nchybí list 12\nhttps://b.example/2");
    // Zpět vrátí oba prameny
    s.undo().unwrap();
    assert_eq!(get(&s, into).unwrap().data, d);
    assert_eq!(get(&s, second).unwrap().data.note, "chybí list 12");
}
