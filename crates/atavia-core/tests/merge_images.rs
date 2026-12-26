//! Odebrání snímku od zápisu z pramene a výměna snímku souborem GEDCOM. Data jsou syntetická.

use std::path::{Path, PathBuf};

use atavia_core::Store;
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::{
    MatchOptions, MergeChoices, MergePairs, MergeReport, OtherTree, load_other,
};
use atavia_core::media::merge_images::{ImageAction, ImagePlan};
use atavia_core::sources::Citation;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("atavia-snimky-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, data).unwrap();
        p
    }

    fn ged(&self, name: &str, records: &str) -> PathBuf {
        self.write(
            name,
            format!(
                "0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n{}\n0 TRLR\n",
                records.trim()
            ),
        )
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Nestlačitelný obrázek; různé `seed` dají různý obsah.
fn png(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    let pixels: Vec<u8> = (0..w * h)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    out
}

/// Dvě svatby na jedné straně. U první je i výřez a zápis dokládá také Janovo povolání.
const TREE: &str = "
0 @A@ INDI
1 REFN 1
1 NAME Jan /Zkušební/
1 SEX M
1 OCCU kovář
2 SOUR @S@
3 PAGE str. 5
3 _UID prvni
0 @B@ INDI
1 REFN 2
1 NAME Marie /Nová/
1 SEX F
0 @C@ INDI
1 REFN 3
1 NAME Petr /Druhý/
1 SEX M
0 @D@ INDI
1 REFN 4
1 NAME Eva /Druhá/
1 SEX F
0 @F@ FAM
1 HUSB @A@
1 WIFE @B@
1 MARR
2 DATE 1850
2 SOUR @S@
3 PAGE str. 5
3 _UID prvni
3 NOTE Přepis první
3 OBJE
4 FILE strana.png
4 TITL Celá strana
4 _CROP
5 LEFT 30
5 TOP 20
5 WIDTH 150
5 HEIGHT 60
3 OBJE
4 FILE vyrez.png
4 TITL Výřez
0 @G@ FAM
1 HUSB @C@
1 WIFE @D@
1 MARR
2 DATE 1851
2 SOUR @S@
3 PAGE str. 5, dole
3 OBJE
4 FILE strana.png
4 TITL Celá strana
4 _CROP
5 LEFT 30
5 TOP 120
5 WIDTH 150
5 HEIGHT 60
0 @S@ SOUR
1 TITL Matrika Tábor O 1840–1860";

fn tree(dir: &Dir, links: bool) -> Store {
    dir.write("strana.png", png(300, 200, 1));
    dir.write("vyrez.png", png(150, 60, 2));
    let opts = GedcomImportOptions {
        media_as_links: links,
        ..Default::default()
    };
    gedcom::import_file(dir.ged("rodokmen.ged", TREE), &opts)
        .unwrap()
        .0
}

fn export(s: &Store, version: GedcomVersion) -> String {
    s.export_gedcom(&GedcomExportOptions {
        version,
        ..Default::default()
    })
    .unwrap()
    .text
}

fn media(s: &Store, title: &str) -> i64 {
    let found: Vec<i64> = s
        .all_media()
        .unwrap()
        .iter()
        .filter(|m| m.title == title)
        .map(|m| m.id)
        .collect();
    assert_eq!(found.len(), 1, "{title}");
    found[0]
}

fn exists(s: &Store, id: i64) -> bool {
    s.media_item(id).unwrap().is_some()
}

/// `_UID` snímku z exportu.
fn image_uid(s: &Store, title: &str) -> String {
    let text = export(s, GedcomVersion::V551);
    let start = format!("0 @M{}@ OBJE", media(s, title));
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != start)
        .skip(1)
        .take_while(|l| !l.starts_with("0 "))
        .find_map(|l| l.strip_prefix("1 _UID "))
        .expect("snímek má číslo")
        .to_string()
}

/// `_UID` zápisu z exportu podle strany.
fn record_uid(s: &Store, page: &str) -> String {
    export(s, GedcomVersion::V551)
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != format!("3 PAGE {page}"))
        .find_map(|l| l.strip_prefix("3 _UID "))
        .expect("zápis má číslo")
        .to_string()
}

fn person(s: &Store, ident: &str) -> i64 {
    let all = s.person_summaries().unwrap();
    all.iter().find(|p| p.ident == ident).unwrap().id
}

