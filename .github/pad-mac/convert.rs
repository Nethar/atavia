use atavia_core::gedcom::{GedcomImportOptions, import_file};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (store, _) = import_file(std::path::Path::new(&a[1]), &GedcomImportOptions::default()).unwrap();
    store.save_as(&a[2]).unwrap();
    let p = store.person_summaries().unwrap();
    println!("osob {}, medii {}", p.len(), store.all_media().unwrap().len());
    println!("{:?}", p.first());
}
