//! Načtení souboru GEDCOM do otevřeného rodokmenu („Spojit s jiným rodokmenem“). Soubor může mít
//! jen nové a změněné osoby; opakované načtení nesmí nic zdvojit. Data jsou syntetická.

use std::path::{Path, PathBuf};

use atavia_core::card::{CardEvent, PersonCard};
use atavia_core::edit::{EventData, PersonData};
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::{
    MatchOptions, MergeChoice, MergeChoices, MergeConflict, MergePairs, MergeReport, NoteChoice,
    load_other,
};
use atavia_core::{Relative, RelativeSource, Store};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("atavia-spojit-ged-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, data).unwrap();
        p
    }

    /// Soubor GEDCOM s hlavičkou programu, který není Atavia.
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

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Grayscale);
    enc.write_header()
        .unwrap()
        .write_image_data(&vec![120; (w * h) as usize])
        .unwrap();
    out
}

/// Otevřený rodokmen: Jan (7) a Marie (8) s dcerou Annou (9), kmotr Petr (10).
const TREE: &str = "
0 @A@ INDI
1 REFN 7
1 NAME Jan /Zkušební/
2 NICK Honza
1 SEX M
1 BIRT
2 DATE 12 MAR 1850
2 PLAC Tábor
2 SOUR @S1@
3 PAGE fol. 1
3 NOTE Přepis křtu
1 OCCU kovář
2 DATE 1880
1 RELI římskokatolické
1 FACT 172 cm
2 TYPE Výška
1 NOTE První poznámka
1 FAMS @F@
0 @B@ INDI
1 REFN 8
1 NAME Marie /Zkušební/
1 NAME Marie /Nová/
2 TYPE birth
1 SEX F
1 BIRT
2 DATE 1855
1 FAMS @F@
0 @C@ INDI
1 REFN 9
1 NAME Anna /Zkušební/
1 SEX F
1 BIRT
2 DATE 1880
1 FAMC @F@
0 @D@ INDI
1 REFN 10
1 NAME Petr /Kmotr/
1 SEX M
0 @F@ FAM
1 HUSB @A@
1 WIFE @B@
1 CHIL @C@
1 MARR
2 DATE 4 FEB 1878
2 PLAC Písek
2 _WITN Josef Svědek
2 _WITN Karel Svědek, rolník
0 @S1@ SOUR
1 TITL Matrika Tábor N 1840–1860
1 AUTH Fara Tábor
1 REPO @R1@
2 CALN kniha 5
0 @R1@ REPO
1 NAME SOA Třeboň
";

fn tree(dir: &Dir) -> Store {
    let path = dir.ged("rodokmen.ged", TREE);
    let mut s = gedcom::import_file(path, &GedcomImportOptions::default())
        .unwrap()
        .0;
    let group = s.create_group("Větev z Tábora").unwrap();
    s.set_group_member(group, id(&s, "7"), true).unwrap();
    s
}

fn id(s: &Store, ident: &str) -> i64 {
    s.person_summaries()
        .unwrap()
        .into_iter()
        .find(|p| p.ident == ident)
        .unwrap_or_else(|| panic!("osoba s ID {ident} chybí"))
        .id
}

fn card(s: &Store, ident: &str) -> PersonCard {
    s.person_card(id(s, ident)).unwrap().unwrap()
}

fn event<'a>(c: &'a PersonCard, kind: &str) -> &'a CardEvent {
    let mut found = c.events.iter().filter(|e| e.kind == kind);
    let e = found.next().unwrap_or_else(|| panic!("chybí {kind}"));
    assert!(found.next().is_none(), "{kind} je dvakrát");
    e
}

/// Rozdíly, které by okno ukázalo, a spojení. `take` = vzít hodnoty ze souboru.
fn load_with(
    s: &mut Store,
    path: &Path,
    links: bool,
    take: impl Into<MergeChoice>,
) -> (Vec<MergeConflict>, MergeReport) {
    let take = take.into();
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
    let conflicts = s.merge_conflicts(&other.store, &pairs).unwrap();
    // okno podle klíčů rozdíly rozlišuje, dva stejné by ho zastavily
    let keys: std::collections::BTreeSet<&str> = conflicts.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys.len(), conflicts.len(), "{conflicts:?}");
    let choices: MergeChoices = conflicts.iter().map(|c| (c.key.clone(), take)).collect();
    let report = s
        .merge_from(&other.store, &pairs, &choices, "zmeny")
        .unwrap();
    (conflicts, report)
}

fn load(s: &mut Store, path: &Path) -> (Vec<MergeConflict>, MergeReport) {
    load_with(s, path, true, true)
}

fn assert_nothing_new(s: &mut Store, path: &Path, links: bool) {
    let undo = s.history_list();
    let (conflicts, report) = load_with(s, path, links, true);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert!(!report.changed, "{report:?}");
    assert_eq!((report.added_persons, report.added_media), (0, 0));
    assert_eq!(report.added_families, 0);
    assert_eq!(format!("{:?}", s.history_list()), format!("{undo:?}"));
}

#[test]
fn partial_file_adds_and_corrects_and_repeats_without_change() {
    let dir = Dir::new("castecny");
    let mut s = tree(&dir);
    let scan = dir.write("snimek.png", png(400, 200));
    let changes = format!(
        "
0 @x7@ INDI
1 REFN 7
1 NAME Jan /Zkušební/
2 NICK Jeník
1 SEX M
1 BIRT
2 DATE 13 MAR 1850
2 SOUR @K1@
3 PAGE fol. 1
3 _URL https://example.com/snimek/1
3 OBJE
4 FILE {scan}
4 _CROP
5 TOP 100
5 LEFT 40
5 HEIGHT 50
5 WIDTH 320
1 CHR
2 DATE 13 MAR 1850
2 PLAC Tábor
2 _OFFI P. Václav Farář
2 ASSO @x10@
3 RELA godparent
2 _GODP Barbora Kmotrová
2 SOUR @K1@
3 PAGE fol. 1
3 NOTE Dne 13. března pokřtěn Jan
1 DEAT
2 DATE 5 MAY 1920
2 CAUS stáří
1 BURI
2 DATE 7 MAY 1920
1 RESI
2 DATE FROM 1880 TO 1900
2 PLAC Tábor č. 5
1 NOTE Druhá poznámka
1 OBJE
2 FILE {scan}
0 @x9@ INDI
1 REFN 9
1 NAME Anna /Zkušební/
0 @x10@ INDI
1 REFN 10
1 NAME Petr /Kmotr/
0 @otec@ INDI
1 REFN m100
1 NAME Matěj /Zkušební/
1 SEX M
0 @matka@ INDI
1 REFN m101
1 NAME ? /?/
1 SEX F
0 @sestra@ INDI
1 REFN m102
1 NAME Kateřina /Zkušební/
1 SEX F
1 BIRT
2 DATE 1852
0 @muz@ INDI
1 REFN m103
1 NAME Tomáš /Ženich/
1 SEX M
0 @R@ FAM
1 HUSB @otec@
1 WIFE @matka@
1 CHIL @x7@
1 CHIL @sestra@
0 @S@ FAM
1 HUSB @muz@
1 WIFE @x9@
1 MARR
2 DATE 1 JUN 1902
2 PLAC Tábor
2 _OFFI P. Jiný Farář
2 _WITN Jan Svědecký
2 _WITN Pavel Svědecký
0 @K1@ SOUR
1 TITL Matrika Tábor N 1840–1860
",
        scan = scan.display()
    );
    let path = dir.ged("zmeny.ged", &changes);
    let (conflicts, report) = load(&mut s, &path);
    let labels: Vec<_> = conflicts
        .iter()
        .map(|c| {
            (
                c.label.as_str(),
                c.this_value.as_str(),
                c.other_value.as_str(),
            )
        })
        .collect();
    assert_eq!(
        labels,
        [
            ("Datum narození", "12.3.1850", "13.3.1850"),
            ("Poznámka", "První poznámka", "Druhá poznámka")
        ]
    );
    assert!(report.changed);
    assert_eq!((report.merged_persons, report.added_persons), (3, 4));
    assert_eq!((report.added_families, report.added_media), (2, 1));

    let jan = card(&s, "7");
    // opravené a doplněné
    let birth = event(&jan, "birth");
    assert_eq!(
        (birth.date.as_str(), birth.place.as_str()),
        ("13.3.1850", "Tábor")
    );
    assert_eq!(
        birth.citations.len(),
        1,
        "stejný pramen a strana je tentýž zápis"
    );
    let c = &birth.citations[0];
    assert_eq!(c.note, "Přepis křtu", "přepis, který soubor nemá, zůstal");
    assert_eq!(c.url, "https://example.com/snimek/1");
    assert_eq!(c.images.len(), 1);
    let f = c.frames[0];
    assert_eq!(
        (f.left, f.top, f.width, f.height),
        (100_000, 500_000, 800_000, 250_000)
    );
    let baptism = event(&jan, "baptism");
    let role = |kind: &str| -> Vec<(&str, bool)> {
        baptism
            .details
            .iter()
            .filter(|d| d.kind == kind)
            .map(|d| (d.value.as_str(), d.person.is_some()))
            .collect()
    };
    assert_eq!(role("officiant"), [("P. Václav Farář", false)]);
    assert_eq!(
        role("godparent"),
        [("Petr Kmotr", true), ("Barbora Kmotrová", false)]
    );
    assert_eq!(baptism.citations[0].source, c.source, "kniha se nezdvojila");
    assert_eq!(s.sources().unwrap().len(), 1);
    assert_eq!(event(&jan, "death").details[0].value, "stáří");
    event(&jan, "burial");
    event(&jan, "residence");
    let father = &jan.parents[0];
    assert_eq!(father.father.as_ref().unwrap().id, id(&s, "m100"));
    assert_eq!(father.mother.as_ref().unwrap().id, id(&s, "m101"));
    assert_eq!(father.siblings[0].id, id(&s, "m102"));
    // co v souboru není, zůstalo
    assert_eq!(event(&jan, "occupation").description, "kovář");
    assert_eq!(
        jan.names
            .iter()
            .filter(|n| n.kind == atavia_core::NameKind::Nickname)
            .count(),
        2
    );
    assert!(jan.attributes.iter().any(|a| a.kind == "religion"));
    assert!(jan.attributes.iter().any(|a| a.value == "172 cm"));
    assert_eq!(jan.groups, ["Větev z Tábora"]);
    let notes: Vec<_> = jan.notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(notes, ["Druhá poznámka"], "nahradila starou");
    assert_eq!(jan.unions.len(), 1);
    assert_eq!(jan.unions[0].children.len(), 1);
    assert_eq!(jan.person.portrait, None, "snímek z matriky není portrét");
    // odkaz zůstal odkazem na soubor na disku
    let media = s.all_media().unwrap();
    assert_eq!(media.len(), 1);
    assert_eq!(media[0].linked_path.as_deref(), scan.to_str());
    // svatba dcery
    let anna = card(&s, "9");
    assert_eq!(anna.unions[0].partner.as_ref().unwrap().id, id(&s, "m103"));
    assert_eq!(anna.unions[0].kind, "married");
    assert_eq!(
        anna.parents.len(),
        1,
        "rodiče, které soubor neuvádí, zůstali"
    );
    assert_eq!(s.stats().unwrap().people, 8);

    // totéž znovu nic nezmění, i když má mezitím osoba další údaje
    assert_nothing_new(&mut s, &path, true);
    let full = s.export_gedcom(&GedcomExportOptions::default()).unwrap();
    assert!(full.text.contains("1 REFN m100"));

    // a celé načtení jde vrátit jedním krokem
    s.undo().unwrap();
    assert_eq!(s.stats().unwrap().people, 4);
    assert_eq!(event(&card(&s, "7"), "birth").date, "12.3.1850");
}

#[test]
fn whole_export_merged_back_changes_nothing() {
    let dir = Dir::new("cely");
    let mut s = tree(&dir);
    let jan = id(&s, "7");
    let photo = dir.write("foto.png", png(30, 20));
    let new = |link| atavia_core::media::NewMedia {
        path: photo.to_string_lossy().into_owned(),
        link,
        ..Default::default()
    };
    s.add_media(Some(jan), &[new(false)]).unwrap();
    frame_on_birth(&mut s, &dir);
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let gdz = dir.write("cely.gdz", export.to_gedzip().unwrap());
        assert_nothing_new(&mut s, &gdz, false);
        let ged = dir.write("cely.ged", export.bytes());
        for (rel, data) in &export.files {
            let p = dir.0.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        // vložená fotka se pozná podle obsahu, i když se mají soubory jen odkazovat
        assert_nothing_new(&mut s, &ged, false);
        assert_nothing_new(&mut s, &ged, true);
    }
}

