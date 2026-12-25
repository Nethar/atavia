//! Kontrola vlastních rodokmenů na vlastním počítači. Nic nikam neposílá
//! a původní soubory jen čte.
//!
//! `cargo run --release -p atavia-core --example check_trees -- ~/cesta/ke/slozce`
//!
//! Projde složku (i podsložky), každý soubor .rodz, .rodx, .rod a .ancestry
//! otevře, převede, ukáže kartu, shrnutí a strom každé osoby, uloží do dočasného
//! souboru, znovu otevře a porovná. Vypíše jen počty, upozornění a chyby.

use std::path::{Path, PathBuf};
use std::time::Instant;

use atavia_core::{Store, TreeLine, TreeOptions};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
            ["rodz", "rodx", "rod", "ancestry", "atavia"].contains(&x.to_lowercase().as_str())
        }) {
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

fn check(path: &Path, password: Option<&str>, tmp: &Path) -> Result<String, String> {
    let start = Instant::now();
    let (store, warnings) = if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("ancestry"))
    {
        // kopie, aby se původní soubor nezměnil
        let copy = tmp.join("kopie.ancestry");
        std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
        (Store::open(&copy).map_err(|e| e.to_string())?, Vec::new())
    } else {
        let (s, r) = atavia_core::import_legacy_file(path, password).map_err(|e| e.to_string())?;
        (s, r.warnings)
    };
    let loaded = start.elapsed();
    let ids = store.person_ids().map_err(|e| e.to_string())?;
    for &id in &ids {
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
    }
    let saved = tmp.join("kontrola.ancestry");
    std::fs::remove_file(&saved).ok();
    store.save_as(&saved).map_err(|e| format!("uložení: {e}"))?;
    let reopened = Store::open(&saved).map_err(|e| format!("znovuotevření: {e}"))?;
    let broken = reopened.broken_links().map_err(|e| e.to_string())?;
    if !broken.is_empty() {
        return Err(format!("vadné odkazy: {broken:?}"));
    }
    if snapshot(&store)? != snapshot(&reopened)? {
        return Err("po uložení a znovuotevření se data liší".into());
    }
    let stats = store.stats().map_err(|e| e.to_string())?;
    let mut msg = format!(
        "{} osob, {} rodin, {} médií; načtení {:.1} s, celkem {:.1} s",
        stats.people,
        stats.families,
        stats.media,
        loaded.as_secs_f32(),
        start.elapsed().as_secs_f32()
    );
    for w in warnings {
        msg += &format!("\n      upozornění: {w}");
    }
    Ok(msg)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first() else {
        eprintln!("Použití: check_trees <složka s rodokmeny> [heslo]");
        std::process::exit(2);
    };
    let password = args.get(1).map(String::as_str);
    let mut list = Vec::new();
    files(Path::new(dir), &mut list);
    list.sort();
    let tmp = std::env::temp_dir().join(format!("atavia-kontrola-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("dočasná složka");
    let mut failed = 0;
    for path in &list {
        let name = path.strip_prefix(dir).unwrap_or(path).display();
        match check(path, password, &tmp) {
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
