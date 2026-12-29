//! Vějíř pokrytí předků na stránce Statistika: známí předci plnou barvou, neznámí světle
//! a místa nad otcem zapsaným jako neznámý šedě. Obyčejné SVG bez skriptů, barvy bere z tématu webu.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::calendar::pedigree::Parents;
use crate::card::PersonRef;
use crate::model::PersonId;

use super::html::{h, person_url, ref_years};

/// Nejvíc generací, které jsou ještě čitelné.
pub(crate) const MAX_GENERATIONS: u32 = 8;
const CENTER: f64 = 78.0;
const RING: f64 = 66.0;
/// Do které generace se do políčka vejde jméno.
const NAMED: u32 = 3;

/// Bod na kružnici; úhel ve stupních, 0 je vlevo a 180 vpravo.
fn point(r: f64, angle: f64) -> (f64, f64) {
    let a = (180.0 + angle).to_radians();
    (r * a.cos(), r * a.sin())
}

/// Výseč mezikruží.
fn sector(d: &mut String, r1: f64, r2: f64, a1: f64, a2: f64) {
    let (x1, y1) = point(r1, a1);
    let (x2, y2) = point(r2, a1);
    let (x3, y3) = point(r2, a2);
    let (x4, y4) = point(r1, a2);
    let _ = write!(
        d,
        "M{x1:.1} {y1:.1}L{x2:.1} {y2:.1}A{r2} {r2} 0 0 1 {x3:.1} {y3:.1}L{x4:.1} {y4:.1}A{r1} {r1} 0 0 0 {x1:.1} {y1:.1}Z"
    );
}

fn side(generation: u32, index: u64) -> &'static str {
    if index < 1 << (generation - 1) {
        "p"
    } else {
        "q"
    }
}

fn name(r: &PersonRef) -> &str {
    if r.name.trim().is_empty() {
        crate::i18n::text("common.no_name")
    } else {
        &r.name
    }
}

