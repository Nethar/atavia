//! Krajní případy napříč funkcemi: prázdný rodokmen, osoba bez jména, nemožná data,
//! 29. únor, dlouhá jména a znaky HTML. Každá funkce musí doběhnout bez chyby.

use atavia_core::calendar::{
    AnniversaryFilter, AnniversaryScope, FrequencyOptions, IcsOptions, ListOrder, Ymd,
};
use atavia_core::forms::FormSelection;
use atavia_core::gedcom::import::MediaSource;
use atavia_core::web::{TableOptions, build_table};
use atavia_core::{
    EventData, Name, NameKind, PersonData, Relative, RelativeSource, Store, TreeOptions, UnionKind,
};

/// Spustí všechny přehledy a exporty nad celým rodokmenem; vrátí seznam chyb.
fn run_everything(s: &Store) -> Vec<String> {
    let today = Ymd {
        year: 2028,
        month: 2,
        day: 29,
    };
    let filter = AnniversaryFilter::default();
    let mut errors = Vec::new();
    let mut check = |what: &str, r: Result<(), String>| {
        if let Err(e) = r {
            errors.push(format!("{what}: {e}"));
        }
    };
    let e = |e: atavia_core::StoreError| e.to_string();
    check("kontrola", s.check_tree().map(|_| ()).map_err(e));
    check(
        "statistika",
        s.tree_statistics(today).map(|_| ()).map_err(e),
    );
    check(
        "četnosti jmen",
        s.name_frequencies(&FrequencyOptions::default())
            .map(|_| ())
            .map_err(e),
    );
    check(
        "kalendář ics",
        s.anniversaries_ics(&IcsOptions::default(), "20280229T000000Z")
            .map(|_| ())
            .map_err(e),
    );
    for scope in [
        AnniversaryScope::Day,
        AnniversaryScope::Month,
        AnniversaryScope::Year,
    ] {
        check(
            "výročí",
            s.anniversaries(today, scope, &filter)
                .map(|_| ())
                .map_err(e),
        );
    }
    check(
        "nadcházející výročí",
        s.upcoming_anniversaries(today, 30, &filter)
            .map(|_| ())
            .map_err(e),
    );
    for order in [
        ListOrder::Generations,
        ListOrder::Alphabetical,
        ListOrder::Chronological,
    ] {
        check(
            "seznam osob",
            s.person_list(None, order).map(|_| ()).map_err(e),
        );
    }
    check(
        "nepřipojené",
        s.unconnected_persons().map(|_| ()).map_err(e),
    );
    check("o rodokmenu", s.tree_info().map(|_| ()).map_err(e));
    for sel in [FormSelection::All, FormSelection::Blank] {
        check("formuláře", s.person_forms(sel).map(|_| ()).map_err(e));
    }
    check(
        "tabulka",
        build_table(s, &TableOptions::default(), None)
            .map(|_| ())
            .map_err(e),
    );
    check(
        "web",
        atavia_core::web::generate(s, &Default::default())
            .map_err(e)
            .and_then(|site| site.to_zip("web").map(|_| ()).map_err(|e| e.to_string())),
    );
    check(
        "GEDCOM",
        s.export_gedcom(&Default::default())
            .and_then(|g| g.to_gedzip())
            .map(|_| ())
            .map_err(e),
    );
    for id in s.person_ids().unwrap() {
        check(
            "strom",
            s.tree_graph(id, 3, 3, &TreeOptions::default())
                .map(|_| ())
                .map_err(e),
        );
        check(
            "rodina",
            s.family_tree(id, None, false, false).map(|_| ()).map_err(e),
        );
        check("shrnutí", s.person_summary_text(id).map(|_| ()).map_err(e));
    }
    errors
}

#[test]
fn empty_tree_everything_works() {
    let s = Store::in_memory().unwrap();
    assert_eq!(run_everything(&s), Vec::<String>::new());
}

