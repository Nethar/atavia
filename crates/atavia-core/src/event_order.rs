//! Pořadí událostí osoby podle data: mezi křtem a úmrtím jdou události chronologicky.
//! Řadí se až při čtení, uložené pořadí (`event.position`) se nemění.

use std::collections::HashMap;

/// Bydliště, vzdělání a povolání: jejich vzájemné pořadí si uživatel určuje sám (šipkami),
/// stejné jako `PERIOD_KINDS` v `periods.ts`.
const PERIOD_KINDS: [&str; 3] = ["residence", "education", "occupation"];

/// Druhy s pevným místem na začátku a na konci života (viz `EVENT_ORDER` v `card.rs`).
const FIXED_KINDS: [&str; 6] = [
    "birth",
    "baptism",
    "death",
    "cremation",
    "burial",
    "probate",
];

/// Seřadí události podle data; na vstupu jsou už v pořadí `EVENT_ORDER` a pak podle zadání.
///
/// Událost bez data zůstane hned za událostí, za kterou byla. Bydliště, vzdělání a povolání
/// si drží pořadí mezi sebou a mezi ostatní se zařadí podle data. Stejné pravidlo pro události
/// na kartě má `byDate` v `eventOrder.ts`.
pub(crate) fn by_date<T>(
    events: Vec<T>,
    kind: impl Fn(&T) -> &str,
    sort_key: impl Fn(&T) -> Option<i64>,
) -> Vec<T> {
    // poslední událost s datem v každé skupině: (datum, pořadí)
    let mut last: HashMap<&str, (i64, usize)> = HashMap::new();
    let mut keys: Vec<Option<(i64, usize)>> = Vec::with_capacity(events.len());
    for (i, e) in events.iter().enumerate() {
        let kind = kind(e);
        if FIXED_KINDS.contains(&kind) {
            keys.push(None);
            continue;
        }
        let period = PERIOD_KINDS.iter().find(|k| **k == kind);
        let anchor = last
            .entry(period.copied().unwrap_or(""))
            .or_insert((i64::MIN, 0));
        match sort_key(e) {
            Some(key) if period.is_none() || key >= anchor.0 => *anchor = (key, i),
            _ => {}
        }
        keys.push(Some(*anchor));
    }
    // pevné druhy zůstanou na svých místech, ostatní se seřadí mezi sebou
    let slots: Vec<usize> = (0..events.len()).filter(|i| keys[*i].is_some()).collect();
    let mut sorted = slots.clone();
    sorted.sort_by_key(|i| (keys[*i], *i));
    let mut order: Vec<usize> = (0..events.len()).collect();
    for (slot, from) in slots.into_iter().zip(sorted) {
        order[slot] = from;
    }
    let mut events: Vec<Option<T>> = events.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|from| events[from].take())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Ev = (&'static str, Option<i64>, u8);

    fn sorted(list: &[Ev]) -> Vec<u8> {
        let once = by_date(list.to_vec(), |e| e.0, |e| e.1);
        let ids: Vec<u8> = once.iter().map(|e| e.2).collect();
        let twice = by_date(once, |e| e.0, |e| e.1);
        assert_eq!(ids, twice.iter().map(|e| e.2).collect::<Vec<_>>());
        ids
    }

    #[test]
    fn events_between_baptism_and_death_follow_dates() {
        let list = [
            ("birth", Some(1919), 0),
            ("baptism", Some(1918), 1),
            ("Vojna", Some(1955), 2),
            ("Úraz", Some(1950), 3),
            ("death", Some(1940), 4),
            ("burial", None, 5),
        ];
        assert_eq!(sorted(&list), [0, 1, 3, 2, 4, 5]);
    }

    #[test]
    fn undated_event_stays_after_its_neighbour() {
        let list = [
            ("a", None, 0),
            ("b", Some(1955), 1),
            ("c", None, 2),
            ("d", Some(1950), 3),
        ];
        assert_eq!(sorted(&list), [0, 3, 1, 2]);
    }

    #[test]
    fn periods_keep_their_own_order() {
        let list = [
            ("residence", Some(1960), 0),
            ("residence", Some(1920), 1),
            ("a", Some(1955), 2),
            ("b", None, 3),
            ("occupation", Some(1930), 4),
        ];
        assert_eq!(sorted(&list), [4, 2, 3, 0, 1]);
    }
}
