//! Adoptivní, nevlastní a pěstounští rodiče (syntetická data).

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::{
    ChildRelation, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store, TreeOptions,
};

fn person(given: &str, sex: Sex, birth: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![atavia_core::EventData {
            kind: "birth".into(),
            date: birth.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn add(s: &mut Store, anchor: i64, rel: Relative, given: &str, sex: Sex, birth: &str) -> i64 {
    s.add_relative(anchor, rel, &RelativeSource::New(person(given, sex, birth)))
        .unwrap()
}

/// Rodiny rodičů: vztah, otec, matka.
fn families(s: &Store, id: i64) -> Vec<(String, Option<i64>, Option<i64>)> {
    let card = s.person_card(id).unwrap().unwrap();
    card.parents
        .iter()
        .map(|f| {
            (
                f.relation.clone(),
                f.father.as_ref().map(|p| p.id),
                f.mother.as_ref().map(|p| p.id),
            )
        })
        .collect()
}

fn family_of(s: &Store, id: i64, relation: &str) -> i64 {
    let card = s.person_card(id).unwrap().unwrap();
    card.parents
        .iter()
        .find(|f| f.relation == relation)
        .unwrap()
        .family_id
}

/// Změní vztah k oběma rodičům rodiny.
fn set_both(s: &mut Store, child: i64, family: i64, relation: ChildRelation) {
    let card = s.person_card(child).unwrap().unwrap();
    let fam = card.parents.iter().find(|f| f.family_id == family).unwrap();
    let ids: Vec<i64> = [&fam.father, &fam.mother]
        .into_iter()
        .flatten()
        .map(|p| p.id)
        .collect();
    for p in ids {
        s.set_child_relation(child, family, p, relation).unwrap();
    }
}

/// Vztah k otci a k matce v každé rodině.
fn relations(s: &Store, id: i64) -> Vec<(String, String)> {
    let card = s.person_card(id).unwrap().unwrap();
    card.parents
        .iter()
        .map(|f| (f.father_relation.clone(), f.mother_relation.clone()))
        .collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

/// Dítě Petr s rodiči Janem a Marií; Jan má otce Karla.
fn sample(s: &mut Store) -> (i64, i64, i64, i64) {
    let child = s.create_person(&person("Petr", Sex::Male, "1950")).unwrap();
    let father = add(s, child, Relative::Parent, "Jan", Sex::Male, "1920");
    let mother = add(s, child, Relative::Parent, "Marie", Sex::Female, "1925");
    let grandfather = add(s, father, Relative::Parent, "Karel", Sex::Male, "1890");
    (child, father, mother, grandfather)
}

fn tree_people(s: &Store, root: i64, up: u32, down: u32) -> Vec<i64> {
    let g = s
        .tree_graph(root, up, down, &TreeOptions::default())
        .unwrap()
        .unwrap();
    g.people.iter().map(|p| p.id).collect()
}

#[test]
fn adoptive_parents_are_not_ancestors() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    assert_eq!(tree_people(&s, child, 5, 0).len(), 4);

    let fam = family_of(&s, child, "birth");
    set_both(&mut s, child, fam, ChildRelation::Adopted);
    assert_eq!(
        families(&s, child),
        [("adopted".to_string(), Some(father), Some(mother))]
    );
    assert_eq!(tree_people(&s, child, 5, 0), [child]);
    let fan = s.fan_chart(child, 4).unwrap().unwrap();
    assert!(fan.slots.iter().all(|x| x.number <= 1));
    // u adoptivních rodičů dítě mezi potomky zůstává
    assert!(tree_people(&s, father, 0, 3).contains(&child));

    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(tree_people(&s, child, 5, 0).len(), 4);
}

#[test]
fn birth_and_adoptive_parents_together() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, grandfather) = sample(&mut s);
    let a = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Josef",
        Sex::Male,
        "1945",
    );
    let family = family_of(&s, child, "adopted");
    let b = add(
        &mut s,
        child,
        Relative::ParentIn { family },
        "Anna",
        Sex::Female,
        "1946",
    );
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(father), Some(mother)),
            ("adopted".to_string(), Some(a), Some(b)),
        ]
    );
    let mut up = tree_people(&s, child, 5, 0);
    up.sort_unstable();
    assert_eq!(up, [child, father, mother, grandfather]);
    // věk adoptivních rodičů se nehlídá
    let issues = s.check_tree().unwrap();
    assert!(issues.iter().all(|i| i.kind != "parents"), "{issues:?}");

    // vlastní rodiče jsou jen jedni: vztahy se prohodí
    set_both(&mut s, child, family, ChildRelation::Birth);
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(a), Some(b)),
            ("adopted".to_string(), Some(father), Some(mother)),
        ]
    );
}

