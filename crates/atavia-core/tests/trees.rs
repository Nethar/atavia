//! Další druhy stromů (Rodina) na syntetických datech.

use atavia_core::{Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store, TreeOptions};

fn person(given: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Testovací".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn new(given: &str, sex: Sex) -> RelativeSource {
    RelativeSource::New(person(given, sex))
}

#[test]
fn family_tree_shows_one_union_with_both_sets_of_parents() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    let father = s
        .add_relative(me, Relative::Parent, &new("Jan", Sex::Male))
        .unwrap();
    let mother = s
        .add_relative(me, Relative::Parent, &new("Marie", Sex::Female))
        .unwrap();
    let grandpa = s
        .add_relative(father, Relative::Parent, &new("Karel", Sex::Male))
        .unwrap();
    let wife = s
        .add_relative(me, Relative::Partner, &new("Eva", Sex::Female))
        .unwrap();
    let wife_father = s
        .add_relative(wife, Relative::Parent, &new("Oto", Sex::Male))
        .unwrap();
    let wife_mother = s
        .add_relative(wife, Relative::Parent, &new("Ida", Sex::Female))
        .unwrap();
    let first = s.person_card(me).unwrap().unwrap().unions[0].family_id;
    let kid = s
        .add_relative(
            me,
            Relative::Child {
                family: Some(first),
            },
            &new("Adam", Sex::Male),
        )
        .unwrap();
    let grandkid = s
        .add_relative(
            kid,
            Relative::Child { family: None },
            &new("Ben", Sex::Male),
        )
        .unwrap();
    let second_wife = s
        .add_relative(me, Relative::Partner, &new("Jana", Sex::Female))
        .unwrap();

    let t = s.family_tree(me, None, false, false).unwrap().unwrap();
    assert_eq!(t.family, Some(first));
    assert_eq!(t.unions.len(), 2);
    assert_eq!(t.unions[0].partner.as_ref().unwrap().id, wife);
    assert_eq!(t.unions[1].partner.as_ref().unwrap().id, second_wife);
    let ids: Vec<_> = t.graph.people.iter().map(|p| p.id).collect();
    for id in [me, father, mother, wife, wife_father, wife_mother, kid] {
        assert!(ids.contains(&id), "chybí {id}");
    }
    for id in [grandpa, grandkid, second_wife] {
        assert!(!ids.contains(&id), "navíc {id}");
    }
    // svazek s dětmi a rodiny rodičů obou partnerů
    assert_eq!(t.graph.families.len(), 3);
    let union = t.graph.families.iter().find(|f| f.id == first).unwrap();
    assert_eq!(union.children, [kid]);

    // druhý svazek
    let second = t.unions[1].id;
    let t2 = s
        .family_tree(me, Some(second), false, false)
        .unwrap()
        .unwrap();
    assert_eq!(t2.family, Some(second));
    let ids: Vec<_> = t2.graph.people.iter().map(|p| p.id).collect();
    assert!(ids.contains(&second_wife) && !ids.contains(&wife));

    // svazek jiné osoby se nepoužije, osoba bez svazku má jen rodiče
    let t3 = s
        .family_tree(me, Some(9999), false, false)
        .unwrap()
        .unwrap();
    assert_eq!(t3.family, Some(first));
    let alone = s.create_person(&person("Sám", Sex::Male)).unwrap();
    let single = s.family_tree(alone, None, false, false).unwrap().unwrap();
    assert_eq!(single.family, None);
    assert_eq!(single.graph.people.len(), 1);
    // otcův svazek s rodiči otce (dědeček) i matky (bez rodičů)
    let up = s.family_tree(father, None, false, false).unwrap().unwrap();
    let ids: Vec<_> = up.graph.people.iter().map(|p| p.id).collect();
    assert!(ids.contains(&grandpa) && ids.contains(&mother) && ids.contains(&me));
    assert!(s.family_tree(9999, None, false, false).unwrap().is_none());
}

