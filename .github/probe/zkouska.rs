use atavia_core::{Name, Sex, Store};
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let mut s = Store::open(&path).unwrap();
    let name = Name { given: "Jan".into(), surname: "Zkouška".into(), ..Default::default() };
    s.add_person(Sex::Male, &[name], true).unwrap();
}
