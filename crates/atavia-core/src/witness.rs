//! Svědci události. Každý člověk má vlastní údaj `witness` s celým textem („Josef Malý, rolník,
//! Tábor 7“). Starší údaj `witnesses` drží jedním textem, co bylo v Ancestry 1 v jednom políčku
//! („Adam, Bohumil“) nebo co starší verze načetly z GEDCOM; může v něm být i jediný člověk.

/// Je to údaj o svědcích, ať jednom, nebo všech v jednom textu?
pub(crate) fn is_witness(kind: &str) -> bool {
    matches!(kind, "witness" | "witnesses")
}

/// Druh údaje pro zobrazení a úpravy: `witnesses` s jediným člověkem je obyčejný `witness`.
pub(crate) fn kind_of(kind: String, value: &str, linked: bool) -> String {
    if kind == "witnesses" && (linked || is_one(value)) {
        "witness".into()
    } else {
        kind
    }
}

/// Části textu oddělené čárkou nebo středníkem; oddělovače v závorkách se nepočítají.
fn parts(text: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0usize, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' | ';' | '\n' if depth == 0 => {
                out.push(&text[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

/// Kolik slov části začíná velkým písmenem (bez textu v závorkách).
fn capitals(part: &str) -> usize {
    part.split('(')
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter(|w| w.chars().next().is_some_and(char::is_uppercase))
        .count()
}

fn starts_upper(part: &str) -> bool {
    part.chars().next().is_some_and(char::is_uppercase)
}

/// Spojka nebo znaménko mezi dvěma jmény („Adam a Bohumil“) v jazycích programu.
fn joins_names(part: &str) -> bool {
    part.split_whitespace().any(|w| {
        matches!(
            w.to_lowercase().as_str(),
            "a" | "i" | "y" | "e" | "et" | "und" | "u." | "and" | "&" | "+"
        )
    }) || part.contains('/')
}

/// Popisuje text jistě jen jednoho člověka? Za jménem smí být povolání malým písmenem a nakonec
/// jedno místo („Josef Malý, rolník, Tábor 7“). Nejasný text („Josef Malý, Česká Lípa“) ne.
pub(crate) fn is_one(text: &str) -> bool {
    if text.contains([';', '\n']) {
        return false;
    }
    let parts = parts(text);
    let Some((name, rest)) = parts.split_first() else {
        return false;
    };
    if joins_names(name) {
        return false;
    }
    let Some((last, middle)) = rest.split_last() else {
        return true;
    };
    if middle.iter().any(|p| starts_upper(p)) {
        return false;
    }
    if !starts_upper(last) {
        return true;
    }
    // poslední část je místo, ne další jméno: má číslo, nebo stojí za povoláním
    let number = last.chars().any(|c| c.is_ascii_digit());
    capitals(last) < 2 && !joins_names(last) && (number || !middle.is_empty() && capitals(name) > 1)
}

/// Lidé ve společném textu pro větu v životopise. Povolání a bydliště zůstanou u svého jména.
pub(crate) fn people(text: &str) -> Vec<String> {
    if is_one(text) {
        return vec![text.trim().to_string()];
    }
    if text.contains([';', '\n']) {
        return text
            .split([';', '\n'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
    }
    let parts = parts(text);
    let names_only = parts
        .iter()
        .all(|p| starts_upper(p) && !p.contains(|c: char| c.is_ascii_digit()));
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        let next = starts_upper(p)
            && (names_only || capitals(p) > 1 && !p.contains(|c: char| c.is_ascii_digit()));
        match out.last_mut() {
            Some(last) if !next => {
                last.push_str(", ");
                last.push_str(p);
            }
            _ => out.push(p.to_string()),
        }
    }
    out
}

/// Svědci za sebou v jednom řádku; mají-li v textu čárky, dělí je středník.
pub(crate) fn join<S: AsRef<str>>(people: &[S]) -> String {
    let comma = people.iter().any(|p| p.as_ref().contains(','));
    let people: Vec<&str> = people.iter().map(AsRef::as_ref).collect();
    people.join(if comma { "; " } else { ", " })
}

/// Kde v `all` začíná celá posloupnost `run`.
fn find_run(all: &[&str], run: &[&str]) -> Option<usize> {
    if run.is_empty() {
        return None;
    }
    all.windows(run.len()).position(|w| w == run)
}

/// Doplní svědka (nebo společný text více svědků) k údajům události, které ho ještě nemají.
/// Porovnávají se celí lidé: stejné povolání nebo bydliště dvou svědků nic nevynechá.
pub(crate) fn add(details: &mut Vec<(String, String)>, kind: &str, value: &str) {
    let value = value.trim();
    let new = parts(value);
    if new.is_empty() {
        return;
    }
    let own: Vec<(usize, bool, Vec<&str>)> = details
        .iter()
        .enumerate()
        .filter(|(_, (k, _))| is_witness(k))
        .map(|(i, (k, v))| (i, k == "witnesses", parts(v)))
        .collect();
    // už zapsaný: sám, ve společném textu, nebo s údaji, které k němu uživatel dopsal
    if own.iter().any(|(_, joint, p)| match find_run(p, &new) {
        Some(0) => true,
        Some(_) => *joint,
        None => false,
    }) {
        return;
    }
    if kind == "witness" {
        // starší verze vynechala povolání nebo bydliště, které měl i jiný svědek: doplní se
        let cut = own.iter().find(|(i, joint, p)| {
            let mut left = p.iter().peekable();
            let missing: Vec<&&str> = new
                .iter()
                .filter(|n| left.next_if(|l| l == n).is_none())
                .collect();
            *joint
                && p.first() == new.first()
                && left.peek().is_none()
                && missing
                    .iter()
                    .all(|m| own.iter().any(|(j, _, o)| j != i && o.contains(m)))
        });
        match cut.map(|c| c.0) {
            Some(i) => details[i] = (kind.into(), value.into()),
            None => details.push((kind.into(), value.into())),
        }
        return;
    }
    // ze společného textu se vynechají lidé, kteří už u události jsou
    let mut left = new.clone();
    for (_, _, p) in &own {
        let Some(at) = find_run(&left, p) else {
            continue;
        };
        let end = at + p.len();
        // „Josef Malý“ u události, v textu „Josef Malý, rolník“: povolání by zůstalo bez jména
        if left.get(end).is_none_or(|next| starts_upper(next)) {
            left.drain(at..end);
        }
    }
    if left.len() == new.len() {
        details.push((kind.into(), value.into()));
    } else if !left.is_empty() {
        let text = left.join(if value.contains(';') { "; " } else { ", " });
        details.push((kind.into(), text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_person_is_recognized() {
        for one in [
            "Josef",
            "Josef Malý",
            "Josef Malý, rolník",
            "Josef Malý, rolník a krejčí, Tábor",
            "Bedřich Horský (?), revírní myslivec, Lhota 1",
            "Josef Malý (rolník, Tábor č. 5)",
            "Josef Malý, Tábor 7",
        ] {
            assert!(is_one(one), "{one}");
        }
        for unclear in [
            "",
            "Adam, Bohumil",
            "Adam a Bohumil",
            "Adam Novák, Bohumil Malý",
            "Adam Novák; Bohumil",
            "Adam, rolník, Bohumil",
            "Adam Novák, rolník, Bohumil Malý, krejčí",
            "Josef Malý, Česká Lípa",
        ] {
            assert!(!is_one(unclear), "{unclear}");
        }
    }

    #[test]
    fn joint_text_is_split_into_people() {
        assert_eq!(
            people("Petr Malý, Pavel Velký"),
            ["Petr Malý", "Pavel Velký"]
        );
        assert_eq!(people("Adam, Bohumil"), ["Adam", "Bohumil"]);
        assert_eq!(
            people("Adam Novák, rolník, Tábor 7, Bohumil Malý, krejčí"),
            ["Adam Novák, rolník, Tábor 7", "Bohumil Malý, krejčí"]
        );
        assert_eq!(
            people("Josef Malý, rolník, Tábor"),
            ["Josef Malý, rolník, Tábor"]
        );
    }

    fn added(own: &[(&str, &str)], new: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut d: Vec<(String, String)> = own
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        for (k, v) in new {
            add(&mut d, k, v);
        }
        d
    }

    #[test]
    fn whole_people_are_compared() {
        let (adam, bohumil) = ("Adam Novák, rolník, Tábor", "Bohumil Malý, rolník, Tábor");
        let both = [("witness", adam), ("witness", bohumil)];
        let values = |d: Vec<(String, String)>| d.into_iter().map(|x| x.1).collect::<Vec<_>>();
        // stejné povolání i bydliště nic neubere
        assert_eq!(values(added(&[], &both)), [adam, bohumil]);
        // načtené starší verzí jedním textem
        let joint = format!("{adam}, {bohumil}");
        assert_eq!(added(&[("witnesses", &joint)], &both).len(), 1);
        // společný text k lidem, kteří už jsou zvlášť
        assert_eq!(added(&both, &[("witnesses", &joint)]).len(), 2);
        // starší verze u druhého vynechala, co měl i první
        let cut = [("witness", adam), ("witnesses", "Bohumil Malý")];
        assert_eq!(values(added(&cut, &both)), [adam, bohumil]);
        // dopsané povolání svědka nezdvojí
        assert_eq!(
            added(&[("witness", adam)], &[("witness", "Adam Novák")]).len(),
            1
        );
        // společný text z Ancestry 1
        let old = [("witnesses", "Adam, Bohumil")];
        assert_eq!(added(&old, &[("witness", "Bohumil")]).len(), 1);
        assert_eq!(added(&old, &[("witness", "Cyril")]).len(), 2);
        assert_eq!(
            values(added(&[("witness", "Adam")], &old)),
            ["Adam", "Bohumil"]
        );
        assert_eq!(
            values(added(
                &[("witness", "Adam Novák")],
                &[("witnesses", &joint)]
            )),
            ["Adam Novák", joint.as_str()]
        );
    }
}
