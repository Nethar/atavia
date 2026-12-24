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
    assert_eq!(r.registers.len(), 1);
    let at = &r.registers[0];
    assert_eq!(at.municipality, "Horní Sloupnice");
    assert_eq!(at.region, "Pardubický kraj");
    assert_eq!(at.archive.as_ref().map(|a| a.id), Some("soahk"));
    assert_eq!(at.events[0].years, Some((1845, 1855)));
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
    let archive = r.registers[0].archive.as_ref();
    assert_eq!(archive.map(|a| a.id), Some("zao"));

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
    assert!(r.registers[0].archive.is_none());
    assert!(r.links.iter().any(|l| l.id == "familysearch"));
}

#[test]
fn registers_for_marriage_and_death() {
    use atavia_core::{Relative, RelativeSource};
    let event = |kind: &str, date: &str, place: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        ..Default::default()
    };
    // místa zápisů: obec, archiv a události s roky
    fn summary(s: &Store, id: i64) -> Vec<String> {
        let r = s.online_search(id).unwrap().unwrap();
        r.registers
            .iter()
            .map(|r| {
                let events: Vec<String> = r
                    .events
                    .iter()
                    .map(|e| match e.years {
                        Some((a, b)) => format!("{} {a}-{b}", e.kind),
                        None => e.kind.to_string(),
                    })
                    .collect();
                let archive = r.archive.as_ref().map_or("", |a| a.id);
                format!("{} {archive}: {}", r.municipality, events.join(", "))
            })
            .collect()
    }

    let mut s = Store::in_memory().unwrap();
    let mut eva = person("Eva", "Zkušební", "", "1870", "Dukovany");
    eva.events.push(event("death", "asi 1930", "Vsetín"));
    eva.events.push(event("burial", "1930", "Olomouc"));
    let eva = s.create_person(&eva).unwrap();
    assert_eq!(
        summary(&s, eva),
        [
            "Dukovany mza: birth 1868-1872",
            "Vsetín zao: death 1925-1935"
        ]
    );

    // sňatek ve stejné obci (jen jinak zapsané místo) se přidá k narození
    let mut muz = person("Jan", "Zkušební", "", "1868", "Olomouc");
    muz.sex = Some(Sex::Male);
    s.add_relative(eva, Relative::Partner, &RelativeSource::New(muz))
        .unwrap();
    let family = s.person_card(eva).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        atavia_core::UnionKind::Married,
        &[event("marriage", "1890", "Dukovany 12")],
    )
    .unwrap();
    assert_eq!(
        summary(&s, eva),
        [
            "Dukovany mza: birth 1868-1872, marriage 1888-1892",
            "Vsetín zao: death 1925-1935"
        ]
    );

    // okres má správný kroužek nad u
    let mut iva = person("Iva", "Zkušební", "", "1900", "Dačice");
    iva.sex = Some(Sex::Female);
    let iva = s.create_person(&iva).unwrap();
    let r = s.online_search(iva).unwrap().unwrap();
    assert_eq!(r.registers[0].district, "okres Jindřichův Hradec");

    // jen místo pohřbu; bez jediného místa není kde hledat
    let mut petr = person("Petr", "Zkušební", "", "1900", "");
    petr.events.push(event("burial", "", "Jilemnice"));
    let petr = s.create_person(&petr).unwrap();
    assert_eq!(summary(&s, petr), ["Jilemnice soahk: death"]);
    let nikdo = s
        .create_person(&person("Karel", "Zkušební", "", "1900", ""))
        .unwrap();
    assert!(summary(&s, nikdo).is_empty());

    // slovenská sbírka i podle místa úmrtí
    let mut ema = person("Ema", "Zkušební", "", "1900", "Olomouc");
    ema.events.push(event("death", "1950", "Žilina"));
    let ema = s.create_person(&ema).unwrap();
    let links = s.online_search(ema).unwrap().unwrap().links;
    assert!(links.iter().any(|l| l.id == "familysearch-sk"));
    assert!(links.iter().any(|l| l.id == "kdejsme"));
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

    // otec zapsaný jako neznámý se nehledá, matka ano
    s.set_father_unknown(deda, true).unwrap();
    let g = s.tree_gaps(jan).unwrap().unwrap();
    let end = g.ends.iter().find(|e| e.person.id == deda).unwrap();
    assert!(!end.missing_father && end.missing_mother);
    let mut babicka = person("Babička", "Zkušební", "", "", "");
    babicka.sex = Some(Sex::Female);
    s.add_relative(deda, Relative::Parent, &RelativeSource::New(babicka))
        .unwrap();
    let g = s.tree_gaps(jan).unwrap().unwrap();
    assert!(g.ends.iter().all(|e| e.person.id != deda));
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