#[test]
fn files_are_embedded_or_linked() {
    let dir = Dir::new("soubory");
    std::fs::create_dir_all(dir.0.join("snimky")).unwrap();
    dir.write("snimky/a.png", png(20, 10));
    let path = dir.ged(
        "foto.ged",
        "0 @x@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 OBJE\n2 FILE snimky/a.png\n2 TITL Snímek",
    );
    let mut s = tree(&dir);
    load_with(&mut s, &path, false, true);
    let media = s.all_media().unwrap();
    assert!(media[0].embedded && media[0].linked_path.is_none());
    assert_nothing_new(&mut s, &path, false);

    // odkaz relativní k souboru GEDCOM se uloží jako úplná cesta
    let mut s = tree(&dir);
    load_with(&mut s, &path, true, true);
    let media = s.all_media().unwrap();
    assert!(!media[0].embedded);
    let linked = PathBuf::from(media[0].linked_path.as_deref().unwrap());
    assert_eq!(linked, dir.0.join("snimky").join("a.png"));
    assert_nothing_new(&mut s, &path, true);

    // volba jde změnit i po načtení souboru
    let other = load_other(&path, None, false).unwrap();
    assert!(other.has_links().unwrap());
    for links in [true, false] {
        other.keep_links(links).unwrap();
        let mut s = tree(&dir);
        let pairs = s.merge_proposal(&other.store, MatchOptions { same_ident: true });
        let pairs = pairs.unwrap().persons;
        let pairs = pairs.iter().filter_map(|p| Some((p.id, p.matched?)));
        s.merge_from(&other.store, &pairs.collect(), &Default::default(), "foto")
            .unwrap();
        assert_eq!(s.all_media().unwrap()[0].embedded, !links);
    }
}

/// Co podle nápovědy (Co se načte a co ne) soubor u známých osob nezmění.
#[test]
fn file_does_not_change_parentage_or_lock() {
    let dir = Dir::new("nejde");
    let mut s = tree(&dir);
    let lock = dir.ged(
        "zamek.ged",
        "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 RESN locked",
    );
    load(&mut s, &lock);
    assert!(card(&s, "7").locked);

    let path = dir.ged(
        "nejde.ged",
        "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 FAMS @f@\n\
         0 @b@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 FAMS @f@\n\
         0 @c@ INDI\n1 REFN 9\n1 NAME Anna /Zkušební/\n1 FAMC @f@\n2 PEDI adopted\n\
         0 @f@ FAM\n1 HUSB @a@\n1 WIFE @b@\n1 CHIL @c@",
    );
    assert_nothing_new(&mut s, &path, true);
    assert!(card(&s, "7").locked);
}

/// Soubor se změnami: snímek u Jana.
fn photo_file(dir: &Dir, name: &str, version: &str, file: &str) -> PathBuf {
    dir.write(
        name,
        format!(
            "0 HEAD\n1 GEDC\n2 VERS {version}\n1 CHAR UTF-8\n0 @x@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 OBJE\n2 FILE {file}\n0 TRLR\n"
        ),
    );
    dir.0.join(name)
}

#[test]
fn linked_file_is_not_added_again() {
    let dir = Dir::new("odkaz-jinak");
    dir.write("Snímek 1.png", png(20, 10));
    let file = dir.0.join("Snímek 1.png").to_string_lossy().into_owned();
    let first = photo_file(&dir, "prvni.ged", "5.5.1", &file);
    let mut s = tree(&dir);
    load_with(&mut s, &first, true, true);
    assert_eq!(
        s.all_media().unwrap()[0].linked_path.as_deref(),
        Some(file.as_str())
    );

    // tentýž soubor zapsaný jako URL, jako v exportu GEDCOM 7
    let slashes = file.replace('\\', "/").replace(' ', "%20");
    let url = format!("file:///{}", slashes.trim_start_matches('/'));
    let again = photo_file(&dir, "url.ged", "7.0", &url);
    // kopie s jiným názvem má stejný obsah
    dir.write("kopie.png", png(20, 10));
    let copy = photo_file(&dir, "kopie.ged", "5.5.1", "kopie.png");
    for path in [&again, &copy] {
        for links in [true, false] {
            assert_nothing_new(&mut s, path, links);
            let media = s.all_media().unwrap();
            assert_eq!(media.len(), 1);
            assert!(!media[0].embedded);
        }
    }

    // soubor na disku chybí: rozhodne cesta z Windows bez ohledu na zápis
    let first = photo_file(&dir, "win.ged", "5.5.1", r"C:\Slozka\snimek.jpg");
    let mut s = tree(&dir);
    load_with(&mut s, &first, true, true);
    let again = photo_file(&dir, "win7.ged", "7.0", "file:///c:/slozka/Snimek.jpg");
    assert_nothing_new(&mut s, &again, true);
    assert_nothing_new(&mut s, &again, false);
}

#[test]
fn numbers_decide_who_is_who() {
    let dir = Dir::new("cisla");
    let mut s = tree(&dir);
    // jmenovec se stejným datem, jaké má mít Jan po opravě
    let path = dir.ged(
        "jmenovec.ged",
        "0 @n@ INDI\n1 REFN 20\n1 NAME Jan /Zkušební/\n1 SEX M\n1 BIRT\n2 DATE 1 JAN 1851\n1 DEAT\n2 DATE 1900",
    );
    let (_, report) = load(&mut s, &path);
    assert_eq!(report.added_persons, 1);
    let path = dir.ged(
        "oprava.ged",
        "0 @n@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 DATE 1 JAN 1851
0 @b@ INDI\n1 REFN 8\n1 DEAT\n2 DATE 1930
0 @c@ INDI\n1 REFN 9\n1 NAME Anna /Přejmenovaná/",
    );
    let (_, report) = load(&mut s, &path);
    assert_eq!(report.added_persons, 0);
    assert_eq!(event(&card(&s, "7"), "birth").date, "1.1.1851");
    let marie = card(&s, "8");
    assert_eq!(event(&marie, "death").date, "1930");
    assert_eq!(marie.names[0].given, "Marie", "soubor bez jména ho nesmaže");
    assert!(!marie.person.living);
    assert_eq!(card(&s, "9").names[0].surname, "Přejmenovaná");

    // úplně jiné jméno pod stejným číslem je jiná osoba
    let path = dir.ged(
        "jina.ged",
        "0 @n@ INDI\n1 REFN 7\n1 NAME Rudolf /Cizí/\n1 SEX M",
    );
    let (_, report) = load(&mut s, &path);
    assert_eq!(report.added_persons, 1);
}

#[test]
fn own_choice_keeps_values_of_this_tree() {
    let dir = Dir::new("volba");
    let mut s = tree(&dir);
    let path = dir.ged(
        "zmeny.ged",
        "
0 @x@ INDI
1 REFN 7
1 NAME Jan /Zkušební/
1 BIRT
2 DATE 1849
2 SOUR @K@
3 PAGE fol. 1
3 NOTE Opravený přepis
1 DEAT
2 CAUS souchotiny
0 @K@ SOUR
1 TITL Matrika Tábor N 1840–1860
1 AUTH Fara Tábor
1 REPO @R@
2 CALN kniha 5
0 @R@ REPO
1 NAME SOA Třeboň",
    );
    let (conflicts, _) = load_with(&mut s, &path, true, false);
    let labels: Vec<_> = conflicts.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Datum narození",
            "Přepis z pramene Matrika Tábor N 1840–1860"
        ]
    );
    let birth = event(&card(&s, "7"), "birth").clone();
    assert_eq!(birth.date, "12.3.1850");
    assert_eq!(birth.citations[0].note, "Přepis křtu");

    load_with(&mut s, &path, true, true);
    let birth = event(&card(&s, "7"), "birth").clone();
    assert_eq!(birth.date, "1849");
    assert_eq!(birth.citations.len(), 1);
    assert_eq!(birth.citations[0].note, "Opravený přepis");
    assert_nothing_new(&mut s, &path, true);

    // jiná příčina úmrtí se nabídne k výběru, nepřidá se jako druhá
    let path = dir.ged(
        "pricina.ged",
        "0 @x@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 DEAT\n2 CAUS stáří",
    );
    let (conflicts, _) = load(&mut s, &path);
    assert_eq!(conflicts[0].label, "Příčina úmrtí");
    let death = event(&card(&s, "7"), "death").clone();
    assert_eq!(death.details.len(), 1);
    assert_eq!(death.details[0].value, "stáří");
}

