//! Čtení posunutého zápisu `.rod`, který ukládal program ve verzích 1.0.17 a 1.0.18.
//!
//! První čtyři řádky (hlavička s verzí) jsou čitelné. Za nimi je běžný tvar s klíči
//! v hranatých závorkách, ale každý bajt je zvětšený o 1: z `[jmeno]` je `\knfop^`
//! a z konce řádku `\r\n` bajty 0x0E 0x0B. Od verze 1.0.19 je soubor zase čitelný celý.

/// Počet čitelných řádků na začátku souboru.
const HEADER_LINES: usize = 4;

/// Řádky, podle kterých se pozná běžný zápis. Prázdný rodokmen má aspoň první dva.
const MARKS: [&[u8]; 4] = [b"<obecne>", b"[aktivni]", b"<osoba>", b"[cislo]"];

fn has_marks(body: &[u8]) -> bool {
    body.split(|b| *b == b'\n')
        .any(|line| MARKS.contains(&line.trim_ascii()))
}

/// Vrátí soubor v běžném zápisu, pokud je posunutý. O zápisu rozhoduje obsah, ne číslo verze.
pub(super) fn unshift(bytes: &[u8]) -> Option<Vec<u8>> {
    let start = bytes
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == b'\n')
        .nth(HEADER_LINES - 1)?
        .0
        + 1;
    let (header, body) = bytes.split_at(start);
    if has_marks(body) {
        return None;
    }
    // konec řádku připsaný až za posunutý text
    let body = body.strip_suffix(b"\r\n").unwrap_or(body);
    let mut out = header.to_vec();
    for (i, b) in body.iter().enumerate() {
        // Tabulátor se posunul na znak konce řádku a Windows před něj při zápisu přidaly \r.
        if *b == b'\r' && body.get(i + 1) == Some(&b'\n') {
            continue;
        }
        out.push(b.wrapping_sub(1));
    }
    has_marks(&out[start..]).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &[u8] = b"Ancestry\r\nAutor\r\nverze 1.0.18\r\n\r\n";

    fn shifted(body: &[u8]) -> Vec<u8> {
        let mut out = HEADER.to_vec();
        out.extend(body.iter().map(|b| b.wrapping_add(1)));
        out
    }

    #[test]
    fn restores_all_bytes() {
        let body = b"<osoba>\r\n[jmeno]\r\nJan\tml. \xFF\r\n";
        let expected = [HEADER, body].concat();
        let file = shifted(body);
        assert_eq!(unshift(&file).unwrap(), expected);
        // tabulátor zapsaný jako konec řádku Windows a prázdný řádek navíc na konci
        let mut windows = Vec::new();
        for b in &file[HEADER.len()..] {
            if *b == b'\n' {
                windows.push(b'\r');
            }
            windows.push(*b);
        }
        let windows = [HEADER, &windows, b"\r\n"].concat();
        assert_eq!(unshift(&windows).unwrap(), expected);
    }

    #[test]
    fn leaves_other_files_alone() {
        assert!(unshift(&[HEADER, b"<obecne>\r\n[aktivni]\r\n0\r\n"].concat()).is_none());
        assert!(unshift(&[HEADER, b"cokoli jineho"].concat()).is_none());
        assert!(unshift(HEADER).is_none());
        assert!(unshift(b"").is_none());
    }
}