#[test]
fn own_parents_can_be_added_to_an_adopted_child() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let fam = family_of(&s, child, "birth");
    set_both(&mut s, child, fam, ChildRelation::Foster);
    let own = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Eva",
        Sex::Female,
        "1930",
    );
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), None, Some(own)),
            ("foster".to_string(), Some(father), Some(mother)),
        ]
    );
    // vlastní otec může být neznámý, i když pěstoun je zapsaný
    s.set_father_unknown(child, true).unwrap();
    assert!(s.person_card(child).unwrap().unwrap().father_unknown);

    // připojení jako dítě k vlastní matce nechá pěstouny být
    let mut t = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut t);
    let fam = family_of(&t, child, "birth");
    set_both(&mut t, child, fam, ChildRelation::Foster);
    let eva = t
        .create_person(&person("Eva", Sex::Female, "1930"))
        .unwrap();
    t.add_relative(
        eva,
        Relative::Child { family: None },
        &RelativeSource::Existing(child),
    )
    .unwrap();
    assert_eq!(
        families(&t, child),
        [
            ("birth".to_string(), None, Some(eva)),
            ("foster".to_string(), Some(father), Some(mother)),
        ]
    );
}

#[test]
fn child_of_mother_and_stepfather_is_drawn_once() {
    let mut s = Store::in_memory().unwrap();
    let (child, _, mother, _) = sample(&mut s);
    let step = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Otto",
        Sex::Male,
        "1922",
    );
    let family = family_of(&s, child, "adopted");
    set_both(&mut s, child, family, ChildRelation::Step);
    s.add_relative(
        child,
        Relative::ParentIn { family },
        &RelativeSource::Existing(mother),
    )
    .unwrap();
    assert_eq!(
        families(&s, child)[1],
        ("step".to_string(), Some(step), Some(mother))
    );
    let g = s
        .tree_graph(mother, 0, 3, &TreeOptions::default())
        .unwrap()
        .unwrap();
    let drawn = g.families.iter().filter(|f| f.children.contains(&child));
    assert_eq!(drawn.count(), 1);
    assert_eq!(g.families.len(), 2);
}

#[test]
fn relation_applies_to_one_sibling_and_respects_lock() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, ..) = sample(&mut s);
    let sister = add(
        &mut s,
        child,
        Relative::Sibling,
        "Jana",
        Sex::Female,
        "1952",
    );
    let fam = family_of(&s, child, "birth");
    set_both(&mut s, child, fam, ChildRelation::Adopted);
    assert_eq!(families(&s, sister)[0].0, "birth");
    s.set_locked(child, true).unwrap();
    assert!(
        s.set_child_relation(child, fam, father, ChildRelation::Birth)
            .is_err()
    );
}

