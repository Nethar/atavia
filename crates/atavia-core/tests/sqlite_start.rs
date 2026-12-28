//! Souběžné první otevření databáze z víc vláken. Vlastní soubor, protože SQLite se připravuje
//! jen jednou za běh programu.
use atavia_core::sqlite;
use std::sync::Barrier;

#[test]
fn first_connections_from_more_threads_can_export() {
    let start = Barrier::new(16);
    std::thread::scope(|s| {
        for _ in 0..16 {
            s.spawn(|| {
                start.wait();
                let conn = sqlite::open_in_memory().unwrap();
                let known: bool = conn
                    .query_row(
                        "SELECT count(*) > 0 FROM pragma_function_list WHERE name = 'sqlcipher_export'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert!(known);
            });
        }
    });
}
