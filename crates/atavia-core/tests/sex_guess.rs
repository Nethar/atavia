//! Pohlaví podle křestních jmen v rodokmenu (odhad pohlaví nové osoby).

use atavia_core::{Name, NameKind, PersonData, Sex, Store};

fn add(s: &mut Store, given: &str, sex: Sex) {
    s.create_person(&PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Novák".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
}

#[test]
fn given_names_by_sex_of_bearers() {
    let mut s = Store::in_memory().unwrap();
    for _ in 0..4 {
        add(&mut s, "Vavřinec", Sex::Male);
    }
    // jedna chybně zadaná osoba převahu nezmění
    add(&mut s, "Vavřinec", Sex::Female);
    add(&mut s, "Ludmila Anna", Sex::Female);
    add(&mut s, "ludmila", Sex::Female);
    add(&mut s, "Saša", Sex::Male);
    add(&mut s, "Saša", Sex::Female);
    add(&mut s, "Kim", Sex::Unknown);
    let map = s.given_name_sexes().unwrap();
    assert_eq!(map.get("vavřinec"), Some(&Sex::Male));
    assert_eq!(map.get("ludmila"), Some(&Sex::Female));
    assert_eq!(map.get("saša"), None);
    assert_eq!(map.get("kim"), None);
    assert_eq!(map.len(), 2);
}