#[test]
fn wide_family_adds_grandparents_uncles_and_cousins() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    let mut add = |to: i64, relative: Relative, name: &str, sex: Sex| {
        s.add_relative(to, relative, &new(name, sex)).unwrap()
    };
    let child = Relative::Child { family: None };
    let father = add(me, Relative::Parent, "Jan", Sex::Male);
    let grandpa = add(father, Relative::Parent, "Karel", Sex::Male);
    let great = add(grandpa, Relative::Parent, "Josef", Sex::Male);
    let uncle = add(grandpa, child, "Emil", Sex::Male);
    let aunt = add(uncle, Relative::Partner, "Olga", Sex::Female);
    let cousin = add(uncle, child, "Alois", Sex::Male);
    let cousin_kid = add(cousin, child, "Vít", Sex::Male);
    let great_uncle = add(great, child, "Matouš", Sex::Male);
    let brother = add(father, child, "Pavel", Sex::Male);
    let wife = add(me, Relative::Partner, "Eva", Sex::Female);
    let wife_mother = add(wife, Relative::Parent, "Ida", Sex::Female);
    let wife_grandma = add(wife_mother, Relative::Parent, "Anežka", Sex::Female);
    let wife_uncle = add(wife_grandma, child, "Hugo", Sex::Male);
    let union = s.person_card(me).unwrap().unwrap().unions[0].family_id;
    let kid = s
        .add_relative(
            me,
            Relative::Child {
                family: Some(union),
            },
            &new("Adam", Sex::Male),
        )
        .unwrap();

    let ids = |wide: bool| -> Vec<i64> {
        let t = s.family_tree(me, None, wide, false).unwrap().unwrap();
        t.graph.people.iter().map(|p| p.id).collect()
    };
    let mut narrow = ids(false);
    narrow.sort_unstable();
    let mut expected = vec![me, father, wife, wife_mother, kid];
    expected.sort_unstable();
    assert_eq!(narrow, expected);

    let mut wide = ids(true);
    wide.sort_unstable();
    expected.extend([
        brother,
        grandpa,
        uncle,
        aunt,
        cousin,
        wife_grandma,
        wife_uncle,
    ]);
    expected.sort_unstable();
    assert_eq!(wide, expected);
    for id in [great, great_uncle, cousin_kid] {
        assert!(!wide.contains(&id), "navíc {id}");
    }
}

/// Osoby se zapsaným otcem i matkou jsou v `both_parents`, i když je strom nekreslí.
#[test]
fn both_parents_are_known_outside_the_view() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    let mut add = |to: i64, relative: Relative, name: &str, sex: Sex| {
        s.add_relative(to, relative, &new(name, sex)).unwrap()
    };
    let wife = add(me, Relative::Partner, "Eva", Sex::Female);
    add(wife, Relative::Parent, "Oto", Sex::Male);
    add(wife, Relative::Parent, "Ida", Sex::Female);
    let kid = add(me, Relative::Child { family: None }, "Adam", Sex::Male);
    // muž má jen otce, jeho rodiče jsou oba
    let father = add(me, Relative::Parent, "Jan", Sex::Male);
    add(father, Relative::Parent, "Karel", Sex::Male);
    add(father, Relative::Parent, "Anežka", Sex::Female);

    let down = s
        .tree_graph(me, 0, 1, &TreeOptions::default())
        .unwrap()
        .unwrap();
    assert!(down.both_parents.contains(&wife));
    assert!(!down.both_parents.contains(&me));
    // dítě bez zapsané matky
    assert!(!down.both_parents.contains(&kid));
    let family = s.family_tree(me, None, false, false).unwrap().unwrap();
    assert!(family.graph.both_parents.contains(&father));
    assert!(!family.graph.both_parents.contains(&me));
}

/// Křest bez data ukáže v boxu první řádek poznámky (v Ancestry 1 byl křest volný text).
#[test]
fn baptism_without_date_shows_its_note() {
    use atavia_core::EventData;
    let mut s = Store::in_memory().unwrap();
    let mut shown = |rows: &[(&str, &str)]| {
        let mut data = person("Karel", Sex::Male);
        data.events = rows
            .iter()
            .map(|(date, note)| EventData {
                kind: "baptism".into(),
                date: (*date).into(),
                description: (*note).into(),
                ..Default::default()
            })
            .collect();
        let id = s.create_person(&data).unwrap();
        let d = s.box_details(&[id]).unwrap();
        d[0].fields.get("baptism").cloned()
    };
    assert_eq!(shown(&[("", "NOZ\nDruhý řádek")]).as_deref(), Some("NOZ"));
    assert_eq!(shown(&[("3.5.1900", "NOZ")]).as_deref(), Some("3.5.1900"));
    assert_eq!(
        shown(&[("", "farnost"), ("3.5.1900", "")]).as_deref(),
        Some("3.5.1900")
    );
    assert_eq!(shown(&[("", "")]), None);
}