#[test]
fn custom_fields_are_matched_by_name() {
    let dir = Dir::new("vlastni");
    let mut s = tree(&dir);
    // v souboru je „Výška“ až druhá, v rodokmenu první
    let path = dir.ged(
        "vlastni.ged",
        "0 @x@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 FACT modré\n2 TYPE Oči\n1 FACT 175 cm\n2 TYPE Výška",
    );
    let (conflicts, _) = load(&mut s, &path);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(
        (
            conflicts[0].this_value.as_str(),
            conflicts[0].other_value.as_str()
        ),
        ("172 cm", "175 cm")
    );
    let jan = card(&s, "7");
    let custom: Vec<_> = jan
        .attributes
        .iter()
        .filter(|a| a.kind.starts_with("custom"))
        .map(|a| (a.label.as_deref().unwrap_or(""), a.value.as_str()))
        .collect();
    assert_eq!(custom, [("Výška", "175 cm"), ("Oči", "modré")]);
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn child_gets_one_pair_of_parents() {
    let dir = Dir::new("rodice");
    let mut s = tree(&dir);
    // Anna patří k jiným rodičům, které už rodokmen má
    let other = dir.ged(
        "druzi.ged",
        "0 @o@ INDI\n1 REFN 20\n1 NAME Adam /Druhý/\n1 SEX M\n0 @m@ INDI\n1 REFN 21\n1 NAME Eva /Druhá/\n1 SEX F
0 @f@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1870",
    );
    load(&mut s, &other);
    let path = dir.ged(
        "presun.ged",
        "0 @o@ INDI\n1 REFN 20\n1 NAME Adam /Druhý/\n0 @m@ INDI\n1 REFN 21\n1 NAME Eva /Druhá/
0 @c@ INDI\n1 REFN 9\n1 NAME Anna /Zkušební/\n0 @f@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 CHIL @c@",
    );
    let (conflicts, _) = load_with(&mut s, &path, true, false);
    assert_eq!(
        conflicts.len(),
        1,
        "druh svazku soubor neuvádí: {conflicts:?}"
    );
    assert_eq!(conflicts[0].label, "Rodiče");
    assert_eq!(card(&s, "9").parents.len(), 1);
    assert_eq!(
        card(&s, "9").parents[0].father.as_ref().unwrap().id,
        id(&s, "7")
    );

    load(&mut s, &path);
    let anna = card(&s, "9");
    assert_eq!(anna.parents.len(), 1);
    assert_eq!(anna.parents[0].father.as_ref().unwrap().id, id(&s, "20"));
    assert_eq!(card(&s, "20").unions[0].kind, "married");
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn second_parent_completes_the_family() {
    let dir = Dir::new("doplneni");
    let mut s = tree(&dir);
    // Petr má v rodokmenu jen otce, matka je tam zatím bez vazby
    let father = id(&s, "10");
    s.add_relative(
        father,
        Relative::Parent,
        &RelativeSource::New(atavia_core::PersonData {
            sex: Some(atavia_core::Sex::Male),
            names: vec![atavia_core::Name {
                given: "Ondřej".into(),
                surname: "Kmotr".into(),
                ..Default::default()
            }],
            ..Default::default()
        }),
    )
    .unwrap();
    let ondrej = card(&s, "10").parents[0].father.as_ref().unwrap().id;
    s.set_identifier(ondrej, "30").unwrap();
    let mother = dir.ged(
        "matka.ged",
        "0 @m@ INDI\n1 REFN 31\n1 NAME Ludmila /Kmotrová/\n1 SEX F",
    );
    load(&mut s, &mother);
    let path = dir.ged(
        "rodina.ged",
        "0 @o@ INDI\n1 REFN 30\n1 NAME Ondřej /Kmotr/\n0 @m@ INDI\n1 REFN 31\n1 NAME Ludmila /Kmotrová/
0 @c@ INDI\n1 REFN 10\n1 NAME Petr /Kmotr/\n0 @f@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 CHIL @c@",
    );
    let (conflicts, report) = load(&mut s, &path);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(report.added_families, 0);
    let petr = card(&s, "10");
    assert_eq!(petr.parents.len(), 1);
    assert_eq!(petr.parents[0].mother.as_ref().unwrap().id, id(&s, "31"));
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn warns_about_people_missing_in_the_file() {
    let dir = Dir::new("chybi");
    let path = dir.ged(
        "chybi.ged",
        "0 @x@ INDI\n1 NAME Jan /Zkušební/\n0 @f@ FAM\n1 HUSB @x@\n1 WIFE @nikdo@",
    );
    let other = load_other(&path, None, true).unwrap();
    assert!(!other.numbered, "bez REFN se podle ID nepáruje samo");
    assert_eq!(
        other.warnings,
        ["Rodina @f@ odkazuje na osobu @nikdo@, která v souboru není."]
    );
}

fn notes(s: &Store, ident: &str) -> Vec<String> {
    card(s, ident)
        .notes
        .iter()
        .map(|n| n.text.clone())
        .collect()
}

fn note_file(dir: &Dir, name: &str, lines: &str) -> PathBuf {
    dir.ged(
        name,
        &format!("0 @x@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n{lines}"),
    )
}

#[test]
fn different_note_is_replaced_kept_or_both() {
    let dir = Dir::new("poznamka");
    let path = note_file(&dir, "p.ged", "1 NOTE Jiné znění\n2 CONT na dvou řádcích");
    let new = "Jiné znění\nna dvou řádcích";
    let old = "První poznámka";
    for (choice, expected) in [
        (NoteChoice::Replace(0), vec![new]),
        (NoteChoice::Keep, vec![old]),
        (NoteChoice::Both, vec![old, new]),
    ] {
        let mut s = tree(&dir);
        let (conflicts, _) = load_with(&mut s, &path, true, MergeChoice::Note(choice));
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].notes, [old]);
        assert_eq!(conflicts[0].other_value, new);
        assert_eq!(notes(&s, "7"), expected);
        if choice == NoteChoice::Keep {
            // odmítnuté znění se nikam neukládá: nic se nezměnilo, příště se zeptá znovu
            let (conflicts, report) = load_with(&mut s, &path, true, MergeChoice::Note(choice));
            assert_eq!((conflicts.len(), report.changed), (1, false));
            assert_eq!(notes(&s, "7"), expected);
            continue;
        }
        // podruhé se už neptá a nic nezmění
        assert_nothing_new(&mut s, &path, true);
        assert_eq!(notes(&s, "7"), expected);
        s.undo().unwrap();
        assert_eq!(notes(&s, "7"), [old]);
        let (conflicts, _) = load_with(&mut s, &path, true, MergeChoice::Note(choice));
        assert_eq!(conflicts.len(), 1);
    }
    // bez volby zůstanou obě
    let mut s = tree(&dir);
    let other = load_other(&path, None, true).unwrap();
    let pairs: MergePairs = [(id(&other.store, "7"), id(&s, "7"))].into();
    s.merge_from(&other.store, &pairs, &MergeChoices::new(), "x")
        .unwrap();
    assert_eq!(notes(&s, "7"), [old, new]);
}

#[test]
fn longer_or_same_note_does_not_ask() {
    let dir = Dir::new("delsi");
    let mut s = tree(&dir);
    let path = note_file(&dir, "a.ged", "1 NOTE První poznámka\n2 CONT a pokračování");
    let (conflicts, _) = load(&mut s, &path);
    assert!(conflicts.is_empty());
    assert_eq!(notes(&s, "7"), ["První poznámka\na pokračování"]);
    assert_nothing_new(&mut s, &path, true);
    let path = note_file(&dir, "b.ged", "1 NOTE První poznámka");
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn one_of_several_notes_is_replaced() {
    let dir = Dir::new("vic");
    let mut s = tree(&dir);
    for (file, text) in [("a.ged", "Druhá"), ("b.ged", "Třetí")] {
        let path = note_file(&dir, file, &format!("1 NOTE {text}"));
        load_with(&mut s, &path, true, MergeChoice::Note(NoteChoice::Both));
    }
    assert_eq!(notes(&s, "7"), ["První poznámka", "Druhá", "Třetí"]);
    // poznámka, kterou soubor uvádí beze změny, se k nahrazení nenabízí
    let path = note_file(&dir, "c.ged", "1 NOTE Druhá\n1 NOTE Nová");
    let (conflicts, _) = load_with(
        &mut s,
        &path,
        true,
        MergeChoice::Note(NoteChoice::Replace(1)),
    );
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].notes, ["První poznámka", "Třetí"]);
    assert_eq!(notes(&s, "7"), ["První poznámka", "Druhá", "Nová"]);
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn family_note_asks_once_for_both_partners() {
    let dir = Dir::new("rodinna");
    let family = |text: &str| {
        format!(
            "0 @a@ INDI\n1 REFN 20\n1 NAME Adam /Druhý/\n1 SEX M\n0 @b@ INDI\n1 REFN 21\n1 NAME Eva /Druhá/\n1 SEX F
0 @f@ FAM\n1 HUSB @a@\n1 WIFE @b@\n1 NOTE {text}"
        )
    };
    let first = dir.ged("a.ged", &family("Stará o rodině"));
    let second = dir.ged("b.ged", &family("Nová o rodině"));
    for (choice, expected) in [
        (NoteChoice::Replace(0), "Nová o rodině"),
        (NoteChoice::Keep, "Stará o rodině"),
    ] {
        let mut s = tree(&dir);
        load(&mut s, &first);
        let (conflicts, _) = load_with(&mut s, &second, true, MergeChoice::Note(choice));
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert!(conflicts[0].shared);
        assert_eq!(conflicts[0].subject, "Adam Druhý a Eva Druhá");
        assert_eq!(notes(&s, "20"), [expected]);
        assert_eq!(notes(&s, "21"), [expected]);
        if choice != NoteChoice::Keep {
            assert_nothing_new(&mut s, &second, true);
        }
    }
}

#[test]
fn event_notes_are_chosen_too() {
    let dir = Dir::new("udalosti");
    let file = |name: &str, n: &str| {
        note_file(
            &dir,
            name,
            &format!(
                "1 BIRT\n2 NOTE narození {n}\n1 OCCU kovář\n2 DATE 1880\n2 NOTE povolání {n}\n\
                 1 RESI\n2 DATE 1890\n2 PLAC Tábor\n2 NOTE bydliště {n}\n\
                 1 CHR\n2 DATE 1850\n2 NOTE Kmotr: Petr\n2 _GODP Petr\n2 _GODP Pavel\n\
                 2 _UNVERIFIED Y\n2 NOTE K ověření: {n}\n3 _UNVERIFIED Y"
            ),
        )
    };
    let (first, second) = (file("a.ged", "staré"), file("b.ged", "nové"));
    for (choice, expected) in [
        (NoteChoice::Replace(0), "X nové"),
        (NoteChoice::Keep, "X staré"),
        (NoteChoice::Both, "X staré\nX nové"),
    ] {
        let mut s = tree(&dir);
        let (conflicts, _) = load(&mut s, &first);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_nothing_new(&mut s, &first, true);
        let (conflicts, _) = load_with(&mut s, &second, true, MergeChoice::Note(choice));
        assert_eq!(conflicts.len(), 3, "{conflicts:?}");
        let jan = card(&s, "7");
        let text = |kind: &str| event(&jan, kind).description.clone();
        assert_eq!(text("birth"), expected.replace('X', "narození"));
        assert_eq!(
            text("occupation"),
            format!("kovář\n{}", expected.replace('X', "povolání"))
        );
        assert_eq!(text("residence"), expected.replace('X', "bydliště"));
        assert_eq!(text("baptism"), "", "kmotři a „k ověření“ nejsou poznámka");
        if choice != NoteChoice::Keep {
            assert_nothing_new(&mut s, &second, true);
        }
    }
}

fn export(s: &Store, version: GedcomVersion) -> String {
    s.export_gedcom(&GedcomExportOptions {
        version,
        ..Default::default()
    })
    .unwrap()
    .text
}

/// Číslo záznamu nebo události, která v exportu začíná řádkem `line`.
fn uid(text: &str, line: &str) -> String {
    let mut lines = text.lines().skip_while(|l| *l != line).skip(1);
    lines
        .find_map(|l| l.split_once("UID ").map(|x| x.1.to_string()))
        .unwrap_or_else(|| panic!("{line} nemá číslo"))
}

/// Snímek s rámečkem u zápisu o narození Jana.
fn frame_on_birth(s: &mut Store, dir: &Dir) -> PathBuf {
    let image = dir.write("strana.png", png(333, 217));
    let path = frame_file(dir, "ramecek.ged", (40, 100, 120, 50));
    load(s, &path);
    image
}

fn frame_file(dir: &Dir, name: &str, (left, top, width, height): (u32, u32, u32, u32)) -> PathBuf {
    dir.ged(
        name,
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @S1@\n3 PAGE fol. 1\n\
             3 OBJE\n4 FILE strana.png\n4 _CROP\n5 LEFT {left}\n5 TOP {top}\n5 WIDTH {width}\n\
             5 HEIGHT {height}\n0 @S1@ SOUR\n1 TITL Matrika Tábor N 1840–1860"
        ),
    )
}

fn frame_of(s: &Store) -> (u32, u32, u32, u32) {
    let c = card(s, "7");
    let birth = event(&c, "birth");
    birth.citations[0].frames[0].to_pixels((333, 217))
}

#[test]
fn moved_frame_is_asked_about() {
    let dir = Dir::new("ramecek");
    let mut s = tree(&dir);
    frame_on_birth(&mut s, &dir);
    assert_eq!(frame_of(&s), (40, 100, 120, 50));
    let same = frame_file(&dir, "stejny.ged", (40, 100, 120, 50));
    assert_nothing_new(&mut s, &same, true);

    let moved = frame_file(&dir, "jiny.ged", (10, 20, 200, 60));
    let (conflicts, report) = load_with(&mut s, &moved, true, false);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert!(conflicts[0].frames.is_some());
    assert!(!report.changed);
    assert_eq!(frame_of(&s), (40, 100, 120, 50));
    load(&mut s, &moved);
    assert_eq!(frame_of(&s), (10, 20, 200, 60));
    assert_nothing_new(&mut s, &moved, true);
    s.undo().unwrap();
    assert_eq!(frame_of(&s), (40, 100, 120, 50));
}

#[test]
fn numbered_occupation_is_corrected_not_added() {
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let dir = Dir::new("povolani");
        let mut s = tree(&dir);
        let number = uid(&export(&s, version), "1 OCCU kovář");
        let tag = if version == GedcomVersion::V70 {
            "UID"
        } else {
            "_UID"
        };
        let person = "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n";
        let path = dir.ged(
            "oprava.ged",
            &format!("{person}1 OCCU mlynář\n2 {tag} {number}\n2 DATE 1882\n2 NOTE ve mlýně"),
        );
        // odmítnutá oprava nic nepřidá
        let (conflicts, report) = load_with(&mut s, &path, true, false);
        assert_eq!(conflicts.len(), 2, "{conflicts:?}");
        assert!(report.changed, "poznámka se doplní");
        s.undo().unwrap();
        load(&mut s, &path);
        let c = card(&s, "7");
        let e = event(&c, "occupation");
        assert_eq!(
            (e.description.as_str(), e.date.as_str()),
            ("mlynář\nve mlýně", "1882")
        );
        assert_nothing_new(&mut s, &path, true);

        // bez čísla je to další povolání, cizí číslo nic neopraví
        let other = dir.ged(
            "dalsi.ged",
            &format!("{person}1 OCCU kostelník\n2 {tag} 01234567-89ab-8cde-8f01-000000000001"),
        );
        let (conflicts, _) = load(&mut s, &other);
        assert!(conflicts.is_empty());
        let c = card(&s, "7");
        assert_eq!(
            c.events.iter().filter(|e| e.kind == "occupation").count(),
            2
        );
    }
}