/// Jméno a roky do políčka; co se nevejde ani malým písmem, zkrátí se.
fn label(r: &PersonRef, x: f64, y: f64, angle: f64, width: f64) -> String {
    let full = name(r);
    let (first, last) = full.rsplit_once(' ').unwrap_or(("", full));
    let years = ref_years(r);
    let lines: Vec<(&str, &str)> = [(first, "n"), (last, "s"), (&years, "y")]
        .into_iter()
        .filter(|(t, _)| !t.is_empty())
        .collect();
    let mut s = format!(r#"<text transform="translate({x:.1} {y:.1}) rotate({angle:.1})">"#);
    for (i, (text, class)) in lines.iter().enumerate() {
        let count = text.chars().count().max(1);
        let size = (width / (count as f64 * 0.58)).clamp(8.5, 14.0);
        let room = (width / (size * 0.58)) as usize;
        let shown = if count > room {
            let cut: String = text.chars().take(room.saturating_sub(1)).collect();
            format!("{}…", cut.trim_end())
        } else {
            (*text).to_string()
        };
        let dy = (i as f64 - (lines.len() as f64 - 1.0) / 2.0) * 16.0 + 4.5;
        let _ = write!(
            s,
            r#"<tspan class="{class}" x="0" y="{dy:.1}" font-size="{size:.1}">{}</tspan>"#,
            h(&shown)
        );
    }
    s.push_str("</text>");
    s
}

/// `generations` je počet mezikruží, `person` vrátí osobu na webu.
pub(crate) fn coverage_fan<'a>(
    root: PersonId,
    generations: u32,
    parents: impl Fn(PersonId) -> Parents,
    person: impl Fn(PersonId) -> Option<&'a PersonRef>,
) -> String {
    let radius = CENTER + f64::from(generations) * RING;
    let mut known = String::new();
    // prázdná políčka jedné barvy jsou jedna cesta, aby stránka nenarostla
    let mut empty: BTreeMap<&str, String> = BTreeMap::new();
    let mut level: Vec<(u64, PersonId)> = vec![(0, root)];
    for g in 1..=generations {
        let step = 180.0 / (1u64 << g) as f64;
        let r1 = CENTER + f64::from(g - 1) * RING;
        let mut next = Vec::new();
        for (index, child) in level {
            let pair = parents(child);
            for (i, parent) in pair.known.into_iter().enumerate() {
                let place = index * 2 + i as u64;
                if let Some((id, r)) = parent.and_then(|id| Some((id, person(id)?))) {
                    let from = place as f64 * step;
                    let mut d = String::new();
                    sector(&mut d, r1, r1 + RING, from, from + step);
                    let years = ref_years(r);
                    let _ = write!(
                        known,
                        r#"<a href="{}"{}><path class="{}" d="{d}"/><title>{}{}{}</title>"#,
                        person_url(id),
                        if g > NAMED { r#" tabindex="-1""# } else { "" },
                        side(g, place),
                        h(name(r)),
                        if years.is_empty() { "" } else { " " },
                        h(&years)
                    );
                    if g <= NAMED {
                        let mid = from + step / 2.0;
                        let (x, y) = point(r1 + RING / 2.0, mid);
                        let width = (step.to_radians() * r1).min(150.0) * 0.98;
                        known.push_str(&label(r, x, y, mid - 90.0, width));
                    }
                    known.push_str("</a>");
                    next.push((place, id));
                    continue;
                }
                // prázdné místo a všechna místa nad ním
                let closed = i == 0 && pair.father_unknown;
                for above in g..=generations {
                    let width = 1u64 << (above - g);
                    let first = place * width;
                    let step = 180.0 / (1u64 << above) as f64;
                    let r1 = CENTER + f64::from(above - 1) * RING;
                    let d = empty
                        .entry(match (closed, side(above, first)) {
                            (true, _) => "closed",
                            (_, "p") => "p unknown",
                            _ => "q unknown",
                        })
                        .or_default();
                    if closed {
                        let from = first as f64 * step;
                        sector(d, r1, r1 + RING, from, from + step * width as f64);
                    } else {
                        for n in first..first + width {
                            let from = n as f64 * step;
                            sector(d, r1, r1 + RING, from, from + step);
                        }
                    }
                }
            }
        }
        level = next;
    }

    let mut s = format!(
        r#"<svg class="coverage-fan" viewBox="{:.0} {:.0} {:.0} {:.0}" role="group" aria-label="{}">"#,
        -radius - 4.0,
        -radius - 4.0,
        radius * 2.0 + 8.0,
        radius + 30.0,
        h(&tr!("web.stats.pedigree"))
    );
    for (class, d) in &empty {
        let _ = write!(s, r#"<path class="{class}" d="{d}"/>"#);
    }
    s.push_str(&known);
    // silnější mezery mezi čtvrtinami prarodičů
    if generations > 1 {
        for (from, angle) in [
            (CENTER + RING, 45.0),
            (CENTER, 90.0),
            (CENTER + RING, 135.0),
        ] {
            let (x1, y1) = point(from, angle);
            let (x2, y2) = point(radius, angle);
            let _ = write!(
                s,
                r#"<path class="ray" d="M{x1:.1} {y1:.1}L{x2:.1} {y2:.1}"/>"#
            );
        }
    }
    if let Some(r) = person(root) {
        let mut d = String::new();
        sector(&mut d, 0.0, CENTER, 0.0, 180.0);
        let _ = write!(
            s,
            r#"<a href="{}"><path class="root" d="{d}"/>{}</a>"#,
            person_url(root),
            label(r, 0.0, -CENTER * 0.42, 0.0, CENTER * 1.5)
        );
    }
    for g in 1..=generations {
        let r = CENTER + (f64::from(g) - 0.5) * RING;
        let _ = write!(
            s,
            r#"<text class="ring" x="{:.0}" y="19">{g}</text><text class="ring" x="{r:.0}" y="19">{g}</text>"#,
            -r
        );
    }
    let _ = write!(
        s,
        r#"</svg><p class="coverage-legend"><span><i class="p"></i><i class="q"></i>{}</span><span><i class="p unknown"></i><i class="q unknown"></i>{}</span>"#,
        h(&tr!("web.stats.fan_known")),
        h(&tr!("web.stats.fan_unknown"))
    );
    if empty.contains_key("closed") {
        let _ = write!(
            s,
            r#"<span><i class="closed"></i>{}</span>"#,
            h(&tr!("web.stats.fan_closed"))
        );
    }
    s.push_str("</p>");
    s
}
