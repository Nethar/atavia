//! Popis události: u povolání, vzdělání a obecné události je první řádek hlavní údaj („kovář“)
//! a další řádky poznámka (stejně se zapisují do GEDCOM). U ostatních událostí je celý popis poznámka.

/// Hlavní údaj a poznámka události (obojí oříznuté).
pub(crate) fn split<'a>(kind: &str, description: &'a str) -> (&'a str, &'a str) {
    let text = description.trim();
    if !matches!(kind, "occupation" | "education" | "event") {
        return ("", text);
    }
    match text.split_once('\n') {
        Some((head, rest)) => (head.trim(), rest.trim()),
        None => (text, ""),
    }
}

/// První řádek popisu, pro místa, kam se poznámka nevejde (box stromu, seznamy, statistika).
pub(crate) fn first_line(description: &str) -> &str {
    description.trim().lines().next().unwrap_or("").trim()
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty())
}

/// Řádky poznámky za sebou na jednom řádku, oddělené tečkou uprostřed jako na kartě osoby.
pub(crate) fn one_line(text: &str) -> String {
    lines(text).collect::<Vec<_>>().join(" · ")
}

/// Hlavní údaj, místo a datum události a za nimi poznámka: „kovář, Praha (1890) · vyučen u otce“.
pub(crate) fn with_place(kind: &str, description: &str, place: &str, date: &str) -> String {
    let (head, note) = split(kind, description);
    // poznámka jiných událostí stojí před místem
    let (first, after) = match head {
        "" => (one_line(note), String::new()),
        _ => (head.to_string(), one_line(note)),
    };
    let main = [first.as_str(), place.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let main = match (main.is_empty(), date.trim().is_empty()) {
        (_, true) => main,
        (true, false) => date.trim().to_string(),
        (false, false) => format!("{main} ({})", date.trim()),
    };
    if after.is_empty() {
        main
    } else {
        format!("{main} · {after}")
    }
}

/// Hlavní údaj a místo události a za nimi poznámka s původními řádky (časová osa životopisu).
/// Jednořádková poznámka bez hlavního údaje je hned za místem: „Písek, č. p. 5“.
pub(crate) fn place_then_note(kind: &str, description: &str, place: &str) -> String {
    let (head, note) = split(kind, description);
    let note = lines(note).collect::<Vec<_>>().join("\n");
    let main = [head, place.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let inline = head.is_empty() && !note.contains('\n');
    match (main.is_empty(), note.is_empty()) {
        (_, true) => main,
        (true, false) => note,
        (false, false) if inline => format!("{main}, {note}"),
        (false, false) => format!("{main}\n{note}"),
    }
}

/// Poznámka jako souvislý text: každý řádek je samostatná věta. Řádek končící čárkou, středníkem,
/// dvojtečkou nebo pomlčkou pokračuje na dalším.
pub(crate) fn sentences(note: &str) -> String {
    let mut out = String::new();
    let mut open = false;
    for line in lines(note) {
        if !out.is_empty() {
            out.push(' ');
        }
        if open {
            out.push_str(line);
        } else {
            out.push_str(&crate::web::site::capitalize_first(line));
        }
        open = line.ends_with([',', ';', ':', '-', '–']);
        let closed = line
            .trim_end_matches(['"', '“', '”', '»', ')', '\''])
            .ends_with(['.', '!', '?', '…']);
        if !open && !closed {
            out.push('.');
        }
    }
    if open {
        // poslední řádek už nemá kde pokračovat
        out.truncate(out.trim_end_matches([',', ';', ':', '-', '–', ' ']).len());
        out.push('.');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_and_note() {
        assert_eq!(
            split("occupation", " kovář\nvyučen\nu otce "),
            ("kovář", "vyučen\nu otce")
        );
        assert_eq!(split("education", "gymnázium"), ("gymnázium", ""));
        assert_eq!(split("baptism", "a\nb"), ("", "a\nb"));
        assert_eq!(first_line("kovář\r\nvyučen"), "kovář");
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn note_as_sentences() {
        assert_eq!(
            sentences("vyučen u otce\n\nMistr od 1890."),
            "Vyučen u otce. Mistr od 1890."
        );
        assert_eq!(
            sentences("sloužil v Praze,\npak ve Vídni"),
            "Sloužil v Praze, pak ve Vídni."
        );
        assert_eq!(sentences("konec,"), "Konec.");
        assert_eq!(sentences("(viz kronika.)"), "(viz kronika.)");
        assert_eq!(sentences(""), "");
    }

    #[test]
    fn on_one_line() {
        assert_eq!(
            with_place("occupation", "kovář\nvyučen\nu otce", "Praha", "1890"),
            "kovář, Praha (1890) · vyučen · u otce"
        );
        assert_eq!(
            with_place("residence", "č. p. 5", "Praha", ""),
            "č. p. 5, Praha"
        );
        assert_eq!(with_place("occupation", "", "", "1890"), "1890");
    }
    #[test]
    fn note_below_place() {
        for (kind, description, place, expected) in [
            (
                "occupation",
                "kovář\nvyučen\n\nu otce",
                "Praha",
                "kovář, Praha\nvyučen\nu otce",
            ),
            ("occupation", "kovář", "Praha", "kovář, Praha"),
            ("birth", "první\r\ndruhý", "Písek", "Písek\nprvní\ndruhý"),
            ("birth", "č. p. 5", "Písek", "Písek, č. p. 5"),
            ("birth", "první\ndruhý", "", "první\ndruhý"),
            ("birth", "", " Písek ", "Písek"),
        ] {
            assert_eq!(place_then_note(kind, description, place), expected);
        }
    }
}
