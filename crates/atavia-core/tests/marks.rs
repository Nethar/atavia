//! Zvýraznění přímých předků domovské osoby a dětí zemřelých v útlém věku.

use atavia_core::{EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store};

fn person(given: &str, sex: Sex, birth: &str, death: &str) -> PersonData {
    let event = |kind: &str, date: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        ..Default::default()
    };
    let mut events = Vec::new();
    if !birth.is_empty() {
        events.push(event("birth", birth));
    }
    if !death.is_empty() {
        events.push(event("death", death));
    }
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Testovací".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn new(given: &str, sex: Sex) -> RelativeSource {
    RelativeSource::New(person(given, sex, "", ""))
}

#[test]
fn ancestors_of_home_person_only_when_asked() {
    let mut s = Store::in_memory().unwrap();
    let me = s.create_person(&person("Petr", Sex::Male, "", "")).unwrap();
    let father = s
        .add_relative(me, Relative::Parent, &new("Jan", Sex::Male))
        .unwrap();
    let mother = s
        .add_relative(me, Relative::Parent, &new("Marie", Sex::Female))
        .unwrap();
    let grandpa = s
        .add_relative(father, Relative::Parent, &new("Karel", Sex::Male))
        .unwrap();
    let uncle = s
        .add_relative(
            grandpa,
            Relative::Child { family: None },
            &new("Josef", Sex::Male),
        )
        .unwrap();
    let wife = s
        .add_relative(me, Relative::Partner, &new("Eva", Sex::Female))
        .unwrap();

    // bez domovské osoby nikdo
    assert!(s.marks(true, None).unwrap().ancestors.is_empty());

    s.set_meta("home_person", &me.to_string()).unwrap();
    let m = s.marks(true, None).unwrap();
    assert_eq!(m.home, Some(me));
    let mut expected = vec![father, mother, grandpa];
    expected.sort_unstable();
    assert_eq!(m.ancestors, expected);
    assert!(!m.ancestors.contains(&uncle));
    assert!(!m.ancestors.contains(&wife));
    assert!(m.died_young.is_empty());

    // volba vypnutá
    assert!(s.marks(false, None).unwrap().ancestors.is_empty());
}

#[test]
fn children_who_died_young() {
    let mut s = Store::in_memory().unwrap();
    let baby = s
        .create_person(&person("Jan", Sex::Male, "3.4.1890", "10.5.1890"))
        .unwrap();
    let newborn = s
        .create_person(&person("Anna", Sex::Female, "3.4.1890", "8.4.1890"))
        .unwrap();
    let boy = s
        .create_person(&person("Karel", Sex::Male, "1.1.1900", "5.6.1903"))
        .unwrap();
    let rough = s
        .create_person(&person("Ema", Sex::Female, "1900", "1900"))
        .unwrap();
    let adult = s
        .create_person(&person("Josef", Sex::Male, "1.1.1900", "1.1.1960"))
        .unwrap();
    let fourteen = s
        .create_person(&person("Pavel", Sex::Male, "2.2.1900", "1.2.1915"))
        .unwrap();
    let no_birth = s
        .create_person(&person("Ida", Sex::Female, "", "1.1.1900"))
        .unwrap();

    let m = s.marks(false, Some(15)).unwrap();
    let age = |id| {
        m.died_young
            .iter()
            .find(|y| y.id == id)
            .map(|y| y.age.clone())
    };
    assert_eq!(age(baby).as_deref(), Some("1 měsíc"));
    assert_eq!(age(newborn).as_deref(), Some("5 dní"));
    assert_eq!(age(boy).as_deref(), Some("3 roky"));
    assert_eq!(age(rough).as_deref(), Some("do 1 roku"));
    assert_eq!(age(fourteen).as_deref(), Some("14 let"));
    assert_eq!(age(adult), None);
    assert_eq!(age(no_birth), None);

    // jiná věková hranice
    let m = s.marks(false, Some(1)).unwrap();
    let ids: Vec<_> = m.died_young.iter().map(|y| y.id).collect();
    assert!(ids.contains(&baby) && !ids.contains(&boy) && !ids.contains(&fourteen));
    // vypnuto
    assert!(s.marks(false, None).unwrap().died_young.is_empty());
}