/// Zápis u svatby osoby.
fn wedding(s: &Store, ident: &str) -> Citation {
    let c = s.person_card(person(s, ident)).unwrap().unwrap();
    let e = c.unions[0].events.iter().find(|e| e.kind == "marriage");
    let e = e.unwrap();
    assert_eq!(e.citations.len(), 1);
    e.citations[0].clone()
}

fn occupation(s: &Store) -> Citation {
    let c = s.person_card(person(s, "1")).unwrap().unwrap();
    let e = c.events.iter().find(|e| e.kind == "occupation").unwrap();
    assert_eq!(e.citations.len(), 1);
    e.citations[0].clone()
}

fn open(s: &Store, path: &Path, links: bool) -> (OtherTree, MergePairs, ImagePlan) {
    let other = load_other(path, None, links).unwrap();
    let options = MatchOptions {
        same_ident: other.ids_match(s).unwrap(),
    };
    let pairs: MergePairs = s
        .merge_proposal(&other.store, options)
        .unwrap()
        .persons
        .iter()
        .filter_map(|p| p.matched.map(|m| (p.id, m)))
        .collect();
    let plan = s.merge_images(&other.store).unwrap();
    (other, pairs, plan)
}

/// Načte soubor se všemi pokyny zaškrtnutými.
fn load_with(s: &mut Store, path: &Path, links: bool) -> (ImagePlan, MergeReport) {
    let (other, pairs, plan) = open(s, path, links);
    let choices: MergeChoices = plan
        .changes
        .iter()
        .map(|c| (c.key.clone(), true.into()))
        .collect();
    let report = s
        .merge_from(&other.store, &pairs, &choices, "zmeny")
        .unwrap();
    (plan, report)
}

fn load(s: &mut Store, path: &Path) -> (ImagePlan, MergeReport) {
    load_with(s, path, false)
}

fn remove(dir: &Dir, image: &str, from: &[&str]) -> PathBuf {
    let from: String = from.iter().map(|f| format!("\n2 _FROM {f}")).collect();
    dir.ged(
        "odebrat.ged",
        &format!("0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n0 _REMOVE\n1 _IMAGE {image}{from}"),
    )
}

#[test]
fn number_of_an_image_is_stable() {
    let dir = Dir::new("cislo");
    let s = tree(&dir, false);
    let uid = image_uid(&s, "Celá strana");
    assert_ne!(uid, image_uid(&s, "Výřez"));
    assert!(export(&s, GedcomVersion::V70).contains(&format!("\n1 UID {uid}\r\n")));

    // po uložení, otevření a načtení vlastního exportu
    let file = dir.0.join("strom.atavia");
    s.save_as(&file).unwrap();
    drop(s);
    let mut s = Store::open(&file).unwrap();
    assert_eq!(image_uid(&s, "Celá strana"), uid);
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let mut out = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        for (path, data) in out.files.drain(..) {
            let p = dir.0.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        let path = dir.write("cely.ged", &out.text);
        let (plan, report) = load(&mut s, &path);
        assert_eq!(plan, ImagePlan::default());
        assert!(!report.changed, "{report:?}");
        assert_eq!(image_uid(&s, "Celá strana"), uid);

        // i v novém rodokmenu, který z exportu vznikne, a v dalším po něm
        let new = gedcom::import_file(&path, &GedcomImportOptions::default())
            .unwrap()
            .0;
        assert_eq!(image_uid(&new, "Celá strana"), uid);
    }
}

#[test]
fn own_number_of_a_new_image_is_kept() {
    let dir = Dir::new("vlastni");
    let mut s = tree(&dir, false);
    dir.write("nova.png", png(50, 40, 9));
    let path = dir.ged(
        "nova.ged",
        "0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n1 OBJE @m@\n\
         0 @m@ OBJE\n1 FILE nova.png\n2 TITL Nová\n1 _UID muj-snimek-1",
    );
    load(&mut s, &path);
    assert_eq!(image_uid(&s, "Nová"), "muj-snimek-1");
    dir.write("jina.png", png(50, 40, 10));
    let path = dir.ged(
        "vymena.ged",
        "0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n0 _REPLACE\n1 _IMAGE MUJ-SNIMEK-1\n2 FILE jina.png",
    );
    let (_, report) = load(&mut s, &path);
    assert_eq!(report.images.replaced, 1);
    assert_eq!(image_uid(&s, "Nová"), "muj-snimek-1");
}