#[test]
fn relation_survives_gedcom() {
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        for relation in [
            ChildRelation::Adopted,
            ChildRelation::Step,
            ChildRelation::Foster,
        ] {
            let mut s = Store::in_memory().unwrap();
            let (child, ..) = sample(&mut s);
            add(
                &mut s,
                child,
                Relative::OtherParents,
                "Josef",
                Sex::Male,
                "1900",
            );
            let family = family_of(&s, child, "adopted");
            set_both(&mut s, child, family, relation);
            let out = s
                .export_gedcom(&GedcomExportOptions {
                    version,
                    ..Default::default()
                })
                .unwrap();
            let path = std::env::temp_dir().join(format!(
                "atavia-adoption-{}-{version:?}-{}.ged",
                std::process::id(),
                relation.code()
            ));
            std::fs::write(&path, out.bytes()).unwrap();
            let imported = gedcom::import_file(&path, &GedcomImportOptions::default());
            std::fs::remove_file(&path).unwrap();
            let (copy, _) = imported.unwrap();
            let petr = copy
                .person_summaries()
                .unwrap()
                .into_iter()
                .find(|p| p.given == "Petr")
                .unwrap()
                .id;
            let relations: Vec<String> = families(&copy, petr).into_iter().map(|f| f.0).collect();
            assert_eq!(relations, ["birth", relation.code()], "{version:?}");
        }
    }
}

#[test]
fn adoptive_father_with_birth_mother() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, grandfather) = sample(&mut s);
    let grandmother = add(
        &mut s,
        mother,
        Relative::Parent,
        "Olga",
        Sex::Female,
        "1900",
    );
    let family = family_of(&s, child, "birth");
    s.set_child_relation(child, family, father, ChildRelation::Adopted)
        .unwrap();
    assert_eq!(relations(&s, child), [pair("adopted", "birth")]);

    // na kartě otce je dítě adoptivní, na kartě matky vlastní
    let noted = |id: i64| {
        s.person_card(id).unwrap().unwrap().unions[0]
            .child_relations
            .clone()
    };
    assert_eq!(
        noted(father).get(&child).map(String::as_str),
        Some("adopted")
    );
    assert!(noted(mother).is_empty());

    // předci jen po matce, otčím ani jeho otec se nekreslí
    let mut up = tree_people(&s, child, 5, 0);
    up.sort_unstable();
    assert_eq!(up, [child, mother, grandmother]);
    let fan = s.fan_chart(child, 4).unwrap().unwrap();
    let drawn: Vec<i64> = fan.slots.iter().map(|x| x.person.id).collect();
    assert!(drawn.contains(&mother) && !drawn.contains(&father) && !drawn.contains(&grandfather));
    let mut family_tree: Vec<i64> = s
        .family_tree(child, None, false, false)
        .unwrap()
        .unwrap()
        .graph
        .people
        .iter()
        .map(|p| p.id)
        .collect();
    family_tree.sort_unstable();
    assert_eq!(family_tree, [child, mother]);
    // u obou rodičů je dítě mezi potomky a svazek zůstane celý
    for p in [father, mother] {
        let g = s
            .tree_graph(p, 0, 2, &TreeOptions::default())
            .unwrap()
            .unwrap();
        assert_eq!(g.families.len(), 1);
        assert!(g.families[0].partner1.is_some() && g.families[0].partner2.is_some());
        assert_eq!(g.families[0].children, [child]);
    }

    // skutečný otec: přidá se k matce jako vlastní, adoptivní zůstane vedle
    let own = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Karel",
        Sex::Male,
        "1922",
    );
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(own), Some(mother)),
            ("adopted".to_string(), Some(father), Some(mother)),
        ]
    );
    assert_eq!(
        relations(&s, child),
        [pair("birth", "birth"), pair("adopted", "birth")]
    );
    let mut up = tree_people(&s, child, 5, 0);
    up.sort_unstable();
    assert_eq!(up, [child, mother, grandmother, own]);
}

#[test]
fn removing_the_adoptive_father_keeps_the_birth_mother() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let family = family_of(&s, child, "birth");
    s.set_child_relation(child, family, father, ChildRelation::Adopted)
        .unwrap();
    s.delete_person(father).unwrap();
    assert_eq!(
        families(&s, child),
        [("birth".to_string(), None, Some(mother))]
    );
    // nový otec je zase vlastní
    let own = add(
        &mut s,
        child,
        Relative::ParentIn { family },
        "Karel",
        Sex::Male,
        "1922",
    );
    assert_eq!(
        families(&s, child),
        [("birth".to_string(), Some(own), Some(mother))]
    );
    assert_eq!(relations(&s, child), [pair("birth", "birth")]);
}

