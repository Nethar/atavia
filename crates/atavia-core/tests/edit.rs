//! Úpravy rodokmenu a historie Zpět/Znovu na syntetických datech.

use atavia_core::card::EventDetail;
use atavia_core::{
    AttributeData, EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
    TreeLine, TreeOptions, UnionKind,
};

fn person(given: &str, surname: &str, sex: Sex, birth: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: true,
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
                place: "Brno".into(),
                ..Default::default()
            }]
        },
        ..Default::default()
    }
}

#[test]
fn builds_family_and_undoes_everything() {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, "1890"))
        .unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1895")),
        )
        .unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    assert_eq!(card.unions.len(), 1);
    let family = card.unions[0].family_id;

    let petr = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person("Petr", "Novák", Sex::Male, "1920")),
        )
        .unwrap();
    let eva = s
        .add_relative(
            petr,
            Relative::Sibling,
            &RelativeSource::New(person("Eva", "Nováková", Sex::Female, "1918")),
        )
        .unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert_eq!(card.parents[0].father.as_ref().unwrap().id, jan);
    assert_eq!(card.parents[0].mother.as_ref().unwrap().id, marie);
    assert_eq!(card.parents[0].siblings[0].id, eva);
    // děti seřazené podle narození
    let jan_card = s.person_card(jan).unwrap().unwrap();
    let kids: Vec<_> = jan_card.unions[0].children.iter().map(|c| c.id).collect();
    assert_eq!(kids, [eva, petr]);

    // sňatek k rodině
    s.update_family(
        family,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            date: "5.5.1915".into(),
            place: "Brno".into(),
            details: vec![EventDetail {
                kind: "witnesses".into(),
                value: "Josef".into(),
                person: None,
            }],
            ..Default::default()
        }],
    )
    .unwrap();
    let before_delete = s.person_card(jan).unwrap().unwrap();
    assert_eq!(before_delete.unions[0].events[0].date, "5.5.1915");

    // Smazání Marie a návrat zpět obnoví vše včetně vazeb.
    s.delete_person(marie).unwrap();
    assert!(s.person_card(marie).unwrap().is_none());
    let after = s.person_card(jan).unwrap().unwrap();
    assert!(after.unions[0].partner.is_none());
    assert_eq!(
        s.history_state().undo.as_deref(),
        Some("smazání osoby Marie Nováková")
    );
    let list = s.history_list();
    assert!(list.undone.is_empty());
    assert_eq!(list.done[0].label, "přidání osoby Jan Novák");
    assert_eq!(
        list.done[1].label,
        "přidání partnera Marie Nováková k osobě Jan Novák"
    );
    // skok o několik kroků zpět a zase dopředu
    let total = list.done.len();
    s.history_go(-3).unwrap();
    let list = s.history_list();
    assert_eq!(list.done.len(), total - 3);
    assert_eq!(list.undone.len(), 3);
    s.history_go(2).unwrap();
    assert_eq!(s.history_list().undone.len(), 1);
    s.history_go(1).unwrap();
    assert!(s.person_card(marie).unwrap().is_none());
    s.undo().unwrap();
    assert_eq!(s.person_card(jan).unwrap().unwrap(), before_delete);
    s.redo().unwrap();
    assert!(s.person_card(marie).unwrap().is_none());
    s.undo().unwrap();

    // Vrácení všech kroků vede k prázdnému rodokmenu, Znovu vše obnoví.
    while s.undo().unwrap().is_some() {}
    assert_eq!(s.stats().unwrap().people, 0);
    assert_eq!(s.stats().unwrap().families, 0);
    while s.redo().unwrap().is_some() {}
    // posledním krokem je znovu smazání Marie
    assert!(s.person_card(marie).unwrap().is_none());
    s.undo().unwrap();
    assert_eq!(s.person_card(jan).unwrap().unwrap(), before_delete);
}

