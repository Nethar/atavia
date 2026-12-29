//! Export webu na vymyšlené rodině: stránky, odkazy a ochrana soukromí.

use atavia_core::web::site::{Field, FieldRule, Hide, Profile};
use atavia_core::web::{SiteOptions, generate, home_preview, summary};
use atavia_core::{
    AttributeData, ChildRelation, EventData, Name, NameKind, PersonData, PersonId, Relative,
    RelativeSource, Sex, Store,
};

fn person(
    given: &str,
    surname: &str,
    sex: Sex,
    living: bool,
    events: Vec<EventData>,
) -> PersonData {
    PersonData {
        sex: Some(sex),
        living,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn event(kind: &str, date: &str, place: &str) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        place: place.into(),
        ..Default::default()
    }
}

struct Family {
    store: Store,
    grandpa: PersonId,
    living: PersonId,
}

fn family() -> Family {
    let mut s = Store::in_memory().unwrap();
    let grandpa = s
        .create_person(&person(
            "Václav",
            "Vzorový",
            Sex::Male,
            false,
            vec![
                event("birth", "12.3.1880", "Chrudim"),
                event("death", "1.2.1950", "Pardubice"),
                event("occupation", "", "Chrudim"),
            ],
        ))
        .unwrap();
    s.add_relative(
        grandpa,
        Relative::Partner,
        &RelativeSource::New(person(
            "Anna",
            "Vzorová",
            Sex::Female,
            false,
            vec![event("birth", "1885", "Hlinsko")],
        )),
    )
    .unwrap();
    let card = s.person_card(grandpa).unwrap().unwrap();
    let fam = card.unions[0].family_id;
    let father = s
        .add_relative(
            grandpa,
            Relative::Child { family: Some(fam) },
            &RelativeSource::New(person(
                "Karel",
                "Vzorový",
                Sex::Male,
                false,
                vec![event("birth", "5.6.1910", "Chrudim")],
            )),
        )
        .unwrap();
    let mut living = person(
        "Žofie",
        "Vzorová",
        Sex::Female,
        true,
        vec![event("birth", "24.12.1990", "Tajné Město")],
    );
    living.attributes = vec![AttributeData {
        kind: "email".into(),
        value: "zofie@example.invalid".into(),
    }];
    let living = s
        .add_relative(
            father,
            Relative::Child { family: None },
            &RelativeSource::New(living),
        )
        .unwrap();
    Family {
        store: s,
        grandpa,
        living,
    }
}

fn text(site: &atavia_core::web::Site, path: &str) -> String {
    let f = site
        .files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("chybí {path}"));
    String::from_utf8(f.data.clone()).unwrap()
}

fn all_text(site: &atavia_core::web::Site) -> String {
    site.files
        .iter()
        .filter(|f| !f.path.starts_with("media/"))
        .map(|f| String::from_utf8_lossy(&f.data).into_owned())
        .collect()
}