#[test]
fn numbered_book_is_corrected_not_added() {
    let dir = Dir::new("kniha");
    let mut s = tree(&dir);
    let book = s.sources().unwrap()[0].id;
    let text = export(&s, GedcomVersion::V551);
    let number = uid(&text, &format!("0 @SR{book}@ SOUR"));
    let path = dir.ged(
        "kniha.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @S1@\n3 PAGE fol. 1\n\
             3 NOTE Opravený přepis\n0 @S1@ SOUR\n1 _UID {number}\n1 TITL Tábor, narození 1840–1861\n\
             1 REPO @R1@\n2 CALN kniha 5\n0 @R1@ REPO\n1 NAME SOA Třeboň"
        ),
    );
    let (conflicts, _) = load(&mut s, &path);
    assert_eq!(conflicts.len(), 2, "{conflicts:?}");
    let books = s.sources().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(
        (books[0].id, books[0].data.title.as_str()),
        (book, "Tábor, narození 1840–1861")
    );
    assert_eq!(books[0].data.author, "Fara Tábor", "chybějící údaj zůstane");
    let c = card(&s, "7");
    assert_eq!(event(&c, "birth").citations.len(), 1);
    assert_eq!(event(&c, "birth").citations[0].note, "Opravený přepis");
    assert_nothing_new(&mut s, &path, true);

    // odmítnutý název: zápis zůstane u téže knihy a druhá se nezaloží
    let refused = dir.ged(
        "kniha2.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @S1@\n3 PAGE fol. 9\n\
             0 @S1@ SOUR\n1 _UID {number}\n1 TITL Jiný název"
        ),
    );
    load_with(&mut s, &refused, true, false);
    let books = s.sources().unwrap();
    assert_eq!(books.len(), 1, "{books:?}");
    assert_eq!(books[0].citations, 2);
}

#[test]
fn groups_travel_in_gedcom() {
    let dir = Dir::new("skupiny");
    let mut s = tree(&dir);
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        assert!(export(&s, version).contains("\n1 _GROUP Větev z Tábora\r\n"));
    }
    let path = dir.ged(
        "skupiny.ged",
        "0 @A@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 _GROUP Větev z Tábora\n1 _GROUP Nová",
    );
    load(&mut s, &path);
    let groups = s.groups().unwrap();
    let mut sizes: Vec<(String, usize)> = groups
        .iter()
        .map(|g| (g.name.clone(), g.members as usize))
        .collect();
    sizes.sort();
    assert_eq!(
        sizes,
        [("Nová".to_string(), 1), ("Větev z Tábora".to_string(), 2)]
    );
    assert_nothing_new(&mut s, &path, true);
}

const REMOVE_FATHER: &str =
    "0 _REMOVE\n1 _PERSON 7\n2 NAME Jan /Zkušební/\n1 _FROM 9\n2 NAME Anna /Zkušební/";

#[test]
fn parent_is_unlinked_only_when_agreed() {
    let dir = Dir::new("odpojit");
    let mut s = tree(&dir);
    let path = dir.ged("odpojit.ged", REMOVE_FATHER);
    let parents = |s: &Store| {
        let c = card(s, "9");
        c.parents
            .iter()
            .flat_map(|f| [f.father.as_ref(), f.mother.as_ref()])
            .flatten()
            .map(|p| p.id)
            .collect::<Vec<_>>()
    };
    let before = parents(&s);
    let (conflicts, report) = load_with(&mut s, &path, true, false);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert!(!report.changed);
    assert_eq!(parents(&s), before);
    load(&mut s, &path);
    assert_eq!(parents(&s), [id(&s, "8")]);
    assert_nothing_new(&mut s, &path, true);
    s.undo().unwrap();
    assert_eq!(parents(&s), before);

    // jméno k ID nesedí: soubor je k jinému rodokmenu
    let wrong = dir.ged(
        "cizi.ged",
        &REMOVE_FATHER.replace("Jan /Zkušební/", "Karel /Cizí/"),
    );
    assert_nothing_new(&mut s, &wrong, true);
}

#[test]
fn partner_leaves_and_children_stay() {
    let dir = Dir::new("partner");
    let mut s = tree(&dir);
    let path = dir.ged(
        "partner.ged",
        &REMOVE_FATHER
            .replace("_FROM 9", "_FROM 8")
            .replace("Anna", "Marie"),
    );
    let (conflicts, _) = load(&mut s, &path);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert!(card(&s, "7").unions.is_empty());
    assert_eq!(card(&s, "8").unions[0].children.len(), 1);
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn events_are_deleted_when_agreed() {
    let dir = Dir::new("smazat");
    let mut s = tree(&dir);
    let number = uid(&export(&s, GedcomVersion::V551), "1 OCCU kovář");
    let path = dir.ged(
        "smazat.ged",
        &format!(
            "0 _REMOVE\n1 _UID {number}\n0 _REMOVE\n1 _PERSON 7\n2 NAME Jan /Zkušební/\n1 _EVENT BIRT"
        ),
    );
    let (conflicts, _) = load_with(&mut s, &path, true, false);
    assert_eq!(conflicts.len(), 2, "{conflicts:?}");
    assert_eq!(conflicts[0].this_value, "kovář, 1880");
    assert_eq!(card(&s, "7").events.len(), 2);
    load(&mut s, &path);
    assert!(card(&s, "7").events.is_empty());
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn numbers_of_another_tree_do_not_match_people() {
    let dir = Dir::new("cizi");
    let s = tree(&dir);
    let own = dir.write("vlastni.ged", export(&s, GedcomVersion::V551));
    let foreign = dir.write("jiny.ged", export(&tree(&dir), GedcomVersion::V551));
    let matches = |p: &Path| load_other(p, None, true).unwrap().ids_match(&s).unwrap();
    assert!(matches(&own));
    assert!(!matches(&foreign));
    // soubor ze skriptu o svém rodokmenu nic neříká
    assert!(matches(&dir.ged("skript.ged", TREE)));
}

#[test]
fn number_of_a_deleted_record_is_never_used_again() {
    let dir = Dir::new("smazane");
    let mut s = tree(&dir);
    let book = |title: &str| atavia_core::sources::SourceData {
        title: title.into(),
        ..Default::default()
    };
    let old = s.create_source(&book("Stará kniha")).unwrap();
    let text = export(&s, GedcomVersion::V551);
    let number = uid(&text, &format!("0 @SR{old}@ SOUR"));
    s.delete_source(old).unwrap();
    s.undo().unwrap();
    assert!(s.sources().unwrap().iter().any(|b| b.id == old));
    s.redo().unwrap();
    let new = s.create_source(&book("Nová kniha")).unwrap();
    assert!(new > old, "{new} > {old}");

    // starší export už na novou knihu nemíří, i po uložení a otevření
    let file = dir.0.join("strom.atavia");
    s.save_as(&file).unwrap();
    drop(s);
    let mut s = Store::open(&file).unwrap();
    s.delete_source(new).unwrap();
    let newest = s.create_source(&book("Nejnovější kniha")).unwrap();
    assert!(newest > new);
    let path = dir.ged(
        "stara.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @S1@\n3 PAGE fol. 3\n\
             0 @S1@ SOUR\n1 _UID {number}\n1 TITL Stará kniha"
        ),
    );
    let (conflicts, _) = load(&mut s, &path);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert!(
        s.sources()
            .unwrap()
            .iter()
            .any(|b| b.data.title == "Nejnovější kniha")
    );

    // ani po vrácení založení knihy tlačítkem Zpět
    let undone = s.create_source(&book("Vrácená kniha")).unwrap();
    s.undo().unwrap();
    assert!(s.create_source(&book("Další kniha")).unwrap() > undone);

    // totéž u osob a událostí
    let new_person = |s: &mut Store| {
        let id = s
            .create_person(&PersonData {
                names: vec![atavia_core::model::Name {
                    given: "Dočasný".into(),
                    ..Default::default()
                }],
                events: vec![EventData {
                    kind: "occupation".into(),
                    description: "tkadlec".into(),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .unwrap();
        (id, s.person_card(id).unwrap().unwrap().events[0].id)
    };
    let first = new_person(&mut s);
    s.delete_person(first.0).unwrap();
    let second = new_person(&mut s);
    assert!(
        second.0 > first.0 && second.1 > first.1,
        "{first:?} {second:?}"
    );
}

/// Zápis svatby: celý u svatby, u bydliště a narození jen odkaz stejným číslem.
fn wedding_record(dir: &Dir, name: &str, note: &str) -> PathBuf {
    dir.write("strana57.png", png(300, 200));
    dir.ged(
        name,
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 RESI\n2 DATE 1878\n2 PLAC Písek 46\n\
             2 SOUR @S@\n3 PAGE str. 57\n3 _UID zapis-1\n1 FAMS @F@\n\
             0 @B@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 BIRT\n2 SOUR @S@\n3 PAGE str. 57\n3 _UID zapis-1\n\
             1 CHR\n2 DATE 3 APR 1855\n2 SOUR @S@\n3 PAGE str. 57\n3 _UID zapis-2\n3 NOTE Jiný zápis\n1 FAMS @F@\n\
             0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 MARR\n2 DATE 4 FEB 1878\n2 SOUR @S@\n3 PAGE str. 57\n\
             3 _UID zapis-1\n3 NOTE {note}\n3 OBJE\n4 FILE strana57.png\n\
             4 _CROP\n5 LEFT 20\n5 TOP 30\n5 WIDTH 200\n5 HEIGHT 50\n\
             0 @S@ SOUR\n1 TITL Matrika Písek O 1870–1890"
        ),
    )
}

#[test]
fn one_record_supports_more_events() {
    let dir = Dir::new("zapis-vic-udalosti");
    let mut s = tree(&dir);
    let file = wedding_record(&dir, "svatba.ged", "Přepis svatby");
    let (conflicts, _) = load_with(&mut s, &file, false, true);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let check = |s: &Store, note: &str| {
        let (jan, marie) = (card(s, "7"), card(s, "8"));
        let main = &event(&jan, "residence").citations[0];
        let birth = &event(&marie, "birth").citations[0];
        assert_eq!((main.shared, main.note.as_str()), (2, note));
        assert_eq!((main.images.len(), main.frames.len()), (1, 1));
        assert_eq!((birth.share, &birth.note), (main.share, &main.note));
        assert_eq!(birth.images, main.images);
        // jiný zápis na téže straně zůstane sám
        let other = &event(&marie, "baptism").citations[0];
        assert_eq!((other.shared, other.note.as_str()), (0, "Jiný zápis"));
    };
    check(&s, "Přepis svatby");
    assert_nothing_new(&mut s, &file, false);

    // oprava přepisu: jedna otázka, platí u všech událostí
    let fixed = wedding_record(&dir, "oprava.ged", "Opravený přepis");
    let (conflicts, _) = load_with(&mut s, &fixed, false, true);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    check(&s, "Opravený přepis");
    assert_nothing_new(&mut s, &fixed, false);
}

#[test]
fn existing_record_is_attached_to_more_events() {
    let dir = Dir::new("zapis-zpetne");
    let mut s = tree(&dir);
    let text = export(&s, GedcomVersion::V551);
    let block = &text[text.find("2 SOUR @SR").unwrap()..];
    let record = uid(block, "3 PAGE fol. 1");
    let job = uid(&text, "1 OCCU kovář");
    // stačí číslo zápisu; hlavní událost ani přepis v souboru být nemusí
    let file = dir.ged(
        "zpetne.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 OCCU kovář\n2 _UID {job}\n2 SOUR @S@\n3 PAGE fol. 1\n3 _UID {record}\n\
             0 @D@ INDI\n1 REFN 10\n1 NAME Petr /Kmotr/\n1 RESI\n2 PLAC Tábor 19\n2 SOUR @S@\n3 _UID {record}\n\
             0 @S@ SOUR\n1 TITL Matrika Tábor N 1840–1860\n1 AUTH Fara Tábor\n1 REPO @R@\n2 CALN kniha 5\n0 @R@ REPO\n1 NAME SOA Třeboň"
        ),
    );
    let (conflicts, _) = load(&mut s, &file);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let jan = card(&s, "7");
    let birth = &event(&jan, "birth").citations;
    assert_eq!((birth.len(), birth[0].shared), (1, 2));
    for (who, kind) in [("7", "occupation"), ("10", "residence")] {
        let c = card(&s, who);
        let c = &event(&c, kind).citations;
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].share, birth[0].share);
        assert_eq!(
            (c[0].page.as_str(), c[0].note.as_str()),
            ("fol. 1", "Přepis křtu")
        );
    }
    assert_nothing_new(&mut s, &file, true);
}

#[test]
fn shared_record_survives_export() {
    let dir = Dir::new("zapis-export");
    let mut s = tree(&dir);
    let file = wedding_record(&dir, "svatba.ged", "Přepis svatby");
    load(&mut s, &file);
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let path = dir.write("cely.ged", export(&s, version));
        assert_nothing_new(&mut s, &path, true);
        let fresh = gedcom::import_file(&path, &GedcomImportOptions::default())
            .unwrap()
            .0;
        let jan = card(&fresh, "7");
        assert_eq!(event(&jan, "residence").citations[0].shared, 2);
        assert_eq!(event(&jan, "birth").citations[0].shared, 0);
    }
}