#[test]
fn second_parent_joins_existing_union() {
    let mut s = Store::in_memory().unwrap();
    let child = s
        .create_person(&person("Karel", "", Sex::Male, ""))
        .unwrap();
    let mother = s
        .add_relative(
            child,
            Relative::Parent,
            &RelativeSource::New(person("Eva", "", Sex::Female, "")),
        )
        .unwrap();
    let father = s
        .add_relative(
            mother,
            Relative::Partner,
            &RelativeSource::New(person("Adam", "", Sex::Male, "")),
        )
        .unwrap();
    // Otec se přidá jako rodič: dítě se přesune do svazku Eva + Adam.
    s.add_relative(child, Relative::Parent, &RelativeSource::Existing(father))
        .unwrap();
    let card = s.person_card(child).unwrap().unwrap();
    assert_eq!(card.parents.len(), 1);
    assert_eq!(card.parents[0].father.as_ref().unwrap().id, father);
    assert_eq!(card.parents[0].mother.as_ref().unwrap().id, mother);
    assert_eq!(s.stats().unwrap().families, 1);

    // třetí rodič už nejde
    let other = s.create_person(&person("Jiný", "", Sex::Male, "")).unwrap();
    assert!(
        s.add_relative(child, Relative::Parent, &RelativeSource::Existing(other))
            .is_err()
    );
}

#[test]
fn update_person_replaces_data_and_keeps_event_ids() {
    let mut s = Store::in_memory().unwrap();
    let id = s
        .create_person(&person("Jan", "Novák", Sex::Male, "1890"))
        .unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    let birth_id = card.events[0].id;

    let mut data = person("Jan", "Novák", Sex::Male, "");
    data.living = false;
    data.events = vec![
        EventData {
            id: Some(birth_id),
            kind: "birth".into(),
            date: "12.3.1890".into(),
            place: "Olomouc".into(),
            ..Default::default()
        },
        EventData {
            kind: "death".into(),
            date: "okolo 1950".into(),
            ..Default::default()
        },
    ];
    s.update_person(id, &data).unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    assert_eq!(card.events.len(), 2);
    assert_eq!(card.events[0].id, birth_id);
    assert_eq!(card.events[0].place, "Olomouc");
    assert_eq!(card.person.death.as_deref(), Some("okolo 1950"));
    assert!(!card.person.living);
    // nepoužité místo „Brno“ zmizí
    let summaries = s.person_summaries().unwrap();
    assert_eq!(summaries[0].birth.as_deref(), Some("12.3.1890"));

    s.undo().unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    assert_eq!(card.events.len(), 1);
    assert_eq!(card.events[0].place, "Brno");
}