#[test]
fn shared_page_leaves_only_the_given_record() {
    let dir = Dir::new("spolecna");
    let mut s = tree(&dir, false);
    let (page, crop) = (media(&s, "Celá strana"), media(&s, "Výřez"));
    let (first, second) = (record_uid(&s, "str. 5"), record_uid(&s, "str. 5, dole"));
    let uid = image_uid(&s, "Celá strana");
    let before = wedding(&s, "1");
    assert_eq!(before.images, [page, crop]);
    assert_eq!(occupation(&s).images, [page, crop]);

    let path = remove(&dir, &uid, &[&first]);
    let (plan, report) = load(&mut s, &path);
    let change = &plan.changes[0];
    assert_eq!(
        (plan.changes.len(), change.action),
        (1, ImageAction::Remove)
    );
    // zápis dokládá svatbu i povolání, druhá svatba stranu dál používá
    assert_eq!(change.uses.len(), 2);
    assert!(change.uses.iter().any(|u| u.name.contains("Jan")
        && u.name.contains("Marie")
        && u.book.starts_with("Matrika Tábor")
        && u.page == "str. 5"));
    assert_eq!(change.elsewhere.len(), 1);
    assert_eq!(change.elsewhere[0].page, "str. 5, dole");
    assert_eq!(change.size, png(300, 200, 1).len() as u64);
    assert_eq!((report.images.removed, report.images.deleted), (1, 0));

    // zmizela jen vazba s rámečkem, všechno ostatní u zápisu zůstalo
    let after = wedding(&s, "1");
    assert_eq!(after.images, [crop]);
    assert!(after.frames.is_empty());
    assert_eq!(
        (after.id, after.share, after.note, after.page),
        (before.id, before.share, before.note, before.page)
    );
    assert_eq!(occupation(&s).images, [crop]);
    assert_eq!(wedding(&s, "3").images, [page]);
    assert_eq!(wedding(&s, "3").frames.len(), 1);

    // podruhé už není co odebrat
    let (plan, report) = load(&mut s, &path);
    assert!(plan.changes.is_empty() && !report.changed);
    assert_eq!(plan.skipped.len(), 1);

    // s posledním zápisem se smaže i obrázek; Zpět ho vrátí
    let path = remove(&dir, &uid, &[&second]);
    let (plan, report) = load(&mut s, &path);
    assert!(plan.changes[0].elsewhere.is_empty());
    assert_eq!(report.images.deleted, 1);
    assert!(!exists(&s, page));
    assert_eq!(wedding(&s, "3").note, "");
    s.undo().unwrap();
    assert!(exists(&s, page));
    assert_eq!(wedding(&s, "3").frames.len(), 1);
}

#[test]
fn image_of_a_person_is_not_deleted() {
    let dir = Dir::new("osoba");
    let mut s = tree(&dir, false);
    let page = media(&s, "Celá strana");
    let id = person(&s, "2");
    s.assign_media(&[page], &[id]).unwrap();
    let from = [record_uid(&s, "str. 5"), record_uid(&s, "str. 5, dole")];
    let path = remove(&dir, &image_uid(&s, "Celá strana"), &[&from[0], &from[1]]);
    let (plan, report) = load(&mut s, &path);
    assert_eq!(plan.changes.len(), 2);
    assert!(plan.changes[0].elsewhere.iter().any(|u| u.record.is_none()));
    assert_eq!((report.images.removed, report.images.deleted), (2, 0));
    assert!(exists(&s, page));
    assert_eq!(s.person_media(id).unwrap().len(), 1);
}

#[test]
fn unknown_numbers_change_nothing() {
    let dir = Dir::new("nezname");
    let mut s = tree(&dir, false);
    let uid = image_uid(&s, "Celá strana");
    let record = record_uid(&s, "str. 5");
    let before = export(&s, GedcomVersion::V551);
    let cases = [
        format!("0 _REMOVE\n1 _IMAGE {uid}"),
        format!("0 _REMOVE\n1 _IMAGE {uid}\n2 _FROM {uid}"),
        format!("0 _REMOVE\n1 _IMAGE {record}\n2 _FROM {record}"),
        format!(
            "0 _REMOVE\n1 _IMAGE {}\n2 _FROM {}",
            image_uid(&s, "Výřez"),
            record_uid(&s, "str. 5, dole")
        ),
        format!("0 _REPLACE\n1 _IMAGE {uid}\n2 FILE neni.png"),
        format!("0 _REPLACE\n1 _IMAGE {uid}\n2 FILE strana.png"),
        format!("0 _REPLACE\n1 _IMAGE {uid}"),
        "0 _REPLACE\n1 _IMAGE nesmysl\n2 FILE vyrez.png".to_string(),
    ];
    for case in cases {
        let path = dir.ged(
            "spatne.ged",
            &format!("0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n{case}"),
        );
        let (plan, report) = load(&mut s, &path);
        assert!(plan.changes.is_empty(), "{case}: {plan:?}");
        assert_eq!(plan.skipped.len(), 1, "{case}: {plan:?}");
        assert!(!report.changed, "{case}: {report:?}");
        assert_eq!(report.added_media, 0, "{case}");
    }
    assert_eq!(export(&s, GedcomVersion::V551), before);
}