/// Zápisy, které v rodokmenu vznikly jako samostatné kopie.
#[test]
fn separate_copies_become_one_only_when_they_agree() {
    let dir = Dir::new("zapis-kopie");
    let mut s = tree(&dir);
    let record = |who: &str, name: &str, uid: &str, note: &str| {
        format!(
            "0 @X{who}@ INDI\n1 REFN {who}\n1 NAME {name}\n1 DEAT\n2 DATE 1900\n2 SOUR @S@\n3 PAGE 3{uid}{note}\n"
        )
    };
    let book = "0 @S@ SOUR\n1 TITL Matrika Písek Z";
    let people = [
        ("7", "Jan /Zkušební/"),
        ("8", "Marie /Zkušební/"),
        ("10", "Petr /Kmotr/"),
    ];
    let all = |uid: &str, notes: [&str; 3]| {
        let records: String = people
            .iter()
            .zip(notes)
            .map(|((who, name), note)| record(who, name, uid, note))
            .collect();
        records + book
    };
    let copies = dir.ged(
        "kopie.ged",
        &all("", ["\n3 NOTE Přepis", "\n3 NOTE Přepis", "\n3 NOTE Jinak"]),
    );
    load(&mut s, &copies);
    let file = dir.ged("spojit.ged", &all("\n3 _UID z", ["", "", ""]));
    let (conflicts, _) = load(&mut s, &file);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let shared = |who: &str| {
        let c = card(&s, who);
        let c = &event(&c, "death").citations[0];
        (c.shared, c.note.clone())
    };
    assert_eq!(shared("7"), (1, "Přepis".into()));
    assert_eq!(shared("8"), (1, "Přepis".into()));
    assert_eq!(shared("10"), (0, "Jinak".into()));
}

/// Hlavní událost zápisu určuje `EVEN`, bez ní první událost v souboru.
#[test]
fn main_event_of_a_record_travels_in_gedcom() {
    let dir = Dir::new("zapis-hlavni");
    let main = |s: &Store| {
        let (jan, marie) = (card(s, "7"), card(s, "8"));
        let is = |c: &PersonCard, kind| event(c, kind).citations[0].main;
        let wedding = &marie.unions[0].events[0];
        assert_eq!(wedding.kind, "marriage");
        [
            is(&jan, "residence"),
            is(&marie, "birth"),
            wedding.citations[0].main,
        ]
    };
    let plain = wedding_record(&dir, "bez.ged", "Přepis svatby");
    let text = std::fs::read_to_string(&plain).unwrap();
    let mut s = tree(&dir);
    load(&mut s, &plain);
    assert_eq!(main(&s), [true, false, false]);

    // soubor s EVEN hlavní událost známého zápisu změní, i když uvádí jen ji
    let number = uid(&export(&s, GedcomVersion::V551), "1 RESI");
    let record = {
        let all = export(&s, GedcomVersion::V551);
        let block = &all[all.find("1 MARR").unwrap()..];
        uid(block, "3 PAGE str. 57")
    };
    assert_ne!(number, record);
    let change = dir.ged(
        "zmena.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 FAMS @F@\n\
             0 @B@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 FAMS @F@\n\
             0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 MARR\n2 DATE 4 FEB 1878\n2 SOUR @S@\n\
             3 PAGE str. 57\n3 _UID {record}\n3 EVEN MARR\n\
             0 @S@ SOUR\n1 TITL Matrika Písek O 1870–1890"
        ),
    );
    load(&mut s, &change);
    assert_eq!(main(&s), [false, false, true]);
    assert_nothing_new(&mut s, &change, false);
    // bez EVEN zůstane, jaká je
    load(&mut s, &plain);
    assert_eq!(main(&s), [false, false, true]);

    // export ji píše jednou a načtení ji pozná
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = export(&s, version);
        assert_eq!(text.matches("3 EVEN ").count(), 1, "{text}");
        assert!(text.contains("3 EVEN MARR"));
        let path = dir.write("cely.ged", text);
        assert_nothing_new(&mut s, &path, true);
        let fresh = gedcom::import_file(&path, &GedcomImportOptions::default())
            .unwrap()
            .0;
        assert_eq!(main(&fresh), [false, false, true]);
    }

    // nový zápis se značkou
    let marked = dir.ged(
        "s-even.ged",
        text.split_once("1 CHAR UTF-8\n")
            .unwrap()
            .1
            .replace("0 TRLR", "")
            .replace("3 NOTE Přepis svatby", "3 EVEN MARR\n3 NOTE Přepis svatby")
            .as_str(),
    );
    let mut s = tree(&dir);
    load(&mut s, &marked);
    assert_eq!(main(&s), [false, false, true]);
}

fn witnesses(s: &Store) -> Vec<(String, String)> {
    let c = card(s, "7");
    let wedding = &c.unions[0].events[0];
    wedding
        .details
        .iter()
        .map(|d| (d.kind.clone(), d.value.clone()))
        .collect()
}

fn wedding(dir: &Dir, name: &str, lines: &str) -> PathBuf {
    dir.ged(
        name,
        &format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n0 @b@ INDI\n1 REFN 8\n\
             1 NAME Marie /Zkušební/\n0 @f@ FAM\n1 HUSB @a@\n1 WIFE @b@\n1 MARR\n{lines}"
        ),
    )
}

#[test]
fn every_witness_is_one_whole_person() {
    let dir = Dir::new("svedci");
    let mut s = tree(&dir);
    let old = ["Josef Svědek", "Karel Svědek, rolník"];
    let one = |v: &str| ("witness".to_string(), v.to_string());
    assert_eq!(witnesses(&s), old.map(one));

    // stejné povolání i bydliště jako u jiného svědka se neztratí
    let file = wedding(
        &dir,
        "dalsi.ged",
        "2 _WITN Karel Svědek, rolník\n2 _WITN Emil Nový, rolník, Písek 3\n\
         2 _WITN Bedřich Horský (?), revírní myslivec, Písek 3",
    );
    load(&mut s, &file);
    let all = [
        old[0],
        old[1],
        "Emil Nový, rolník, Písek 3",
        "Bedřich Horský (?), revírní myslivec, Písek 3",
    ];
    assert_eq!(witnesses(&s), all.map(one));
    assert_nothing_new(&mut s, &file, true);
}

#[test]
fn joint_witnesses_stay_and_are_not_doubled() {
    let dir = Dir::new("svedci-spolu");
    let mut s = tree(&dir);
    // jeden text za všechny: Ancestry 1, nebo soubor načtený starší verzí
    let joint = "Emil Nový, rolník, Písek, Karel Svědek, rolník";
    let c = card(&s, "7");
    let (family, event) = (c.unions[0].family_id, c.unions[0].events[0].clone());
    let mut set = |value: &str| {
        let data = EventData {
            id: Some(event.id),
            kind: "marriage".into(),
            date: event.date.clone(),
            place: event.place.clone(),
            details: vec![atavia_core::card::EventDetail {
                kind: "witnesses".into(),
                value: value.into(),
                person: None,
            }],
            ..Default::default()
        };
        s.update_family(family, atavia_core::UnionKind::Married, &[data])
            .unwrap();
        witnesses(&s)
    };
    // jediný člověk je svědek, i když ho starší verze uložila jako svědky
    let single = "Bedřich Horský (?), revírní myslivec, Písek 3";
    assert_eq!(set(single), [("witness".into(), single.to_string())]);
    let kept = [("witnesses".to_string(), joint.to_string())];
    assert_eq!(set(joint), kept);

    let file = wedding(
        &dir,
        "znovu.ged",
        "2 _WITN Emil Nový, rolník, Písek\n2 _WITN Karel Svědek, rolník",
    );
    assert_nothing_new(&mut s, &file, true);

    // export a zpět: společný text zůstane společný
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = export(&s, version);
        let path = dir.write("export.ged", &text);
        let (back, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        assert_eq!(witnesses(&back), kept, "{version:?}");
        assert_nothing_new(&mut s, &path, true);
    }
}

#[test]
fn finer_date_and_place_are_marked() {
    let dir = Dir::new("presnejsi");
    let person = |birth: &str, place: &str| {
        format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 DATE {birth}\n2 PLAC {place}"
        )
    };
    let tree = dir.ged("puvodni.ged", &person("ABT 1754", "Lhota"));
    let mut s = gedcom::import_file(tree, &GedcomImportOptions::default())
        .unwrap()
        .0;
    let mut finer = |name: &str, birth: &str, place: &str| -> Vec<(String, bool)> {
        let file = dir.ged(name, &person(birth, place));
        let (conflicts, _) = load_with(&mut s, &file, true, false);
        conflicts.into_iter().map(|c| (c.label, c.finer)).collect()
    };
    let both = |date, place| {
        vec![
            ("Datum narození".to_string(), date),
            ("Místo narození".to_string(), place),
        ]
    };
    assert_eq!(
        finer("a.ged", "ABT 3 NOV 1754", "Lhota 22"),
        both(true, true)
    );
    assert_eq!(finer("b.ged", "3 NOV 1755", "Písek"), both(false, false));
}

/// Kolik fotek a souborů zůstane v rodokmenu, když se smaže pramen načteného zápisu.
fn media_without_record(s: &mut Store) -> usize {
    let c = card(s, "7");
    let record = event(&c, "birth")
        .citations
        .iter()
        .find(|c| c.page == "fol. 9")
        .unwrap();
    s.delete_source(record.source).unwrap();
    s.all_media().unwrap().len()
}

#[test]
fn image_loaded_only_for_a_record_leaves_with_it() {
    let dir = Dir::new("uklid");
    let scan = dir.write("snimek.png", png(40, 20));
    let photo = dir.write("foto.png", png(30, 30));
    let file = dir.ged(
        "zmeny.ged",
        &format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @s@\n3 PAGE fol. 9\n\
             3 OBJE\n4 FILE {scan}\n3 OBJE\n4 FILE {photo}\n1 OBJE\n2 FILE {photo}\n\
             0 @s@ SOUR\n1 TITL Matrika Tábor N 1840–1860",
            scan = scan.display(),
            photo = photo.display()
        ),
    );
    for links in [true, false] {
        // fotka osoby zůstane, snímek jen u zápisu ne; Zpět ho vrátí
        let mut s = tree(&dir);
        load_with(&mut s, &file, links, true);
        assert_eq!(s.all_media().unwrap().len(), 2);
        assert_eq!(s.discard_pending_uploads().unwrap(), 0);
        assert_eq!(media_without_record(&mut s), 1, "odkazy: {links}");
        s.undo().unwrap();
        assert_eq!(s.all_media().unwrap().len(), 2);

        // soubor, který v rodokmenu byl už před načtením, zůstane
        let mut s = tree(&dir);
        let own = atavia_core::media::NewMedia {
            path: scan.to_string_lossy().into_owned(),
            link: links,
            ..Default::default()
        };
        s.add_media(None, &[own]).unwrap();
        load_with(&mut s, &file, links, true);
        assert_eq!(s.all_media().unwrap().len(), 2);
        assert_eq!(media_without_record(&mut s), 2, "odkazy: {links}");
    }

    // totéž u nového rodokmenu z GEDCOM
    let mut s = gedcom::import_file(&file, &GedcomImportOptions::default())
        .unwrap()
        .0;
    assert_eq!(media_without_record(&mut s), 1);
}

/// Zrnitý obrázek jako fotka staré matriky: v PNG velký, v JPG malý.
fn big_png(seed: u32) -> Vec<u8> {
    let (w, h) = (1600, 1000);
    let mut noise = seed;
    let pixels: Vec<u8> = (0..w * h)
        .map(|_| {
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            190 + ((noise >> 16) % 8) as u8
        })
        .collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Grayscale);
    // bez komprese, aby velikost nezávisela na knihovně
    enc.set_compression(png::Compression::NoCompression);
    enc.write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    out
}

fn types(s: &Store) -> Vec<String> {
    s.all_media()
        .unwrap()
        .into_iter()
        .map(|m| m.file_type)
        .collect()
}