#[test]
fn different_relations_survive_gedcom() {
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        for with_own_father in [false, true] {
            let mut s = Store::in_memory().unwrap();
            let (child, father, ..) = sample(&mut s);
            let family = family_of(&s, child, "birth");
            s.set_child_relation(child, family, father, ChildRelation::Step)
                .unwrap();
            if with_own_father {
                add(
                    &mut s,
                    child,
                    Relative::OtherParents,
                    "Karel",
                    Sex::Male,
                    "1922",
                );
            }
            let out = s
                .export_gedcom(&GedcomExportOptions {
                    version,
                    ..Default::default()
                })
                .unwrap();
            let path = std::env::temp_dir().join(format!(
                "atavia-mixed-{}-{version:?}-{with_own_father}.ged",
                std::process::id()
            ));
            std::fs::write(&path, out.bytes()).unwrap();
            let imported = gedcom::import_file(&path, &GedcomImportOptions::default());
            std::fs::remove_file(&path).unwrap();
            let (copy, _) = imported.unwrap();
            let petr = copy
                .person_summaries()
                .unwrap()
                .into_iter()
                .find(|p| p.given == "Petr")
                .unwrap()
                .id;
            assert_eq!(relations(&copy, petr), relations(&s, child), "{version:?}");
        }
    }
}

/// Soubor bez nových sloupců se otevře, číslo schématu se nemění a starší verze čte dál.
#[test]
fn older_file_gets_the_columns() {
    let path = std::env::temp_dir().join(format!("atavia-relation-{}.atavia", std::process::id()));
    let (child, father, mother);
    {
        let mut s = Store::in_memory().unwrap();
        (child, father, mother, _) = sample(&mut s);
        s.save_as(&path).unwrap();
    }
    let version = |c: &rusqlite::Connection| -> i64 {
        c.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    let before = {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "PRAGMA foreign_keys = OFF;
             CREATE TABLE fc_old (
                 family_id INTEGER NOT NULL REFERENCES family(id) ON DELETE CASCADE,
                 person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
                 relation  TEXT NOT NULL DEFAULT 'birth',
                 position  INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (family_id, person_id));
             INSERT INTO fc_old SELECT family_id, person_id, relation, position FROM family_child;
             DROP TABLE family_child;
             ALTER TABLE fc_old RENAME TO family_child;
             CREATE INDEX family_child_person ON family_child(person_id);",
        )
        .unwrap();
        version(&c)
    };
    {
        let mut s = Store::open(&path).unwrap();
        assert_eq!(
            families(&s, child),
            [("birth".to_string(), Some(father), Some(mother))]
        );
        let family = family_of(&s, child, "birth");
        s.set_child_relation(child, family, father, ChildRelation::Adopted)
            .unwrap();
        assert_eq!(relations(&s, child), [pair("adopted", "birth")]);
    }
    let c = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(version(&c), before);
    drop(c);
    std::fs::remove_file(&path).unwrap();
}

/// Strom bez adoptivních, nevlastních a svěřených dětí: osoby ve stromu.
fn own_only(s: &Store, root: i64, up: u32, down: u32, siblings: bool) -> Vec<i64> {
    let options = TreeOptions {
        siblings,
        own_children_only: true,
        ..Default::default()
    };
    let g = s.tree_graph(root, up, down, &options).unwrap().unwrap();
    g.people.iter().map(|p| p.id).collect()
}

fn family_people(s: &Store, root: i64, wide: bool, own_children_only: bool) -> Vec<i64> {
    let t = s
        .family_tree(root, None, wide, own_children_only)
        .unwrap()
        .unwrap();
    t.graph.people.iter().map(|p| p.id).collect()
}

