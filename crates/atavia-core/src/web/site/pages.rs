//! Stránky webu.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

use crate::calendar::age::{Years, years_of};
use crate::card::{CardEvent, PersonRef};
use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::kin::HomeRelations;
use crate::model::{NameKind, PersonId, Sex};
use crate::web::data::{cmp_cs, initial_cs};

use super::html::*;
use super::lifespan::lifespan;
use super::model::{Model, Person, point};
use super::privacy::{Field, Hide};
use super::scans::{Scan, Scans};
use super::source_list::ListedSource;
use super::stats::age;
use super::{Progress, SiteFile, SiteOptions, Step, stats};
use crate::store::StoreError;

/// Přeložený text pro HTML (už ošetřený).
fn l10n(key: &str) -> String {
    h(crate::i18n::text(key))
}

/// Přeložený text podle pohlaví osoby, pro HTML.
fn l10n_sex(key: &str, sex: Sex) -> String {
    h(crate::i18n::text_sex(key, Some(sex)))
}

pub(crate) const STYLE: &str = include_str!("assets/style.css");
pub(super) const SCRIPT: &str = include_str!("assets/app.js");

/// Cesta k souboru média na webu.
pub(crate) fn media_file(m: &Model, id: i64) -> String {
    format!(
        "media/{id}.{}",
        m.exts.get(&id).map(String::as_str).unwrap_or("bin")
    )
}

pub(super) fn is_image(m: &Model, id: i64) -> bool {
    matches!(
        m.exts.get(&id).map(String::as_str),
        Some("jpg" | "png" | "gif" | "webp" | "svg" | "bmp" | "avif")
    )
}

struct Ctx<'a> {
    m: &'a Model,
    o: &'a SiteOptions,
    nav: Vec<NavItem>,
    /// Vztahy k hlavní osobě (je-li vybraná a na webu).
    home: Option<HomeRelations>,
    scans: &'a Scans,
    /// Zmenšené náhledy fotek podle média.
    thumbs: &'a HashMap<i64, String>,
}