#[test]
fn big_images_from_gedcom_become_jpg() {
    let dir = Dir::new("zmenseni");
    let scan = dir.write("strana.png", big_png(1));
    let small = dir.write("maly.png", png(30, 30));
    let file = dir.ged(
        "zmeny.ged",
        &format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @s@\n3 PAGE fol. 9\n\
             3 OBJE\n4 FILE {scan}\n4 _CROP\n5 LEFT 160\n5 TOP 100\n5 WIDTH 800\n5 HEIGHT 500\n\
             1 OBJE\n2 FILE {small}\n0 @s@ SOUR\n1 TITL Matrika Tábor N 1840–1860",
            scan = scan.display(),
            small = small.display()
        ),
    );
    let merge = |s: &mut Store, path: &Path, links: bool| -> (usize, MergeReport) {
        let other = load_other(path, None, links).unwrap();
        let images = other.shrinkable(s).unwrap();
        other.shrink(&images).unwrap();
        let options = MatchOptions { same_ident: true };
        let proposal = s.merge_proposal(&other.store, options).unwrap();
        let pairs: MergePairs = proposal
            .persons
            .iter()
            .filter_map(|p| p.matched.map(|m| (p.id, m)))
            .collect();
        let report = s
            .merge_from(&other.store, &pairs, &MergeChoices::new(), "zmeny")
            .unwrap();
        (images.len(), report)
    };
    let mut s = tree(&dir);
    assert_eq!(merge(&mut s, &file, false).0, 1);
    let mut kinds = types(&s);
    kinds.sort();
    assert_eq!(kinds, ["jpg", "png"]);
    let frame = |s: &Store| {
        let c = card(s, "7");
        let cites = &event(&c, "birth").citations;
        let frame = &cites.iter().find(|c| c.page == "fol. 9").unwrap().frames[0];
        format!("{:?}", (frame.left, frame.top, frame.width, frame.height))
    };
    let kept = frame(&s);
    assert_eq!(kept, "(100000, 100000, 500000, 500000)");

    // podruhé se původní soubor pozná: nic se nepřidá, na nic se neptá
    let (asked, report) = merge(&mut s, &file, false);
    assert_eq!((asked, report.changed), (0, false), "{report:?}");
    assert_eq!(frame(&s), kept);
    assert_eq!(types(&s).len(), 2);

    // jen odkazy na disk se nepřevádějí
    let mut linked = tree(&dir);
    assert_eq!(merge(&mut linked, &file, true).0, 0);
    assert_eq!(types(&linked), ["png", "png"]);

    // nový rodokmen z GEDCOM
    let (new, _) = gedcom::import_file(&file, &GedcomImportOptions::default()).unwrap();
    let images = new.loaded_images().unwrap();
    assert_eq!(images.len(), 1);
    assert!(images[0].saving.after * 2 <= images[0].saving.before);
    new.shrink_loaded(&images).unwrap();
    assert_eq!(types(&new).iter().filter(|t| *t == "jpg").count(), 1);
    assert_eq!(frame(&new), kept);
    assert_eq!(new.history_list().done.len(), 0);
}

/// Velké JPG zmenšené až v rodokmenu se při dalším načtení téhož souboru GEDCOM pozná.
#[test]
fn shrunk_jpeg_is_recognized_in_gedcom() {
    let dir = Dir::new("zmenseni-jpg");
    let (w, h) = (1600, 1200);
    let mut noise = 5_u32;
    let pixels: Vec<u8> = (0..u32::from(w) * u32::from(h))
        .map(|_| {
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            150 + ((noise >> 16) % 64) as u8
        })
        .collect();
    let mut page = Vec::new();
    jpeg_encoder::Encoder::new(&mut page, 95)
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Luma)
        .unwrap();
    let scan = dir.write("strana.jpg", page);
    let file = dir.ged(
        "zmeny.ged",
        &format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 BIRT\n2 SOUR @s@\n3 PAGE fol. 9\n\
             3 OBJE\n4 FILE {}\n4 _CROP\n5 LEFT 160\n5 TOP 120\n5 WIDTH 800\n5 HEIGHT 600\n\
             0 @s@ SOUR\n1 TITL Matrika Tábor N 1840–1860",
            scan.display()
        ),
    );
    let mut s = tree(&dir);
    load_with(&mut s, &file, false, true);
    let ids: Vec<i64> = s.all_media().unwrap().iter().map(|m| m.id).collect();
    assert_eq!(ids.len(), 1);
    assert_eq!(s.shrink_media(&ids).unwrap(), 1);
    let (_, report) = load_with(&mut s, &file, false, true);
    assert!(!report.changed, "{report:?}");
    assert_eq!(s.all_media().unwrap().len(), 1);
}

/// Koho navrhne spojit: ID v souboru → ID v rodokmenu, a co u něj nesouhlasí.
fn proposed(tree: &str, file: &str) -> Vec<(String, String, String)> {
    let dir = Dir::new(&format!("shoda-{}", file.len() * 31 + tree.len()));
    let mut s = Store::in_memory().unwrap();
    load(&mut s, &dir.ged("strom.ged", tree));
    let other = load_other(&dir.ged("soubor.ged", file), None, true).unwrap();
    let options = MatchOptions {
        same_ident: other.ids_match(&s).unwrap(),
    };
    let proposal = s.merge_proposal(&other.store, options).unwrap();
    let ident = |id: i64| {
        let people = s.person_summaries().unwrap();
        people.iter().find(|p| p.id == id).unwrap().ident.clone()
    };
    let mut out: Vec<_> = proposal
        .persons
        .into_iter()
        .filter_map(|p| Some((p.ident, ident(p.matched?), p.doubt)))
        .collect();
    out.sort();
    out
}

/// Dcera s rodiči: (ID, jméno, další řádky jmen, narození, otec, matka).
fn daughter(id: &str, names: &str, birth: &str, father: &str, mother: &str) -> String {
    let parent = |tag: &str, name: &str, sex: &str| match name {
        "" => (String::new(), String::new()),
        name => (
            format!("0 @{id}{tag}@ INDI\n1 REFN {id}{tag}\n1 NAME {name}\n1 SEX {sex}\n"),
            format!("1 {tag} @{id}{tag}@\n"),
        ),
    };
    let (f, husb) = parent("HUSB", father, "M");
    let (m, wife) = parent("WIFE", mother, "F");
    let family = match (father, mother) {
        ("", "") => String::new(),
        _ => format!("0 @{id}FAM@ FAM\n{husb}{wife}1 CHIL @{id}@\n"),
    };
    format!(
        "0 @{id}@ INDI\n1 REFN {id}\n1 NAME {names}\n1 SEX F\n1 BIRT\n2 DATE {birth}\n{f}{m}{family}"
    )
}

fn matched(tree: &str, file: &str, id: &str) -> bool {
    proposed(tree, file).iter().any(|(o, _, _)| o == id)
}

/// Provdaná žena a jiná, která se s týmž příjmením narodila ve stejném roce.
#[test]
fn married_surname_is_not_a_birth_surname() {
    let tree = daughter(
        "1",
        "Klára /Vrbová/\n1 NAME Klára /Smrková/\n2 TYPE married",
        "2 OCT 1856",
        "Jan /Vrba/",
        "Kristina /Habrová/",
    );
    let other = |birth, father, mother| daughter("g1", "Klára /Smrková/", birth, father, mother);
    let (father, mother) = ("Antonín /Smrk/", "Anna /Lípová/");
    assert!(!matched(&tree, &other("25 NOV 1856", father, mother), "g1"));
    // stačí kterýkoli z těch údajů: rodiče, rodné příjmení podle otce, celé datum
    assert!(!matched(&tree, &other("1856", father, mother), "g1"));
    assert!(!matched(&tree, &other("1856", father, ""), "g1"));
    assert!(!matched(&tree, &other("25 NOV 1856", "", ""), "g1"));
    // zapsaná příjmením po sňatku, jinak nic neodporuje
    assert!(matched(&tree, &other("1856", "", ""), "g1"));
    assert!(matched(&tree, &other("2 OCT 1856", "", ""), "g1"));
}

/// Překlepy, cizí tvary jmen, opravené datum a chybějící údaje shodu neruší.
#[test]
fn small_differences_do_not_part_the_same_person() {
    let tree = daughter(
        "1",
        "Klára /Vrbová/",
        "2 OCT 1856",
        "Jan /Vrba/",
        "Kristina /Habrová/",
    );
    let same = |birth, father, mother| {
        matched(
            &tree,
            &daughter("g1", "Klára /Vrbová/", birth, father, mother),
            "g1",
        )
    };
    assert!(same("12 OCT 1856", "Johann /Wrba/", "Christina /Habrowa/"));
    assert!(same("20 NOV 1856", "Jan /Vrba/", "Kristýna /Habrová/"));
    assert!(same("5 OCT 1856", "", ""), "křest místo narození");
    assert!(same("2 OCT 1856", "Josef /Vrba/", "Marie /Habrová/"));
    assert!(same("1856", "Jan /Vrba/", "Marie /Dubová/"));
    assert!(same("1856", "", "Kristina /Vrbová/"));
    // sestřenice téhož jména a další dítě po smrti prvního
    assert!(!same("1856", "Josef /Vrba/", "Marie /Dubová/"));
    assert!(!same("1 DEC 1857", "Jan /Vrba/", "Kristina /Habrová/"));
}

/// Stejné ID spojí i osoby s jinými údaji, protože je soubor může opravovat, ale upozorní.
#[test]
fn same_number_with_other_parents_warns() {
    let tree = daughter(
        "1",
        "Klára /Vrbová/",
        "2 OCT 1856",
        "Jan /Vrba/",
        "Kristina /Habrová/",
    );
    let file = |birth, father, mother| {
        daughter("1", "Klára /Vrbová/", birth, father, mother)
            .replace("1HUSB\n", "x1\n")
            .replace("1WIFE\n", "x2\n")
    };
    let doubt = |file: &str| {
        let found = proposed(&tree, file);
        found.into_iter().find(|p| p.0 == "1").unwrap().2
    };
    assert_eq!(doubt(&file("3 MAR 1857", "", "")), "");
    assert!(doubt(&file("3 MAR 1857", "Josef /Dub/", "Marie /Dubová/")).contains("jiní rodiče"));
}

/// Soubor, který zná ID osob rodokmenu, dal osobě nové ID: samotné jméno a rok pak nestačí.
#[test]
fn new_number_in_a_file_with_known_numbers_is_a_new_person() {
    let known = "0 @k@ INDI\n1 REFN 50\n1 NAME Petr /Buk/\n1 SEX M\n";
    let tree = format!(
        "{known}{}",
        daughter("1", "Klára /Vrbová/", "1856", "Jan /Vrba/", "")
    );
    let klara = |father| daughter("g1", "Klára /Vrbová/", "1856", father, "");
    assert!(matched(&tree, &klara(""), "g1"));
    assert!(!matched(&tree, &format!("{known}{}", klara("")), "g1"));
    assert!(matched(
        &tree,
        &format!("{known}{}", klara("Jan /Vrba/")),
        "g1"
    ));
}

/// ID dětí první rodiny Jana (7) v pořadí, jak jsou na kartě.
fn children(s: &Store) -> Vec<String> {
    let people = s.person_summaries().unwrap();
    card(s, "7").unions[0]
        .children
        .iter()
        .map(|c| people.iter().find(|p| p.id == c.id).unwrap().ident.clone())
        .collect()
}

#[test]
fn added_children_are_sorted_by_birth() {
    let dir = Dir::new("poradi-deti");
    let mut s = tree(&dir);
    let family = "0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n0 @m@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F";
    let child = |id: &str, name: &str, birth: &str| {
        let birth = if birth.is_empty() {
            String::new()
        } else {
            format!("\n1 BIRT\n2 DATE {birth}")
        };
        format!("\n0 @{id}@ INDI\n1 REFN {id}\n1 NAME {name} /Zkušební/\n1 SEX M{birth}")
    };
    let links = |ids: &[&str]| {
        let list: String = ids.iter().map(|i| format!("\n1 CHIL @{i}@")).collect();
        format!("\n0 @f@ FAM\n1 HUSB @o@\n1 WIFE @m@{list}")
    };
    let path = dir.ged(
        "deti.ged",
        &format!(
            "{family}{}{}{}{}{}",
            child("m1", "Cyril", "1899"),
            child("m2", "Bez", ""),
            child("m3", "Adam", "1 JAN 1860"),
            child("m4", "Data", ""),
            links(&["m1", "m2", "m3", "m4"])
        ),
    );
    load(&mut s, &path);
    let order = children(&s);
    assert_eq!(order, ["m3", "9", "m1", "m2", "m4"]);
    assert_nothing_new(&mut s, &path, true);
    assert_eq!(children(&s), order);

    // doplněné datum narození přesune dítě na jeho místo
    let path = dir.ged("datum.ged", child("m4", "Data", "1855").trim());
    load(&mut s, &path);
    assert_eq!(children(&s)[0], "m4");
    s.undo().unwrap();
    assert_eq!(children(&s), order);
}