#[test]
fn trees_can_leave_out_adopted_children() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let family = family_of(&s, child, "birth");
    let in_family = Relative::Child {
        family: Some(family),
    };
    let adopted = add(&mut s, father, in_family, "Eva", Sex::Female, "1955");
    let grandkid = add(
        &mut s,
        adopted,
        Relative::Child { family: None },
        "Ivo",
        Sex::Male,
        "1980",
    );
    let grandson = add(
        &mut s,
        child,
        Relative::Child { family: None },
        "Ota",
        Sex::Male,
        "1975",
    );
    set_both(&mut s, adopted, family, ChildRelation::Adopted);

    // výchozí stromy se nemění, bez adoptivních dětí zmizí i jejich potomci
    let all = tree_people(&s, father, 0, 3);
    assert!(all.contains(&adopted) && all.contains(&grandkid));
    let own = own_only(&s, father, 0, 3, false);
    assert!(own.contains(&child) && own.contains(&mother) && own.contains(&grandson));
    assert!(!own.contains(&adopted) && !own.contains(&grandkid));

    // příbuzenstvo: ani mezi sourozenci
    assert!(!own_only(&s, child, 2, 2, true).contains(&adopted));

    // Rodina: děti svazku, sourozenci osoby a děti prarodičů
    assert!(family_people(&s, father, false, false).contains(&adopted));
    assert!(!family_people(&s, father, false, true).contains(&adopted));
    assert!(family_people(&s, child, true, false).contains(&adopted));
    assert!(!family_people(&s, child, true, true).contains(&adopted));
    let wide = family_people(&s, grandson, true, true);
    assert!(wide.contains(&child) && wide.contains(&father));
    assert!(!wide.contains(&adopted) && !wide.contains(&grandkid));

    // strom samotného adoptovaného se nemění
    assert!(own_only(&s, adopted, 2, 2, true).contains(&grandkid));
}

#[test]
fn stepchild_stays_in_the_tree_of_its_own_parent() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let family = family_of(&s, child, "birth");
    let sibling = add(
        &mut s,
        father,
        Relative::Child {
            family: Some(family),
        },
        "Eva",
        Sex::Female,
        "1955",
    );
    s.set_child_relation(sibling, family, father, ChildRelation::Step)
        .unwrap();
    assert!(!own_only(&s, father, 0, 2, false).contains(&sibling));
    assert!(own_only(&s, mother, 0, 2, false).contains(&sibling));
    assert!(!family_people(&s, father, false, true).contains(&sibling));
    assert!(family_people(&s, mother, false, true).contains(&sibling));
    // společná vlastní matka: sourozenec zůstane
    assert!(own_only(&s, child, 1, 1, true).contains(&sibling));
}

#[test]
fn union_with_only_adopted_children_disappears() {
    let mut s = Store::in_memory().unwrap();
    let parent = s.create_person(&person("Jan", Sex::Male, "1920")).unwrap();
    let child = add(
        &mut s,
        parent,
        Relative::Child { family: None },
        "Petr",
        Sex::Male,
        "1950",
    );
    let family = family_of(&s, child, "birth");
    set_both(&mut s, child, family, ChildRelation::Adopted);
    let options = TreeOptions {
        own_children_only: true,
        ..Default::default()
    };
    for down in [0, 2] {
        let g = s.tree_graph(parent, 0, down, &options).unwrap().unwrap();
        assert_eq!(g.people.len(), 1);
        assert!(g.families.is_empty() && g.more_descendants.is_empty());
    }
}