impl Ctx<'_> {
    /// Obrázek do dlaždice nebo portrétu: náhled, a není-li, celý soubor.
    fn thumb(&self, id: i64) -> String {
        self.thumbs
            .get(&id)
            .cloned()
            .unwrap_or_else(|| media_file(self.m, id))
    }

    fn page(&self, path: &str, current: &str, title: &str, class: &str, content: &str) -> SiteFile {
        SiteFile {
            path: path.into(),
            data: page(
                self.o,
                &self.nav,
                current,
                title,
                class,
                content,
                &dock(&self.nav, path, current),
            )
            .into_bytes(),
        }
    }

    fn media_of(&self, kind: &str) -> Vec<&super::model::Media> {
        self.m
            .media
            .values()
            .filter(|x| {
                x.info.kind == kind
                    || (kind == "file" && !matches!(x.info.kind.as_str(), "photo" | "document"))
            })
            .collect()
    }

    /// Web s portréty ukazuje u osob bez fotky siluetu. Skrývá-li soukromí portréty u všech,
    /// byly by siluety úplně všude, stránky pak mají jen jména.
    fn has_portraits(&self) -> bool {
        self.o.privacy.rule(Field::Portrait) != Hide::Always
    }

    fn portrait(&self, p: &PersonRef, class: &str) -> String {
        match p.portrait.filter(|id| self.m.portraits.contains(id)) {
            Some(id) => format!(
                r#"<img class="{class}" src="{}" alt="" loading="lazy"{}>"#,
                self.thumb(id),
                // portrét na webu je kruh
                self.m
                    .focuses
                    .get(&p.id)
                    .map(|f| format!(r#" style="object-position:{}""#, f.object_position(1.0)))
                    .unwrap_or_default()
            ),
            None if !self.has_portraits() => String::new(),
            None => format!(
                r#"<span class="{class} none {}" aria-hidden="true"></span>"#,
                sex_class(p.sex)
            ),
        }
    }
}

/// Počet stránek webu (bez jejich sestavení, pro souhrn v okně exportu).
pub(crate) fn page_count(m: &Model, o: &SiteOptions) -> usize {
    // úvod, seznam osob a hledání + vybrané části + stránky osob, svazků a médií
    3 + navigation(m, o).len() - 1 + m.people.len() + m.families.len() + m.media.len()
}

fn navigation(m: &Model, o: &SiteOptions) -> Vec<NavItem> {
    let s = &o.sections;
    let mut nav = vec![NavItem {
        href: "osoby.html",
        label: crate::i18n::text("web.nav.people"),
    }];
    let has_media = |k: &str| {
        m.media.values().any(|x| {
            x.info.kind == k
                || (k == "file" && !matches!(x.info.kind.as_str(), "photo" | "document"))
        })
    };
    let hierarchy = s.hierarchy && !m.people.is_empty();
    for (on, href, label) in [
        (hierarchy, "rody.html", "web.nav.lineages"),
        (s.table, "tabulka.html", "web.nav.table"),
        (s.tree && !m.people.is_empty(), "strom.html", "web.nav.tree"),
        (s.places, "mista.html", "web.nav.places"),
        (
            s.photos && has_media("photo"),
            "fotografie.html",
            "web.nav.photos",
        ),
        (
            s.documents && has_media("document"),
            "dokumenty.html",
            "web.nav.documents",
        ),
        (
            s.files && has_media("file"),
            "soubory.html",
            "web.nav.files",
        ),
        (s.statistics, "statistika.html", "web.nav.stats"),
    ] {
        if on {
            nav.push(NavItem {
                href,
                label: crate::i18n::text(label),
            });
        }
    }
    nav
}

/// Úvodní stránka sama o sobě pro náhled motivu: styly uvnitř, bez skriptů.
pub(super) fn home_alone(m: &Model, o: &SiteOptions) -> String {
    let scans = Scans::default();
    let thumbs = HashMap::new();
    let page = index(&Ctx {
        m,
        o,
        nav: navigation(m, o),
        home: None,
        scans: &scans,
        thumbs: &thumbs,
    });
    // náhled ukazuje základní podobu motivu, ne tmavou podle nastavení počítače
    let style = STYLE.replace("(prefers-color-scheme: dark)", "not all");
    String::from_utf8_lossy(&page.data)
        .replace(
            r#"<link rel="stylesheet" href="assets/style.css">"#,
            &format!("<style>{style}</style>"),
        )
        .replace(super::ICON_LINK, "")
        .replace(r#"<script src="assets/data.js" defer></script>"#, "")
        .replace(r#"<script src="assets/app.js" defer></script>"#, "")
}

pub(crate) fn render(
    m: &Model,
    o: &SiteOptions,
    scans: &Scans,
    thumbs: &HashMap<i64, String>,
    progress: &Progress,
) -> Result<Vec<SiteFile>, StoreError> {
    let total = page_count(m, o);
    let nav = navigation(m, o);
    let c = Ctx {
        m,
        o,
        nav,
        home: m.home_relations(o.main_person),
        scans,
        thumbs,
    };
    let mut files = vec![
        super::icon(),
        SiteFile {
            path: "assets/style.css".into(),
            data: STYLE.as_bytes().to_vec(),
        },
        SiteFile {
            path: "assets/app.js".into(),
            data: SCRIPT.as_bytes().to_vec(),
        },
        SiteFile {
            path: "assets/data.js".into(),
            data: data_js(&c).into_bytes(),
        },
        index(&c),
        list(&c),
        search_page(&c),
    ];
    let enabled = |h: &str| c.nav.iter().any(|n| n.href == h);
    if enabled("rody.html") {
        files.push(hierarchy_page(&c));
    }
    if enabled("tabulka.html") {
        files.push(table(&c));
    }
    if enabled("strom.html") {
        files.push(tree_page(&c));
    }
    if enabled("mista.html") {
        files.push(places(&c));
    }
    if enabled("statistika.html") {
        files.push(c.page(
            "statistika.html",
            "statistika.html",
            crate::i18n::text("web.nav.stats"),
            "stats",
            &stats::render(m, c.o.maps, c.o.main_person),
        ));
    }
    for (kind, href, title) in [
        ("photo", "fotografie.html", "web.nav.photos"),
        ("document", "dokumenty.html", "web.nav.documents"),
        ("file", "soubory.html", "web.files_title"),
    ] {
        if enabled(href) {
            files.push(gallery(&c, kind, href, crate::i18n::text(title)));
        }
    }
    for (i, p) in m.people.iter().enumerate() {
        progress.store(Step::Pages, files.len(), total)?;
        files.push(person_page(&c, p, i));
    }
    for f in m.families.values() {
        progress.store(Step::Pages, files.len(), total)?;
        files.push(family_page(&c, f));
    }
    for item in m.media.values() {
        progress.store(Step::Pages, files.len(), total)?;
        files.push(media_page(&c, item));
    }
    Ok(files)
}

// ── data pro hledání a strom ──

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Místa z událostí osoby a jejích svateb, každé jednou (pro hledání podle místa).
fn places_of(p: &Person) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let weddings = p.card.unions.iter().flat_map(|u| &u.events);
    for e in p.card.events.iter().chain(weddings) {
        let place = e.place.trim();
        if !place.is_empty() && !out.contains(&place) {
            out.push(place);
        }
    }
    out
}

/// Texty, které ukazuje skript webu, jako objekt JavaScriptu.
fn script_texts() -> String {
    let texts = [
        ("noName", "common.no_name"),
        ("nothing", "web.js.nothing_found"),
        ("emptyTree", "web.js.empty_tree"),
        ("treeOf", "web.js.tree_of"),
        ("fatherUnknown", "summary.father_unknown"),
        ("tree", "web.nav.tree"),
        ("openCard", "web.tree.open_card"),
        ("fromHere", "web.tree.from_here"),
        ("nearHint", "web.tree.near_hint"),
        ("siblings", "web.family.siblings"),
        ("close", "web.viewer.close"),
        ("previous", "web.viewer.previous"),
        ("next", "web.viewer.next"),
        ("details", "web.viewer.details"),
        ("ofCount", "web.viewer.position"),
    ];
    let all: Vec<String> = texts
        .iter()
        .map(|(name, key)| format!("{name}:{}", js_str(crate::i18n::text(key))))
        .collect();
    format!("{{{}}}", all.join(","))
}

/// Začátek delšího textu; celý je na stránce média.
fn shortened(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", s[..end].trim_end()),
        None => s.to_string(),
    }
}

/// `assets/data.js`: osoby a rodiny pro hledání a interaktivní strom.
fn data_js(c: &Ctx) -> String {
    let mut s = String::from("window.ATAVIA={main:");
    let main =
        c.o.main_person
            .filter(|id| c.m.index.contains_key(id))
            .or_else(|| c.m.people.first().map(|p| p.id()));
    let _ = write!(
        s,
        "{}",
        main.map(|i| i.to_string()).unwrap_or("null".into())
    );
    s.push_str(",people:[\n");
    for p in &c.m.people {
        let r = &p.card.person;
        // další jména pro hledání (rodné příjmení, jiná jména)
        let mut keys: Vec<String> = p
            .card
            .names
            .iter()
            .map(|n| format!("{} {}", n.given, n.surname))
            .collect();
        keys.retain(|k| k.trim() != r.name.trim() && !k.trim().is_empty());
        let img = r
            .portrait
            .filter(|id| c.m.portraits.contains(id))
            .map(|id| c.thumb(id))
            .unwrap_or_default();
        // kam v portrétu míří kruh ve stromu: střed a poměr stran
        let focus =
            c.m.focuses
                .get(&p.id())
                .filter(|_| !img.is_empty())
                .map(|f| format!("[{:.3},{:.3},{:.3}]", f.x, f.y, f.ratio))
                .unwrap_or_else(|| "0".into());
        let _ = writeln!(
            s,
            "[{},{},{},{},{},{},{focus},[{}]],",
            p.id(),
            js_str(&r.name),
            js_str(&ref_years(r)),
            js_str(sex_class(r.sex)),
            js_str(&img),
            js_str(&keys.join(" ")),
            places_of(p)
                .into_iter()
                .map(js_str)
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    s.push_str("],families:[\n");
    for f in c.m.families.values() {
        let ids = |v: &[PersonId]| {
            v.iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let _ = writeln!(
            s,
            "[{},[{}],[{}]],",
            f.id,
            ids(&f.partners),
            ids(&f.children)
        );
    }
    // u koho otec není známý a kdo má jiné vlastní rodiče než partnery své první rodiny
    s.push_str("],unknown:[");
    for p in c.m.people.iter().filter(|p| father_unknown(p)) {
        let _ = write!(s, "{},", p.id());
    }
    s.push_str("],own:{");
    for p in &c.m.people {
        let listed =
            |f: &crate::card::ParentFamily| [&f.father, &f.mother].into_iter().flatten().count();
        let own: Vec<String> = own_parents(p)
            .into_iter()
            .flat_map(|f| [f.own_father(), f.own_mother()])
            .flatten()
            .map(|r| r.id.to_string())
            .collect();
        if own.len() != p.card.parents.iter().map(listed).sum::<usize>() {
            let _ = write!(s, "{}:[{}],", p.id(), own.join(","));
        }
    }
    // fotky pro prohlížeč přes celou obrazovku: [číslo, soubor, název, rok, [osoby], popis]
    s.push_str("},media:[\n");
    for item in c.m.media.values().filter(|x| is_image(c.m, x.info.id)) {
        let people: Vec<String> = item
            .people
            .iter()
            .filter(|id| c.m.person(**id).is_some())
            .map(|id| id.to_string())
            .collect();
        let _ = writeln!(
            s,
            "[{},{},{},{},[{}],{}],",
            item.info.id,
            js_str(&media_file(c.m, item.info.id)),
            js_str(&media_title(item)),
            js_str(item.info.year.trim()),
            people.join(","),
            js_str(&shortened(item.info.comment.trim(), 400)),
        );
    }
    let _ = writeln!(
        s,
        "],portraits:{},texts:{}}};",
        c.has_portraits(),
        script_texts()
    );
    s
}

// ── úvod ──

fn index(c: &Ctx) -> SiteFile {
    let m = c.m;
    let mut s = format!(r#"<section class="hero"><h1>{}</h1>"#, h(&c.o.title));
    if !c.o.intro.trim().is_empty() {
        s.push_str(&paragraphs(&c.o.intro));
    }
    let living = m.people.iter().filter(|p| p.living).count();
    let _ = write!(
        s,
        r#"<p class="lead">{}</p>"#,
        h(&{
            let mut parts = vec![if living > 0 {
                trn!("web.lead.people_living", m.people.len(), living = living)
            } else {
                trn!("web.lead.people", m.people.len())
            }];
            parts.push(trn!("web.lead.unions", m.families.len()));
            if !m.media.is_empty() {
                parts.push(trn!("web.lead.media", m.media.len()));
            }
            parts.join(", ")
        })
    );
    let _ = write!(
        s,
        r#"<form class="big-search" action="hledani.html"><input type="search" name="q" placeholder="{}…" aria-label="{}"><button>{}</button></form></section>"#,
        l10n("web.search_hint"),
        l10n("web.search_person"),
        l10n("web.search")
    );

    if let Some(main) = c.o.main_person.and_then(|id| m.person(id)) {
        let _ = write!(
            s,
            r#"<section class="card"><div class="main-person">{}<div><p class="kicker">{}</p><h2>{}</h2>{}</div></div>{}</section>"#,
            c.portrait(&main.card.person, "portrait"),
            l10n("web.main_person"),
            person_link(&main.card.person),
            if c.nav.iter().any(|n| n.href == "strom.html") {
                format!(
                    r#"<p><a class="button" href="strom.html#{}">{}</a></p>"#,
                    main.id(),
                    l10n("web.show_in_tree")
                )
            } else {
                String::new()
            },
            relatives(&l10n("web.home.closest"), &closest_family(c, main))
        );
    }

    // sem vede „Více“ ze spodní lišty, když v prohlížeči neběží skripty
    s.push_str(r#"<div class="tiles" id="casti">"#);
    let descriptions = [
        ("osoby.html", "web.tile.people"),
        ("rody.html", "web.tile.lineages"),
        ("tabulka.html", "web.tile.table"),
        ("strom.html", "web.tile.tree"),
        ("mista.html", "web.tile.places"),
        ("fotografie.html", "web.tile.photos"),
        ("dokumenty.html", "web.tile.documents"),
        ("soubory.html", "web.tile.files"),
        ("statistika.html", "web.tile.stats"),
    ];
    for n in &c.nav {
        let d = descriptions
            .iter()
            .find(|d| d.0 == n.href)
            .map(|d| l10n(d.1))
            .unwrap_or_default();
        let _ = write!(
            s,
            r#"<a class="tile" href="{}"><strong>{}</strong><span>{}</span></a>"#,
            n.href, n.label, d
        );
    }
    s.push_str("</div>");

    // nejčastější příjmení jako rychlý rozcestník
    let mut surnames: BTreeMap<String, usize> = BTreeMap::new();
    for p in &m.people {
        let sn = p.surname().trim();
        if !sn.is_empty() {
            *surnames.entry(sn.to_string()).or_default() += 1;
        }
    }
    let mut top: Vec<_> = surnames.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| cmp_cs(&a.0, &b.0)));
    top.truncate(24);
    top.sort_by(|a, b| cmp_cs(&a.0, &b.0));
    if !top.is_empty() {
        let _ = write!(
            s,
            r#"<section class="card"><h2>{}</h2><p class="cloud">"#,
            l10n("web.surnames")
        );
        for (n, count) in top {
            let _ = write!(
                s,
                r#"<a href="osoby.html#{}">{}</a> <span class="years">{count}</span> "#,
                h(&surname_anchor(&n)),
                h(&n)
            );
        }
        s.push_str("</p></section>");
    }
    c.page("index.html", "index.html", "", "home", &s)
}

fn surname_anchor(s: &str) -> String {
    let a: String = s
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    format!("p-{a}")
}

// ── abecední seznam ──

fn list(c: &Ctx) -> SiteFile {
    let mut s = format!(
        r##"<h1>{}</h1><input class="filter" type="search" placeholder="{}…" aria-label="{}" data-filter="#seznam li">"##,
        l10n("web.list.title"),
        l10n("web.list.filter"),
        l10n("web.list.filter")
    );
    // rejstřík písmen
    let mut letters: Vec<String> = Vec::new();
    for p in &c.m.people {
        let l = initial_cs(p.surname());
        if letters.last() != Some(&l) {
            letters.push(l);
        }
    }
    s.push_str(r#"<nav class="letters">"#);
    for l in &letters {
        let _ = write!(s, r##"<a href="#l-{0}">{0}</a>"##, h(l));
    }
    s.push_str(r#"</nav><div id="seznam" class="columns">"#);
    let mut letter = String::new();
    let mut surname: Option<String> = None;
    for p in &c.m.people {
        let l = initial_cs(p.surname());
        if l != letter {
            if surname.is_some() {
                s.push_str("</ul></section>");
                surname = None;
            }
            let _ = write!(s, r#"<h2 class="letter" id="l-{0}">{0}</h2>"#, h(&l));
            letter = l;
        }
        let sn = p.surname().trim().to_string();
        if surname.as_deref() != Some(sn.as_str()) {
            if surname.is_some() {
                s.push_str("</ul></section>");
            }
            let _ = write!(
                s,
                r#"<section class="surname" id="{}"><h3>{}</h3><ul>"#,
                h(&surname_anchor(&sn)),
                if sn.is_empty() {
                    l10n("web.no_surname")
                } else {
                    h(&sn)
                }
            );
            surname = Some(sn);
        }
        // místo narození (nebo jiné první) je vidět i kvůli filtrování podle místa
        let place = first_event(p, "birth")
            .map(|e| e.place.trim())
            .filter(|t| !t.is_empty())
            .or_else(|| places_of(p).first().copied())
            .map(|t| format!(r#"<span class="from">{}</span>"#, h(t)))
            .unwrap_or_default();
        let _ = write!(
            s,
            r#"<li>{}<span class="line">{} {place}</span></li>"#,
            c.portrait(&p.card.person, "portrait small"),
            person_link(&p.card.person)
        );
    }
    if surname.is_some() {
        s.push_str("</ul></section>");
    }
    s.push_str("</div>");
    c.page(
        "osoby.html",
        "osoby.html",
        crate::i18n::text("web.nav.people"),
        "list",
        &s,
    )
}

fn search_page(c: &Ctx) -> SiteFile {
    c.page(
        "hledani.html",
        "",
        crate::i18n::text("web.search_title"),
        "search-page",
        &format!(
            r#"<h1>{}</h1><form class="big-search" action="hledani.html"><input type="search" name="q" aria-label="{}" placeholder="{}…"><button>{}</button></form><ul id="vysledky" class="results-list"></ul><noscript><p>{}</p></noscript>"#,
            l10n("web.search_title"),
            l10n("web.search_person"),
            l10n("web.search_hint"),
            l10n("web.search"),
            tr!(
                "web.search_needs_js",
                list = format!(r#"<a href="osoby.html">{}</a>"#, l10n("web.person_list"))
            )
        ),
    )
}

// ── hierarchický seznam ──

fn hierarchy_page(c: &Ctx) -> SiteFile {
    let m = c.m;
    // zakladatelé rodů: osoby bez rodičů na webu, které mají potomky
    let mut scored: Vec<(usize, &Person)> = m
        .people
        .iter()
        .filter(|p| p.card.parents.is_empty())
        .filter(|p| {
            // u páru stačí jeden zakladatel (muž, nebo kdo je první)
            !p.card.unions.iter().any(|u| {
                u.partner.as_ref().is_some_and(|q| {
                    m.person(q.id).is_some_and(|q| {
                        q.card.parents.is_empty()
                            && (q.summary.sex == Sex::Male && p.summary.sex != Sex::Male
                                || (q.summary.sex == p.summary.sex && q.id() < p.id()))
                    })
                })
            })
        })
        .map(|p| (descendants(m, p.id()), p))
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id().cmp(&b.1.id())));
    let mut roots: Vec<PersonId> = scored.into_iter().map(|(_, p)| p.id()).collect();
    // rod hlavní osoby jako první, ostatní rody za ním
    if let Some(main) = c.o.main_person.filter(|id| m.index.contains_key(id)) {
        match lineage_root(m, main, &roots) {
            Some(i) => {
                let root = roots.remove(i);
                roots.insert(0, root);
            }
            None => roots.insert(0, main),
        }
    }
    // přepínač Podle rodů / Podle generací (obojí na stejné stránce)
    let center =
        c.o.main_person
            .filter(|id| m.index.contains_key(id))
            .or_else(|| roots.first().copied());
    let title = tr!("web.nav.lineages");
    let mut s = format!(
        r##"<h1>{}</h1><div class="view-switch" role="tablist"><a role="tab" href="#rody" data-view="rody" aria-selected="true">{}</a><a role="tab" href="#generace" data-view="generace" aria-selected="false">{}</a></div><div class="view" id="rody"><p class="note">{}</p><div class="toolbar"><button data-details="open">{}</button><button data-details="close">{}</button></div><div class="hierarchy">"##,
        h(&title),
        h(&tr!("web.lineages.by_lineage")),
        h(&tr!("web.lineages.by_generation")),
        h(&tr!("web.lineages.note")),
        h(&tr!("web.lineages.expand")),
        h(&tr!("web.lineages.collapse")),
    );
    let mut lineages = Lineages::new(c, REPEATED_LIMIT);
    for id in roots {
        lineages.add(id);
    }
    s.push_str(&lineages.finish());
    s.push_str("</div></div>");
    generations_view(c, center, &mut s);
    c.page("rody.html", "rody.html", &title, "hierarchy-page", &s)
}

/// Generace osob webu vůči hlavní osobě: 0 = generace hlavní osoby (i sourozenci,
/// bratranci a partneři), 1 = rodiče, -1 = děti … Kdo s ní není spojený, chybí.
fn generations(m: &Model, center: PersonId) -> HashMap<PersonId, i32> {
    let mut level = HashMap::from([(center, 0)]);
    let mut queue = std::collections::VecDeque::from([center]);
    while let Some(id) = queue.pop_front() {
        let Some(p) = m.person(id) else { continue };
        let g = level[&id];
        let parents = p
            .card
            .parents
            .iter()
            .flat_map(|f| [&f.father, &f.mother])
            .flatten()
            .map(|q| (q.id, g + 1));
        let unions = p.card.unions.iter().flat_map(|u| {
            u.partner
                .iter()
                .map(move |q| (q.id, g))
                .chain(u.children.iter().map(move |ch| (ch.id, g - 1)))
        });
        for (next, ng) in parents.chain(unions) {
            if m.person(next).is_some() && !level.contains_key(&next) {
                level.insert(next, ng);
                queue.push_back(next);
            }
        }
    }
    level
}

/// Název generace: hlavní osoba je v 1. generaci, rodiče ve 2. …; potomci zvlášť.
fn generation_label(g: i32) -> (String, String) {
    if g >= 0 {
        (tr!("web.lineages.nth", n = g + 1), format!("{}", g + 1))
    } else {
        (tr!("generation.descendants", n = -g), format!("+{}", -g))
    }
}

/// Seznam osob po generacích (jako hierarchický seznam z Ancestry 1): od nejstarší
/// generace po nejmladší, u osoby narození a místo; nahoře čísla generací pro skok a výběr.
fn generations_view(c: &Ctx, center: Option<PersonId>, s: &mut String) {
    s.push_str(r#"<div class="view" id="generace" hidden>"#);
    let Some(center) = center else {
        let _ = write!(
            s,
            r#"<p class="note">{}</p></div>"#,
            h(&tr!("web.lineages.empty"))
        );
        return;
    };
    let level = generations(c.m, center);
    let mut by_gen: BTreeMap<i32, Vec<&Person>> = BTreeMap::new();
    for p in &c.m.people {
        if let Some(g) = level.get(&p.id()) {
            by_gen.entry(*g).or_default().push(p);
        }
    }
    let name =
        c.m.person(center)
            .map(|p| person_link(&p.card.person))
            .unwrap_or_default();
    // jméno je odkaz, proto se vkládá až do zabezpečeného textu
    let note = h(&tr!("web.lineages.generations_note", name = "\u{1}")).replace('\u{1}', &name);
    let _ = write!(
        s,
        r#"<p class="note">{note}</p><nav class="letters gen-nav">"#
    );
    for g in by_gen.keys().rev() {
        let (title, short) = generation_label(*g);
        let _ = write!(
            s,
            r##"<a href="#g-{g}" data-gen="g-{g}" title="{}">{}</a>"##,
            h(&title),
            h(&short)
        );
    }
    s.push_str("</nav>");
    for (g, people) in by_gen.iter().rev() {
        let (title, _) = generation_label(*g);
        let _ = write!(
            s,
            r#"<section class="generation" id="g-{g}"><h2 class="letter">{} <span class="count">({})</span></h2><ul class="columns">"#,
            h(&title),
            people.len()
        );
        for p in people {
            // jméno s roky jednou (person_link), pod ním jen data a místa narození a úmrtí
            let fact = |sign: &str, kinds: [&str; 2]| -> Option<String> {
                let e = first_event(p, kinds[0]).or_else(|| first_event(p, kinds[1]))?;
                let t = [e.date.trim(), e.place.trim()]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                (!t.is_empty()).then(|| format!("<span>{sign} {}</span>", h(&t)))
            };
            let facts: Vec<String> = [
                fact("*", ["birth", "baptism"]),
                fact("†", ["death", "burial"]),
            ]
            .into_iter()
            .flatten()
            .collect();
            let facts = if facts.is_empty() {
                String::new()
            } else {
                format!(r#"<span class="facts">{}</span>"#, facts.join(" "))
            };
            let _ = write!(s, "<li>{}{facts}</li>", person_link(&p.card.person));
        }
        s.push_str("</ul></section>");
    }
    s.push_str("</div>");
}

/// Rodina vlastních rodičů (adoptivní nejsou předci).
pub(crate) fn own_parents(p: &Person) -> Option<&crate::card::ParentFamily> {
    p.card.parents.iter().find(|f| f.relation == "birth")
}

/// Vlastní otec je zapsaný jako neznámý (a web to u osoby neskrývá).
fn father_unknown(p: &Person) -> bool {
    p.card.father_unknown && own_parents(p).is_none_or(|f| f.own_father().is_none())
}

/// Který zakladatel z `roots` je rodem hlavní osoby: předek po otci (není-li otec, po matce),
/// u ženy bez rodičů její muž; jinak první zakladatel, mezi jehož potomky osoba je.
fn lineage_root(m: &Model, main: PersonId, roots: &[PersonId]) -> Option<usize> {
    let mut top = main;
    let mut seen = HashSet::from([main]);
    while let Some(parent) = m.person(top).and_then(|p| {
        own_parents(p).and_then(|f| {
            [f.own_father(), f.own_mother()]
                .into_iter()
                .flatten()
                .map(|q| q.id)
                .find(|id| m.person(*id).is_some())
        })
    }) {
        if !seen.insert(parent) {
            break;
        }
        top = parent;
    }
    let partners = m
        .person(top)
        .into_iter()
        .flat_map(|p| p.card.unions.iter().filter_map(|u| u.partner.as_ref()))
        .map(|q| q.id);
    if let Some(i) = std::iter::once(top)
        .chain(partners)
        .find_map(|id| roots.iter().position(|r| *r == id))
    {
        return Some(i);
    }
    roots.iter().position(|r| *r == main || under(m, *r, main))
}

/// Je `id` mezi potomky osoby `root`?
fn under(m: &Model, root: PersonId, id: PersonId) -> bool {
    let mut seen = HashSet::new();
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        if let Some(p) = m.person(i) {
            for ch in p.card.unions.iter().flat_map(|u| &u.children) {
                if ch.id == id {
                    return true;
                }
                if seen.insert(ch.id) {
                    stack.push(ch.id);
                }
            }
        }
    }
    false
}

fn descendants(m: &Model, id: PersonId) -> usize {
    let mut seen = HashSet::new();
    let mut stack = vec![id];
    while let Some(i) = stack.pop() {
        if let Some(p) = m.person(i) {
            for u in &p.card.unions {
                for ch in &u.children {
                    if seen.insert(ch.id) {
                        stack.push(ch.id);
                    }
                }
            }
        }
    }
    seen.len()
}

/// Kolik osob navíc se na stránce Rody smí zopakovat ve větvích, které už ukázal jiný rod.
/// I rodokmen s tisíci osob se vejde celý; u obřích (desítky tisíc) by stránka jinak narostla
/// o desítky megabajtů, tam je dál místo větve odkaz na její první výskyt.
const REPEATED_LIMIT: usize = 50_000;

/// Výpis rodů: každý rod je úplný, opakované větve jsou sbalené.
struct Lineages<'a> {
    c: &'a Ctx<'a>,
    s: String,
    root: PersonId,
    /// Osoby vypsané v tomto rodu a kde v `s` začínají atributy jejich prvku.
    here: HashMap<PersonId, usize>,
    /// Osoby vypsané v dřívějších rodech: rod prvního výskytu a místo v `s`.
    before: HashMap<PersonId, (PersonId, usize)>,
    /// Prvky, na které vede odkaz „viz výše“ (místo v `s` → id).
    anchors: BTreeMap<usize, String>,
    repeated: usize,
    limit: usize,
}

impl<'a> Lineages<'a> {
    fn new(c: &'a Ctx<'a>, limit: usize) -> Self {
        Lineages {
            c,
            s: String::new(),
            root: 0,
            here: HashMap::new(),
            before: HashMap::new(),
            anchors: BTreeMap::new(),
            repeated: 0,
            limit,
        }
    }

    fn add(&mut self, root: PersonId) {
        self.root = root;
        self.node(root, 1, false);
        for (id, at) in self.here.drain() {
            self.before.entry(id).or_insert((root, at));
        }
    }

    /// HTML všech rodů; id dostanou jen prvky, na které vede odkaz.
    fn finish(self) -> String {
        let mut out = String::with_capacity(self.s.len() + self.anchors.len() * 24);
        let mut from = 0;
        for (at, id) in &self.anchors {
            out.push_str(&self.s[from..*at]);
            let _ = write!(out, r#" id="{id}""#);
            from = *at;
        }
        out.push_str(&self.s[from..]);
        out
    }

    /// Osoba, která už je výš: jméno a odkaz na její první výskyt.
    fn see_above(&mut self, p: &Person, generation: usize, root: PersonId, at: usize) {
        let anchor = format!("rod-{root}-{}", p.id());
        let _ = write!(
            self.s,
            r##"<div class="node repeat"><span class="gen">{generation}.</span> {} <span class="years">(<a class="see-above" href="#{anchor}">{}</a>)</span></div>"##,
            person_link(&p.card.person),
            l10n("web.see_above")
        );
        self.anchors.insert(at, anchor);
    }

    /// `again`: jsme uvnitř větve, kterou už ukázal jiný rod (sbalený je jen její začátek).
    fn node(&mut self, id: PersonId, generation: usize, again: bool) {
        let c = self.c;
        let Some(p) = c.m.person(id) else { return };
        // opakování uvnitř rodu (sňatek příbuzných): jen odkaz, jinak by se výpis mohl zacyklit
        if let Some(at) = self.here.get(&id).copied() {
            self.see_above(p, generation, self.root, at);
            return;
        }
        let has_children = p.card.unions.iter().any(|u| !u.children.is_empty());
        let before = self.before.get(&id).copied();
        if let (Some((root, at)), true, false) = (before, has_children, again) {
            let size = descendants(c.m, id);
            if self.repeated + size > self.limit {
                self.see_above(p, generation, root, at);
                return;
            }
            self.repeated += size;
        }
        let partners: Vec<String> = p
            .card
            .unions
            .iter()
            .filter_map(|u| u.partner.as_ref())
            .map(|q| format!(r#"<span class="partner">⚭ {}</span>"#, person_link(q)))
            .collect();
        let head = format!(
            r#"<span class="gen">{generation}.</span> {} {}"#,
            person_link(&p.card.person),
            partners.join(" ")
        );
        if !has_children {
            self.s.push_str("<div");
            self.here.insert(id, self.s.len());
            let _ = write!(self.s, r#" class="node">{head}</div>"#);
            return;
        }
        let folded = before.is_some() && !again;
        self.s.push_str("<details");
        self.here.insert(id, self.s.len());
        let _ = write!(
            self.s,
            r#" class="node{}"{}><summary>{head}</summary><div class="children">"#,
            if folded { " again" } else { "" },
            if generation < 4 && !folded {
                " open"
            } else {
                ""
            }
        );
        for u in &p.card.unions {
            for ch in &u.children {
                self.node(ch.id, generation + 1, again || folded);
            }
        }
        self.s.push_str("</div></details>");
    }
}

// ── tabulka ──

fn first_event<'a>(p: &'a Person, kind: &str) -> Option<&'a CardEvent> {
    p.card
        .events
        .iter()
        .filter(|e| e.kind == kind)
        .max_by_key(|e| e.primary)
}

fn sort_key(text: &str) -> String {
    point(text)
        .map(|d| d.sort_key().to_string())
        .unwrap_or_default()
}

fn table(c: &Ctx) -> SiteFile {
    let mut s = format!(
        r##"<h1>{}</h1><input class="filter" type="search" placeholder="{f}…" aria-label="{f}" data-filter="#tabulka tbody tr"><p class="note">{}</p><div class="table-box"><div class="table-wrap"><table id="tabulka" class="sortable"><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th data-type="num">{}</th></tr></thead><tbody>"##,
        l10n("web.table.title"),
        l10n("web.table.sort_hint"),
        l10n("table.surname"),
        l10n("table.given"),
        l10n("event.birth"),
        l10n("table.birth_place"),
        l10n("event.death"),
        l10n("table.death_place"),
        l10n("web.table.age"),
        f = l10n("web.table.filter"),
    );
    for p in &c.m.people {
        let b = first_event(p, "birth");
        let d = first_event(p, "death");
        let bd = b.map(|e| e.date.as_str()).unwrap_or("");
        let dd = d.map(|e| e.date.as_str()).unwrap_or("");
        let years = age_of(p, c.m.today);
        // „nejméně 41“ se řadí podle čísla
        let sort = years.map(|y| y.known().to_string()).unwrap_or_default();
        let a = years.map(Years::count).unwrap_or_default();
        let _ = write!(
            s,
            r#"<tr><td>{}</td><td><a href="{}">{}</a></td><td data-sort="{}">{}</td><td>{}</td><td data-sort="{}">{}</td><td>{}</td><td data-sort="{sort}">{a}</td></tr>"#,
            h(p.surname()),
            person_url(p.id()),
            h(if p.summary.given.trim().is_empty() {
                crate::i18n::text("common.no_name")
            } else {
                &p.summary.given
            }),
            sort_key(bd),
            h(bd),
            h(b.map(|e| e.place.as_str()).unwrap_or("")),
            sort_key(dd),
            h(dd),
            h(d.map(|e| e.place.as_str()).unwrap_or("")),
        );
    }
    s.push_str("</tbody></table></div></div>");
    c.page(
        "tabulka.html",
        "tabulka.html",
        crate::i18n::text("web.nav.table"),
        "table-page",
        &s,
    )
}

// ── strom ──

fn tree_page(c: &Ctx) -> SiteFile {
    c.page(
        "strom.html",
        "strom.html",
        crate::i18n::text("web.nav.tree"),
        "tree-page",
        &format!(
            r##"<div class="tree-bar"><h1 id="strom-nadpis">{}</h1>
<span class="tree-modes"><button data-mode="near">{}</button><button data-mode="wide">{}</button></span>
<label>{} <select id="strom-nahoru"><option>0</option><option>1</option><option>2</option><option selected>3</option><option>4</option><option>5</option><option>6</option></select></label>
<label>{} <select id="strom-dolu"><option>0</option><option>1</option><option selected>2</option><option>3</option><option>4</option><option>5</option></select></label>
<span class="zoom"><button id="strom-mensi" aria-label="{}">−</button><button id="strom-cely">{}</button><button id="strom-vetsi" aria-label="{}">+</button></span>
</div>
<div class="tree-frame"><div id="strom" class="tree" tabindex="0" aria-label="{}"></div></div>
<p class="note">{}</p>
<noscript><p>{}</p></noscript>"##,
            l10n("web.nav.tree"),
            l10n("web.tree.near"),
            l10n("web.tree.wide"),
            l10n("web.tree.ancestors"),
            l10n("web.tree.descendants"),
            l10n("web.tree.zoom_out"),
            l10n("web.tree.whole"),
            l10n("web.tree.zoom_in"),
            l10n("web.tree.aria"),
            l10n("web.tree.hint"),
            l10n("web.tree.needs_js"),
        ),
    )
}

// ── místa ──

fn places(c: &Ctx) -> SiteFile {
    // s volbou „jen obce“ jsou adresy pod svou obcí („Bratrouchov, č. 41“ → Bratrouchov)
    let towns = c.o.places_towns;
    let key_of = |place: &str| -> String {
        if towns {
            c.m.towns
                .get(place)
                .cloned()
                .unwrap_or_else(|| place.to_owned())
        } else {
            place.to_owned()
        }
    };
    // každá osoba (svazek) je u místa jednou: odkaz a výčet výskytů
    // [(druh, [adresy pod obcí])] v pořadí, v jakém se objevily
    type Uses = Vec<(String, Vec<String>)>;
    let mut map: BTreeMap<String, Vec<(String, Uses)>> = BTreeMap::new();
    // souřadnice oddílu: obce samotné, jinak první adresy v ní, která je má
    let mut coords: HashMap<String, (f64, f64)> = HashMap::new();
    let mut add = |place: &str, link: String, role: String| {
        let place = place.trim();
        if place.is_empty() {
            return;
        }
        let key = key_of(place);
        // u adresy pod obcí zůstane vidět její zbytek („Bratrouchov, č. 41“ → „č. 41“)
        let address = if key != place {
            place
                .strip_prefix(key.as_str())
                .map(|rest| rest.trim_start_matches([',', ' ']))
                .filter(|rest| !rest.is_empty())
                .unwrap_or(place)
                .to_owned()
        } else {
            String::new()
        };
        if let Some(&xy) =
            c.m.coords
                .get(key.as_str())
                .or_else(|| c.m.coords.get(place))
        {
            coords.entry(key.clone()).or_insert(xy);
        }
        let entries = map.entry(key).or_default();
        let uses = match entries.iter().position(|(l, _)| *l == link) {
            Some(i) => &mut entries[i].1,
            None => {
                entries.push((link, Vec::new()));
                &mut entries.last_mut().expect("právě vloženo").1
            }
        };
        let addresses = match uses.iter().position(|(r, _)| *r == role) {
            Some(i) => &mut uses[i].1,
            None => {
                uses.push((role, Vec::new()));
                &mut uses.last_mut().expect("právě vloženo").1
            }
        };
        if !address.is_empty() && !addresses.contains(&address) {
            addresses.push(address);
        }
    };
    for p in &c.m.people {
        for e in &p.card.events {
            add(
                &e.place,
                person_link(&p.card.person),
                event_label(&e.kind).to_lowercase(),
            );
        }
    }
    for f in c.m.families.values() {
        let names: Vec<String> = f
            .partners
            .iter()
            .filter_map(|id| c.m.person(*id))
            .map(|p| person_link(&p.card.person))
            .collect();
        for e in &f.events {
            add(
                &e.place,
                format!(
                    r#"{} <a class="union" href="{}">({})</a>"#,
                    crate::i18n::join_and(names.clone()),
                    family_url(f.id),
                    l10n("web.union_link")
                ),
                event_label(&e.kind).to_lowercase(),
            );
        }
    }
    let mut names: Vec<&String> = map.keys().collect();
    names.sort_by(|a, b| cmp_cs(a, b));
    let mut s = format!(
        r##"<h1>{}</h1><input class="filter" type="search" placeholder="{f}…" aria-label="{f}" data-filter="#mista section">"##,
        l10n("web.nav.places"),
        f = l10n("web.places.filter"),
    );
    if names.is_empty() {
        let _ = write!(s, r#"<p class="note">{}</p>"#, l10n("web.places.none"));
    }
    // mapa míst se souřadnicemi: [název, šířka, délka, počet záznamů, kotva]
    let points: Vec<serde_json::Value> = names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let (lat, lon) = coords.get(name.as_str())?;
            Some(serde_json::json!([
                name,
                (lat * 1e5).round() / 1e5,
                (lon * 1e5).round() / 1e5,
                map[name.as_str()].len(),
                format!("misto-{}", i + 1)
            ]))
        })
        .collect();
    if c.o.sections.map && !points.is_empty() {
        let json = serde_json::to_string(&points)
            .unwrap_or_default()
            .replace("</", "<\\/");
        let _ = write!(
            s,
            r#"<div id="mapa" class="site-map" role="application" tabindex="0" aria-label="{label}" data-zoom-in="{zi}" data-zoom-out="{zo}" data-fit="{fit}" data-attribution="{attr}" data-file-note="{file_note}"></div><script>window.ATAVIA_MAP = {json};</script>"#,
            label = l10n("web.map.label"),
            zi = l10n("web.map.zoom_in"),
            zo = l10n("web.map.zoom_out"),
            fit = l10n("web.map.fit"),
            attr = l10n("web.map.attribution"),
            file_note = l10n("web.map.file_note"),
        );
    }
    // rejstřík písmen jako na stránce Osoby; sloupce jen v rámci písmena
    let mut letters: Vec<String> = Vec::new();
    for name in &names {
        let l = initial_cs(name);
        if letters.last() != Some(&l) {
            letters.push(l);
        }
    }
    if letters.len() > 1 {
        s.push_str(r#"<nav class="letters">"#);
        for l in &letters {
            let _ = write!(s, r##"<a href="#m-{0}">{0}</a>"##, h(l));
        }
        s.push_str("</nav>");
    }
    s.push_str(r#"<div id="mista">"#);
    let mut letter: Option<String> = None;
    for (i, name) in names.into_iter().enumerate() {
        let l = initial_cs(name);
        if letter.as_deref() != Some(l.as_str()) {
            if letter.is_some() {
                s.push_str("</div>");
            }
            let _ = write!(
                s,
                r#"<h2 class="letter" id="m-{0}">{0}</h2><div class="columns letter-group">"#,
                h(&l)
            );
            letter = Some(l);
        }
        let _ = write!(
            s,
            r#"<section class="place" id="misto-{}"><h3>{}{}</h3><ul>"#,
            i + 1,
            h(name),
            map_link(name, coords.get(name.as_str()).copied(), c.o.maps)
        );
        for (link, uses) in &map[name] {
            let text = uses
                .iter()
                .map(|(role, addresses)| {
                    if addresses.is_empty() {
                        role.clone()
                    } else {
                        format!("{role} {}", crate::i18n::join_and(addresses.clone()))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(
                s,
                r#"<li>{link} <span class="role">· {}</span></li>"#,
                h(&text)
            );
        }
        s.push_str("</ul></section>");
    }
    if letter.is_some() {
        s.push_str("</div>");
    }
    s.push_str("</div>");
    c.page(
        "mista.html",
        "mista.html",
        crate::i18n::text("web.nav.places"),
        "places-page",
        &s,
    )
}

// ── fotky, dokumenty, soubory ──

fn media_title(item: &super::model::Media) -> String {
    let title = item.info.title.trim();
    if title.is_empty() {
        let kind = match item.info.kind.as_str() {
            "photo" => "web.media.photo",
            "document" => "web.media.document",
            _ => "web.media.file",
        };
        format!("{} {}", crate::i18n::text(kind), item.info.id)
    } else {
        title.to_string()
    }
}

fn media_thumb(c: &Ctx, item: &super::model::Media) -> String {
    let id = item.info.id;
    let title = media_title(item);
    let visual = if is_image(c.m, id) {
        format!(r#"<img src="{}" alt="" loading="lazy">"#, c.thumb(id))
    } else {
        format!(
            r#"<span class="file-icon">{}</span>"#,
            h(&c.m
                .exts
                .get(&id)
                .cloned()
                .unwrap_or_default()
                .to_uppercase())
        )
    };
    format!(
        r#"<a class="thumb{}" href="{}">{visual}<span class="caption">{}{}</span></a>"#,
        // fotku otevře prohlížeč přes celou obrazovku, bez skriptů vede odkaz na její stránku
        if is_image(c.m, id) { " image" } else { "" },
        media_page_url(id),
        h(&title),
        if item.info.year.trim().is_empty() {
            String::new()
        } else {
            format!(
                r#" <span class="years">{}</span>"#,
                h(item.info.year.trim())
            )
        }
    )
}

fn kind_label(kind: &str) -> String {
    l10n(match kind {
        "photo" => "web.media.photo",
        "document" => "web.media.document",
        _ => "web.media.file",
    })
}

fn gallery(c: &Ctx, kind: &str, href: &str, title: &str) -> SiteFile {
    let mut s = format!(r#"<h1>{}</h1><div class="gallery">"#, h(title));
    for item in c.media_of(kind) {
        s.push_str(&media_thumb(c, item));
    }
    s.push_str("</div>");
    c.page(href, href, title, "gallery-page", &s)
}

fn media_page(c: &Ctx, item: &super::model::Media) -> SiteFile {
    let id = item.info.id;
    let title = media_title(item);
    let file = media_file(c.m, id);
    let mut s = format!(r#"<h1>{}</h1>"#, h(&title));
    if is_image(c.m, id) {
        let _ = write!(
            s,
            r#"<figure class="media-view"><a href="{file}"><img src="{file}" alt="{}"></a></figure>"#,
            h(&title)
        );
    }
    s.push_str(r#"<dl class="facts">"#);
    let _ = write!(
        s,
        "<dt>{}</dt><dd>{}</dd>",
        l10n("web.media.kind"),
        kind_label(&item.info.kind)
    );
    if !item.info.year.trim().is_empty() {
        let _ = write!(
            s,
            "<dt>{}</dt><dd>{}</dd>",
            l10n("web.media.year"),
            h(item.info.year.trim())
        );
    }
    let people: Vec<String> = item
        .people
        .iter()
        .filter_map(|id| c.m.person(*id))
        .map(|p| person_link(&p.card.person))
        .collect();
    if !people.is_empty() {
        let _ = write!(
            s,
            "<dt>{}</dt><dd>{}</dd>",
            l10n("web.nav.people"),
            people.join(", ")
        );
    }
    s.push_str("</dl>");
    if !item.info.comment.trim().is_empty() {
        let _ = write!(
            s,
            r#"<div class="comment">{}</div>"#,
            paragraphs(&item.info.comment)
        );
    }
    let _ = write!(
        s,
        r#"<p><a class="button" href="{file}" download>{}</a></p>"#,
        l10n("web.media.download")
    );
    let back = match item.info.kind.as_str() {
        "photo" => "fotografie.html",
        "document" => "dokumenty.html",
        _ => "soubory.html",
    };
    c.page(&media_page_url(id), back, &title, "media-page", &s)
}

// ── osoba ──

/// Tabulka událostí. Popisek má jen první z událostí stejného druhu jdoucích po sobě;
/// u dalších zůstane prázdná buňka a druh nese `aria-label` pro čtečky obrazovky.
fn events_table(events: &[CardEvent], c: &Ctx) -> String {
    let mut s = String::from(r#"<table class="events">"#);
    let mut previous = None;
    for e in events {
        let label = event_label(&e.kind);
        if previous.as_ref() == Some(&label) {
            let _ = write!(s, r#"<tr><th scope="row" aria-label="{}"></th>"#, h(&label));
        } else {
            let _ = write!(s, r#"<tr><th scope="row">{}</th>"#, h(&label));
        }
        s.push_str(&event_cell(e, c));
        s.push_str("</tr>");
        previous = Some(label);
    }
    s.push_str("</table>");
    s
}

fn event_cell(e: &CardEvent, c: &Ctx) -> String {
    format!("<td>{}</td>", event_text(e, c))
}

/// Popis, datum a místo události, odkaz do mapy a podrobnosti.
fn event_text(e: &CardEvent, c: &Ctx) -> String {
    let mut s = String::new();
    let mut parts = Vec::new();
    // víceřádková poznámka stojí pod údaji, aby se její řádky neslily; jednořádková je mezi nimi
    let (head, note) = crate::event_note::split(&e.kind, &e.description);
    let (first, below) = match note.contains('\n') || !head.is_empty() {
        true => (head, note),
        false => (note, ""),
    };
    if !first.is_empty() {
        parts.push(h(first));
    }
    let place = e.place.trim();
    let mut map = String::new();
    if !place.is_empty() {
        map = map_link(place, c.m.coords.get(place).copied(), c.o.maps);
        parts.push(format!(r#"<span class="place">{}</span>"#, h(place)));
    }
    if !e.date.trim().is_empty() {
        let date = format!(r#"<span class="date">{}</span>"#, h(e.date.trim()));
        // u bydliště je hodnotou místo, léta patří až za něj; jinde je datum před místem
        if e.kind == "residence" || place.is_empty() {
            parts.push(date);
        } else {
            parts.insert(parts.len() - 1, date);
        }
    }
    s.push_str(&parts.join(", "));
    s.push_str(&map);
    if !below.is_empty() {
        let lines: Vec<String> = below.lines().map(|l| h(l.trim())).collect();
        let _ = write!(s, r#"<div class="event-note">{}</div>"#, lines.join("<br>"));
    }
    for d in &e.details {
        if !d.value.trim().is_empty() {
            let _ = write!(
                s,
                r#"<div class="detail">{}: {}</div>"#,
                h(&detail_label(&d.kind, &e.kind)),
                h(d.value.trim())
            );
        }
    }
    s
}

/// Řádek časové osy.
struct Moment {
    date: Option<PartialDate>,
    /// Rok, jak se ukáže („1890“, „19xx“).
    year: String,
    kind: String,
    label: String,
    /// Věk osoby („28 let“), je-li známý.
    age: String,
    /// Obsah řádku (už HTML).
    text: String,
}

/// Události od úmrtí dál: do osy se před ně řadí i svatby a děti s datem, i když samy datum nemají.
fn after_life(kind: &str) -> bool {
    matches!(kind, "death" | "burial" | "cremation")
}

/// Datum „po 1908“?
fn after(text: &str) -> bool {
    matches!(
        GenDate::parse_legacy(text),
        Some(GenDate::Single {
            qualifier: DateQualifier::After,
            ..
        })
    )
}

/// Místo na časové ose; „po 1908“ je až za vším, co se v roce 1908 stalo.
fn axis_point(text: &str) -> Option<PartialDate> {
    let d = point(text)?;
    Some(if after(text) {
        PartialDate::ymd(d.year, d.month.unwrap_or(12), d.day.unwrap_or(31))
    } else {
        d
    })
}

fn whole_years(from: PartialDate, to: PartialDate) -> Option<i64> {
    age(from, to).map(i64::from)
}

/// Datum události, dá-li se s ním počítat.
fn dated(e: &CardEvent) -> Option<GenDate> {
    GenDate::parse_legacy(&e.date).filter(|d| d.ends().is_some())
}

/// Věk osoby: u zemřelé při úmrtí, u žijící dnes.
fn age_of(p: &Person, today: PartialDate) -> Option<Years> {
    let birth = first_event(p, "birth").and_then(dated)?;
    let to = match first_event(p, "death").and_then(dated) {
        Some(d) => d,
        None if p.living => GenDate::exact(today),
        None => return None,
    };
    years_of(&birth, &to, whole_years)
}

/// Časová osa života: události osoby, její svatby a narození vlastních dětí. Pořadí událostí
/// osoby zůstává, ostatní se mezi ně zařadí podle data.
fn timeline(c: &Ctx, p: &Person) -> String {
    let birth = first_event(p, "birth").and_then(|e| GenDate::parse_legacy(&e.date));
    // „po 1908“ konec života neurčuje, i pozdější událost mohla být ještě za života
    let death = first_event(p, "death")
        .filter(|e| !after(&e.date))
        .and_then(|e| point(&e.date));
    let key = |d: PartialDate| (d.year, d.month.unwrap_or(0), d.day.unwrap_or(0));
    // věk jen u toho, co se stalo za života
    let year = |e: &CardEvent| {
        GenDate::shown_year(&e.date)
            .map(|y| y.replace('\u{a0}', " "))
            .unwrap_or_default()
    };
    let aged = |kind: &str, e: &CardEvent| {
        let (Some(b), Some(at)) = (&birth, GenDate::parse_legacy(&e.date)) else {
            return String::new();
        };
        let Some((d, _)) = at.ends() else {
            return String::new();
        };
        if matches!(kind, "birth" | "baptism" | "burial" | "cremation")
            || death.is_some_and(|x| key(d) > key(x) && d.year != x.year)
        {
            return String::new();
        }
        match years_of(b, &at, whole_years) {
            Some(Years::Between(_, 0)) | None => String::new(),
            Some(years) => years.text(),
        }
    };
    let mut moments: Vec<Moment> = p
        .card
        .events
        .iter()
        .map(|e| {
            let date = axis_point(&e.date);
            Moment {
                date,
                year: year(e),
                kind: e.kind.clone(),
                label: event_label(&e.kind),
                age: aged(&e.kind, e),
                text: event_text(e, c),
            }
        })
        .collect();

    let mut others = Vec::new();
    for u in &p.card.unions {
        for e in &u.events {
            let Some(date) = axis_point(&e.date) else {
                continue;
            };
            let partner = u
                .partner
                .as_ref()
                .map(|q| format!("{} · ", person_name_link(q)))
                .unwrap_or_default();
            others.push(Moment {
                date: Some(date),
                year: year(e),
                kind: e.kind.clone(),
                label: event_label(&e.kind),
                age: aged(&e.kind, e),
                text: partner + &event_text(e, c),
            });
        }
        // děti, kterým osoba není vlastním rodičem, se jí nenarodily
        for ch in u
            .children
            .iter()
            .filter(|ch| !u.child_relations.contains_key(&ch.id))
        {
            let Some(e) = c.m.person(ch.id).and_then(|q| first_event(q, "birth")) else {
                continue;
            };
            let Some(date) = axis_point(&e.date) else {
                continue;
            };
            others.push(Moment {
                date: Some(date),
                year: year(e),
                kind: "child".into(),
                label: crate::i18n::text_sex("web.life.child_born", Some(ch.sex)).to_string(),
                age: aged("child", e),
                text: format!("{} · {}", person_name_link(ch), h(&date_place(e))),
            });
        }
    }
    others.sort_by_key(|x| x.date.map(key));
    for x in others {
        let at = moments
            .iter()
            .position(|y| match (y.date, x.date) {
                (Some(there), Some(this)) => key(there) > key(this),
                _ => after_life(&y.kind),
            })
            .unwrap_or(moments.len());
        moments.insert(at, x);
    }

    // popisek má každá událost: mezi roky by bez něj nebylo poznat, co se stalo
    // „po 1908“ potřebuje širší sloupec s rokem
    let wide = moments.iter().any(|x| x.year.contains(' '));
    let mut s = format!(
        r#"<ol class="timeline{}">"#,
        if wide { " wide" } else { "" }
    );
    for x in &moments {
        let _ = write!(
            s,
            r#"<li><span class="when">{}</span><div><b>{}</b>{}<div class="what">{}</div></div></li>"#,
            h(&x.year),
            h(&x.label),
            if x.age.is_empty() {
                String::new()
            } else {
                format!(r#" <span class="age">{}</span>"#, h(&x.age))
            },
            x.text
        );
    }
    s.push_str("</ol>");
    if moments.is_empty() { String::new() } else { s }
}

/// Osoba jako dlaždice s portrétem; `role` je vztah k osobě na stránce („otec“).
fn person_tile(c: &Ctx, r: &PersonRef, role: &str) -> String {
    let name = if r.name.trim().is_empty() {
        crate::i18n::text("common.no_name")
    } else {
        &r.name
    };
    let years = ref_years(r);
    let mut under = String::new();
    if !role.is_empty() {
        let _ = write!(under, r#"<span class="role">{}</span> "#, h(role));
    }
    if !years.is_empty() {
        let _ = write!(under, r#"<span class="years">{}</span>"#, h(&years));
    }
    format!(
        r#"<a class="who {}" href="{}">{}<span class="who-text"><b>{}</b><small>{under}</small></span></a>"#,
        sex_class(r.sex),
        person_url(r.id),
        c.portrait(r, "portrait small"),
        h(name)
    )
}

/// Skupina příbuzných s nadpisem (už HTML).
fn relatives(title: &str, tiles: &str) -> String {
    if tiles.is_empty() {
        return String::new();
    }
    format!(r#"<h3>{title}</h3><div class="relatives">{tiles}</div>"#)
}

/// Rodiče, partneři a děti osoby na úvodní stránku.
fn closest_family(c: &Ctx, p: &Person) -> String {
    let mut s = String::new();
    if let Some(f) = own_parents(p) {
        for (role, r) in [
            ("web.role.father", f.own_father()),
            ("web.role.mother", f.own_mother()),
        ] {
            if let Some(r) = r {
                s.push_str(&person_tile(c, r, crate::i18n::text(role)));
            }
        }
    }
    for u in &p.card.unions {
        if let Some(q) = &u.partner {
            let role = crate::i18n::text_sex(partner_role_key(&u.kind), Some(q.sex));
            s.push_str(&person_tile(c, q, role));
        }
    }
    for ch in p.card.unions.iter().flat_map(|u| &u.children) {
        let role = crate::i18n::text_sex("web.role.child", Some(ch.sex));
        s.push_str(&person_tile(c, ch, role));
    }
    s
}

/// Rodina osoby: rodiče, svazky s dětmi a sourozenci.
fn family_section(c: &Ctx, p: &Person) -> String {
    let card = &p.card;
    let mut s = String::new();
    for f in &card.parents {
        let mut tiles = String::new();
        for (role, relation, r) in [
            ("web.role.father", &f.father_relation, &f.father),
            ("web.role.mother", &f.mother_relation, &f.mother),
        ] {
            if let Some(r) = r {
                // liší-li se vztah k otci a k matce, je u toho, kdo není vlastní
                let role = match (f.common_relation(), parent_label(relation, r.sex)) {
                    (None, Some(label)) => label,
                    _ => crate::i18n::text(role),
                };
                tiles.push_str(&person_tile(c, r, role));
            }
        }
        s.push_str(&relatives(
            &h(&capitalize_first(relation_label(
                f.common_relation().unwrap_or("birth"),
            ))),
            &tiles,
        ));
    }
    for u in &card.unions {
        let marriage = u
            .events
            .iter()
            .find(|e| e.kind == "marriage")
            .map(date_place)
            .filter(|t| !t.is_empty())
            .map(|t| format!(r#" <span class="date">⚭ {}</span>"#, h(&t)))
            .unwrap_or_default();
        let title = format!(
            r#"<a href="{}">{}</a>{marriage}"#,
            family_url(u.family_id),
            union_label(&u.kind)
        );
        let mut tiles = String::new();
        if let Some(q) = &u.partner {
            let role = crate::i18n::text_sex(partner_role_key(&u.kind), Some(q.sex));
            tiles.push_str(&person_tile(c, q, role));
        }
        for ch in &u.children {
            let role = crate::i18n::text_sex("web.role.child", Some(ch.sex));
            tiles.push_str(&person_tile(c, ch, role));
        }
        if tiles.is_empty() {
            let _ = write!(s, "<h3>{title}</h3>");
        } else {
            s.push_str(&relatives(&title, &tiles));
        }
    }
    for f in &card.parents {
        for (title, list) in [
            ("web.family.siblings", &f.siblings),
            (
                "web.family.paternal_half_siblings",
                &f.paternal_half_siblings,
            ),
            (
                "web.family.maternal_half_siblings",
                &f.maternal_half_siblings,
            ),
        ] {
            let tiles: String = list.iter().map(|r| person_tile(c, r, "")).collect();
            s.push_str(&relatives(&l10n(title), &tiles));
        }
    }
    s
}

/// Vývod předků na tři generace (rodiče, prarodiče, praprarodiče).
fn pedigree(c: &Ctx, p: &Person) -> String {
    fn parents_of(m: &Model, id: PersonId) -> (Option<PersonRef>, Option<PersonRef>) {
        m.person(id)
            .and_then(own_parents)
            .map(|f| (f.own_father().cloned(), f.own_mother().cloned()))
            .unwrap_or((None, None))
    }
    let mut gens: Vec<Vec<Option<PersonRef>>> = vec![vec![Some(p.card.person.clone())]];
    for _ in 0..3 {
        let prev = gens.last().cloned().unwrap_or_default();
        let next: Vec<Option<PersonRef>> = prev
            .iter()
            .flat_map(|r| match r {
                Some(r) => {
                    let (f, m) = parents_of(c.m, r.id);
                    [f, m]
                }
                None => [None, None],
            })
            .collect();
        let unknown = |r: &PersonRef| c.m.person(r.id).is_some_and(father_unknown);
        if next.iter().all(Option::is_none) && !prev.iter().flatten().any(unknown) {
            break;
        }
        gens.push(next);
    }
    if gens.len() < 2 {
        return String::new();
    }
    let rows = 1 << (gens.len() - 1);
    let mut s = format!(
        r#"<section class="card pedigree-card" id="predci"><h2>{}</h2><div class="pedigree" style="--cols:{};--rows:{rows}">"#,
        l10n("web.tree.ancestors"),
        gens.len()
    );
    for (g, people) in gens.iter().enumerate() {
        let span = rows / people.len();
        for (i, r) in people.iter().enumerate() {
            let pos = format!(
                "grid-column:{};grid-row:{} / span {span}",
                g + 1,
                i * span + 1
            );
            match r {
                Some(r) => {
                    let _ = write!(
                        s,
                        r#"<div class="slot {}" style="{pos}">{}</div>"#,
                        sex_class(r.sex),
                        person_link(r)
                    );
                }
                // liché místo je matka, sudé otec osoby z předchozího sloupce
                None if g > 0
                    && i % 2 == 0
                    && gens[g - 1][i / 2]
                        .as_ref()
                        .and_then(|r| c.m.person(r.id))
                        .is_some_and(father_unknown) =>
                {
                    let _ = write!(
                        s,
                        r#"<div class="slot unknown" style="{pos}">{}</div>"#,
                        l10n("summary.father_unknown")
                    );
                }
                None => {
                    let _ = write!(s, r#"<div class="slot empty" style="{pos}"></div>"#);
                }
            }
        }
    }
    s.push_str("</div></section>");
    s
}

/// Vztah k hlavní osobě: krátce do záhlaví (čím jí osoba je) a oddíl s celou cestou a odkazy.
fn home_relation(c: &Ctx, p: &Person) -> Option<(String, String)> {
    let parent_name = |child: PersonId, parent: PersonId| {
        c.m.person(child)?.card.parents.iter().find_map(|f| {
            [
                (&f.father, &f.father_relation),
                (&f.mother, &f.mother_relation),
            ]
            .into_iter()
            .find_map(|(r, relation)| {
                let r = r.as_ref().filter(|r| r.id == parent)?;
                parent_label(relation, r.sex).map(str::to_string)
            })
        })
    };
    let full_siblings = |a: PersonId, b: PersonId| {
        c.m.person(a).is_some_and(|a| {
            let mut families = a.card.parents.iter();
            families.any(|f| f.siblings.iter().any(|s| s.id == b))
        })
    };
    let (name, steps) = c
        .home
        .as_ref()
        .and_then(|home| home.to(p.id(), parent_name, full_siblings))?;
    let path: Vec<String> = steps
        .iter()
        .filter_map(|step| {
            let r = &c.m.person(step.person)?.card.person;
            let who = if step.person == p.id() {
                let name = if r.name.trim().is_empty() {
                    crate::i18n::text("common.no_name")
                } else {
                    &r.name
                };
                format!("<strong>{}</strong>", h(name))
            } else {
                person_name_link(r)
            };
            let link = if step.link.is_empty() {
                l10n("web.relation.main")
            } else {
                h(&step.link)
            };
            Some(format!(r#"{who} <span class="role">({link})</span>"#))
        })
        .collect();
    let name = name
        .map(|n| format!(": <strong>{}</strong>", h(&n)))
        .unwrap_or_default();
    let title = format!("{}{name}", l10n("web.relation.title"));
    let section = format!(
        r#"<section class="card home-relation" id="vztah"><h2>{title}</h2><p>{}</p></section>"#,
        path.join(" — ")
    );
    Some((title, section))
}

/// Den z časové značky („2026-12-22T10:00:00Z“) jako „22. 12. 2026“.
fn stamp_day(stamp: Option<&str>) -> Option<String> {
    let mut parts = stamp?.get(..10)?.split('-').map(|p| p.parse::<u32>().ok());
    match (parts.next()??, parts.next()??, parts.next()??) {
        (y, m @ 1..=12, d @ 1..=31) if y > 0 => Some(format!("{d}. {m}. {y}")),
        _ => None,
    }
}

/// Řádek „Vloženo … · naposledy upraveno …“ dole na stránce osoby.
fn record_dates(card: &crate::card::PersonCard) -> String {
    let created = stamp_day(card.created_at.as_deref());
    // úpravy z téhož dne jsou ještě vkládání
    let changed = stamp_day(card.changed_at.as_deref()).filter(|d| created.as_ref() != Some(d));
    let parts: Vec<String> = created
        .map(|d| tr!("web.person.created", date = d))
        .into_iter()
        .chain(changed.map(|d| tr!("web.person.changed", date = d)))
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    format!(
        r#"<p class="note record-dates">{}</p>"#,
        h(&capitalize_first(&parts.join(" · ")))
    )
}

/// Popis pramene, s webovou adresou jako odkaz.
fn source_link(text: &str, url: &str) -> String {
    let web = url.starts_with("https://") || url.starts_with("http://");
    let text = h(if text.is_empty() { url } else { text });
    if web {
        format!(r#"<a href="{}" rel="noopener">{text}</a>"#, h(url))
    } else {
        text
    }
}

/// Seznam pramenů na konci stránky, u každého údaje, které dokládá.
fn source_list(sources: Option<&Vec<ListedSource>>) -> String {
    let Some(sources) = sources else {
        return String::new();
    };
    let items: String = sources
        .iter()
        .map(|x| {
            format!(
                r#"<li>{} <span class="proves">{}</span></li>"#,
                source_link(&x.text, &x.url),
                h(&x.labels.join(" · "))
            )
        })
        .collect();
    format!(
        r#"<section class="card" id="seznam-pramenu"><h2>{}</h2><ol class="source-list">{items}</ol></section>"#,
        l10n("bio.sources")
    )
}

/// Zápis z pramene: snímek přes šířku stránky, pod ním pramen a přepis.
fn scan_figure(x: &Scan) -> String {
    let title = x.labels.join(" · ");
    let mut s = format!(r#"<figure class="scan"><h3>{}</h3>"#, h(&title));
    for i in &x.images {
        let _ = write!(
            s,
            r#"<a{4} href="{0}"><img src="{0}" alt="{1}" width="{2}" height="{3}" loading="lazy"></a>"#,
            i.path,
            h(&title),
            i.width,
            i.height,
            // nízký výřez by na mobilu nebyl čitelný, tam se posouvá do stran
            if i.width >= 3 * i.height {
                r#" class="scan-strip""#
            } else {
                ""
            }
        );
    }
    let source = source_link(&x.source, &x.url);
    if !source.is_empty() {
        let _ = write!(s, "<figcaption>{source}</figcaption>");
    }
    if !x.transcript.is_empty() {
        let _ = write!(
            s,
            r#"<blockquote class="transcript">{}</blockquote>"#,
            paragraphs(&x.transcript)
        );
    }
    s.push_str("</figure>");
    s
}

fn scans_section(content: &str) -> String {
    format!(
        r#"<section class="card scans" id="prameny"><h2>{}</h2>{content}</section>"#,
        l10n("web.person.scans")
    )
}

/// Snímky pramenů osoby; snímky svatby jsou na stránce svazku, tady je na ně odkaz.
fn person_scans(c: &Ctx, p: &Person) -> String {
    let mut out: String = c
        .scans
        .people
        .get(&p.id())
        .into_iter()
        .flatten()
        .map(scan_figure)
        .collect();
    for u in &p.card.unions {
        for x in c.scans.families.get(&u.family_id).into_iter().flatten() {
            let mut title = x.labels.join(" · ");
            if let Some(q) = &u.partner {
                title = format!("{title} – {}", q.name);
            }
            let _ = write!(
                out,
                r#"<p class="scan-link"><a href="{}#prameny">{}</a></p>"#,
                family_url(u.family_id),
                h(&title)
            );
        }
    }
    if out.is_empty() {
        return out;
    }
    scans_section(&out)
}

fn person_page(c: &Ctx, p: &Person, i: usize) -> SiteFile {
    let card = &p.card;
    let r = &card.person;
    let mut s = String::from(r#"<article class="person-page">"#);

    // záhlaví
    let birth_name = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Birth)
        .map(|n| n.surname.trim())
        .filter(|sn| !sn.is_empty() && *sn != p.summary.surname.trim());
    // v nadpisu je rodné příjmení (volba Jména žen): pod ním příjmení po sňatku
    let married = p.summary.surname.trim();
    let show_married = crate::names::birth_surnames() && !married.is_empty();
    let _ = write!(
        s,
        r#"<header class="person-head {}">{}<div><h1>{}</h1>"#,
        sex_class(r.sex),
        c.portrait(r, "portrait"),
        h(&full_name(p))
    );
    if birth_name.is_some() && show_married {
        // „provdaná“ jen u ženy s manželstvím, jinak „později“
        let sex = if r.wedded { r.sex } else { Sex::Unknown };
        let _ = write!(
            s,
            r#"<p class="subtitle">{} {}</p>"#,
            l10n_sex("web.person.married_as", sex),
            h(married)
        );
    } else if let Some(bn) = birth_name {
        let _ = write!(
            s,
            r#"<p class="subtitle">{} {}</p>"#,
            l10n_sex("web.person.born_as", r.sex),
            h(bn)
        );
    }
    let birth = first_event(p, "birth");
    let death = first_event(p, "death");
    let mut life = Vec::new();
    if let Some(b) = birth.map(date_place).filter(|t| !t.is_empty()) {
        life.push(format!("* {}", h(&b)));
    }
    if let Some(d) = death.map(date_place).filter(|t| !t.is_empty()) {
        life.push(format!("† {}", h(&d)));
    }
    if let Some(a) = age_of(p, c.m.today).map(Years::text) {
        let a = if death.and_then(dated).is_some() {
            crate::i18n::fill(
                crate::i18n::text_sex("web.person.died_aged", Some(r.sex)),
                &[("age", &a)],
            )
        } else {
            a
        };
        life.push(h(&a));
    }
    if !life.is_empty() {
        let _ = write!(s, r#"<p class="life">{}</p>"#, life.join(" · "));
    }
    let relation = home_relation(c, p);
    if let Some((title, _)) = &relation {
        let _ = write!(
            s,
            r##"<p class="relation"><a href="#vztah">{title}</a></p>"##
        );
    }
    if c.nav.iter().any(|n| n.href == "strom.html") {
        let _ = write!(
            s,
            r#"<p class="to-tree"><a class="button" href="strom.html#{}">{}</a></p>"#,
            p.id(),
            l10n("web.show_in_tree")
        );
    }
    s.push_str("</div></header>");

    // oddíly stránky a k nim odkazy hned pod jménem
    let mut parts: Vec<(&str, String)> = Vec::new();
    let mut family_card = String::new();
    let family = family_section(c, p);
    if !family.is_empty() {
        let title = l10n("web.family.title");
        parts.push(("rodina", title.clone()));
        family_card = format!(
            r#"<section class="card family" id="rodina"><h2>{title}</h2>{family}</section>"#
        );
    }

    // vlevo život a údaje
    let mut left = String::new();
    let life = timeline(c, p);
    if !life.is_empty() {
        let title = l10n("web.person.life");
        let _ = write!(
            left,
            r#"<section class="card" id="zivot"><h2>{title}</h2>{life}{}</section>"#,
            lifespan(
                birth.map(|e| e.date.as_str()),
                death.map(|e| e.date.as_str()),
                p.living,
                c.m.today
            )
        );
        parts.push(("zivot", title));
    }

    // další jména a údaje
    let other_names: Vec<String> = card
        .names
        .iter()
        .filter(|n| n.kind != NameKind::Primary)
        .map(|n| {
            let kind = match n.kind {
                NameKind::Birth => l10n("web.name.birth"),
                NameKind::Married => l10n("web.name.married"),
                NameKind::Nickname => l10n("web.name.nickname"),
                NameKind::Primary => String::new(),
            };
            format!(
                "{} <span class=\"years\">({kind})</span>",
                h(format!("{} {}", n.given, n.surname).trim())
            )
        })
        .collect();
    if !card.attributes.is_empty() || !other_names.is_empty() {
        let title = l10n("web.person.facts");
        let _ = write!(
            left,
            r#"<section class="card" id="udaje"><h2>{title}</h2><dl class="facts">"#
        );
        parts.push(("udaje", title));
        if !other_names.is_empty() {
            let _ = write!(
                left,
                "<dt>{}</dt><dd>{}</dd>",
                l10n("web.person.other_names"),
                other_names.join("<br>")
            );
        }
        let mut previous = None;
        for a in &card.attributes {
            let v = a.value.trim();
            let value = match a.kind.as_str() {
                "email" => format!(r#"<a href="mailto:{0}">{0}</a>"#, h(v)),
                "phone" => format!(r#"<a href="tel:{}">{}</a>"#, h(&v.replace(' ', "")), h(v)),
                "web" => {
                    let url = if v.contains("://") {
                        v.to_string()
                    } else {
                        format!("https://{v}")
                    };
                    format!(r#"<a href="{}" rel="noopener">{}</a>"#, h(&url), h(v))
                }
                _ => h(v),
            };
            // víc údajů stejného druhu za sebou má společný popisek
            let label = attribute_label(&a.kind, a.label.as_deref());
            if previous.as_ref() != Some(&label) {
                let _ = write!(left, "<dt>{}</dt>", h(&label));
            }
            let _ = write!(left, "<dd>{value}</dd>");
            previous = Some(label);
        }
        left.push_str("</dl></section>");
    }

    // vpravo poznámky, matriky a média; dlouhý text by v užším sloupci stránku neúměrně
    // prodloužil, proto je pod oběma sloupci přes celou šířku
    let mut right = String::new();
    let mut long_notes = String::new();
    let mut long_parts = Vec::new();
    for (kind, anchor, title) in [
        ("note", "poznamky", "web.person.notes"),
        ("registry", "matriky", "web.person.registry"),
    ] {
        let notes: String = card
            .notes
            .iter()
            .filter(|n| n.kind == kind)
            .map(|n| paragraphs(&n.text))
            .collect();
        if !notes.is_empty() {
            let title = l10n(title);
            let long = is_long(
                card.notes
                    .iter()
                    .filter(|n| n.kind == kind)
                    .map(|n| n.text.as_str()),
            );
            let (place, list, class) = if long {
                (&mut long_notes, &mut long_parts, "card long")
            } else {
                (&mut right, &mut parts, "card")
            };
            let _ = write!(
                place,
                r#"<section class="{class}" id="{anchor}"><h2>{title}</h2>{notes}</section>"#
            );
            list.push((anchor, title));
        }
    }
    for (kind, anchor, title) in [
        ("photo", "fotografie", "web.nav.photos"),
        ("document", "dokumenty", "web.nav.documents"),
        ("file", "soubory", "web.files_title"),
    ] {
        let items: Vec<String> = card
            .media
            .iter()
            .filter(|x| {
                x.kind == kind
                    || (kind == "file" && !matches!(x.kind.as_str(), "photo" | "document"))
            })
            .filter_map(|x| c.m.media.get(&x.id))
            .map(|x| media_thumb(c, x))
            .collect();
        if !items.is_empty() {
            let title = l10n(title);
            let _ = write!(
                right,
                r#"<section class="card" id="{anchor}"><h2>{title}</h2><div class="gallery small">{}</div></section>"#,
                items.concat()
            );
            parts.push((
                anchor,
                format!(r#"{title} <span class="count">{}</span>"#, items.len()),
            ));
        }
    }
    parts.append(&mut long_parts);
    let scans = person_scans(c, p);
    if !scans.is_empty() {
        parts.push(("prameny", l10n("web.person.scans")));
    }
    let mut ancestors = if c.o.person_tree {
        pedigree(c, p)
    } else {
        String::new()
    };
    if !ancestors.is_empty() {
        parts.push(("predci", l10n("web.tree.ancestors")));
    }
    let sources = source_list(c.m.sources.people.get(&p.id()));
    if !sources.is_empty() {
        parts.push(("seznam-pramenu", l10n("bio.sources")));
    }

    if parts.len() > 1 {
        let _ = write!(
            s,
            r#"<nav class="jump" aria-label="{}">"#,
            l10n("web.person.parts")
        );
        for (anchor, title) in &parts {
            let _ = write!(s, r##"<a href="#{anchor}">{title}</a>"##);
        }
        s.push_str("</nav>");
    }
    s.push_str(&family_card);
    // vývod vyplní pravý sloupec, když v něm nic jiného není
    if right.is_empty() {
        right = std::mem::take(&mut ancestors);
    }
    if left.is_empty() || right.is_empty() {
        s.push_str(&left);
        s.push_str(&right);
    } else {
        let _ = write!(
            s,
            r#"<div class="person-grid"><div class="col">{left}</div><div class="col">{right}</div></div>"#
        );
    }
    s.push_str(&long_notes);
    s.push_str(&scans);
    s.push_str(&ancestors);
    if let Some((_, section)) = &relation {
        s.push_str(section);
    }
    s.push_str(&sources);
    s.push_str(&record_dates(card));

    // předchozí a další osoba v abecedním seznamu
    let prev = i.checked_sub(1).and_then(|j| c.m.people.get(j));
    let next = c.m.people.get(i + 1);
    s.push_str(r#"<nav class="pager">"#);
    if let Some(q) = prev {
        let _ = write!(
            s,
            r#"<a rel="prev" href="{}">← {}</a>"#,
            person_url(q.id()),
            h(&q.card.person.name)
        );
    }
    let _ = write!(s, r#"<a href="osoby.html">{}</a>"#, l10n("web.person_list"));
    if let Some(q) = next {
        let _ = write!(
            s,
            r#"<a rel="next" href="{}">{} →</a>"#,
            person_url(q.id()),
            h(&q.card.person.name)
        );
    }
    s.push_str("</nav></article>");
    c.page(
        &person_url(p.id()),
        "osoby.html",
        &full_name(p),
        "person",
        &s,
    )
}

/// Zabral by text v užším sloupci stránky osoby víc než asi půl obrazovky?
fn is_long<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    const LINE: usize = 50;
    const MAX_LINES: usize = 14;
    let lines: usize = texts
        .flat_map(str::lines)
        .map(|l| l.chars().count().div_ceil(LINE).max(1))
        .sum();
    lines > MAX_LINES
}

pub(crate) fn capitalize_first(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().chain(ch).collect(),
        None => String::new(),
    }
}

fn partner_role_key(kind: &str) -> &'static str {
    match kind {
        "married" => "web.role.spouse",
        "divorced" => "web.role.former_spouse",
        _ => "web.role.partner",
    }
}

// ── svazek ──

fn family_page(c: &Ctx, f: &super::model::Family) -> SiteFile {
    let partners: Vec<&Person> = f.partners.iter().filter_map(|id| c.m.person(*id)).collect();
    let title = partners
        .iter()
        .map(|p| p.card.person.name.clone())
        .collect::<Vec<_>>();
    let title = crate::i18n::join_and(title);
    let mut s = format!(
        r#"<article class="family-page"><p class="kicker">{}</p><h1>{}</h1><div class="couple">"#,
        union_label(&f.kind),
        h(&title)
    );
    for p in &partners {
        let _ = write!(
            s,
            r#"<div class="card partner-card">{}<div>{}</div></div>"#,
            c.portrait(&p.card.person, "portrait small"),
            person_link(&p.card.person)
        );
    }
    s.push_str("</div>");
    if !f.events.is_empty() {
        let _ = write!(
            s,
            r#"<section class="card"><h2>{}</h2>{}</section>"#,
            l10n("web.family.events"),
            events_table(&f.events, c)
        );
    }
    let children: Vec<PersonRef> = f
        .children
        .iter()
        .filter_map(|id| c.m.person(*id))
        .map(|p| p.card.person.clone())
        .collect();
    if !children.is_empty() {
        let tiles: String = children
            .iter()
            .map(|ch| {
                let role = crate::i18n::text_sex("web.role.child", Some(ch.sex));
                person_tile(c, ch, role)
            })
            .collect();
        let _ = write!(
            s,
            r#"<section class="card"><h2>{}</h2><div class="relatives">{tiles}</div></section>"#,
            l10n("web.family.children")
        );
    }
    if let Some(scans) = c.scans.families.get(&f.id).filter(|s| !s.is_empty()) {
        s.push_str(&scans_section(
            &scans.iter().map(scan_figure).collect::<String>(),
        ));
    }
    s.push_str(&source_list(c.m.sources.families.get(&f.id)));
    s.push_str("</article>");
    c.page(&family_url(f.id), "osoby.html", &title, "family", &s)
}