#[test]
fn edits_are_saved_in_file() {
    let dir = std::env::temp_dir().join(format!("atavia-edit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strom.atavia");
    std::fs::remove_file(&path).ok();
    {
        let mut s = Store::open(&path).unwrap();
        s.create_person(&person("Jan", "Novák", Sex::Male, "1890"))
            .unwrap();
        s.set_tree_name("Novákovi").unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.stats().unwrap().people, 1);
    assert_eq!(s.meta("name").unwrap().as_deref(), Some("Novákovi"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn warns_about_conflicting_dates() {
    let mut s = Store::in_memory().unwrap();
    let mut jan_data = person("Jan", "Novák", Sex::Male, "1890");
    jan_data.events.push(EventData {
        kind: "death".into(),
        date: "1950".into(),
        ..Default::default()
    });
    let jan = s.create_person(&jan_data).unwrap();

    // dítě narozené 1880 (před otcem) a nesmyslné datum
    let mut child = person("Petr", "Novák", Sex::Male, "1880");
    child.events.push(EventData {
        kind: "death".into(),
        date: "31.2.1960".into(),
        ..Default::default()
    });
    let warnings = s
        .check_person(None, &child, Some((jan, Relative::Child { family: None })))
        .unwrap();
    let text: Vec<_> = warnings.iter().map(|w| w.message.as_str()).collect();
    assert!(text.iter().any(|m| m.contains("neexistuje")), "{text:?}");
    assert!(
        text.iter().any(|m| m.contains("až po narození dítěte")),
        "{text:?}"
    );

    // úmrtí před narozením u samotné osoby
    let mut bad = person("Eva", "", Sex::Female, "1900");
    bad.events.push(EventData {
        kind: "death".into(),
        date: "1899".into(),
        ..Default::default()
    });
    let w = s.check_person(None, &bad, None).unwrap();
    assert!(w.iter().any(|w| w.message.contains("Úmrtí je dřív")));

    // existující dítě, otec zemřel dávno před jeho narozením
    let petr = s
        .add_relative(
            jan,
            Relative::Child { family: None },
            &RelativeSource::New(person("Karel", "Novák", Sex::Male, "1955")),
        )
        .unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    let data = atavia_core::PersonData {
        sex: Some(Sex::Male),
        names: card.names.clone(),
        events: vec![EventData {
            kind: "birth".into(),
            date: "1955".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let w = s.check_person(Some(petr), &data, None).unwrap();
    assert!(
        w.iter()
            .any(|w| w.message.contains("Otec Jan Novák zemřel před narozením")),
        "{w:?}"
    );

    // sňatek před narozením partnera
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "", Sex::Female, "1900")),
        )
        .unwrap();
    let family = s.person_card(marie).unwrap().unwrap().unions[0].family_id;
    let w = s
        .check_family(
            family,
            &[EventData {
                kind: "marriage".into(),
                date: "1895".into(),
                ..Default::default()
            }],
        )
        .unwrap();
    assert!(
        w.iter().any(|w| w.message.contains("ještě nenarodil")),
        "{w:?}"
    );
    assert_eq!(s.place_names().unwrap(), ["Brno"]);
}

#[test]
fn tree_graph_collects_ancestors_and_descendants() {
    let mut s = Store::in_memory().unwrap();
    let me = s
        .create_person(&person("Petr", "Novák", Sex::Male, "1950"))
        .unwrap();
    let new = |g: &str, sex: Sex| RelativeSource::New(person(g, "", sex, ""));
    let father = s
        .add_relative(me, Relative::Parent, &new("Jan", Sex::Male))
        .unwrap();
    let mother = s
        .add_relative(me, Relative::Parent, &new("Marie", Sex::Female))
        .unwrap();
    let grandpa = s
        .add_relative(father, Relative::Parent, &new("Karel", Sex::Male))
        .unwrap();
    let great = s
        .add_relative(grandpa, Relative::Parent, &new("Josef", Sex::Male))
        .unwrap();
    let wife = s
        .add_relative(me, Relative::Partner, &new("Eva", Sex::Female))
        .unwrap();
    let card = s.person_card(me).unwrap().unwrap();
    let fam = card.unions[0].family_id;
    let kid = s
        .add_relative(
            me,
            Relative::Child { family: Some(fam) },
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

    let g = s
        .tree_graph(me, 2, 1, &TreeOptions::default())
        .unwrap()
        .unwrap();
    let ids: Vec<_> = g.people.iter().map(|p| p.id).collect();
    for id in [me, father, mother, grandpa, wife, kid] {
        assert!(ids.contains(&id), "chybí {id}");
    }
    assert!(!ids.contains(&great));
    assert!(!ids.contains(&grandkid));
    assert_eq!(g.more_ancestors, [grandpa]);
    assert_eq!(g.more_descendants, [kid]);

    // celkový počet generací: s ním už strom nic nevynechá, o jednu méně ještě ano
    let depth = |line: TreeLine| {
        let options = TreeOptions {
            line,
            ..Default::default()
        };
        s.tree_depth(me, &options).unwrap()
    };
    let all = depth(TreeLine::All);
    assert_eq!((all.up, all.down), (3, 2));
    assert_eq!(depth(TreeLine::Agnatic).up, 3);
    assert_eq!(depth(TreeLine::Cognatic).up, 1);
    let g = s
        .tree_graph(me, all.up, all.down, &TreeOptions::default())
        .unwrap()
        .unwrap();
    assert!(g.more_ancestors.is_empty() && g.more_descendants.is_empty());
    let g = s
        .tree_graph(me, all.up - 1, all.down - 1, &TreeOptions::default())
        .unwrap()
        .unwrap();
    assert!(!g.more_ancestors.is_empty() && !g.more_descendants.is_empty());
    let last = s.tree_depth(great, &TreeOptions::default()).unwrap();
    assert_eq!((last.up, last.down), (0, 5));
    assert_eq!(s.fan_chart(me, 1).unwrap().unwrap().total, 3);
    assert_eq!(s.fan_chart(great, 5).unwrap().unwrap().total, 0);
    let parents = g
        .families
        .iter()
        .find(|f| f.children.contains(&me))
        .unwrap();
    assert_eq!(parents.partner1, Some(father));
    assert_eq!(parents.partner2, Some(mother));
    assert!(
        s.tree_graph(9999, 1, 1, &TreeOptions::default())
            .unwrap()
            .is_none()
    );

    // sourozenci a jejich potomci (strom příbuzenstva)
    let sister = s
        .add_relative(me, Relative::Sibling, &new("Jana", Sex::Female))
        .unwrap();
    let nephew = s
        .add_relative(
            sister,
            Relative::Child { family: None },
            &new("Ota", Sex::Male),
        )
        .unwrap();
    let plain = s
        .tree_graph(me, 1, 1, &TreeOptions::default())
        .unwrap()
        .unwrap();
    assert!(!plain.people.iter().any(|p| p.id == sister));
    let opts = TreeOptions {
        siblings: true,
        ..Default::default()
    };
    let g = s.tree_graph(me, 1, 1, &opts).unwrap().unwrap();
    let ids: Vec<_> = g.people.iter().map(|p| p.id).collect();
    assert!(ids.contains(&sister) && ids.contains(&nephew));
    let parents = g
        .families
        .iter()
        .find(|f| f.children.contains(&me))
        .unwrap();
    assert!(parents.children.contains(&sister));

    // agnátní a kognátní vývod
    let grandma = s
        .add_relative(mother, Relative::Parent, &new("Anna", Sex::Female))
        .unwrap();
    let line = |line| {
        let g = s
            .tree_graph(
                me,
                5,
                0,
                &TreeOptions {
                    siblings: false,
                    line,
                    ..Default::default()
                },
            )
            .unwrap()
            .unwrap();
        let mut ids: Vec<_> = g.families.iter().flat_map(|f| f.children.clone()).collect();
        ids.sort_unstable();
        ids
    };
    let mut agnatic = vec![me, father, grandpa];
    agnatic.sort_unstable();
    assert_eq!(line(TreeLine::Agnatic), agnatic);
    assert_eq!(line(TreeLine::Cognatic), [me, mother]);
    assert!(!line(TreeLine::Agnatic).contains(&grandma));
}

#[test]
fn suggestions_rank_used_values_first() {
    let mut s = Store::in_memory().unwrap();
    for (given, title) in [("Jan", "Ing."), ("Jan", "Ing."), ("Petr", "Mgr. art.")] {
        let mut p = person(given, "Novák", Sex::Male, "");
        p.names[0].prefix_title = title.into();
        p.attributes = vec![
            AttributeData {
                kind: "religion".into(),
                value: "římskokatolické".into(),
            },
            AttributeData {
                kind: "email".into(),
                value: format!("{given}@example.com"),
            },
        ];
        p.events = vec![
            EventData {
                kind: "death".into(),
                date: "1950".into(),
                details: vec![atavia_core::card::EventDetail {
                    kind: "cause".into(),
                    value: "tuberkulóza".into(),
                    person: None,
                }],
                ..Default::default()
            },
            EventData {
                kind: "occupation".into(),
                description: "rolník".into(),
                ..Default::default()
            },
        ];
        s.create_person(&p).unwrap();
    }
    let sg = s.suggestions().unwrap();
    assert_eq!(sg.given, ["Jan", "Petr"]);
    assert_eq!(sg.surnames, ["Novák"]);
    // použité i běžné tituly podle abecedy; žádný dvakrát
    assert!(sg.prefix_titles.contains(&"Mgr. art.".to_owned()));
    let mut sorted = sg.prefix_titles.clone();
    sorted.sort_by_key(|t| t.to_lowercase());
    assert_eq!(sg.prefix_titles, sorted);
    assert!(sg.prefix_titles.contains(&"MUDr.".to_owned()));
    assert_eq!(sg.prefix_titles.iter().filter(|t| *t == "Ing.").count(), 1);
    assert!(sg.suffix_titles.contains(&"Ph.D.".to_owned()));
    assert!(sg.details["cause"].contains(&"tuberkulóza".to_owned()));
    assert!(sg.details["cause"].contains(&"nehoda".to_owned()));
    assert_eq!(sg.attributes["religion"], ["římskokatolické"]);
    assert!(!sg.attributes.contains_key("email"));
    assert_eq!(sg.descriptions["occupation"], ["rolník"]);
}

/// Nabídky při psaní jsou podle české abecedy (jako v Ancestry 1), ne podle četnosti.
#[test]
fn suggestions_in_czech_alphabetical_order() {
    let mut s = Store::in_memory().unwrap();
    for (given, surname) in [
        ("Šimon", "Chalupa"),
        ("Zdeněk", "Hájek"),
        ("Zdeněk", "Čermák"),
        ("Zdeněk", "Cibulka"),
        ("Adam", "Řezníček"),
        ("Čeněk", "Rybář"),
        ("Zdeněk", "Hájek"),
    ] {
        s.create_person(&person(given, surname, Sex::Male, "1900"))
            .unwrap();
    }
    let sg = s.suggestions().unwrap();
    assert_eq!(sg.given, ["Adam", "Čeněk", "Šimon", "Zdeněk"]);
    assert_eq!(
        sg.surnames,
        ["Cibulka", "Čermák", "Hájek", "Chalupa", "Rybář", "Řezníček"]
    );
}

/// Mužům se nabízejí příjmení mužů, ženám příjmení žen (i tvary jako Novotná, ne jen -ová).
#[test]
fn surname_suggestions_by_sex() {
    let mut s = Store::in_memory().unwrap();
    for (given, surname, sex) in [
        ("Jan", "Novotný", Sex::Male),
        ("Eva", "Novotná", Sex::Female),
        ("Marie", "Dvořáková", Sex::Female),
        ("Petr", "Dvořák", Sex::Male),
        ("Alex", "Krejčí", Sex::Unknown),
        ("Anna", "Krejčí", Sex::Female),
        ("Kim", "Sůva", Sex::Unknown),
    ] {
        s.create_person(&person(given, surname, sex, "1900"))
            .unwrap();
    }
    let sg = s.suggestions().unwrap();
    assert_eq!(sg.surnames_male, ["Dvořák", "Novotný", "Sůva"]);
    assert_eq!(
        sg.surnames_female,
        ["Dvořáková", "Krejčí", "Novotná", "Sůva"]
    );
    assert_eq!(sg.surnames.len(), 6);
}

#[test]
fn half_siblings_and_partner_order() {
    let mut s = Store::in_memory().unwrap();
    let petr = s
        .create_person(&person("Petr", "Novák", Sex::Male, "1920"))
        .unwrap();
    let jan = s
        .add_relative(
            petr,
            Relative::Parent,
            &RelativeSource::New(person("Jan", "Novák", Sex::Male, "1890")),
        )
        .unwrap();
    let marie = s
        .add_relative(
            petr,
            Relative::Parent,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1895")),
        )
        .unwrap();
    let karel = s
        .add_relative(
            petr,
            Relative::HalfSibling { parent: jan },
            &RelativeSource::New(person("Karel", "Novák", Sex::Male, "1930")),
        )
        .unwrap();
    let card = s.person_card(petr).unwrap().unwrap();
    assert!(card.parents[0].siblings.is_empty());
    let half: Vec<_> = card.parents[0]
        .paternal_half_siblings
        .iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(half, vec![karel]);
    assert!(card.parents[0].maternal_half_siblings.is_empty());
    // Karel má jen otce
    let k = s.person_card(karel).unwrap().unwrap();
    assert_eq!(k.parents[0].father.as_ref().map(|p| p.id), Some(jan));
    assert!(k.parents[0].mother.is_none());
    // rodič, který není rodičem osoby, je chyba
    assert!(
        s.add_relative(
            petr,
            Relative::HalfSibling { parent: karel },
            &RelativeSource::New(person("X", "Y", Sex::Male, "")),
        )
        .is_err()
    );

    // Jan má dva svazky: s Marií a s neznámou; pořadí lze změnit
    let order = |s: &Store| -> Vec<Option<i64>> {
        s.person_card(jan)
            .unwrap()
            .unwrap()
            .unions
            .iter()
            .map(|u| u.partner.as_ref().map(|p| p.id))
            .collect()
    };
    assert_eq!(order(&s), vec![Some(marie), None]);
    let second = s.person_card(jan).unwrap().unwrap().unions[1].family_id;
    s.move_union(jan, second, -1).unwrap();
    assert_eq!(order(&s), vec![None, Some(marie)]);
    s.undo().unwrap();
    assert_eq!(order(&s), vec![Some(marie), None]);
}

#[test]
fn identifiers_are_unique_and_editable() {
    let mut s = Store::in_memory().unwrap();
    let a = s
        .create_person(&person("Jan", "Novák", Sex::Male, ""))
        .unwrap();
    let b = s
        .create_person(&person("Eva", "Nováková", Sex::Female, ""))
        .unwrap();
    let ident = |s: &Store, id| {
        s.person_summaries()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
            .ident
    };
    assert_eq!(ident(&s, a), a.to_string());
    s.set_identifier(a, "N-1").unwrap();
    assert_eq!(ident(&s, a), "N-1");
    assert!(s.set_identifier(b, "N-1").is_err());
    // číslo, které jako identifikátor už někdo má, nová osoba nedostane
    let next = b + 1;
    s.set_identifier(a, &next.to_string()).unwrap();
    let c = s
        .create_person(&person("Petr", "Novák", Sex::Male, ""))
        .unwrap();
    assert_eq!(c, next);
    assert_ne!(ident(&s, c), next.to_string());
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(ident(&s, a), "N-1");
}

/// Přidaní rodiče jsou manželé, ať se přidají po jednom nebo až po sourozenci. Dítě (i nevlastní
/// sourozenec) s neznámým druhým rodičem je ze svazku Partneři; ten ani svazek změněný ručně
/// doplnění druhého rodiče nezmění.
#[test]
fn added_parents_are_married() {
    fn add(s: &mut Store, of: i64, rel: Relative, name: &str, sex: Sex) -> i64 {
        let new = RelativeSource::New(person(name, "Novák", sex, ""));
        s.add_relative(of, rel, &new).unwrap()
    }
    let union = |s: &Store, id: i64| {
        let card = s.person_card(id).unwrap().unwrap();
        assert_eq!(card.unions.len(), 1);
        let u = &card.unions[0];
        (u.family_id, u.kind.clone(), u.partner.is_some())
    };
    let mut s = Store::in_memory().unwrap();

    let petr = s
        .create_person(&person("Petr", "Novák", Sex::Male, "1920"))
        .unwrap();
    let father = add(&mut s, petr, Relative::Parent, "Jan", Sex::Male);
    assert_eq!(union(&s, father).1, "married");
    let mother = add(&mut s, petr, Relative::Parent, "Marie", Sex::Female);
    let (_, kind, couple) = union(&s, mother);
    assert!(kind == "married" && couple);

    // sourozenci bez rodičů, otec doplněný až pak
    let eva = s
        .create_person(&person("Eva", "Nováková", Sex::Female, "1920"))
        .unwrap();
    add(&mut s, eva, Relative::Sibling, "Karel", Sex::Male);
    let father = add(&mut s, eva, Relative::Parent, "Josef", Sex::Male);
    assert_eq!(union(&s, father).1, "married");

    // dítě s neznámým partnerem; matka doplněná na kartě dítěte druh nezmění
    let top = s
        .create_person(&person("Adam", "Novák", Sex::Male, "1850"))
        .unwrap();
    let child = add(
        &mut s,
        top,
        Relative::Child { family: None },
        "Filip",
        Sex::Male,
    );
    let (_, kind, couple) = union(&s, top);
    assert!(kind == "partners" && !couple);
    let mother = add(&mut s, child, Relative::Parent, "Anna", Sex::Female);
    let (_, kind, couple) = union(&s, mother);
    assert!(kind == "partners" && couple);

    // nevlastní sourozenec po otci s neznámou matkou
    let half = Relative::HalfSibling { parent: top };
    add(&mut s, child, half, "Hugo", Sex::Male);
    let card = s.person_card(top).unwrap().unwrap();
    let kinds: Vec<_> = card.unions.iter().map(|u| u.kind.as_str()).collect();
    assert_eq!(kinds, ["partners", "partners"]);

    // ruční volba zůstane
    let ota = s
        .create_person(&person("Ota", "Novák", Sex::Male, "1900"))
        .unwrap();
    let mother = add(&mut s, ota, Relative::Parent, "Běta", Sex::Female);
    let family = union(&s, mother).0;
    s.update_family(family, UnionKind::Partners, &[]).unwrap();
    let father = add(&mut s, ota, Relative::Parent, "Václav", Sex::Male);
    assert_eq!(union(&s, father), (family, "partners".into(), true));
}

/// Uzamčená osoba (jako v Ancestry 1): údaje a vazby nelze měnit, dokud se neodemkne.
#[test]
fn locked_person_is_protected() {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Zamčený", Sex::Male, "1890"))
        .unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Zamčená", Sex::Female, "1895")),
        )
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    let petr = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person("Petr", "Zamčený", Sex::Male, "1920")),
        )
        .unwrap();

    s.set_locked(jan, true).unwrap();
    assert!(s.is_locked(jan).unwrap());
    assert!(s.person_card(jan).unwrap().unwrap().locked);
    assert!(s.history_state().undo.unwrap().contains("Jan Zamčený"));

    // úprava údajů odmítnuta, hláška jmenuje osobu
    let mut data = person("Johann", "Zamčený", Sex::Male, "1890");
    data.locked = true;
    let e = s.update_person(jan, &data).unwrap_err().to_string();
    assert!(e.contains("Jan Zamčený") && e.contains("uzamčen"), "{e}");
    // vazby uzamčené osoby
    assert!(s.remove_child(family, petr).is_err());
    assert!(s.remove_partner(family, marie).is_err());
    assert!(s.update_family(family, UnionKind::Partners, &[]).is_err());
    assert!(s.move_union(jan, family, 1).is_err());
    assert!(s.set_identifier(jan, "X1").is_err());
    assert!(
        s.add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person("Otec", "Zamčený", Sex::Male, "1860"))
        )
        .is_err()
    );
    // uzamčenou osobu nelze připojit jako dítě (změnili by se jí rodiče)
    let anna = s
        .create_person(&person("Anna", "Volná", Sex::Female, "1900"))
        .unwrap();
    s.set_locked(anna, true).unwrap();
    assert!(
        s.add_relative(
            jan,
            Relative::Child {
                family: Some(family)
            },
            &RelativeSource::Existing(anna)
        )
        .is_err()
    );
    // nové dítě nebo partnera přidat jde, stejně jako u Ancestry 1
    s.add_relative(
        jan,
        Relative::Child {
            family: Some(family),
        },
        &RelativeSource::New(person("Karel", "Zamčený", Sex::Male, "1925")),
    )
    .unwrap();
    // ostatní osoby se upravují normálně
    s.update_person(petr, &person("Petr", "Zamčený", Sex::Male, "1921"))
        .unwrap();

    // odemčení přes formulář je dovolené, pak jdou úpravy
    let mut unlocked = person("Jan", "Zamčený", Sex::Male, "1890");
    unlocked.locked = false;
    s.update_person(jan, &unlocked).unwrap();
    assert!(!s.is_locked(jan).unwrap());
    s.set_identifier(jan, "X1").unwrap();
    // zámek jde vrátit přes Zpět
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(s.is_locked(jan).unwrap());
    // smazat uzamčenou osobu jádro dovolí (rozhraní se zeptá)
    s.delete_person(jan).unwrap();
}