/// Svatby Jana a Marie: datum a místo.
fn weddings(s: &Store) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = card(s, "7")
        .unions
        .iter()
        .flat_map(|u| &u.events)
        .filter(|e| e.kind == "marriage")
        .map(|e| (e.date.clone(), e.place.clone()))
        .collect();
    list.sort();
    list
}

#[test]
fn second_wedding_is_corrected_by_its_number() {
    let dir = Dir::new("dve-svatby");
    let couple = "0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n0 @m@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F\n";
    let first = "0 @f1@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1938\n2 PLAC Praha\n";
    let second = "0 @f2@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1942\n2 PLAC Písek\n";
    let path = dir.ged("dve.ged", &format!("{couple}{first}{second}"));
    let mut s = gedcom::import_file(&path, &GedcomImportOptions::default())
        .unwrap()
        .0;
    let text = export(&s, GedcomVersion::V551);
    let number = |date: &str| {
        let marr = text.split("1 MARR").find(|p| p.contains(date)).unwrap();
        uid(&format!("x{marr}"), "x")
    };
    let fix = |uid: &str, partner: &str| {
        format!("{couple}{partner}0 @f@ FAM\n1 HUSB @o@\n1 WIFE @w@\n1 MARR\n2 _UID {uid}\n2 PLAC Beroun\n")
            .replace("@w@", if partner.is_empty() { "@m@" } else { "@n@" })
    };

    // bez data rozhoduje číslo, ne první svatba v pořadí
    let path = dir.ged("oprava.ged", &fix(&number("2 DATE 1942"), ""));
    let (conflicts, _) = load_with(&mut s, &path, true, true);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].this_value, "Písek");
    let wedding = |date: &str, place: &str| (date.to_string(), place.to_string());
    assert_eq!(
        weddings(&s),
        [wedding("1938", "Praha"), wedding("1942", "Beroun")]
    );
    assert_nothing_new(&mut s, &path, true);

    // jiná svatba bez čísla v témže souboru opravovanou neobsadí
    let both = format!(
        "{couple}0 @f0@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 PLAC Praha\n0 @f@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 _UID {}\n2 PLAC Tábor\n",
        number("2 DATE 1942")
    );
    let path = dir.ged("obe.ged", &both);
    let (conflicts, _) = load_with(&mut s, &path, true, true);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(
        weddings(&s),
        [wedding("1938", "Praha"), wedding("1942", "Tábor")]
    );

    // číslo opsané k jinému páru svatbu nezmění
    let other = "0 @n@ INDI\n1 REFN n1\n1 NAME Eva /Jiná/\n1 SEX F\n";
    let path = dir.ged("jiny-par.ged", &fix(&number("2 DATE 1942"), other));
    let (conflicts, report) = load_with(&mut s, &path, true, true);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(report.added_families, 1);

    // svatba se souborem nemaže
    let path = dir.ged(
        "smazat.ged",
        &format!("0 _REMOVE\n1 _UID {}", number("2 DATE 1942")),
    );
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn place_note_travels_in_gedcom() {
    let dir = Dir::new("poznamka-mista");
    let mut s = tree(&dir);
    let note = |s: &Store, name: &str| {
        let places = s.places_overview().unwrap();
        let p = places.iter().find(|p| p.data.name == name).unwrap();
        p.data.note.clone()
    };
    let file = |name: &str, text: &str| {
        dir.ged(
            name,
            &format!("0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n1 BIRT\n2 PLAC Tábor\n3 NOTE {text}"),
        )
    };
    // místo bez poznámky ji dostane bez ptaní
    let first = file("a.ged", "Dříve Hradiště\n4 CONT u Lužnice");
    let (conflicts, _) = load_with(&mut s, &first, true, true);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(note(&s, "Tábor"), "Dříve Hradiště\nu Lužnice");
    assert_nothing_new(&mut s, &first, true);

    // export ji zapíše a zpětné načtení nic nezmění
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = export(&s, version);
        assert!(text.contains("3 NOTE Dříve Hradiště\r\n4 CONT u Lužnice"));
        let path = dir.write("zpet.ged", &text);
        assert_nothing_new(&mut s, &path, true);
        let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        assert_eq!(note(&copy, "Tábor"), "Dříve Hradiště\nu Lužnice");
    }

    // jiné znění: uživatel vybírá jako u ostatních poznámek
    let second = file("b.ged", "Město na jihu");
    for (choice, expected) in [
        (NoteChoice::Keep, "Dříve Hradiště\nu Lužnice"),
        (NoteChoice::Replace(0), "Město na jihu"),
        (NoteChoice::Both, "Dříve Hradiště\nu Lužnice\nMěsto na jihu"),
    ] {
        let (conflicts, report) = load_with(&mut s, &second, true, MergeChoice::Note(choice));
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert_eq!(conflicts[0].subject, "Tábor");
        assert_eq!(conflicts[0].notes, ["Dříve Hradiště\nu Lužnice"]);
        assert_eq!(note(&s, "Tábor"), expected);
        if report.changed {
            s.undo().unwrap();
        }
    }
}

/// Anna (9) s oběma rodiči a řádky pod `FAMC`; `father` je celý záznam otce.
fn parents_file(dir: &Dir, name: &str, father: &str, mark: &str) -> PathBuf {
    dir.ged(
        name,
        &format!(
            "0 @A@ INDI\n{father}\n1 SEX M\n0 @B@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F\n\
             0 @C@ INDI\n1 REFN 9\n1 NAME Anna /Zkušební/\n1 SEX F\n1 FAMC @F@\n{mark}\n\
             0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 CHIL @C@"
        ),
    )
}

#[test]
fn verified_parent_loses_the_mark() {
    let dir = Dir::new("overeny-rodic");
    let jan = "1 REFN 7\n1 NAME Jan /Zkušební/";
    let both = |s: &mut Store| {
        for parent in ["7", "8"] {
            s.set_parent_unverified(id(s, "9"), id(s, parent), true)
                .unwrap();
        }
    };
    let marked = |s: &Store| {
        let ged = export(s, GedcomVersion::V551);
        assert_eq!(ged.contains("STAT challenged"), ged.contains("_UNVERIFIED"));
        assert!(!ged.contains("_VERIFIED "));
        ged.lines()
            .find_map(|l| l.strip_prefix("2 _UNVERIFIED "))
            .unwrap_or("")
            .to_string()
    };
    for (mark, asked, left) in [
        ("2 _VERIFIED HUSB", 1, "WIFE"),
        ("2 _VERIFIED WIFE", 1, "HUSB"),
        ("2 _VERIFIED BOTH", 2, ""),
        // řádky opsané z exportu nevadí
        (
            "2 _UNVERIFIED BOTH\n2 STAT challenged\n2 _VERIFIED HUSB",
            1,
            "WIFE",
        ),
        ("2 PEDI birth", 0, "BOTH"),
    ] {
        let mut s = tree(&dir);
        both(&mut s);
        let file = parents_file(&dir, "a.ged", jan, mark);
        // nesouhlas nic nezmění
        let (conflicts, report) = load_with(&mut s, &file, true, false);
        assert_eq!(conflicts.len(), asked, "{mark}: {conflicts:?}");
        assert!(!report.changed);
        assert_eq!(marked(&s), "BOTH");

        let (conflicts, report) = load(&mut s, &file);
        assert!(conflicts.iter().all(|c| c.verifies == Some(vec![])));
        assert_eq!(report.changed, asked > 0);
        assert_eq!(marked(&s), left, "{mark}");
        assert_nothing_new(&mut s, &file, true);
        if asked > 0 {
            s.undo().unwrap();
            assert_eq!(marked(&s), "BOTH");
        }
    }

    // jiný otec v souboru: značky dosavadního se to netýká
    let mut s = tree(&dir);
    both(&mut s);
    let petr = "1 REFN 10\n1 NAME Petr /Kmotr/";
    let file = parents_file(&dir, "b.ged", petr, "2 _VERIFIED HUSB");
    let (conflicts, _) = load_with(&mut s, &file, true, false);
    assert!(
        conflicts.iter().all(|c| c.verifies.is_none()),
        "{conflicts:?}"
    );
    assert_eq!(marked(&s), "BOTH");
}

#[test]
fn verified_parent_is_named_in_the_question() {
    let dir = Dir::new("overeny-popis");
    let mut s = tree(&dir);
    s.set_parent_unverified(id(&s, "9"), id(&s, "7"), true)
        .unwrap();
    let jan = "1 REFN 7\n1 NAME Jan /Zkušební/";
    let file = parents_file(&dir, "a.ged", jan, "2 _VERIFIED HUSB");
    let (conflicts, _) = load(&mut s, &file);
    assert_eq!(conflicts[0].label, "Zrušit „k ověření“: otec Jan Zkušební");
    assert_eq!(conflicts[0].subject, "Anna Zkušební");
}

/// Rodokmen, ve kterém čeká na ověření Janovo narození a obě povolání a svatba.
fn unverified_events(dir: &Dir) -> Store {
    let mark = "2 _UNVERIFIED Y\n2 NOTE K ověření: proč\n3 _UNVERIFIED Y";
    let text = TREE
        .replace("2 PLAC Tábor\n", &format!("2 PLAC Tábor\n{mark}\n"))
        .replace(
            "1 OCCU kovář\n2 DATE 1880\n",
            &format!("1 OCCU kovář\n2 DATE 1880\n{mark}\n1 OCCU mlynář\n{mark}\n"),
        )
        .replace("2 PLAC Písek\n", &format!("2 PLAC Písek\n{mark}\n"));
    gedcom::import_file(
        dir.ged("neoverene.ged", &text),
        &GedcomImportOptions::default(),
    )
    .unwrap()
    .0
}

/// Události, které čekají na ověření: druh a co ověřit.
fn waiting(s: &Store) -> Vec<String> {
    let jan = card(s, "7");
    let own = jan.events.iter();
    own.chain(jan.unions.iter().flat_map(|u| &u.events))
        .filter(|e| e.unverified)
        .map(|e| format!("{} {} {}", e.kind, e.description, e.verify_note))
        .collect()
}

#[test]
fn verified_event_loses_the_mark_and_its_note() {
    let dir = Dir::new("overena-udalost");
    let s = unverified_events(&dir);
    let all = waiting(&s);
    assert_eq!(all.len(), 4, "{all:?}");
    let ged = export(&s, GedcomVersion::V551);
    let miller = uid(&ged, "1 OCCU mlynář");
    let wedding = uid(&ged, "1 MARR");

    let cases = [
        ("1 BIRT\n2 _VERIFIED Y".to_string(), "birth"),
        (
            "1 BIRT\n2 DATE 12 MAR 1850\n2 PLAC Tábor\n2 _VERIFIED Y".into(),
            "birth",
        ),
        (
            format!("1 OCCU mlynář\n2 _UID {miller}\n2 _VERIFIED Y"),
            "occupation mlynář",
        ),
        (
            format!("1 OCCU\n2 _UID {miller}\n2 _VERIFIED Y"),
            "occupation mlynář",
        ),
        (
            "1 OCCU kovář\n2 DATE 1880\n2 _VERIFIED Y".into(),
            "occupation kovář",
        ),
    ];
    for (lines, gone) in cases {
        let mut s = unverified_events_of(&s, &dir);
        let file = note_file(&dir, "a.ged", &lines);
        let (conflicts, report) = load_with(&mut s, &file, true, false);
        assert_eq!(conflicts.len(), 1, "{lines}: {conflicts:?}");
        assert_eq!(conflicts[0].this_value, "K ověření: proč");
        assert!(!report.changed);
        load(&mut s, &file);
        let left: Vec<_> = all
            .iter()
            .filter(|e| !e.starts_with(gone))
            .cloned()
            .collect();
        assert_eq!(waiting(&s), left, "{lines}");
        assert!(left.len() == 3);
        assert_nothing_new(&mut s, &file, true);
    }

    let mut s = unverified_events_of(&s, &dir);
    let file = dir.ged(
        "svatba.ged",
        &format!(
            "0 @A@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n\
             0 @B@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F\n\
             0 @F@ FAM\n1 HUSB @A@\n1 WIFE @B@\n1 MARR\n2 _UID {wedding}\n2 _VERIFIED Y"
        ),
    );
    load(&mut s, &file);
    assert!(waiting(&s).iter().all(|e| !e.starts_with("marriage")));
    assert_eq!(waiting(&s).len(), 3);
}

