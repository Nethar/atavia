//! Hledání osoby online: archiv podle místa narození a odkazy (syntetická data).

use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn person(given: &str, surname: &str, birth_surname: &str, birth: &str, place: &str) -> PersonData {
    let mut names = vec![Name {
        given: given.into(),
        surname: surname.into(),
        kind: NameKind::Primary,
        ..Default::default()
    }];
    if !birth_surname.is_empty() {
        names.push(Name {
            surname: birth_surname.into(),
            kind: NameKind::Birth,
            ..Default::default()
        });
    }
    PersonData {
        sex: Some(Sex::Female),
        living: false,
        names,
        events: vec![EventData {
            kind: "birth".into(),
            date: birth.into(),
            place: place.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn archive_from_birth_place() {
    let mut s = Store::in_memory().unwrap();
    let anna = s
        .create_person(&person(
            "Anna Marie",
            "Nováková",
            "Zkušební",
            "asi 1850",
            "Horní Sloupnice 12",
        ))
        .unwrap();
    let r = s.online_search(anna).unwrap().unwrap();
    assert_eq!(r.municipality, "Horní Sloupnice");
    assert_eq!(r.region, "Pardubický kraj");
    assert_eq!(r.archive.as_ref().map(|a| a.id), Some("soahk"));
    assert_eq!(r.birth_year, Some(1850));
    assert!(r.birth_approx);
    let fs = &r.links.iter().find(|l| l.id == "familysearch").unwrap().url;
    // v záznamech o narození rodné příjmení, rozmezí ±5 let u přibližného data
    assert!(fs.contains("q.surname=Zku%C5%A1ebn%C3%AD"), "{fs}");
    assert!(
        fs.contains("q.birthLikeDate.from=1845&q.birthLikeDate.to=1855"),
        "{fs}"
    );
    assert!(r.links.iter().any(|l| l.id == "kdejsme"));

    let jan = s
        .create_person(&person("Jan", "Zkušební", "", "3.4.1890", "Olomouc"))
        .unwrap();
    let r = s.online_search(jan).unwrap().unwrap();
    assert_eq!(r.archive.as_ref().map(|a| a.id), Some("zao"));

    // místo mimo seznam obcí: archiv neznámý, odkazy zůstávají
    let x = s
        .create_person(&person(
            "Petr",
            "Zkušební",
            "",
            "1900",
            "Zkušebnov nad Testem",
        ))
        .unwrap();
    let r = s.online_search(x).unwrap().unwrap();
    assert!(r.archive.is_none());
    assert!(r.links.iter().any(|l| l.id == "familysearch"));
}

#[test]
fn gaps_in_pedigree() {
    use atavia_core::{Relative, RelativeSource};
    let mut s = Store::in_memory().unwrap();
    let mut jan = person("Jan", "Zkušební", "", "1900", "Horní Sloupnice");
    jan.sex = Some(Sex::Male);
    let jan = s.create_person(&jan).unwrap();
    let mut otec = person("Otec", "Zkušební", "", "1870", "Olomouc");
    otec.sex = Some(Sex::Male);
    let otec = s
        .add_relative(jan, Relative::Parent, &RelativeSource::New(otec))
        .unwrap();
    let mut deda = person("Děda", "Zkušební", "", "", "");
    deda.sex = Some(Sex::Male);
    deda.events.clear();
    let deda = s
        .add_relative(otec, Relative::Parent, &RelativeSource::New(deda))
        .unwrap();

    let g = s.tree_gaps(jan).unwrap().unwrap();
    let stats: Vec<(u32, u64, u64)> = g
        .generations
        .iter()
        .map(|x| (x.generation, x.expected, x.known))
        .collect();
    assert_eq!(stats, vec![(1, 2, 1), (2, 4, 1), (3, 8, 0)]);
    assert_eq!(g.ancestors, 2);
    // linie končí u Jana (chybí matka), otce (chybí matka) a dědy (chybí oba)
    let ends: Vec<(i64, u32, bool, bool)> = g
        .ends
        .iter()
        .map(|e| {
            (
                e.person.id,
                e.generation,
                e.missing_father,
                e.missing_mother,
            )
        })
        .collect();
    assert_eq!(
        ends,
        vec![
            (jan, 0, false, true),
            (otec, 1, false, true),
            (deda, 2, true, true)
        ]
    );
    let otec_end = g.ends.iter().find(|e| e.person.id == otec).unwrap();
    assert_eq!(otec_end.birth_year, Some(1870));
    assert_eq!(otec_end.archive.as_ref().map(|a| a.id), Some("zao"));
    assert_eq!(
        g.no_birth_date.iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![deda]
    );
    assert_eq!(
        g.no_birth_place.iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![deda]
    );
    assert_eq!(g.no_sources.len(), 3);
    assert!(s.tree_gaps(9999).unwrap().is_none());
}

#[test]
fn pedigree_collapse_of_cousin_marriage() {
    use atavia_core::{PersonId, Relative, RelativeSource};
    let mut s = Store::in_memory().unwrap();
    let mk = |given: &str, sex: Sex| {
        let mut p = person(given, "Zkušební", "", "", "");
        p.sex = Some(sex);
        p.events.clear();
        p
    };
    fn union(s: &Store, a: PersonId) -> i64 {
        s.person_card(a).unwrap().unwrap().unions[0].family_id
    }
    fn child(s: &mut Store, parent: PersonId, data: atavia_core::PersonData) -> PersonId {
        let family = Some(union(s, parent));
        s.add_relative(
            parent,
            Relative::Child { family },
            &RelativeSource::New(data),
        )
        .unwrap()
    }
    // Děd a Babička → Syn, Dcera → Bratranec × Sestřenice → Vnuk
    let ded = s.create_person(&mk("Děd", Sex::Male)).unwrap();
    let bab = s
        .add_relative(
            ded,
            Relative::Partner,
            &RelativeSource::New(mk("Babička", Sex::Female)),
        )
        .unwrap();
    let syn = child(&mut s, ded, mk("Syn", Sex::Male));
    let dcera = child(&mut s, ded, mk("Dcera", Sex::Female));
    s.add_relative(
        syn,
        Relative::Partner,
        &RelativeSource::New(mk("Snacha", Sex::Female)),
    )
    .unwrap();
    s.add_relative(
        dcera,
        Relative::Partner,
        &RelativeSource::New(mk("Zeť", Sex::Male)),
    )
    .unwrap();
    let x = child(&mut s, syn, mk("Bratranec", Sex::Male));
    let y = child(&mut s, dcera, mk("Sestřenice", Sex::Female));
    s.add_relative(x, Relative::Partner, &RelativeSource::Existing(y))
        .unwrap();
    let z = child(&mut s, x, mk("Vnuk", Sex::Male));

    let g = s.tree_gaps(z).unwrap().unwrap();
    let stats: Vec<(u32, u64, u64)> = g
        .generations
        .iter()
        .map(|x| (x.generation, x.known, x.repeated))
        .collect();
    // rodiče, 4 prarodiče, 3. generace: Děd a Babička dvakrát
    assert_eq!(stats[0], (1, 2, 0));
    assert_eq!(stats[1], (2, 4, 0));
    assert_eq!(stats[2], (3, 4, 2));
    // Statistika počítá totéž, jen bez poslední prázdné generace
    let fill = s.pedigree_fill(z).unwrap();
    assert_eq!(fill.generations[..], g.generations[..3]);
    assert_eq!((fill.known, fill.expected, fill.repeated), (10, 14, 2));
    let mut rep: Vec<(i64, u32, u32)> = g
        .repeated
        .iter()
        .map(|r| (r.person.id, r.slots, r.generation))
        .collect();
    rep.sort();
    let mut want = vec![(ded, 2, 3), (bab, 2, 3)];
    want.sort();
    assert_eq!(rep, want);
    // každý předek jen jednou
    assert_eq!(g.ancestors, 8);
}