#[test]
fn person_with_death_is_not_living() {
    let mut s = Store::in_memory().unwrap();
    let id = s
        .create_person(&person("Jan", "Novák", Sex::Male, "1990"))
        .unwrap();
    assert!(s.person_card(id).unwrap().unwrap().person.living);

    // zaškrtnuté „žijící“ spolu s pohřbem: jádro osobu uloží jako zemřelou
    let mut data = person("Jan", "Novák", Sex::Male, "1990");
    data.living = true;
    data.events.push(EventData {
        kind: "burial".into(),
        place: "Brno".into(),
        ..Default::default()
    });
    s.update_person(id, &data).unwrap();
    assert!(!s.person_card(id).unwrap().unwrap().person.living);

    // prázdná událost úmrtí se neukládá a osoba dál žije
    let mut data = person("Jan", "Novák", Sex::Male, "1990");
    data.events.push(EventData {
        kind: "death".into(),
        ..Default::default()
    });
    s.update_person(id, &data).unwrap();
    assert!(s.person_card(id).unwrap().unwrap().person.living);
}

/// Údaje u události mají pevné pořadí podle druhu, i když je starší záznam má v jiném.
#[test]
fn event_details_have_fixed_order() {
    let mut s = Store::in_memory().unwrap();
    let detail = |kind: &str, value: &str| atavia_core::card::EventDetail {
        kind: kind.into(),
        value: value.into(),
        person: None,
    };
    let data = PersonData {
        events: vec![EventData {
            kind: "baptism".into(),
            details: vec![
                detail("vlastní", "x"),
                detail("officiant", "farář"),
                detail("godparent", "Bohumil"),
                detail("godparent", "Adam"),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    let id = s.create_person(&data).unwrap();
    let card = s.person_card(id).unwrap().unwrap();
    let values: Vec<&str> = card.events[0]
        .details
        .iter()
        .map(|d| d.value.as_str())
        .collect();
    assert_eq!(values, ["Bohumil", "Adam", "farář", "x"]);
}

#[test]
fn changed_birth_moves_child_among_siblings() {
    let mut s = Store::in_memory().unwrap();
    let father = s
        .create_person(&person("Jan", "Novák", Sex::Male, "1890"))
        .unwrap();
    let mut add = |given: &str, birth: &str| {
        s.add_relative(
            father,
            Relative::Child { family: None },
            &RelativeSource::New(person(given, "Novák", Sex::Male, birth)),
        )
        .unwrap()
    };
    let (petr, karel, ota) = (add("Petr", "1920"), add("Karel", "1925"), add("Ota", ""));
    let kids = |s: &Store| -> Vec<_> {
        let card = s.person_card(father).unwrap().unwrap();
        card.unions[0].children.iter().map(|c| c.id).collect()
    };
    assert_eq!(kids(&s), [petr, karel, ota]);
    // doplněné datum
    s.update_person(ota, &person("Ota", "Novák", Sex::Male, "3.4.1922"))
        .unwrap();
    assert_eq!(kids(&s), [petr, ota, karel]);
    // změněné datum
    s.update_person(petr, &person("Petr", "Novák", Sex::Male, "1930"))
        .unwrap();
    assert_eq!(kids(&s), [ota, karel, petr]);
    // smazané datum
    s.update_person(ota, &person("Ota", "Novák", Sex::Male, ""))
        .unwrap();
    assert_eq!(kids(&s), [karel, petr, ota]);
    s.undo().unwrap();
    assert_eq!(kids(&s), [ota, karel, petr]);
}