/// Vlastní otec neznámý vedle adoptivního: karta, shrnutí, tabulka a GEDCOM si neodporují
/// a skutečný otec přidaný později nerozdělí sourozence.
#[test]
fn unknown_own_father_next_to_the_adoptive_one() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let sister = add(
        &mut s,
        child,
        Relative::Sibling,
        "Jana",
        Sex::Female,
        "1952",
    );
    let family = family_of(&s, child, "birth");
    s.set_child_relation(child, family, father, ChildRelation::Adopted)
        .unwrap();
    s.set_father_unknown(child, true).unwrap();

    let text = s.person_summary_text(child).unwrap().unwrap();
    assert!(text.contains("vlastní otec neznámý"), "{text}");
    assert!(text.contains("adoptivní otec: "), "{text}");
    assert!(text.contains("matka: "), "{text}");
    assert!(!text.contains("\notec: "), "{text}");

    let table = atavia_core::web::table::build_table(
        &s,
        &atavia_core::web::table::TableOptions {
            columns: vec![
                atavia_core::web::table::Column::Given,
                atavia_core::web::table::Column::FatherName,
            ],
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let cell = |given: &str| table.rows.iter().find(|r| r[0] == given).unwrap()[1].clone();
    assert!(cell("Petr").ends_with("(adoptivní otec), vlastní otec neznámý"));
    assert!(!cell("Jana").contains('('));

    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let out = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let path = std::env::temp_dir().join(format!(
            "atavia-unknown-own-{}-{version:?}.ged",
            std::process::id()
        ));
        std::fs::write(&path, out.bytes()).unwrap();
        let imported = gedcom::import_file(&path, &GedcomImportOptions::default());
        std::fs::remove_file(&path).unwrap();
        let (copy, _) = imported.unwrap();
        let petr = copy
            .person_summaries()
            .unwrap()
            .into_iter()
            .find(|p| p.given == "Petr")
            .unwrap()
            .id;
        assert_eq!(relations(&copy, petr), [pair("adopted", "birth")]);
        assert!(copy.person_card(petr).unwrap().unwrap().father_unknown);
    }

    let own = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Karel",
        Sex::Male,
        "1922",
    );
    let card = s.person_card(child).unwrap().unwrap();
    assert!(!card.father_unknown);
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(own), Some(mother)),
            ("adopted".to_string(), Some(father), Some(mother)),
        ]
    );
    assert_eq!(card.parents[1].siblings[0].id, sister);
    assert_eq!(
        families(&s, sister),
        [("birth".to_string(), Some(father), Some(mother))]
    );
    let text = s.person_summary_text(child).unwrap().unwrap();
    assert_eq!(text.matches("matka: ").count(), 1, "{text}");
    assert!(text.contains("adoptivní otec: "), "{text}");
}

/// Strom a vějíř vědí o neznámém otci, i když osoba nemá zapsanou ani matku, a jeho rámeček
/// se počítá jako generace.
#[test]
fn trees_know_the_unknown_father() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let family = family_of(&s, child, "birth");
    s.set_child_relation(child, family, father, ChildRelation::Adopted)
        .unwrap();
    s.set_father_unknown(child, true).unwrap();
    s.set_father_unknown(mother, true).unwrap();
    let graph = |up: u32, line: atavia_core::TreeLine| {
        let options = TreeOptions {
            line,
            ..Default::default()
        };
        s.tree_graph(child, up, 0, &options).unwrap().unwrap()
    };
    use atavia_core::TreeLine::{Agnatic, All, Cognatic};
    let mut both = graph(5, All).father_unknown;
    both.sort_unstable();
    assert_eq!(both, [child, mother]);
    // za poslední generací se rámeček nekreslí, jde ale rozbalit
    let cut = graph(1, All);
    assert_eq!(cut.father_unknown, [child]);
    assert_eq!(cut.more_ancestors, [mother]);
    assert_eq!(graph(5, Agnatic).father_unknown, [child]);
    assert!(graph(5, Cognatic).father_unknown.is_empty());
    let depth = |id: i64| s.tree_depth(id, &TreeOptions::default()).unwrap().up;
    assert_eq!((depth(child), depth(mother)), (2, 1));

    let fan = s.fan_chart(child, 4).unwrap().unwrap();
    assert_eq!(fan.total, 2);
    assert!(fan.slots.iter().all(|x| x.father_unknown));

    let family = s.family_tree(child, None, false, false).unwrap().unwrap();
    assert!(family.graph.father_unknown.contains(&child));
}
