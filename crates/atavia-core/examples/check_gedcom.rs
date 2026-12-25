//! Zátěžová kontrola importu GEDCOM na vlastním počítači. Nic nikam neposílá
//! a původní soubory jen čte.
//!
//! `cargo run --release -p atavia-core --example check_gedcom -- ~/cesta/ke/slozce`
//!
//! Projde složku (i podsložky), každý soubor .ged, .gdz a .zip naimportuje,
//! ukáže kartu, shrnutí a strom každé osoby, spustí přehledy celého rodokmenu
//! (místa, mapa, kontrola, duplicity, hledání), vyexportuje GEDCOM 5.5.1 i 7.0,
//! znovu naimportuje a porovná počty, uloží, znovu otevře a porovná.
//! Vypíše počty, časy nejpomalejších kroků, upozornění a chyby.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use atavia_core::gedcom::{GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::{Store, TreeLine, TreeOptions};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| ["ged", "gdz", "zip"].contains(&x.to_lowercase().as_str()))
        {
            out.push(p);
        }
    }
}

fn snapshot(s: &Store) -> Result<String, String> {
    let mut out = format!("{:?}", s.person_summaries().map_err(|e| e.to_string())?);
    for id in s.person_ids().map_err(|e| e.to_string())? {
        let mut card = s
            .person_card(id)
            .map_err(|e| e.to_string())?
            .ok_or("karta chybí")?;
        card.changed_at = None;
        out += &format!("{card:?}");
    }
    Ok(out)
}

/// Změří krok a zapamatuje si ho, pokud trval déle než 0,5 s.
fn timed<T>(
    slow: &mut Vec<(String, Duration)>,
    what: &str,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let start = Instant::now();
    let r = f().map_err(|e| format!("{what}: {e}"))?;
    let took = start.elapsed();
    if took > Duration::from_millis(500) {
        slow.push((what.to_string(), took));
    }
    Ok(r)
}

fn counts(s: &Store) -> Result<(i64, i64, i64), String> {
    let st = s.stats().map_err(|e| e.to_string())?;
    Ok((st.people, st.families, st.media))
}

fn check(path: &Path, tmp: &Path) -> Result<String, String> {
    let start = Instant::now();
    let mut slow = Vec::new();
    let opts = GedcomImportOptions::default();
    let (store, report) = timed(&mut slow, "import", || {
        atavia_core::gedcom::import_file(path, &opts).map_err(|e| e.to_string())
    })?;
    let loaded = start.elapsed();
    let ids = store.person_ids().map_err(|e| e.to_string())?;
    let mut worst = (Duration::ZERO, 0);
    for &id in &ids {
        let t = Instant::now();
        store
            .person_card(id)
            .map_err(|e| format!("karta {id}: {e}"))?;
        store
            .person_summary_text(id)
            .map_err(|e| format!("shrnutí {id}: {e}"))?;
        store
            .tree_graph(
                id,
                4,
                3,
                &TreeOptions {
                    siblings: true,
                    line: TreeLine::All,
                    ..Default::default()
                },
            )
            .map_err(|e| format!("strom {id}: {e}"))?;
        if t.elapsed() > worst.0 {
            worst = (t.elapsed(), id);
        }
    }
    let e = |e: atavia_core::StoreError| e.to_string();
    timed(&mut slow, "seznam osob", || {
        store.person_summaries().map_err(e)
    })?;
    let places = timed(&mut slow, "místa", || store.places_overview().map_err(e))?;
    let map = timed(&mut slow, "mapa", || store.map_data(None, None).map_err(e))?;
    timed(&mut slow, "kontrola", || store.check_tree().map_err(e))?;
    timed(&mut slow, "duplicity", || {
        store.find_duplicates().map_err(e)
    })?;
    timed(&mut slow, "doplňky seznamu", || {
        store.list_extras().map_err(e)
    })?;

    let before = counts(&store)?;
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let label = format!("export {version:?}");
        let exp = timed(&mut slow, &label, || {
            store
                .export_gedcom(&GedcomExportOptions {
                    version,
                    ..Default::default()
                })
                .map_err(e)
        })?;
        let file = tmp.join(format!("export-{version:?}.gdz"));
        std::fs::write(&file, exp.to_gedzip().map_err(e)?).map_err(|e| e.to_string())?;
        let (again, _) = timed(&mut slow, &format!("reimport {version:?}"), || {
            atavia_core::gedcom::import_file(&file, &opts).map_err(|e| e.to_string())
        })?;
        let after = counts(&again)?;
        if after != before {
            return Err(format!(
                "{label} a zpět: osoby/rodiny/média {before:?} → {after:?}"
            ));
        }
    }

    let saved = tmp.join("kontrola.atavia");
    std::fs::remove_file(&saved).ok();
    timed(&mut slow, "uložení", || store.save_as(&saved).map_err(e))?;
    let reopened = Store::open(&saved).map_err(|e| format!("znovuotevření: {e}"))?;
    let broken = reopened.broken_links().map_err(|e| e.to_string())?;
    if !broken.is_empty() {
        return Err(format!("vadné odkazy: {broken:?}"));
    }
    if snapshot(&store)? != snapshot(&reopened)? {
        return Err("po uložení a znovuotevření se data liší".into());
    }
    let mut msg = format!(
        "{} osob, {} rodin, {} událostí, {} médií, {} míst ({} na mapě); import {:.1} s, celkem {:.1} s, \
         nejpomalejší osoba {} ({} ms)",
        report.people,
        report.families,
        report.events,
        report.media,
        places.len(),
        map.places.len(),
        loaded.as_secs_f32(),
        start.elapsed().as_secs_f32(),
        worst.1,
        worst.0.as_millis()
    );
    for (what, took) in slow {
        msg += &format!("\n      pomalé: {what} {:.1} s", took.as_secs_f32());
    }
    let n = report.warnings.len();
    for w in report.warnings.iter().take(15) {
        msg += &format!("\n      upozornění: {w}");
    }
    if n > 15 {
        msg += &format!("\n      … a dalších {} upozornění", n - 15);
    }
    Ok(msg)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first() else {
        eprintln!("Použití: check_gedcom <složka se soubory GEDCOM>");
        std::process::exit(2);
    };
    let mut list = Vec::new();
    files(Path::new(dir), &mut list);
    list.sort();
    let tmp = std::env::temp_dir().join(format!("atavia-gedcom-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("dočasná složka");
    let mut failed = 0;
    for path in &list {
        let name = path.strip_prefix(dir).unwrap_or(path).display();
        let r = std::panic::catch_unwind(|| check(path, &tmp))
            .unwrap_or_else(|_| Err("program spadl (panic)".into()));
        match r {
            Ok(msg) => println!("OK     {name}: {msg}"),
            Err(e) => {
                failed += 1;
                println!("CHYBA  {name}: {e}");
            }
        }
    }
    std::fs::remove_dir_all(&tmp).ok();
    println!("\nZkontrolováno {} souborů, chyb: {failed}.", list.len());
    if failed > 0 {
        std::process::exit(1);
    }
}