/// Číslo události se snímkem pod sebou nesmí událost smazat.
#[test]
fn image_under_a_number_never_deletes_the_event() {
    let dir = Dir::new("zamena");
    let mut s = tree(&dir, false);
    let text = export(&s, GedcomVersion::V551);
    let event = text
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != "1 OCCU kovář")
        .find_map(|l| l.strip_prefix("2 _UID "))
        .unwrap()
        .to_string();
    let uid = image_uid(&s, "Celá strana");
    let record = record_uid(&s, "str. 5");
    for (first, changes) in [(&event, 0), (&record, 1)] {
        let path = dir.ged(
            "zamena.ged",
            &format!(
                "0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n0 _REMOVE\n1 _UID {first}\n2 _IMAGE {uid}"
            ),
        );
        let (other, pairs, plan) = open(&s, &path, false);
        assert!(s.merge_conflicts(&other.store, &pairs).unwrap().is_empty());
        assert_eq!(plan.changes.len(), changes);
        load(&mut s, &path);
        assert_eq!(occupation(&s).images.len(), 2 - changes);
    }
}

#[test]
fn unchecked_changes_are_not_made() {
    let dir = Dir::new("odmitnuto");
    let mut s = tree(&dir, false);
    let path = remove(
        &dir,
        &image_uid(&s, "Celá strana"),
        &[&record_uid(&s, "str. 5")],
    );
    let (other, pairs, plan) = open(&s, &path, false);
    assert_eq!(plan.changes.len(), 1);
    let report = s
        .merge_from(&other.store, &pairs, &MergeChoices::new(), "zmeny")
        .unwrap();
    assert!(!report.changed);
    assert_eq!(wedding(&s, "1").images.len(), 2);
}

/// Hlavní použití: soubor přidá výřez a celou stranu od téhož zápisu odebere.
#[test]
fn crop_comes_and_page_goes_in_one_file() {
    let dir = Dir::new("vyrez");
    let mut s = tree(&dir, false);
    let page = media(&s, "Celá strana");
    let record = record_uid(&s, "str. 5, dole");
    dir.write("vyrez2.png", png(150, 60, 3));
    // starou stranu soubor omylem uvádí u zápisu znovu; odebrání má přednost
    let path = dir.ged(
        "vyrez.ged",
        &format!(
            "0 @x@ INDI\n1 REFN 3\n1 NAME Petr /Druhý/\n0 @y@ INDI\n1 REFN 4\n1 NAME Eva /Druhá/\n\
             0 @f@ FAM\n1 HUSB @x@\n1 WIFE @y@\n1 MARR\n2 DATE 1851\n2 SOUR @s@\n3 PAGE str. 5, dole\n\
             3 _UID {record}\n3 OBJE\n4 FILE vyrez2.png\n4 TITL Nový výřez\n3 OBJE\n4 FILE strana.png\n\
             0 @s@ SOUR\n1 TITL Matrika Tábor O 1840–1860\n\
             0 _REMOVE\n1 _IMAGE {uid}\n2 _FROM {record}\n2 _FROM {first}",
            uid = image_uid(&s, "Celá strana"),
            first = record_uid(&s, "str. 5"),
        ),
    );
    let (_, report) = load(&mut s, &path);
    assert_eq!(wedding(&s, "3").images, [media(&s, "Nový výřez")]);
    assert_eq!((report.images.removed, report.images.deleted), (2, 1));
    assert!(!exists(&s, page));
}