#[test]
fn odd_persons_everything_works_and_roundtrips() {
    let mut s = Store::in_memory().unwrap();
    // bez jména, s nemožným datem a znaky, které by rozbily HTML nebo XML
    s.create_person(&PersonData {
        events: vec![
            EventData {
                kind: "birth".into(),
                date: "29.2.1900".into(),
                ..Default::default()
            },
            EventData {
                kind: "death".into(),
                date: "31.4.1950".into(),
                ..Default::default()
            },
            EventData {
                kind: "baptism".into(),
                date: "před 1800".into(),
                place: "Ústí nad Labem / 🌍 \"<script>\"".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    })
    .unwrap();
    let long = "A".repeat(500);
    s.create_person(&PersonData {
        names: vec![Name {
            given: long.clone(),
            surname: "Ž&<>\"'".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![EventData {
            kind: "birth".into(),
            date: "29.2.2000".into(),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(run_everything(&s), Vec::<String>::new());

    // narození 29. února: v nepřestupném roce se připomene 28. února
    let up = s
        .upcoming_anniversaries(
            Ymd {
                year: 2027,
                month: 2,
                day: 27,
            },
            5,
            &AnniversaryFilter::default(),
        )
        .unwrap();
    assert_eq!(up.len(), 2, "{up:?}");

    // GEDCOM tam a zpět zachová dlouhé jméno i zvláštní znaky
    let g = s.export_gedcom(&Default::default()).unwrap();
    let mut back = Store::in_memory().unwrap();
    let file = atavia_core::gedcom::parse::parse(g.text.as_bytes());
    back.import_gedcom(&file, "zpět", MediaSource::None, &Default::default())
        .unwrap();
    let names: Vec<(String, String)> = back
        .person_ids()
        .unwrap()
        .into_iter()
        .filter_map(|id| back.person_card(id).unwrap())
        .filter_map(|c| {
            c.names
                .first()
                .map(|n| (n.given.clone(), n.surname.clone()))
        })
        .collect();
    assert!(names.contains(&(long, "Ž&<>\"'".into())), "{names:?}");

    // smazat všechny a Zpět vrátí všechny
    let all = s.person_ids().unwrap();
    s.delete_persons(&all).unwrap();
    assert!(s.person_ids().unwrap().is_empty());
    s.undo().unwrap();
    assert_eq!(s.person_ids().unwrap(), all);
}

/// Soubor Ancestry 1 s chybami, jaké se v poškozených souborech objevují.
fn damaged_v1(people: &str, partnerships: &str) -> atavia_core::legacy::LegacyTree {
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Ancestry><Version><MajorVersion>1</MajorVersion>\
         <MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>\
         <General><Name>Poškozený</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>\
         <People>{people}</People><Partnerships>{partnerships}</Partnerships><Trees/></Ancestry>"
    );
    let dir = std::env::temp_dir().join(format!("atavia-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{}.rodx", people.len() + partnerships.len()));
    std::fs::write(&path, xml).unwrap();
    let tree = atavia_core::legacy::load(&path, None).unwrap();
    std::fs::remove_file(&path).ok();
    tree
}

fn v1_person(n: i64, extra: &str) -> String {
    format!(
        "<Person><Number>{n}</Number><ID>{n}</ID><FirstName>Osoba{n}</FirstName><LastName>Testovací</LastName>\
         <Gender>{}</Gender><Locked>false</Locked><IsLiving>true</IsLiving><Head>false</Head>{extra}\
         <InsertDate/><LastChange/></Person>",
        if n % 2 == 1 { "M" } else { "F" }
    )
}

fn v1_union(a: i64, b: i64, wedding: &str) -> String {
    format!(
        "<Partnership><Partner1>{a}</Partner1><Partner2>{b}</Partner2><Tag1>0</Tag1><Tag2>0</Tag2>\
         <Type>1</Type><WeddingDate>{wedding}</WeddingDate></Partnership>"
    )
}

#[test]
fn damaged_v1_links_are_skipped_with_warnings() {
    let tree = damaged_v1(
        &(v1_person(1, "<Father>1</Father><Mother>50</Mother>") + &v1_person(2, "")),
        &(v1_union(1, 1, "") + &v1_union(1, 2, "1.6.1900")),
    );
    let mut s = Store::in_memory().unwrap();
    let report = s.import_legacy(&tree).unwrap();
    assert_eq!(report.warnings.len(), 3, "{:?}", report.warnings);
    let ids: Vec<_> = s.person_summaries().unwrap().iter().map(|p| p.id).collect();
    let card = s.person_card(ids[0]).unwrap().unwrap();
    assert!(card.parents.is_empty(), "vlastní ani chybějící rodič");
    assert_eq!(card.unions.len(), 1, "svazek se sebou samým vynechán");
    assert_eq!(card.unions[0].partner.as_ref().unwrap().id, ids[1]);
    // „žijící“ manželé se svatbou v roce 1900, jinak nic
    let issues = s.check_tree().unwrap();
    assert!(issues.iter().all(|i| i.kind == "living"), "{issues:?}");
    assert_eq!(issues.len(), 2);
}

#[test]
fn union_with_unknown_partner_survives_other_edits() {
    // sňatek s neznámým partnerem (-2) bez dětí, jen s datem a místem
    let tree = damaged_v1(
        &(v1_person(1, "") + &v1_person(3, "") + &v1_person(5, "") + &v1_person(6, "")),
        &(v1_union(1, -2, "1.6.1900") + &v1_union(5, 6, "2.7.1920")),
    );
    let mut s = Store::in_memory().unwrap();
    s.import_legacy(&tree).unwrap();
    let ids: Vec<_> = s.person_summaries().unwrap().iter().map(|p| p.id).collect();
    let unions = |s: &Store, id| s.person_card(id).unwrap().unwrap().unions.len();
    assert_eq!(unions(&s, ids[0]), 1);

    // úprava jiné osoby svazek nesmaže
    s.delete_person(ids[1]).unwrap();
    assert_eq!(unions(&s, ids[0]), 1);
    let family = s.person_card(ids[2]).unwrap().unwrap().unions[0].family_id;
    // odpojení partnera bezdětného sňatku svazek zruší (jako dřív)
    s.remove_partner(family, ids[3]).unwrap();
    assert_eq!(unions(&s, ids[2]), 0);
    assert_eq!(unions(&s, ids[3]), 0);
    assert_eq!(unions(&s, ids[0]), 1);
    // smazání jediného partnera zruší i jeho svazek
    s.delete_person(ids[0]).unwrap();
    assert_eq!(s.stats().unwrap().families, 0);
    s.undo().unwrap();
    assert_eq!(unions(&s, ids[0]), 1);
}

#[test]
fn empty_union_with_unknown_partner_can_be_removed() {
    // sňatek s neznámým partnerem bez dětí a obyčejný sňatek
    let tree = damaged_v1(
        &(v1_person(1, "") + &v1_person(5, "") + &v1_person(6, "")),
        &(v1_union(1, -2, "1.6.1900") + &v1_union(5, 6, "2.7.1920")),
    );
    let mut s = Store::in_memory().unwrap();
    s.import_legacy(&tree).unwrap();
    let ids: Vec<_> = s.person_summaries().unwrap().iter().map(|p| p.id).collect();
    let unions = |s: &Store, id| s.person_card(id).unwrap().unwrap().unions;
    let alone = unions(&s, ids[0])[0].family_id;
    let couple = unions(&s, ids[1])[0].family_id;

    // po odebrání poslední události zmizí sám, jedním krokem Zpět se vrátí i se sňatkem
    s.update_family(alone, UnionKind::Married, &[]).unwrap();
    assert!(unions(&s, ids[0]).is_empty());
    s.undo().unwrap();
    assert_eq!(unions(&s, ids[0])[0].events.len(), 1);
    // svazek dvou osob zůstane i bez událostí
    s.update_family(couple, UnionKind::Married, &[]).unwrap();
    assert_eq!(unions(&s, ids[1]).len(), 1);

    // smazání svazku i se sňatkem; svazek dvou osob, s dětmi nebo zamčené osoby smazat nejde
    assert!(s.delete_union(couple).is_err());
    s.set_locked(ids[0], true).unwrap();
    assert!(s.delete_union(alone).is_err());
    s.set_locked(ids[0], false).unwrap();
    s.delete_union(alone).unwrap();
    assert!(unions(&s, ids[0]).is_empty());
    s.undo().unwrap();
    assert_eq!(unions(&s, ids[0])[0].events.len(), 1);
    let child = RelativeSource::Existing(ids[2]);
    s.add_relative(
        ids[0],
        Relative::Child {
            family: Some(alone),
        },
        &child,
    )
    .unwrap();
    assert!(s.delete_union(alone).is_err());
}

#[test]
fn bulk_delete_drops_childless_marriages_and_view_boxes() {
    // dvě manželství se sňatkem bez dětí; hromadně se smaže jeden z manželů
    let tree = damaged_v1(
        &(v1_person(1, "") + &v1_person(2, "") + &v1_person(3, "") + &v1_person(4, "")),
        &(v1_union(1, 2, "1.6.1900") + &v1_union(3, 4, "1.6.1910")),
    );
    let mut s = Store::in_memory().unwrap();
    s.import_legacy(&tree).unwrap();
    let ids: Vec<_> = s.person_summaries().unwrap().iter().map(|p| p.id).collect();
    let last = *ids.iter().max().unwrap();
    let view = s
        .save_view(
            None,
            "Manželé",
            &serde_json::json!({"version": 1, "boxes": [{"key": "b", "person": last, "x": 0, "y": 0}]}),
        )
        .unwrap();
    // oddělení části rodokmenu bez manželů: sňatky s nimi se nepřenesou
    let part = s.extract(&[ids[0], ids[2]]).unwrap();
    assert_eq!(part.stats().unwrap().families, 0);
    s.delete_persons(&[ids[1], last]).unwrap();
    // manželé smazaných osob nezůstanou se „sňatkem s neznámým partnerem“
    assert_eq!(s.stats().unwrap().families, 0);
    assert_eq!(s.views().unwrap()[0].people, 0);
    let novy = s.create_person(&PersonData::default()).unwrap();
    let data = s.view(view).unwrap().unwrap().data;
    assert!(
        data["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["person"] != serde_json::json!(novy))
    );
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(s.stats().unwrap().families, 2);
    assert_eq!(s.views().unwrap()[0].people, 1);
}

/// Přípona souboru z cizího rodokmenu nesmí vést mimo složku (`..`, oddělovače).
#[test]
fn foreign_media_types_cannot_escape_folders() {
    use atavia_core::gedcom::{
        GedcomExportOptions, GedcomImportOptions, MediaSource, parse::parse,
    };
    // GEDCOM: soubor bez přípony, druh souboru jen ve FORM
    let ged = parse(
        b"0 HEAD\n0 @I1@ INDI\n1 NAME Jan /Testovac\xc3\xad/\n1 OBJE @M1@\n\
          0 @M1@ OBJE\n1 FILE foto\n2 FORM ..\\..\\..\\zlo\n0 TRLR\n",
    );
    let files = std::collections::HashMap::from([("foto".to_string(), b"data".to_vec())]);
    let mut s = Store::in_memory().unwrap();
    s.import_gedcom(
        &ged,
        "x",
        MediaSource::Files(&files),
        &GedcomImportOptions::default(),
    )
    .unwrap();
    let media = s.all_media().unwrap();
    assert_eq!(media.len(), 1);
    assert!(
        media[0]
            .file_type
            .chars()
            .all(|c| c.is_ascii_alphanumeric())
    );
    let content = s.media_content(media[0].id).unwrap().unwrap();
    assert!(content.file_type.chars().all(|c| c.is_ascii_alphanumeric()));
    let export = s
        .export_gedcom(&GedcomExportOptions {
            embedded_media: true,
            media_dir: "soubory".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(export.files.len(), 1);
    for (rel, _) in &export.files {
        assert!(
            std::path::Path::new(rel)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
                && !rel.contains('\\'),
            "{rel}"
        );
    }

    // Ancestry 1: druh souboru z <Type>
    let tree = damaged_v1(
        &v1_person(1, "<Files><FileNumber>1</FileNumber></Files>"),
        "",
    );
    let mut tree = tree;
    tree.media.push(atavia_core::legacy::LegacyMedia {
        kind: atavia_core::legacy::LegacyMediaKind::File,
        number: 1,
        name: "Dopis".into(),
        file_type: "../../../.bashrc".into(),
        year: String::new(),
        comment: Vec::new(),
        linked_path: None,
        data: Some(b"x".to_vec()),
        archive_path: None,
    });
    let mut s = Store::in_memory().unwrap();
    s.import_legacy(&tree).unwrap();
    let media = s.all_media().unwrap();
    assert_eq!(media[0].file_type, "bashrc");
}