/// Kopie rodokmenu se stejnými čísly událostí.
fn unverified_events_of(s: &Store, dir: &Dir) -> Store {
    let path = dir.0.join("kopie.atavia");
    let _ = std::fs::remove_file(&path);
    s.save_as(&path).unwrap();
    Store::open(&path).unwrap()
}

#[test]
fn verified_mark_belongs_to_the_values_of_the_file() {
    let dir = Dir::new("overene-hodnoty");
    let file = note_file(
        &dir,
        "a.ged",
        "1 BIRT\n2 DATE 13 MAR 1850\n2 PLAC Písek\n2 _VERIFIED Y",
    );
    let mut s = unverified_events(&dir);
    let (conflicts, _) = load(&mut s, &file);
    let mark = conflicts.iter().find(|c| c.verifies.is_some()).unwrap();
    // okno podle nich pozná, že s původní hodnotou má zůstat i značka
    let values: Vec<_> = conflicts
        .iter()
        .filter(|c| c.verifies.is_none())
        .map(|c| c.key.clone())
        .collect();
    assert_eq!(values.len(), 2);
    assert_eq!(mark.verifies.as_ref(), Some(&values));
    let jan = card(&s, "7");
    assert!(!event(&jan, "birth").unverified);
    assert_eq!(event(&jan, "birth").place, "Písek");
}

#[test]
fn verified_mark_alone_adds_no_event() {
    let dir = Dir::new("overene-nic");
    let mut s = tree(&dir);
    // křest ani bydliště Jan nemá, narození už na ověření nečeká
    let file = note_file(
        &dir,
        "a.ged",
        "1 BIRT\n2 _VERIFIED Y\n1 CHR\n2 _VERIFIED Y\n1 RESI\n2 _UID nic\n2 _VERIFIED Y",
    );
    assert_nothing_new(&mut s, &file, true);
}

/// Svazky osoby: křestní jméno partnera, datum svatby, křestní jména dětí.
fn unions(s: &Store, ident: &str) -> Vec<(String, String, Vec<String>)> {
    let mut list: Vec<_> = card(s, ident)
        .unions
        .iter()
        .map(|u| {
            let partner = u
                .partner
                .as_ref()
                .map(|p| p.given.clone())
                .unwrap_or_default();
            let wedding = u.events.iter().find(|e| e.kind == "marriage");
            (
                partner,
                wedding.map(|e| e.date.clone()).unwrap_or_default(),
                u.children.iter().map(|c| c.given.clone()).collect(),
            )
        })
        .collect();
    list.sort();
    list
}

fn union(partner: &str, wedding: &str, children: &[&str]) -> (String, String, Vec<String>) {
    let children = children.iter().map(|c| c.to_string()).collect();
    (partner.into(), wedding.into(), children)
}

const WIDOWER: &str = "0 @v@ INDI\n1 REFN 40\n1 NAME Vít /Vdovec/\n1 SEX M
0 @d@ INDI\n1 REFN 41\n1 NAME Dora /Vdovcová/\n1 SEX F
0 @f@ FAM\n1 HUSB @v@\n1 CHIL @d@";

#[test]
fn two_new_wives_do_not_share_one_union() {
    let people = "0 @v@ INDI\n1 REFN 40\n1 NAME Vít /Vdovec/\n1 SEX M
0 @d@ INDI\n1 REFN 41\n1 NAME Dora /Vdovcová/\n1 SEX F
0 @a@ INDI\n1 REFN 42\n1 NAME Alena /První/\n1 SEX F
0 @b@ INDI\n1 REFN 43\n1 NAME Běta /Druhá/\n1 SEX F\n";
    let first = "0 @f1@ FAM\n1 HUSB @v@\n1 WIFE @a@\n1 MARR\n2 DATE 1777\n";
    let second = "0 @f2@ FAM\n1 HUSB @v@\n1 WIFE @b@\n1 CHIL @d@\n1 MARR\n2 DATE 1796\n";
    // na pořadí svateb v souboru nezáleží
    for (name, families) in [
        ("poradi-a", format!("{first}{second}")),
        ("poradi-b", format!("{second}{first}")),
    ] {
        let dir = Dir::new(name);
        let base = dir.ged("vdovec.ged", WIDOWER);
        let mut s = gedcom::import_file(base, &GedcomImportOptions::default())
            .unwrap()
            .0;
        let path = dir.ged("svatby.ged", &format!("{people}{families}"));
        let (conflicts, report) = load(&mut s, &path);
        assert_eq!(conflicts.len(), 1, "jen druh svazku: {conflicts:?}");
        assert_eq!((report.merged_families, report.added_families), (1, 1));
        assert_eq!(
            unions(&s, "40"),
            [
                union("Alena", "1777", &[]),
                union("Běta", "1796", &["Dora"])
            ]
        );
        assert_nothing_new(&mut s, &path, true);
    }
}

#[test]
fn new_wife_is_not_mother_of_children_the_file_leaves_out() {
    let dir = Dir::new("macecha");
    let base = dir.ged("vdovec.ged", WIDOWER);
    let mut s = gedcom::import_file(base, &GedcomImportOptions::default())
        .unwrap()
        .0;
    let path = dir.ged(
        "svatba.ged",
        "0 @v@ INDI\n1 REFN 40\n1 NAME Vít /Vdovec/\n1 SEX M
0 @a@ INDI\n1 REFN 42\n1 NAME Alena /První/\n1 SEX F
0 @f1@ FAM\n1 HUSB @v@\n1 WIFE @a@\n1 MARR\n2 DATE 1777",
    );
    load(&mut s, &path);
    assert_eq!(
        unions(&s, "40"),
        [union("", "", &["Dora"]), union("Alena", "1777", &[])]
    );
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn other_wife_does_not_disappear_in_a_full_union() {
    let dir = Dir::new("jina-matka");
    let mut s = tree(&dir);
    // Anna má v rodokmenu matku Marii, soubor uvádí jinou a k ní dalšího syna
    let path = dir.ged(
        "jina.ged",
        "0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M
0 @e@ INDI\n1 REFN 50\n1 NAME Eva /Jiná/\n1 SEX F
0 @c@ INDI\n1 REFN 9\n1 NAME Anna /Zkušební/\n1 SEX F
0 @n@ INDI\n1 REFN 51\n1 NAME Ota /Zkušební/\n1 SEX M
0 @f@ FAM\n1 HUSB @o@\n1 WIFE @e@\n1 CHIL @c@\n1 CHIL @n@\n1 MARR\n2 DATE 1890",
    );
    let (conflicts, _) = load_with(&mut s, &path, true, false);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].label, "Rodiče");
    assert_eq!(
        unions(&s, "7"),
        [
            union("Eva", "1890", &["Ota"]),
            union("Marie", "4.2.1878", &["Anna"])
        ]
    );
}

#[test]
fn second_wedding_of_the_same_couple_is_added() {
    let dir = Dir::new("znovu-svatba");
    let mut s = tree(&dir);
    let path = dir.ged(
        "znovu.ged",
        "0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M
0 @m@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F
0 @f1@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1890
0 @f2@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 4 FEB 1878",
    );
    let (conflicts, report) = load(&mut s, &path);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!((report.merged_families, report.added_families), (1, 1));
    assert_eq!(
        unions(&s, "7"),
        [
            union("Marie", "1890", &[]),
            union("Marie", "4.2.1878", &["Anna"])
        ]
    );
    assert_nothing_new(&mut s, &path, true);
}

#[test]
fn more_values_for_one_detail_are_separate_questions() {
    let dir = Dir::new("vic-hodnot");
    let mut s = tree(&dir);
    let job = |note: &str| {
        format!("1 OCCU kovář\n2 DATE 1880\n2 SOUR @s@\n3 PAGE fol. 2\n3 NOTE {note}\n")
    };
    let file = |lines: &str| {
        format!(
            "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n{lines}0 @s@ SOUR\n1 TITL Sčítání 1880"
        )
    };
    let path = dir.ged("zapis.ged", &file(&job("Původní")));
    load(&mut s, &path);

    // dvě vyznání, dvakrát totéž povolání s jiným přepisem a dvakrát totéž odpojení
    let unlink =
        "0 _REMOVE\n1 _PERSON 8\n2 NAME Marie /Zkušební/\n1 _FROM 9\n2 NAME Anna /Zkušební/";
    let lines = format!(
        "1 RELI evangelické\n1 RELI bez vyznání\n{}{}",
        job("Druhý"),
        job("Třetí")
    );
    let path = dir.ged("vic.ged", &format!("{}\n{unlink}\n{unlink}", file(&lines)));
    let (conflicts, report) = load_with(&mut s, &path, true, false);
    let values: Vec<&str> = conflicts.iter().map(|c| c.other_value.as_str()).collect();
    assert_eq!(
        values,
        ["odpojit", "evangelické", "bez vyznání", "Druhý", "Třetí"]
    );
    assert!(!report.changed);

    // každá hodnota má vlastní volbu: platí ta, kterou uživatel vybral
    let other = load_other(&path, None, true).unwrap();
    let pairs: MergePairs = s
        .merge_proposal(&other.store, MatchOptions { same_ident: true })
        .unwrap()
        .persons
        .iter()
        .filter_map(|p| p.matched.map(|m| (p.id, m)))
        .collect();
    let choices: MergeChoices = s
        .merge_conflicts(&other.store, &pairs)
        .unwrap()
        .iter()
        .map(|c| {
            let take = ["bez vyznání", "Třetí"].contains(&c.other_value.as_str());
            (c.key.clone(), take.into())
        })
        .collect();
    s.merge_from(&other.store, &pairs, &choices, "zmeny")
        .unwrap();
    let text = export(&s, GedcomVersion::V551);
    assert!(text.contains("1 RELI bez vyznání"), "{text}");
    assert!(text.contains("Třetí") && !text.contains("Druhý"), "{text}");
}

#[test]
fn merged_spouse_keeps_both_weddings() {
    // Jan si Marii vzal dvakrát; druhá podoba Marie zná jen pozdější svatbu
    let dir = Dir::new("duplicita-svatby");
    let base = dir.ged(
        "dvakrat.ged",
        "0 @o@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M
0 @m@ INDI\n1 REFN 8\n1 NAME Marie /Zkušební/\n1 SEX F
0 @n@ INDI\n1 REFN 9\n1 NAME Maria /Zkušební/\n1 SEX F
0 @c@ INDI\n1 REFN 10\n1 NAME Ota /Zkušební/\n1 SEX M
0 @f1@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1870
0 @f2@ FAM\n1 HUSB @o@\n1 WIFE @m@\n1 MARR\n2 DATE 1878
0 @f3@ FAM\n1 HUSB @o@\n1 WIFE @n@\n1 CHIL @c@\n1 MARR\n2 DATE 1878",
    );
    let mut s = gedcom::import_file(base, &GedcomImportOptions::default())
        .unwrap()
        .0;
    let (keep, remove) = (id(&s, "8"), id(&s, "9"));
    let preview = s.person_merge_preview(keep, remove).unwrap();
    assert!(
        preview.conflicts.iter().all(|c| c.other_value != "1878"),
        "{:?}",
        preview.conflicts
    );
    s.merge_persons(keep, remove, &Default::default()).unwrap();
    assert_eq!(
        unions(&s, "7"),
        [
            union("Marie", "1870", &[]),
            union("Marie", "1878", &["Ota"])
        ]
    );
}

#[test]
fn repeated_event_is_confirmed_once() {
    let dir = Dir::new("potvrzeni-dvakrat");
    let mut s = tree(&dir);
    let job = "1 OCCU krejčí\n2 DATE 1885\n";
    let person = "0 @a@ INDI\n1 REFN 7\n1 NAME Jan /Zkušební/\n1 SEX M\n";
    let path = dir.ged("neovereno.ged", &format!("{person}{job}2 _UNVERIFIED Y"));
    load(&mut s, &path);
    // tatáž událost je v souboru dvakrát, zrušení „k ověření“ se nabídne jednou
    let path = dir.ged(
        "overeno.ged",
        &format!("{person}{job}2 _VERIFIED Y\n{job}2 _VERIFIED Y"),
    );
    let (conflicts, _) = load(&mut s, &path);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert!(conflicts[0].verifies.is_some());
    assert_nothing_new(&mut s, &path, true);
}