#[test]
fn replaced_image_keeps_links_title_and_number() {
    let dir = Dir::new("vymena");
    let mut s = tree(&dir, false);
    let page = media(&s, "Celá strana");
    let uid = image_uid(&s, "Celá strana");
    let count = s.all_media().unwrap().len();
    let frames = wedding(&s, "1").frames;

    // táž strana v polovičním rozlišení: rámečky v poměru sedí dál
    dir.write("mala.png", png(150, 100, 5));
    let replace = |dir: &Dir, name: &str| {
        dir.ged(
            "vymena.ged",
            &format!(
                "0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n0 _REPLACE\n1 _IMAGE {uid}\n2 FILE {name}"
            ),
        )
    };
    let path = replace(&dir, "mala.png");
    let (plan, report) = load(&mut s, &path);
    let change = &plan.changes[0];
    assert_eq!(
        (change.action, change.frames_lost),
        (ImageAction::Replace, 0)
    );
    assert_eq!(change.uses.len(), 3, "oba zápisy, první u dvou událostí");
    assert_eq!(change.new_size, png(150, 100, 5).len() as u64);
    assert_eq!((report.images.replaced, report.added_media), (1, 0));
    assert_eq!(s.all_media().unwrap().len(), count);
    assert_eq!(s.stored_media(&[page]).unwrap()[0], png(150, 100, 5));
    assert_eq!(media(&s, "Celá strana"), page);
    assert_eq!(image_uid(&s, "Celá strana"), uid);
    assert_eq!(wedding(&s, "1").frames, frames);

    let (plan, report) = load(&mut s, &path);
    assert!(plan.changes.is_empty() && !report.changed);
    assert_eq!(plan.skipped.len(), 1);

    // výřez má jiný poměr stran, rámeček by ukazoval jinam
    dir.write("sirka.png", png(200, 30, 6));
    let (plan, _) = load(&mut s, &replace(&dir, "sirka.png"));
    assert_eq!(plan.changes[0].frames_lost, 2);
    assert!(wedding(&s, "1").frames.is_empty() && wedding(&s, "3").frames.is_empty());
    assert_eq!(wedding(&s, "3").images, [page]);
    s.undo().unwrap();
    assert_eq!(wedding(&s, "1").frames, frames);
    assert_eq!(s.stored_media(&[page]).unwrap()[0], png(150, 100, 5));
}

#[test]
fn linked_image_changes_only_the_link() {
    let dir = Dir::new("odkaz");
    let mut s = tree(&dir, true);
    let page = media(&s, "Celá strana");
    let uid = image_uid(&s, "Celá strana");
    let new = dir.write("mala.png", png(150, 100, 5));
    let path = dir.ged(
        "vymena.ged",
        &format!("0 @x@ INDI\n1 REFN 1\n1 NAME Jan /Zkušební/\n0 _REPLACE\n1 _IMAGE {uid}\n2 FILE mala.png"),
    );
    // i když se ostatní soubory vkládají, odkaz zůstane odkazem
    let (plan, _) = load_with(&mut s, &path, false);
    assert!(plan.changes[0].linked);
    let item = s.media_item(page).unwrap().unwrap();
    assert!(!item.embedded);
    assert_eq!(item.linked_path.as_deref(), new.to_str());

    let from = [record_uid(&s, "str. 5"), record_uid(&s, "str. 5, dole")];
    let path = remove(&dir, &uid, &[&from[0], &from[1]]);
    let (_, report) = load(&mut s, &path);
    assert_eq!(report.images.deleted, 1);
    assert!(!exists(&s, page));
    assert!(new.exists() && dir.0.join("strana.png").exists());
}

#[test]
fn number_of_a_deleted_image_is_not_used_again() {
    let dir = Dir::new("znovu");
    let mut s = tree(&dir, false);
    let last = s.all_media().unwrap().iter().map(|m| m.id).max().unwrap();
    s.delete_media(&[last]).unwrap();
    let new = s
        .add_citation_image("Další", "png", &png(20, 20, 8))
        .unwrap();
    assert!(new > last);
}

#[test]
fn file_shrinks_after_removal() {
    let dir = Dir::new("misto");
    let mut s = tree(&dir, false);
    let file = dir.0.join("strom.atavia");
    s.save_as(&file).unwrap();
    s = Store::open(&file).unwrap();
    let size = || std::fs::metadata(&file).unwrap().len();
    let before = size();
    let from = [record_uid(&s, "str. 5"), record_uid(&s, "str. 5, dole")];
    let path = remove(&dir, &image_uid(&s, "Celá strana"), &[&from[0], &from[1]]);
    load(&mut s, &path);
    s.compact().unwrap();
    assert!(size() + 50_000 < before, "{before} → {}", size());
    s.undo().unwrap();
    assert_eq!(wedding(&s, "1").images.len(), 2);
}