/// Sňatek bratrance a sestřenice: žena je dcerou mužova strýce, rodina jejích rodičů
/// je ve výřezu jednou a drží všechny jejich děti v pořadí.
#[test]
fn wide_family_handles_marriage_of_cousins() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    let mut add = |to: i64, relative: Relative, name: &str, sex: Sex| {
        s.add_relative(to, relative, &new(name, sex)).unwrap()
    };
    let child = Relative::Child { family: None };
    let father = add(me, Relative::Parent, "Jan", Sex::Male);
    let grandpa = add(father, Relative::Parent, "Karel", Sex::Male);
    let uncle = add(grandpa, child, "Emil", Sex::Male);
    let brother_in_law = add(uncle, child, "Alois", Sex::Male);
    let wife = add(uncle, child, "Eva", Sex::Female);
    s.add_relative(me, Relative::Partner, &RelativeSource::Existing(wife))
        .unwrap();

    let g = s.family_tree(me, None, true, false).unwrap().unwrap().graph;
    let with_wife: Vec<_> = g
        .families
        .iter()
        .filter(|f| f.children.contains(&wife))
        .collect();
    assert_eq!(with_wife.len(), 1);
    assert_eq!(with_wife[0].children, [brother_in_law, wife]);
    let top = g
        .families
        .iter()
        .find(|f| f.partner1 == Some(grandpa) || f.partner2 == Some(grandpa))
        .unwrap();
    assert_eq!(top.children, [father, uncle]);
}

#[test]
fn box_and_union_details_fill_template_fields() {
    use atavia_core::{EventData, UnionKind};
    let mut s = Store::in_memory().unwrap();
    let ev = |kind: &str, date: &str, place: &str, desc: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        description: desc.into(),
        ..Default::default()
    };
    let mut data = person("Karel", Sex::Male);
    data.names[0].prefix_title = "Ing.".into();
    data.names.push(Name {
        surname: "Starý".into(),
        kind: NameKind::Birth,
        ..Default::default()
    });
    data.events = vec![
        ev("birth", "15.3.1900", "Brno", ""),
        ev("death", "20.6.1972", "Praha", "zápal plic"),
        ev("occupation", "", "", "kovář"),
        ev("occupation", "", "", "sedlák"),
    ];
    let karel = s.create_person(&data).unwrap();
    let wife = s
        .add_relative(karel, Relative::Partner, &new("Eva", Sex::Female))
        .unwrap();
    let family = s.person_card(karel).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[ev("marriage", "1.5.1925", "Olomouc", "")],
    )
    .unwrap();

    let d = s.box_details(&[karel, wife, 9999]).unwrap();
    assert_eq!(d.len(), 2);
    let f = &d[0].fields;
    let get = |k: &str| f.get(k).map(String::as_str);
    assert_eq!(get("given"), Some("Karel"));
    assert_eq!(get("surname"), Some("Testovací"));
    assert_eq!(get("birth_surname"), Some("Starý"));
    assert_eq!(get("title_before"), Some("Ing."));
    assert_eq!(get("birth"), Some("15.3.1900"));
    assert_eq!(get("birth_place"), Some("Brno"));
    assert_eq!(get("death_place"), Some("Praha"));
    assert_eq!(get("death_cause"), Some("zápal plic"));
    assert_eq!(get("occupation"), Some("kovář"));
    assert_eq!(get("occupation_all"), Some("kovář, sedlák"));
    assert_eq!(get("age"), Some("72"));
    assert_eq!(get("ident"), Some(karel.to_string().as_str()));
    assert!(!d[1].fields.contains_key("birth"));

    let u = s.union_details(&[family]).unwrap();
    assert_eq!(u[0].fields.get("wedding").unwrap(), "1.5.1925");
    assert_eq!(u[0].fields.get("wedding_place").unwrap(), "Olomouc");
}