#[test]
fn site_pages_and_links() {
    let f = family();
    let options = SiteOptions {
        title: "Rod Vzorových".into(),
        intro: "Úvod <s> značkou".into(),
        main_person: Some(f.grandpa),
        ..Default::default()
    };
    let site = generate(&f.store, &options).unwrap();
    assert_eq!(site.people, 4);
    for path in [
        "index.html",
        "osoby.html",
        "rody.html",
        "tabulka.html",
        "strom.html",
        "mista.html",
        "statistika.html",
        "hledani.html",
        "assets/style.css",
        "assets/app.js",
        "assets/data.js",
    ] {
        assert!(site.files.iter().any(|x| x.path == path), "chybí {path}");
    }
    // žádné fotky → žádná galerie
    assert!(!site.files.iter().any(|x| x.path == "fotografie.html"));

    let index = text(&site, "index.html");
    assert!(index.contains("<title>Rod Vzorových</title>"));
    assert!(index.contains("Úvod &lt;s&gt; značkou"));
    assert!(index.contains(r#"href="rody.html""#));

    let grandpa = text(&site, &format!("osoba-{}.html", f.grandpa));
    assert!(grandpa.contains("Václav Vzorový"));
    assert!(grandpa.contains("12.3.1880"));
    assert!(grandpa.contains("zemřel ve věku 69 let"));
    assert!(grandpa.contains("mapy.com"));
    assert!(grandpa.contains("manželka"));
    assert!(grandpa.contains("Karel Vzorový"));

    // každý odkaz na stránku osoby vede na existující soubor
    let all = all_text(&site);
    for part in all.split("href=\"osoba-").skip(1) {
        let page = format!("osoba-{}", part.split('"').next().unwrap());
        assert!(site.files.iter().any(|x| x.path == page), "odkaz na {page}");
    }
    let places = text(&site, "mista.html");
    assert!(places.contains("Chrudim") && places.contains("Hlinsko"));
    assert!(text(&site, "assets/data.js").contains("\"Žofie Vzorová\""));
    let stats = text(&site, "statistika.html");
    assert!(stats.contains("Generací</dt><dd>3"));

    let sum = summary(&f.store, &options).unwrap();
    assert_eq!(sum.people, 4);
    assert_eq!(sum.living, 1);
    let html_pages = site
        .files
        .iter()
        .filter(|x| x.path.ends_with(".html"))
        .count();
    assert_eq!(sum.pages, html_pages);
}

#[test]
fn lists_by_birth_surname() {
    let mut f = family();
    let anna = f.store.person_card(f.grandpa).unwrap().unwrap().unions[0]
        .partner
        .clone()
        .unwrap();
    let mut data = person("Anna", "Vzorová", Sex::Female, false, vec![]);
    data.names.push(Name {
        surname: "Rodná".into(),
        kind: NameKind::Birth,
        ..Default::default()
    });
    f.store.update_person(anna.id, &data).unwrap();
    let list = |birth_surnames| {
        let options = SiteOptions {
            birth_surnames,
            ..Default::default()
        };
        text(&generate(&f.store, &options).unwrap(), "osoby.html")
    };
    assert!(!list(false).contains("<h3>Rodná</h3>"));
    let by_birth = list(true);
    assert!(by_birth.contains("<h3>Rodná</h3>"));
    assert!(by_birth.find("Rodná").unwrap() < by_birth.find("Vzorov").unwrap());
}

#[test]
fn privacy_hides_living_details() {
    let f = family();
    let mut options = SiteOptions {
        privacy: Profile::Public.privacy(),
        ..Default::default()
    };
    let site = generate(&f.store, &options).unwrap();
    let all = all_text(&site);
    assert!(all.contains("Žofie"), "jméno žijící osoby zůstává");
    assert!(
        !all.contains("24.12.1990"),
        "datum narození žijící osoby skryté"
    );
    assert!(
        !all.contains("Tajné Město"),
        "místo narození žijící osoby skryté"
    );
    assert!(!all.contains("example.invalid"), "kontakty skryté");
    assert!(all.contains("12.3.1880"), "údaje zemřelých zůstávají");

    // pravidlo „vždy“ skryje údaj i u zemřelých
    options.privacy.rules.retain(|r| r.field != Field::Birth);
    options.privacy.rules.push(FieldRule {
        field: Field::Birth,
        hide: Hide::Always,
    });
    let all = all_text(&generate(&f.store, &options).unwrap());
    assert!(!all.contains("12.3.1880"));
    assert!(all.contains("1.2.1950"));

    // žijící osoby vůbec nezveřejnit
    options.privacy.omit_living = true;
    let site = generate(&f.store, &options).unwrap();
    assert_eq!(site.people, 3);
    let all = all_text(&site);
    assert!(!all.contains("Žofie"));
    assert!(
        !site
            .files
            .iter()
            .any(|x| x.path == format!("osoba-{}.html", f.living))
    );
}

/// Odkazy zapsaného webu, které nevedou na žádný jeho soubor.
fn broken_links(dir: &std::path::Path) -> Vec<String> {
    let mut broken = Vec::new();
    for folder in ["", "osoba", "svazek", "medium"] {
        let Ok(entries) = std::fs::read_dir(dir.join(folder)) else {
            continue;
        };
        for page in entries.map(|e| e.unwrap().path()) {
            if page.extension().is_none_or(|e| e != "html") {
                continue;
            }
            let html = std::fs::read_to_string(&page).unwrap();
            for attr in [" href=\"", " src=\"", " action=\""] {
                for part in html.split(attr).skip(1) {
                    let link = part.split('"').next().unwrap();
                    let target = link.split(['#', '?']).next().unwrap();
                    if !target.is_empty()
                        && !target.contains(':')
                        && !page.parent().unwrap().join(target).is_file()
                    {
                        broken.push(format!("{}: {link}", page.display()));
                    }
                }
            }
        }
    }
    broken
}

#[test]
fn site_zip_and_folder() {
    let f = family();
    let site = generate(&f.store, &SiteOptions::default()).unwrap();
    let zip = site.to_zip("web").unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    assert!(archive.by_name("web/index.html").is_ok());
    let person = format!("web/osoba/{}.html", f.living);
    assert!(archive.by_name(&person).is_ok());

    let dir = std::env::temp_dir().join(format!("atavia-web-test-{}", std::process::id()));
    site.write_dir(&dir).unwrap();
    assert!(dir.join("assets/app.js").is_file());
    // osoby a svazky mají vlastní složky, v kořenu jsou jen hlavní stránky
    let person = dir.join(format!("osoba/{}.html", f.living));
    assert!(person.is_file() && dir.join("svazek").is_dir());
    let root: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!root.iter().any(|n| n.contains('-')), "{root:?}");
    assert_eq!(broken_links(&dir), Vec::<String>::new());
    // cizí soubory zůstanou, i když leží ve složkách webu
    let foreign = [
        "vlastni.html",
        "osoba-babicka.html",
        "osoba/997.html",
        "media/logo.png",
    ];
    std::fs::create_dir_all(dir.join("media")).unwrap();
    for name in foreign {
        std::fs::write(dir.join(name), "moje").unwrap();
    }
    site.write_dir(&dir).unwrap();
    assert!(person.is_file());
    for name in foreign {
        assert!(dir.join(name).exists(), "{name}");
    }
    if let Ok(out) = std::env::var("WEB_OUT") {
        site.write_dir(std::path::Path::new(&out)).unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Postup jen roste, projde všechny kroky a zrušené ukládání nechá složku, jak byla.
#[test]
fn saving_reports_progress_and_can_be_cancelled() {
    use atavia_core::web::generate_with;
    use atavia_core::web::site::{Progress, Protection, Step};
    use std::cell::RefCell;

    let f = family();
    let options = SiteOptions::default();
    let password = Protection {
        password: "modrá kočka letí".into(),
        salt: String::new(),
        public_name: String::new(),
    };
    let dir = std::env::temp_dir().join(format!("atavia-web-progress-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    generate(&f.store, &options)
        .unwrap()
        .write_dir(&dir)
        .unwrap();

    // stop = krok, na jehož začátku se uložení zruší
    let save = |stop: Option<Step>| {
        let seen = RefCell::new(Vec::new());
        let report = |step: Step, part: f64| {
            seen.borrow_mut().push((step, part));
            stop != Some(step)
        };
        let steps = [Step::Media, Step::Pages, Step::Encrypt, Step::Write];
        let progress = Progress::new(&steps, &report);
        let done = generate_with(&f.store, &options, &progress)
            .map_err(|e| e.to_string())
            .and_then(|s| {
                s.protected_with(&password, &progress)
                    .and_then(|s| s.write_dir_with(&dir, &progress))
                    .map_err(|e| e.to_string())
            });
        (done.is_ok(), seen.into_inner())
    };
    for stop in [Step::Media, Step::Pages, Step::Encrypt, Step::Write] {
        assert!(!save(Some(stop)).0, "{stop:?}");
        assert!(dir.join("osoby.html").is_file() && !dir.join("data").exists());
    }
    let (done, seen) = save(None);
    assert!(done && dir.join("data/0.js").is_file() && !dir.join("osoby.html").exists());
    assert!(seen.windows(2).all(|w| w[0].1 <= w[1].1));
    assert!(seen.iter().all(|(_, p)| (0.0..=1.0).contains(p)));
    let mut steps: Vec<Step> = seen.iter().map(|(s, _)| *s).collect();
    steps.dedup();
    assert_eq!(
        steps,
        [Step::Media, Step::Pages, Step::Encrypt, Step::Write]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Mapa míst: jen místa se souřadnicemi, která jsou na webu; skryté místo žijící
/// osoby se na mapu nedostane. Odkazy do map vedou na souřadnice.
#[test]
fn place_map_follows_privacy() {
    use atavia_core::places::PlaceData;
    let mut f = family();
    for (name, lat, lon) in [
        ("Chrudim", 49.951, 15.795),
        ("Pardubice", 50.038, 15.779),
        ("Tajné Město", 49.5, 15.5),
    ] {
        let id = f
            .store
            .places_overview()
            .unwrap()
            .into_iter()
            .find(|p| p.data.name == name)
            .unwrap()
            .id;
        f.store
            .update_place(
                id,
                &PlaceData {
                    name: name.into(),
                    lat: Some(lat),
                    lon: Some(lon),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let site = generate(&f.store, &SiteOptions::default()).unwrap();
    let page = text(&site, "mista.html");
    assert!(page.contains(r#"id="mapa""#));
    // stránky z disku: místo dlaždic vysvětlení
    assert!(page.contains(r#"data-file-note="Mapový podklad"#));
    assert!(page.contains(r#"["Chrudim",49.951,15.795,"#));
    assert!(page.contains("Tajné Město"));
    // odkaz do map podle souřadnic (výchozí Mapy.com)
    assert!(page.contains("showmap?center=15.79500,49.95100"));

    let options = SiteOptions {
        privacy: Profile::Public.privacy(),
        ..Default::default()
    };
    let page = text(&generate(&f.store, &options).unwrap(), "mista.html");
    assert!(page.contains(r#"["Pardubice","#));
    assert!(
        !page.contains("Tajné Město"),
        "skryté místo není ani na mapě"
    );

    // mapu jde vypnout
    let mut options = SiteOptions::default();
    options.sections.map = false;
    let page = text(&generate(&f.store, &options).unwrap(), "mista.html");
    assert!(!page.contains(r#"id="mapa""#));
}

#[test]
fn lineages_show_all_with_main_person_first() {
    let mut f = family();
    // druhý, menší rod bez vazby na první
    let other = f
        .store
        .create_person(&person("Josef", "Jiný", Sex::Male, false, vec![]))
        .unwrap();
    let son = f
        .store
        .add_relative(
            other,
            Relative::Child { family: None },
            &RelativeSource::New(person("Petr", "Jiný", Sex::Male, false, vec![])),
        )
        .unwrap();
    let rody = |main: Option<PersonId>| {
        let options = SiteOptions {
            main_person: main,
            ..Default::default()
        };
        text(&generate(&f.store, &options).unwrap(), "rody.html")
    };
    // bez hlavní osoby: větší rod první
    let page = rody(None);
    let (a, b) = (page.find("Václav Vzorový"), page.find("Josef Jiný"));
    assert!(a.is_some() && b.is_some() && a < b, "{page}");
    // hlavní osoba z menšího rodu: jsou tam oba rody, její první
    let page = rody(Some(son));
    let (a, b) = (page.find("Václav Vzorový"), page.find("Josef Jiný"));
    assert!(a.is_some() && b.is_some() && b < a, "{page}");
    assert!(page.contains("Karel Vzorový"), "{page}");
    // hlavní osoba z většího rodu (vnučka): ten zůstane první
    let page = rody(Some(f.living));
    let (a, b) = (page.find("Václav Vzorový"), page.find("Josef Jiný"));
    assert!(a.is_some() && b.is_some() && a < b, "{page}");
}

#[test]
fn places_page_letters_and_towns_only() {
    let mut s = Store::in_memory().unwrap();
    s.create_person(&person(
        "Antonín",
        "Místní",
        Sex::Male,
        false,
        vec![
            event("birth", "1880", "Bratrouchov, č. 41"),
            event("death", "1950", "Adamov"),
        ],
    ))
    .unwrap();
    s.create_person(&person(
        "Bohumil",
        "Místní",
        Sex::Male,
        false,
        vec![
            event("birth", "1882", "Bratrouchov, č. 71"),
            event("residence", "1900", "Bratrouchov, č. 71"),
            event("residence", "1920", "Bratrouchov, č. 13"),
            event("death", "1940", "Bratrouchov, č. 13"),
        ],
    ))
    .unwrap();

    // celé adresy: každá adresa svým oddílem, písmena s vlastními sloupci
    let page = text(
        &generate(&s, &SiteOptions::default()).unwrap(),
        "mista.html",
    );
    assert!(
        page.contains(r##"<nav class="letters"><a href="#m-A">A</a><a href="#m-B">B</a></nav>"##)
    );
    assert!(
        page.contains(r#"<h2 class="letter" id="m-B">B</h2><div class="columns letter-group">"#)
    );
    assert!(page.contains("<h3>Bratrouchov, č. 41"));
    assert!(page.contains("<h3>Bratrouchov, č. 71"));

    // jen obce: obě adresy pod jedním oddílem, u osob celá adresa
    let options = SiteOptions {
        places_towns: true,
        ..Default::default()
    };
    let page = text(&generate(&s, &options).unwrap(), "mista.html");
    assert_eq!(page.matches("<h3>Bratrouchov").count(), 1);
    // každá osoba u obce jednou, za ní výčet výskytů se zbytkem adresy
    assert_eq!(page.matches(">Bohumil Místní</a>").count(), 1, "{page}");
    assert!(page.contains("· narození č. 41"), "{page}");
    assert!(
        page.contains("· narození č. 71, bydliště č. 71 a č. 13, úmrtí č. 13"),
        "{page}"
    );
    assert!(page.contains("<h3>Adamov"));
}

#[test]
fn lineages_page_by_generations() {
    let mut s = Store::in_memory().unwrap();
    let me = s
        .create_person(&person(
            "Petr",
            "Generační",
            Sex::Male,
            false,
            vec![
                event("birth", "1950", "Brno"),
                event("death", "2020", "Praha"),
            ],
        ))
        .unwrap();
    let rel = |s: &mut Store, of: PersonId, r: Relative, given: &str| {
        s.add_relative(
            of,
            r,
            &RelativeSource::New(person(given, "Generační", Sex::Male, false, vec![])),
        )
        .unwrap()
    };
    let father = rel(&mut s, me, Relative::Parent, "Otakar");
    let grandpa = rel(&mut s, father, Relative::Parent, "Děda");
    let uncle = rel(&mut s, grandpa, Relative::Child { family: None }, "Strýc");
    rel(&mut s, uncle, Relative::Child { family: None }, "Bratranec");
    rel(&mut s, me, Relative::Child { family: None }, "Syn");
    let options = SiteOptions {
        main_person: Some(me),
        ..Default::default()
    };
    let page = text(&generate(&s, &options).unwrap(), "rody.html");
    assert!(page.contains(r#"data-view="generace""#));
    // od nejstarší generace po nejmladší, bratranec v generaci hlavní osoby
    let at = |t: &str| page.find(t).unwrap_or_else(|| panic!("{t} chybí: {page}"));
    let gens = &page[at(r#"id="generace""#)..];
    let pos = |t: &str| gens.find(t).unwrap_or_else(|| panic!("{t} chybí"));
    assert!(pos(r#"id="g-2""#) < pos(r#"id="g-1""#));
    assert!(pos(r#"id="g-1""#) < pos(r#"id="g-0""#));
    assert!(pos(r#"id="g-0""#) < pos(r#"id="g--1""#));
    assert!(gens.contains("3. generace") && gens.contains("1. generace potomků"));
    let first = &gens[pos(r#"id="g-0""#)..pos(r#"id="g--1""#)];
    assert!(first.contains("Bratranec") && first.contains("Petr"));
    // jméno s roky jednou, pod ním narození a úmrtí bez opakování roku
    assert!(first.contains("1950–2020"), "{first}");
    assert!(
        first.contains(
            r#"<span class="facts"><span>* 1950, Brno</span> <span>† 2020, Praha</span></span>"#
        ),
        "{first}"
    );
    assert_eq!(first.matches("1950").count(), 2, "{first}");
    assert!(gens[pos(r#"id="g-1""#)..pos(r#"id="g-0""#)].contains("Strýc"));
}

/// Hlavní osoba Eva, její rodiče a dál po přímce matky: babička a prababička.
/// Matka žije, ostatní předci ne. Eva má bratra Petra, matka sestru Olgu.
struct Line {
    store: Store,
    eva: PersonId,
    father: PersonId,
    mother: PersonId,
    grandma: PersonId,
    great: PersonId,
    brother: PersonId,
    aunt: PersonId,
}

fn line(eva_living: bool) -> Line {
    let mut s = Store::in_memory().unwrap();
    let birth = |year: &str| vec![event("birth", year, "Tajemnov")];
    let mut add = |given: &str, sex, living, year: &str| {
        s.create_person(&person(given, "Cestová", sex, living, birth(year)))
            .unwrap()
    };
    let eva = add("Eva", Sex::Female, eva_living, "1990");
    let brother = add("Petr", Sex::Male, false, "1992");
    let father = add("Adam", Sex::Male, false, "1960");
    let mother = add("Marie", Sex::Female, true, "1962");
    let aunt = add("Olga", Sex::Female, false, "1964");
    let grandma = add("Jana", Sex::Female, false, "1930");
    let great = add("Barbora", Sex::Female, false, "1900");
    s.add_relative(eva, Relative::Parent, &RelativeSource::Existing(father))
        .unwrap();
    s.add_relative(eva, Relative::Parent, &RelativeSource::Existing(mother))
        .unwrap();
    let family = s.person_card(eva).unwrap().unwrap().parents[0].family_id;
    s.add_relative(
        father,
        Relative::Child {
            family: Some(family),
        },
        &RelativeSource::Existing(brother),
    )
    .unwrap();
    s.add_relative(mother, Relative::Parent, &RelativeSource::Existing(grandma))
        .unwrap();
    s.add_relative(aunt, Relative::Parent, &RelativeSource::Existing(grandma))
        .unwrap();
    s.add_relative(grandma, Relative::Parent, &RelativeSource::Existing(great))
        .unwrap();
    Line {
        store: s,
        eva,
        father,
        mother,
        grandma,
        great,
        brother,
        aunt,
    }
}

/// Část stránky osoby se vztahem k hlavní osobě.
fn relation_of(site: &atavia_core::web::Site, id: PersonId) -> Option<String> {
    let page = text(site, &format!("osoba-{id}.html"));
    let start = page.find("home-relation")?;
    Some(page[start..].split("</section>").next()?.to_string())
}

#[test]
fn relation_to_main_person_has_whole_path() {
    let l = line(true);
    let options = SiteOptions {
        main_person: Some(l.eva),
        ..Default::default()
    };
    let site = generate(&l.store, &options).unwrap();
    let row = relation_of(&site, l.great).unwrap();
    assert!(row.contains("Vztah k hlavní osobě"));
    assert!(row.contains("prababička z matčiny strany"));
    let link = |id: PersonId, name: &str| {
        format!(r#"<a class="person f" href="osoba-{id}.html">{name} Cestová</a>"#)
    };
    let expected = [
        link(l.eva, "Eva") + r#" <span class="role">(hlavní osoba)</span>"#,
        link(l.mother, "Marie") + r#" <span class="role">(její matka)</span>"#,
        link(l.grandma, "Jana") + r#" <span class="role">(její matka)</span>"#,
        r#"<strong>Barbora Cestová</strong> <span class="role">(její matka)</span>"#.into(),
    ]
    .join(" — ");
    assert!(row.contains(&expected), "{row}");
    // hlavní osoba řádek nemá, bez hlavní osoby ho nemá nikdo
    assert!(relation_of(&site, l.eva).is_none());
    let site = generate(&l.store, &SiteOptions::default()).unwrap();
    assert!(!all_text(&site).contains("card home-relation"));
}

#[test]
fn relation_row_only_for_connected_people() {
    let mut l = line(true);
    let stranger = l
        .store
        .create_person(&person("Cizí", "Osoba", Sex::Male, false, vec![]))
        .unwrap();
    let options = SiteOptions {
        main_person: Some(l.eva),
        ..Default::default()
    };
    let site = generate(&l.store, &options).unwrap();
    assert!(relation_of(&site, stranger).is_none());
    assert!(relation_of(&site, l.father).unwrap().contains("otec"));
}

#[test]
fn relation_row_respects_privacy() {
    // žijící matka na webu je, ale její údaje jsou skryté: v řádku je jen jméno
    let l = line(false);
    let mut privacy = Profile::PublicStrict.privacy();
    let mut options = SiteOptions {
        main_person: Some(l.eva),
        privacy: privacy.clone(),
        ..Default::default()
    };
    let site = generate(&l.store, &options).unwrap();
    let row = relation_of(&site, l.great).unwrap();
    assert!(row.contains("Marie"));
    for year in ["1962", "1990", "1930", "Tajemnov"] {
        assert!(!row.contains(year), "{row}");
    }

    // žijící vynechaní: cesta přes matku se neukáže ani náznakem
    privacy.omit_living = true;
    options.privacy = privacy;
    let site = generate(&l.store, &options).unwrap();
    assert!(
        !site
            .files
            .iter()
            .any(|f| f.path.contains(&format!("osoba-{}.", l.mother)))
    );
    assert!(!all_text(&site).contains("Marie"));
    for id in [l.grandma, l.great, l.aunt] {
        assert!(relation_of(&site, id).is_none());
    }
    // cesta, která vede jen přes osoby na webu, zůstane; vlastní bratr není nevlastní
    let row = relation_of(&site, l.brother).unwrap();
    assert!(row.contains("<strong>bratr</strong>"), "{row}");
    assert!(row.contains("Adam"));

    // vynechaná je sama hlavní osoba: řádek nemá nikdo
    let l = line(true);
    options.main_person = Some(l.eva);
    let site = generate(&l.store, &options).unwrap();
    let all = all_text(&site);
    assert!(!all.contains("card home-relation"));
    assert!(!all.contains("Eva"));
}

#[test]
fn relation_through_adoptive_parent_is_named_so() {
    let mut l = line(true);
    let family = l.store.person_card(l.eva).unwrap().unwrap().parents[0].family_id;
    l.store
        .set_child_relation(l.eva, family, l.father, ChildRelation::Adopted)
        .unwrap();
    let options = SiteOptions {
        main_person: Some(l.eva),
        ..Default::default()
    };
    let site = generate(&l.store, &options).unwrap();
    let row = relation_of(&site, l.father).unwrap();
    assert!(row.contains("(její adoptivní otec)"), "{row}");
    assert!(!row.contains("<strong>otec</strong>"), "{row}");
}

/// Přidá dítě do prvního svazku osoby.
fn child(s: &mut Store, parent: PersonId, given: &str, surname: &str, sex: Sex) -> PersonId {
    let family = s.person_card(parent).unwrap().unwrap().unions[0].family_id;
    s.add_relative(
        parent,
        Relative::Child {
            family: Some(family),
        },
        &RelativeSource::New(person(given, surname, sex, false, vec![])),
    )
    .unwrap()
}

fn marry(s: &mut Store, a: PersonId, b: RelativeSource) -> PersonId {
    s.add_relative(a, Relative::Partner, &b).unwrap()
}

fn new_person(given: &str, surname: &str, sex: Sex) -> RelativeSource {
    RelativeSource::New(person(given, surname, sex, false, vec![]))
}

fn lineages(s: &Store, main: PersonId) -> String {
    let options = SiteOptions {
        main_person: Some(main),
        ..Default::default()
    };
    let page = text(&generate(s, &options).unwrap(), "rody.html");
    let end = page.find(r#"id="generace""#).unwrap();
    page[..end].to_string()
}

#[test]
fn lineages_repeat_married_daughters_branch_folded() {
    let mut s = Store::in_memory().unwrap();
    // rod Horů: Adam, syn Karel, vnuk Petr, pravnučka Iva
    let adam = s
        .create_person(&person("Adam", "Hora", Sex::Male, false, vec![]))
        .unwrap();
    marry(&mut s, adam, new_person("Běta", "Horová", Sex::Female));
    let karel = child(&mut s, adam, "Karel", "Hora", Sex::Male);
    // rod Lípů: Cyril a dcera Dana, provdaná za Karla
    let cyril = s
        .create_person(&person("Cyril", "Lípa", Sex::Male, false, vec![]))
        .unwrap();
    marry(&mut s, cyril, new_person("Ema", "Lípová", Sex::Female));
    let dana = child(&mut s, cyril, "Dana", "Lípová", Sex::Female);
    marry(&mut s, karel, RelativeSource::Existing(dana));
    let petr = child(&mut s, karel, "Petr", "Hora", Sex::Male);
    marry(&mut s, petr, new_person("Olga", "Horová", Sex::Female));
    child(&mut s, petr, "Iva", "Horová", Sex::Female);

    let page = lineages(&s, adam);
    let second = page
        .find(&format!(r#"href="osoba-{cyril}.html""#))
        .expect("rod Lípů");
    let (first, second) = page.split_at(second);
    assert!(first.contains("Iva Horová"), "{first}");
    assert!(!first.contains("again"), "{first}");
    // v rodu matky je celá větev znovu, jen sbalená; hlouběji už se rozbalí s ní
    assert!(second.contains("Iva Horová"), "{second}");
    let again = second
        .find(r#"<details class="node again"><summary>"#)
        .expect("sbalená větev");
    assert!(second[again..].contains("Petr Hora"), "{second}");
    assert!(!page.contains("see-above"), "{page}");
}

#[test]
fn lineages_cousin_marriage_links_to_first_place() {
    let mut s = Store::in_memory().unwrap();
    let adam = s
        .create_person(&person("Adam", "Hora", Sex::Male, false, vec![]))
        .unwrap();
    marry(&mut s, adam, new_person("Běta", "Horová", Sex::Female));
    let karel = child(&mut s, adam, "Karel", "Hora", Sex::Male);
    let hana = child(&mut s, adam, "Hana", "Horová", Sex::Female);
    marry(&mut s, karel, new_person("Ida", "Horová", Sex::Female));
    marry(&mut s, hana, new_person("Jan", "Dub", Sex::Male));
    let groom = child(&mut s, karel, "Petr", "Hora", Sex::Male);
    let bride = child(&mut s, hana, "Lenka", "Dubová", Sex::Female);
    marry(&mut s, groom, RelativeSource::Existing(bride));
    let kid = child(&mut s, groom, "Iva", "Horová", Sex::Female);

    let page = lineages(&s, adam);
    let anchor = format!("rod-{adam}-{kid}");
    let target = page.find(&format!(r#"id="{anchor}""#)).expect("cíl odkazu");
    let link = page
        .find(&format!(r##"<a class="see-above" href="#{anchor}">"##))
        .expect("odkaz viz výše");
    assert!(target < link, "{page}");
    // každý odkaz „viz výše“ na stránce má právě jeden cíl
    for part in page.split(r##"class="see-above" href="#"##).skip(1) {
        let id = part.split('"').next().unwrap();
        assert_eq!(page.matches(&format!(r#"id="{id}""#)).count(), 1, "{id}");
    }

    // v jediném souboru vede odkaz na stejné místo
    let options = SiteOptions {
        main_person: Some(adam),
        ..Default::default()
    };
    let single = generate(&s, &options).unwrap().to_single_html(&options);
    let single = String::from_utf8(single).unwrap();
    assert!(single.contains(&format!(r##"href="#rody--{anchor}""##)));
    assert!(single.contains(&format!(r#"id="rody--{anchor}""#)));
}

/// Řada rodů, které se v každé generaci přižení do téže rodiny: opakovaných větví
/// přibývá se čtvercem počtu generací, stránka proto musí mít strop.
#[test]
fn lineages_page_size_has_limit() {
    let mut s = Store::in_memory().unwrap();
    let founder = s
        .create_person(&person("Adam", "Hora", Sex::Male, false, vec![]))
        .unwrap();
    let mut last = founder;
    for i in 0..400 {
        marry(
            &mut s,
            last,
            new_person(&format!("Žena{i}"), "Nová", Sex::Female),
        );
        last = child(&mut s, last, &format!("Syn{i}"), "Hora", Sex::Male);
    }
    let page = lineages(&s, founder);
    // bez stropu by se zopakovalo 399 + 398 + … = 79 800 osob
    let nodes = page.matches(r#"<span class="gen">"#).count();
    assert!((50_000..52_000).contains(&nodes), "{nodes}");
    // nad strop zůstane odkaz a poslední rod na něj má kam vést
    let last_link = page.rfind(r##"class="see-above" href="#"##).unwrap();
    let id = page[last_link..].split('#').nth(1).unwrap();
    let id = id.split('"').next().unwrap();
    assert!(page.contains(&format!(r#"id="{id}""#)), "{id}");
}

#[test]
fn statistics_births_and_pedigree_fill() {
    let f = family();
    let options = SiteOptions {
        main_person: Some(f.living),
        ..Default::default()
    };
    let page = text(&generate(&f.store, &options).unwrap(), "statistika.html");
    assert!(page.contains(r#"title="1880–1889: 2""#), "{page}");
    assert!(page.contains(r#"title="1890–1899: 0""#));
    assert!(page.contains(r#"title="19. století: 2""#));
    // Žofie: otec (matku nezná), jeho rodiče
    assert!(page.contains("Zaplněnost vývodu"));
    assert!(page.contains("známo 1 z 2") && page.contains("známo 2 z 4"));
    // vějíř má o generaci víc: z 2 + 4 + 8 míst jsou známa 3
    assert!(page.contains("<strong>3</strong> známí předci"), "{page}");
    assert!(page.contains("míst do 3. generace <small>(3 z 14 možných)</small>"));
    let fan = &page[page.find(r#"<svg class="coverage-fan""#).unwrap()..];
    let fan = &fan[..fan.find("</svg>").unwrap()];
    // tři předci a osoba uprostřed vedou na své stránky
    assert_eq!(fan.matches("<a href=").count(), 4, "{fan}");
    assert!(fan.contains(&format!(r#"href="osoba-{}.html""#, f.grandpa)));
    assert!(!fan.contains("closed") && !page.contains("dál to nejde"));
    assert!(!page.contains("sňatek příbuzných"));

    // skryté narození se do grafu nepočítá; bez hlavní osoby na webu není ani vývod
    let options = SiteOptions {
        privacy: atavia_core::web::site::Privacy {
            omit_living: true,
            ..Profile::Public.privacy()
        },
        ..options
    };
    let page = text(&generate(&f.store, &options).unwrap(), "statistika.html");
    assert!(!page.contains("1990–1999"));
    assert!(!page.contains("Zaplněnost vývodu"));
    let options = SiteOptions {
        privacy: Profile::Public.privacy(),
        ..Default::default()
    };
    let page = text(&generate(&f.store, &options).unwrap(), "statistika.html");
    assert!(page.contains("1910–1919") && !page.contains("1990–1999"));
}

#[test]
fn person_page_shows_when_it_was_recorded() {
    let f = family();
    // smyšlený GEDCOM s časy vložení a úpravy
    let gedcom = "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 NAME Jan /Vzorný/\n1 DEAT Y\n\
        1 CHAN\n2 DATE 5 MAR 2021\n1 CREA\n2 DATE 1 FEB 2020\n0 TRLR\n";
    let path = std::env::temp_dir().join(format!("atavia-vlozeno-{}.ged", std::process::id()));
    std::fs::write(&path, gedcom).unwrap();
    let (store, _) = atavia_core::gedcom::import_file(&path, &Default::default()).unwrap();
    std::fs::remove_file(&path).ok();
    let id = store.person_summaries().unwrap()[0].id;
    let page = text(
        &generate(&store, &SiteOptions::default()).unwrap(),
        &format!("osoba-{id}.html"),
    );
    assert!(
        page.contains("Vloženo 1. 2. 2020 · naposledy upraveno 5. 3. 2021"),
        "{page}"
    );

    // u žijící osoby se skrytým narozením řádek není, u zemřelé zůstává
    let options = SiteOptions {
        privacy: Profile::Public.privacy(),
        ..Default::default()
    };
    let site = generate(&f.store, &options).unwrap();
    assert!(!text(&site, &format!("osoba-{}.html", f.living)).contains("record-dates"));
    assert!(text(&site, &format!("osoba-{}.html", f.grandpa)).contains("Vloženo "));
}

/// V časové ose má nadpis každá událost, v údajích jen první ze stejných po sobě.
#[test]
fn person_page_labels_of_same_kind() {
    let mut s = Store::in_memory().unwrap();
    let mut farmer = event("occupation", "1900 – 1910", "");
    farmer.description = "rolník".into();
    let mut smith = event("occupation", "1910 – 1930", "");
    smith.description = "kovář".into();
    let mut data = person(
        "Jan",
        "Vzorový",
        Sex::Male,
        false,
        vec![
            event("birth", "1880", "Chrudim"),
            event("residence", "1880 – 1900", "Chrudim"),
            event("residence", "1900 – 1930", "Hlinsko"),
            farmer,
            smith,
        ],
    );
    data.attributes = ["111 111 111", "222 222 222"]
        .map(|v| AttributeData {
            kind: "phone".into(),
            value: v.into(),
        })
        .into();
    let id = s.create_person(&data).unwrap();
    let page = text(
        &generate(&s, &SiteOptions::default()).unwrap(),
        &format!("osoba-{id}.html"),
    );
    for label in ["Bydliště", "Povolání"] {
        assert_eq!(page.matches(&format!("<b>{label}</b>")).count(), 2);
    }
    assert_eq!(page.matches("<dt>Telefon</dt>").count(), 1);
    assert_eq!(page.matches("<dd><a href=\"tel:").count(), 2);
    let plain = |s: &str| {
        let mut tag = false;
        s.chars()
            .filter(|ch| match ch {
                '<' => {
                    tag = true;
                    false
                }
                '>' => {
                    tag = false;
                    false
                }
                _ => !tag,
            })
            .collect::<String>()
    };
    let shown = plain(&page);
    assert!(shown.contains("Chrudim, 1880 – 1900"));
    assert!(shown.contains("1880, Chrudim"));
    assert!(page.contains(r#"<div class="what">rolník, "#));
}

/// Do časové osy patří i svatby a vlastní děti, s věkem osoby a podle data.
#[test]
fn timeline_mixes_family_events() {
    let mut l = line(true);
    let options = SiteOptions {
        main_person: Some(l.eva),
        ..Default::default()
    };
    let axis = |store: &Store, id: PersonId| {
        let page = text(
            &generate(store, &options).unwrap(),
            &format!("osoba-{id}.html"),
        );
        let start = page.find(r#"<ol class="timeline">"#).unwrap();
        page[start..].split("</ol>").next().unwrap().to_string()
    };
    let mother = axis(&l.store, l.mother);
    let place = |t: &str| {
        mother
            .find(t)
            .unwrap_or_else(|| panic!("chybí {t}: {mother}"))
    };
    assert!(place("Narození<") < place("Narození dcery"), "{mother}");
    assert!(mother.contains("28 let"), "{mother}");
    // nadpis je vidět u každé události, i když jdou po sobě dvě stejné
    assert!(!mother.contains("unseen"), "{mother}");
    // adoptované dítě se osobě nenarodilo
    let family = l.store.person_card(l.eva).unwrap().unwrap().parents[0].family_id;
    l.store
        .set_child_relation(l.eva, family, l.father, ChildRelation::Adopted)
        .unwrap();
    let father = text(
        &generate(&l.store, &options).unwrap(),
        &format!("osoba-{}.html", l.father),
    );
    assert!(!father.contains("Narození dcery"), "{father}");
    assert!(axis(&l.store, l.mother).contains("Narození dcery"));
}

/// Spodní lišta: ze stránky osoby vede do jejího stromu a bez stromu na webu položku nemá.
#[test]
fn bottom_bar_follows_sections() {
    let f = family();
    let mut options = SiteOptions::default();
    let page = format!("osoba-{}.html", f.grandpa);
    let site = generate(&f.store, &options).unwrap();
    let bar = |html: String| {
        let start = html.find(r#"<nav class="dock">"#).unwrap();
        html[start..].split("</nav>").next().unwrap().to_string()
    };
    let person = bar(text(&site, &page));
    assert!(person.contains(&format!(r#"href="strom.html#{}""#, f.grandpa)));
    assert!(person.contains(r#"href="osoby.html" aria-current="page""#));
    let home = bar(text(&site, "index.html"));
    assert!(home.contains(r#"href="index.html" aria-current="page""#));
    // bez skriptů vede „Více“ na dlaždice na úvodní stránce
    assert!(text(&site, "index.html").contains(r#"id="casti""#));
    assert!(
        bar(text(&site, "statistika.html"))
            .contains(r##"href="index.html#casti" aria-current="page""##)
    );
    options.sections.tree = false;
    let site = generate(&f.store, &options).unwrap();
    assert!(!bar(text(&site, &page)).contains("strom.html"));
}

#[test]
fn lifespan_row_respects_privacy() {
    let f = family();
    let page = |privacy, id: PersonId| {
        let options = SiteOptions {
            privacy,
            ..Default::default()
        };
        text(
            &generate(&f.store, &options).unwrap(),
            &format!("osoba-{id}.html"),
        )
    };
    let all = Profile::Relatives.privacy();
    assert!(page(all.clone(), f.living).contains("Dosavadní délka života: "));
    assert!(page(all.clone(), f.grandpa).contains("Délka života: 69 let 10 měsíců 20 dní ("));

    let public = Profile::Public.privacy();
    assert!(!page(public.clone(), f.living).contains("lifespan"));
    assert!(page(public, f.grandpa).contains("Délka života: "));

    // skryté úmrtí: zemřelý nemá ani „dosavadní“ délku
    let mut hidden = all;
    for r in &mut hidden.rules {
        if r.field == Field::Death {
            r.hide = Hide::Always;
        }
    }
    assert!(!page(hidden, f.grandpa).contains("lifespan"));
}

/// Neznámý otec je ve stromu i ve vývodu na webu; u osoby se skrytými údaji se neprozradí.
#[test]
fn unknown_father_is_shown_unless_hidden() {
    let mut l = line(true);
    let family = l.store.person_card(l.eva).unwrap().unwrap().parents[0].family_id;
    l.store
        .set_child_relation(l.eva, family, l.father, ChildRelation::Adopted)
        .unwrap();
    l.store.set_father_unknown(l.eva, true).unwrap();
    let slot = r#"<div class="slot unknown""#;
    let page = format!("osoba-{}.html", l.eva);
    let export = |privacy| {
        let options = SiteOptions {
            privacy,
            main_person: Some(l.eva),
            ..Default::default()
        };
        let site = generate(&l.store, &options).unwrap();
        let stats = text(&site, "statistika.html");
        (
            text(&site, "assets/data.js"),
            text(&site, &page),
            stats.contains("dál to nejde"),
        )
    };
    let (data, html, closed) = export(Profile::Relatives.privacy());
    // ve vějíři pokrytí jsou místa nad ním šedě
    assert!(closed);
    assert!(data.contains(&format!("unknown:[{},]", l.eva)), "{data}");
    // adoptivní otec není ve stromu předek
    assert!(data.contains(&format!("own:{{{}:[", l.eva)), "{data}");
    assert!(html.contains(slot), "{html}");
    let (data, html, closed) = export(Profile::Public.privacy());
    assert!(!closed);
    assert!(data.contains("unknown:[]"), "{data}");
    assert!(!html.contains(slot));
}

/// Dva rody spojené sňatkem: každý manžel má na svém webu svou rodinu, ne rodinu druhého.
#[test]
fn scope_by_main_person() {
    use atavia_core::web::site::Scope;
    let mut s = Store::in_memory().unwrap();
    let new = |given: &str, sex| RelativeSource::New(person(given, "Rodový", sex, false, vec![]));
    let me = s
        .create_person(&person("Já", "Rodový", Sex::Male, false, vec![]))
        .unwrap();
    let mut add = |of: PersonId, how: Relative, given: &str, sex| {
        s.add_relative(of, how, &new(given, sex)).unwrap()
    };
    let father = add(me, Relative::Parent, "Otec", Sex::Male);
    let grandpa = add(father, Relative::Parent, "Děda", Sex::Male);
    let uncle = add(
        grandpa,
        Relative::Child { family: None },
        "Strýc",
        Sex::Male,
    );
    let aunt = add(uncle, Relative::Partner, "Teta", Sex::Female);
    add(aunt, Relative::Parent, "Tetin", Sex::Male);
    let wife = add(me, Relative::Partner, "Manželka", Sex::Female);
    let her_father = add(wife, Relative::Parent, "Tchán", Sex::Male);
    add(
        her_father,
        Relative::Child { family: None },
        "Švagr",
        Sex::Male,
    );
    // dítě je z manželství obou
    let family = s.person_card(me).unwrap().unwrap().unions[0].family_id;
    s.add_relative(
        me,
        Relative::Child {
            family: Some(family),
        },
        &new("Dítě", Sex::Female),
    )
    .unwrap();

    let names = |main: Option<PersonId>, scope: Scope| {
        let options = SiteOptions {
            main_person: main,
            scope,
            ..Default::default()
        };
        let site = generate(&s, &options).unwrap();
        assert_eq!(summary(&s, &options).unwrap().people, site.people);
        // na vynechané osoby nikde nevede odkaz ani není jejich jméno
        let all = all_text(&site);
        let everyone = [
            "Já",
            "Otec",
            "Děda",
            "Strýc",
            "Teta",
            "Tetin",
            "Manželka",
            "Tchán",
            "Švagr",
            "Dítě",
        ];
        let shown: Vec<&str> = everyone
            .into_iter()
            .filter(|n| all.contains(&format!("{n} Rodový")))
            .collect();
        assert_eq!(shown.len(), site.people);
        shown
    };
    assert_eq!(names(Some(me), Scope::Everyone).len(), 10);
    assert_eq!(names(None, Scope::Family).len(), 10);
    assert_eq!(names(Some(9999), Scope::Ancestors).len(), 10);
    assert_eq!(names(Some(me), Scope::Ancestors), ["Já", "Otec", "Děda"]);
    assert_eq!(
        names(Some(me), Scope::Family),
        ["Já", "Otec", "Děda", "Strýc", "Teta", "Manželka", "Dítě"]
    );
    assert_eq!(
        names(Some(wife), Scope::Family),
        ["Já", "Manželka", "Tchán", "Švagr", "Dítě"]
    );
}

/// Úvod ukazuje nejbližší rodinu hlavní osoby, seznam a data hledání místa; místa žijících jen
/// tehdy, když je smí ukázat i stránka osoby.
#[test]
fn home_family_and_search_by_place() {
    let f = family();
    let export = |privacy| {
        let options = SiteOptions {
            main_person: Some(f.grandpa),
            privacy,
            ..Default::default()
        };
        generate(&f.store, &options).unwrap()
    };
    let site = export(Profile::Relatives.privacy());
    let index = text(&site, "index.html");
    assert!(index.contains("Nejbližší rodina"));
    assert!(index.contains("Anna Vzorová") && index.contains("Karel Vzorový"));
    assert!(!index.contains("Žofie"), "vnučka mezi nejbližší nepatří");

    let data = text(&site, "assets/data.js");
    assert!(
        data.contains(r#"["Chrudim","Pardubice"]"#),
        "každé místo jednou"
    );
    assert!(data.contains("Tajné Město"));
    let list = text(&site, "osoby.html");
    assert!(list.contains(r#"<span class="from">Hlinsko</span>"#));

    let site = export(Profile::Public.privacy());
    assert!(!text(&site, "assets/data.js").contains("Tajné Město"));
    assert!(!text(&site, "osoby.html").contains("Tajné Město"));
}

#[test]
fn home_preview_is_the_real_page_and_stands_alone() {
    let f = family();
    let options = SiteOptions {
        title: "Vzorovi".into(),
        main_person: Some(f.grandpa),
        ..Default::default()
    };
    let html = home_preview(&f.store, &options).unwrap();
    // motiv se dosazuje v okně exportu
    assert!(html.contains(r#"data-theme="classic""#));
    assert!(html.contains("<h1>Vzorovi</h1>") && html.contains("Václav"));
    // styly jsou uvnitř a nic se nenačítá zvenčí
    assert!(html.contains("--accent:"));
    assert!(!html.contains("<script") && !html.contains("<link") && !html.contains("<img"));
    assert!(!html.contains("prefers-color-scheme"));
}

/// Portréty u nikoho: místo nich nejsou ani siluety. Skryté jen u žijících siluetu nechají,
/// aby nešlo poznat, kdo žije.
#[test]
fn no_portraits_no_silhouettes() {
    let f = family();
    let text = |hide: Hide| {
        let mut options = SiteOptions {
            main_person: Some(f.living),
            ..Default::default()
        };
        options.privacy.rules = vec![FieldRule {
            field: Field::Portrait,
            hide,
        }];
        let site = generate(&f.store, &options).unwrap();
        let pages: String = site
            .files
            .iter()
            .filter(|x| x.path.ends_with(".html") || x.path.ends_with("data.js"))
            .map(|x| String::from_utf8_lossy(&x.data).into_owned())
            .collect();
        pages
    };
    let without = text(Hide::Always);
    assert!(!without.contains("class=\"portrait") && without.contains("portraits:false"));
    for hide in [Hide::Living, Hide::Never] {
        let with = text(hide);
        assert!(with.contains("class=\"portrait small none") && with.contains("portraits:true"));
    }
}

/// Krátká poznámka stojí ve sloupci vedle života, dlouhá pod oběma sloupci.
#[test]
fn long_notes_take_the_full_width() {
    let page = |text: &str| {
        let mut store = Store::in_memory().unwrap();
        let mut data = person(
            "Jan",
            "Vzorový",
            Sex::Male,
            false,
            vec![event("birth", "1880", "Chrudim")],
        );
        for (kind, text) in [("note", text), ("registry", "N Chrudim, fol. 12")] {
            data.notes.push(atavia_core::card::CardNote {
                kind: kind.into(),
                text: text.into(),
            });
        }
        let id = store.create_person(&data).unwrap();
        let site = generate(&store, &SiteOptions::default()).unwrap();
        let path = format!("osoba-{id}.html");
        let file = site.files.iter().find(|f| f.path == path).unwrap();
        String::from_utf8(file.data.clone()).unwrap()
    };
    let short = page("Vyučil se kovářem.");
    assert!(short.contains(r#"<section class="card" id="poznamky">"#));
    for text in ["Dlouhý životopis. ".repeat(60), "zápis\n".repeat(20)] {
        let long = page(&text);
        let notes = long
            .find(r#"<section class="card long" id="poznamky">"#)
            .unwrap();
        // sloupce končí matrikou, poznámka je až za nimi
        assert!(long.find(r#"id="matriky""#).unwrap() < notes);
        assert!(long.contains("</section></div></div><section class=\"card long\""));
    }
}
