use atavia_core::{Name, NameKind, Sex, Store};

fn name(given: &str, surname: &str, kind: NameKind) -> Name {
    Name {
        given: given.into(),
        surname: surname.into(),
        kind,
        ..Default::default()
    }
}

#[test]
fn person_round_trips_through_file() {
    let dir = std::env::temp_dir().join(format!("atavia-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.atavia");
    let _ = std::fs::remove_file(&path);

    let id = {
        let mut store = Store::open(&path).unwrap();
        store
            .add_person(
                Sex::Female,
                &[
                    name("Marie", "Nováková", NameKind::Primary),
                    name("Marie", "Dvořáková", NameKind::Birth),
                ],
                false,
            )
            .unwrap()
    };

    let store = Store::open(&path).unwrap();
    let p = store.person(id).unwrap().expect("osoba existuje");
    assert_eq!(p.sex, Sex::Female);
    assert_eq!(p.display_name(), "Marie Nováková");
    assert_eq!(p.names[1].kind, NameKind::Birth);
    // bez příjmení se ukáže rodné
    let mut only_birth = p.clone();
    only_birth.names[0].surname.clear();
    assert_eq!(only_birth.display_name(), "Marie Dvořáková");
    assert_eq!(store.person_ids().unwrap(), vec![id]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn person_list_follows_czech_alphabet() {
    let mut store = Store::in_memory().unwrap();
    for surname in [
        "Žák", "Zelený", "Chalupa", "Hudec", "Čermák", "Cibulka", "Šimek", "Svoboda",
    ] {
        store
            .add_person(Sex::Male, &[name("Jan", surname, NameKind::Primary)], false)
            .unwrap();
    }
    let order: Vec<String> = store
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| p.surname)
        .collect();
    assert_eq!(
        order,
        [
            "Cibulka", "Čermák", "Hudec", "Chalupa", "Svoboda", "Šimek", "Zelený", "Žák"
        ]
    );
}