#[test]
fn person_forms_cover_selection_and_render_to_pdf() {
    use atavia_core::forms::{FormSelection, form_pages};
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male)).unwrap();
    let father = s
        .add_relative(me, Relative::Parent, &new("Jan <&>", Sex::Male))
        .unwrap();
    s.add_relative(me, Relative::Partner, &new("Eva", Sex::Female))
        .unwrap();

    let one = s.person_forms(FormSelection::Person { id: me }).unwrap();
    assert_eq!(one.len(), 1);
    assert!(one[0].contains("Formulář osoby: Petr Testovací"));
    assert!(one[0].contains("Jan &lt;&amp;&gt; Testovací"), "otec");
    assert!(one[0].contains("Eva Testovací"), "partnerka");
    assert!(one[0].contains("vyplněno"));

    assert_eq!(s.person_forms(FormSelection::All).unwrap().len(), 3);
    assert_eq!(s.person_forms_count(FormSelection::All).unwrap(), 3);
    // nikdo nemá vyplněno všechno, nikdo nemá méně než 0 %
    assert_eq!(
        s.person_forms_count(FormSelection::Below { percent: 101 })
            .unwrap(),
        3
    );
    assert!(
        s.person_forms(FormSelection::Below { percent: 0 })
            .unwrap()
            .is_empty()
    );
    assert!(
        s.person_forms(FormSelection::Person { id: 9999 })
            .unwrap()
            .is_empty()
    );
    let blank = s.person_forms(FormSelection::Blank).unwrap();
    assert_eq!(blank.len(), 1);
    assert!(blank[0].contains(">Formulář osoby<"));

    // dlouhý seznam dětí pokračuje na další stránce
    for i in 0..40 {
        s.add_relative(
            father,
            Relative::Child { family: None },
            &new(&format!("Dítě {i}"), Sex::Male),
        )
        .unwrap();
    }
    let card = s.person_card(father).unwrap().unwrap();
    let pages = form_pages(Some(&card), None);
    assert!(pages.len() >= 2);
    assert!(pages[1].contains("(pokračování)"));
    assert!(pages[1].contains("strana 2 z"));

    // začátek pro náhled jsou tytéž stránky jako v celém PDF
    let all = s.person_forms(FormSelection::All).unwrap();
    for count in [0, 1, 3, all.len(), all.len() + 5] {
        let (first, more) = s.person_forms_beginning(FormSelection::All, count).unwrap();
        assert_eq!(first, all[..count.min(all.len())]);
        assert_eq!(more, count < all.len());
    }

    let pdf = atavia_core::render::svgs_to_pdf(&pages, "Formuláře", &|_| None).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn birth_surname_falls_back_to_surname() {
    let mut s = Store::in_memory().unwrap();
    // muž jen s rodným příjmením (jako po převodu z Ancestry 1)
    let mut only_birth = person("Václav", Sex::Male);
    only_birth.names[0].surname = String::new();
    only_birth.names.push(Name {
        given: "Václav".into(),
        surname: "Nejedlo".into(),
        kind: NameKind::Birth,
        ..Default::default()
    });
    // muž jen s příjmením: rodné příjmení je totéž
    let mut only_surname = person("Vojtěch", Sex::Male);
    only_surname.names[0].surname = "Nejedlo".into();
    let a = s.create_person(&only_birth).unwrap();
    let b = s.create_person(&only_surname).unwrap();
    // vdaná žena bez rodného příjmení ho nemá (příjmení je po sňatku)
    let mut woman = person("Marie", Sex::Female);
    woman.names[0].surname = "Nejedlá".into();
    let w = s.create_person(&woman).unwrap();
    // svobodná žena (bez partnera) má rodné příjmení stejné jako příjmení (Gramps)
    let wf = &s.box_details(&[w]).unwrap()[0].fields;
    assert_eq!(wf.get("birth_surname").map(String::as_str), Some("Nejedlá"));
    // dítě bez otce z ní vdanou ženu nedělá
    s.add_relative(
        w,
        Relative::Child { family: None },
        &RelativeSource::New(person("Jan", Sex::Male)),
    )
    .unwrap();
    let wf = &s.box_details(&[w]).unwrap()[0].fields;
    assert_eq!(wf.get("birth_surname").map(String::as_str), Some("Nejedlá"));
    s.add_relative(
        w,
        Relative::Partner,
        &RelativeSource::New(person("Josef", Sex::Male)),
    )
    .unwrap();
    let wf = &s.box_details(&[w]).unwrap()[0].fields;
    assert_eq!(wf.get("birth_surname"), None);
    let d = s.box_details(&[a, b]).unwrap();
    for f in &d {
        assert_eq!(f.fields.get("surname").map(String::as_str), Some("Nejedlo"));
        assert_eq!(
            f.fields.get("birth_surname").map(String::as_str),
            Some("Nejedlo")
        );
    }
}

#[test]
fn box_details_carry_named_custom_fields() {
    let mut s = Store::in_memory().unwrap();
    let mut p = person("Karel", Sex::Male);
    p.attributes = vec![
        atavia_core::AttributeData {
            kind: "custom1".into(),
            value: "RL, OL".into(),
        },
        atavia_core::AttributeData {
            kind: "custom2".into(),
            value: "nepojmenovaný".into(),
        },
    ];
    let id = s.create_person(&p).unwrap();
    s.set_custom_label(1, "Doklady").unwrap();
    let f = &s.box_details(&[id]).unwrap()[0].fields;
    assert_eq!(f.get("custom1").map(String::as_str), Some("RL, OL"));
    assert_eq!(f.get("custom2").map(String::as_str), Some("nepojmenovaný"));
    // starší šablony s názvem údaje
    assert_eq!(f.get("custom:Doklady").map(String::as_str), Some("RL, OL"));
    assert!(
        !f.keys()
            .any(|k| k.starts_with("custom:") && k != "custom:Doklady")
    );
    // po přejmenování zůstává pevný klíč
    s.set_custom_label(1, "Listiny").unwrap();
    let f = &s.box_details(&[id]).unwrap()[0].fields;
    assert_eq!(f.get("custom1").map(String::as_str), Some("RL, OL"));
}

#[test]
fn union_line_follows_kind_and_recorded_events() {
    use atavia_core::{EventData, TreeOptions, UnionKind};
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Karel", Sex::Male)).unwrap();
    for name in ["Eva", "Dana"] {
        s.add_relative(me, Relative::Partner, &new(name, Sex::Female))
            .unwrap();
    }
    let ids: Vec<i64> = s.person_card(me).unwrap().unwrap().unions[..]
        .iter()
        .map(|u| u.family_id)
        .collect();
    let ev = |kind: &str, date: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        ..Default::default()
    };
    let shown = |s: &Store| {
        let tree = s
            .tree_graph(me, 0, 1, &TreeOptions::default())
            .unwrap()
            .unwrap();
        let partners: Vec<i64> = tree.people.iter().map(|p| p.id).collect();
        let view = s.view_graph(&partners).unwrap();
        let line = |g: &atavia_core::TreeGraph, id: i64| {
            let f = g.families.iter().find(|f| f.id == id).unwrap();
            (f.kind.clone(), f.position1)
        };
        for id in &ids {
            assert_eq!(line(&tree, *id), line(&view, *id));
        }
        [line(&tree, ids[0]), line(&tree, ids[1])]
    };
    let of = |kind: &str, pos: i64| (kind.to_string(), pos);

    s.update_family(ids[0], UnionKind::Partners, &[]).unwrap();
    assert_eq!(shown(&s), [of("partners", 0), of("married", 1)]);
    // partneři se zapsaným sňatkem jsou manželé, se zapsaným rozvodem rozvedení
    s.update_family(ids[0], UnionKind::Partners, &[ev("marriage", "1.5.1925")])
        .unwrap();
    s.update_family(ids[1], UnionKind::Married, &[ev("divorce", "1930")])
        .unwrap();
    assert_eq!(shown(&s), [of("married", 0), of("divorced", 1)]);
    s.move_union(me, ids[1], -1).unwrap();
    assert_eq!(shown(&s), [of("married", 1), of("divorced", 0)]);
}
