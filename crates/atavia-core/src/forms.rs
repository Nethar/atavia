//! Formuláře osob k tisku (jako „Formulář“ v Ancestry 1): všechny důležité
//! údaje osoby na stránce A4 s linkami, na které jde chybějící údaje dopsat
//! rukou. Formulář pro jednu osobu, pro všechny, pro osoby s méně než X %
//! vyplněných údajů, nebo prázdný. Výsledkem jsou stránky SVG, které
//! [`crate::render::svgs_to_pdf`] spojí do jednoho PDF.

use serde::{Deserialize, Serialize};

use crate::card::{CardEvent, PersonCard, PersonRef};
use crate::model::{NameKind, PersonId, Sex};
use crate::render::FONT_FAMILY;
use crate::store::{Store, StoreError};

/// Pro koho formuláře vytvořit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormSelection {
    /// Jedna osoba.
    Person { id: PersonId },
    /// Všechny osoby rodokmenu (podle jména).
    All,
    /// Osoby, které mají vyplněno méně než `percent` % důležitých údajů.
    Below { percent: u8 },
    /// Prázdný formulář k ručnímu vyplnění.
    Blank,
}

// Stránka A4 v pixelech SVG (1/96 palce).
const PAGE_W: f32 = 794.0;
const PAGE_H: f32 = 1123.0;
const MARGIN: f32 = 56.0;
const FOOTER: f32 = 40.0;
const VALUE_X: f32 = 170.0;

enum Row {
    Title(String),
    Section(String),
    Field(String, String),
    /// Dva údaje vedle sebe.
    Pair(String, String, String, String),
    /// Položka seznamu (prázdná = linka k dopsání).
    Item(String),
    Gap(f32),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Title(_) => 40.0,
            Row::Section(_) => 28.0,
            Row::Field(..) | Row::Pair(..) => 23.0,
            Row::Item(_) => 21.0,
            Row::Gap(h) => *h,
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Zkrátí text na počet znaků (odhad podle šířky).
fn fit(s: &str, width: f32, size: f32) -> String {
    let max = (width / (size * 0.52)).floor().max(4.0) as usize;
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

fn person_line(p: &PersonRef) -> String {
    let mut s = p.name.clone();
    let years = match (&p.birth, &p.death) {
        (Some(b), Some(d)) => format!(" (* {b}, † {d})"),
        (Some(b), None) => format!(" (* {b})"),
        (None, Some(d)) => format!(" († {d})"),
        _ => String::new(),
    };
    s.push_str(&years);
    s
}

fn first<'a>(events: &'a [CardEvent], kind: &str) -> Option<&'a CardEvent> {
    events.iter().find(|e| e.kind == kind)
}

fn detail(e: Option<&CardEvent>, kind: &str) -> String {
    e.map(|e| {
        // starší svědci jsou jedním textem („witnesses“), jinak každý zvlášť
        let values: Vec<&str> = e
            .details
            .iter()
            .filter(|d| d.kind == kind || kind == "witnesses" && d.kind == "witness")
            .map(|d| d.value.as_str())
            .collect();
        crate::witness::join(&values)
    })
    .unwrap_or_default()
}

fn date(e: Option<&CardEvent>) -> String {
    e.map(|e| e.date.clone()).unwrap_or_default()
}

fn place(e: Option<&CardEvent>) -> String {
    e.map(|e| e.place.clone()).unwrap_or_default()
}

/// Údaje události jako text (období, popis, místo), např. u bydliště.
fn period(e: &CardEvent) -> String {
    [e.date.as_str(), e.description.as_str(), e.place.as_str()]
        .iter()
        .filter(|s| !s.trim().is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

fn rows(card: Option<&PersonCard>) -> (String, Vec<Row>) {
    let mut r = Vec::new();
    let name = card.map(|c| c.person.name.clone()).unwrap_or_default();
    r.push(Row::Title(if name.is_empty() {
        tr!("form.title")
    } else {
        tr!("form.title_of", name = name)
    }));

    let names = card.map(|c| c.names.as_slice()).unwrap_or_default();
    let primary = names
        .iter()
        .find(|n| n.kind == NameKind::Primary)
        .or(names.first());
    let birth_name = names
        .iter()
        .find(|n| n.kind == NameKind::Birth)
        .map(|n| n.surname.clone())
        .unwrap_or_default();
    let full = primary
        .map(|n| {
            let full = [
                n.prefix_title.as_str(),
                n.given.as_str(),
                crate::names::shown_surname(&n.surname, &birth_name),
                n.suffix_title.as_str(),
            ]
            .iter()
            .filter(|s| !s.trim().is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
            // rodné příjmení má vlastní řádek, příjmení po sňatku by jinak chybělo
            let other = if crate::names::birth_surnames() {
                let (sex, wedded) =
                    card.map_or((Sex::Unknown, false), |c| (c.person.sex, c.person.wedded));
                crate::names::other_surname(&n.surname, &birth_name, sex, wedded)
            } else {
                String::new()
            };
            full + &other
        })
        .unwrap_or_default();
    let sex = match card.map(|c| c.person.sex) {
        Some(Sex::Male) => tr!("form.male"),
        Some(Sex::Female) => tr!("form.female"),
        _ => String::new(),
    };
    let id = card.map(|c| c.person.id.to_string()).unwrap_or_default();
    let ev = card.map(|c| c.events.as_slice()).unwrap_or_default();

    r.push(Row::Section(tr!("form.person")));
    r.push(Row::Field(tr!("form.full_name"), full));
    r.push(Row::Field(tr!("form.birth_surname"), birth_name));
    r.push(Row::Pair(tr!("form.sex"), sex, tr!("form.number"), id));

    r.push(Row::Section(tr!("form.birth_death")));
    let birth = first(ev, "birth");
    let baptism = first(ev, "baptism");
    let death = first(ev, "death");
    let burial = first(ev, "burial");
    r.push(Row::Pair(
        tr!("form.birth_date"),
        date(birth),
        tr!("form.place"),
        place(birth),
    ));
    r.push(Row::Pair(
        tr!("form.baptism_date"),
        date(baptism),
        tr!("form.place"),
        place(baptism),
    ));
    // porodní bába a kdo křtil jen vyplněné, aby se formulář vešel na stránku
    let (midwife, baptized_by) = (detail(birth, "midwife"), detail(baptism, "officiant"));
    if !midwife.is_empty() || !baptized_by.is_empty() {
        r.push(Row::Pair(
            tr!("form.midwife"),
            midwife,
            tr!("form.baptized_by"),
            baptized_by,
        ));
    }
    let living = card.is_some_and(|c| c.person.living) && death.is_none();
    if !living {
        let cause = {
            let d = detail(death, "cause");
            if d.is_empty() {
                death.map(|e| e.description.clone()).unwrap_or_default()
            } else {
                d
            }
        };
        r.push(Row::Pair(
            tr!("form.death_date"),
            date(death),
            tr!("form.place"),
            place(death),
        ));
        r.push(Row::Field(tr!("form.death_cause"), cause));
        r.push(Row::Pair(
            tr!("form.burial_date"),
            date(burial),
            tr!("form.place"),
            place(burial),
        ));
        let (last_rites, buried_by) = (detail(death, "last_rites"), detail(burial, "officiant"));
        if !last_rites.is_empty() || !buried_by.is_empty() {
            r.push(Row::Pair(
                tr!("form.last_rites"),
                last_rites,
                tr!("form.buried_by"),
                buried_by,
            ));
        }
    }

    r.push(Row::Section(tr!("form.parents")));
    let parents = card.and_then(|c| c.parents.first());
    r.push(Row::Field(
        tr!("form.father"),
        parents
            .and_then(|p| p.father.as_ref())
            .map(person_line)
            .unwrap_or_default(),
    ));
    r.push(Row::Field(
        tr!("form.mother"),
        parents
            .and_then(|p| p.mother.as_ref())
            .map(person_line)
            .unwrap_or_default(),
    ));

    r.push(Row::Section(tr!("form.partners")));
    let unions = card.map(|c| c.unions.as_slice()).unwrap_or_default();
    let mut children = Vec::new();
    for u in unions {
        let m = first(&u.events, "marriage");
        let d = first(&u.events, "divorce");
        r.push(Row::Field(
            tr!("form.partner"),
            u.partner.as_ref().map(person_line).unwrap_or_default(),
        ));
        r.push(Row::Pair(
            tr!("form.wedding_date"),
            date(m),
            tr!("form.place"),
            place(m),
        ));
        r.push(Row::Pair(
            tr!("form.officiant"),
            detail(m, "officiant"),
            tr!("form.witnesses"),
            detail(m, "witnesses"),
        ));
        r.push(Row::Field(tr!("form.divorce_date"), date(d)));
        r.push(Row::Gap(6.0));
        children.extend(u.children.iter().map(person_line));
    }
    // jeden prázdný svazek k dopsání
    r.push(Row::Field(tr!("form.partner"), String::new()));
    r.push(Row::Pair(
        tr!("form.wedding_date"),
        String::new(),
        tr!("form.place"),
        String::new(),
    ));
    r.push(Row::Pair(
        tr!("form.officiant"),
        String::new(),
        tr!("form.witnesses"),
        String::new(),
    ));

    r.push(Row::Section(tr!("form.children")));
    let blank_children = if children.is_empty() { 3 } else { 2 };
    r.extend(children.into_iter().map(Row::Item));
    r.extend((0..blank_children).map(|_| Row::Item(String::new())));

    for (kind, title) in [
        ("residence", tr!("form.residence")),
        ("education", tr!("form.education")),
        ("occupation", tr!("form.occupation")),
    ] {
        r.push(Row::Section(title));
        let items: Vec<_> = ev.iter().filter(|e| e.kind == kind).map(period).collect();
        let blank = if items.is_empty() { 2 } else { 1 };
        r.extend(items.into_iter().map(Row::Item));
        r.extend((0..blank).map(|_| Row::Item(String::new())));
    }

    r.push(Row::Section(tr!("form.notes")));
    let notes = card.map(|c| c.notes.as_slice()).unwrap_or_default();
    for n in notes {
        for line in n.text.lines().filter(|l| !l.trim().is_empty()) {
            r.push(Row::Item(line.trim().to_owned()));
        }
    }
    r.extend((0..3).map(|_| Row::Item(String::new())));
    (name, r)
}

/// Stránky SVG formuláře jedné osoby (bez osoby prázdný formulář).
pub fn form_pages(card: Option<&PersonCard>, filled: Option<u8>) -> Vec<String> {
    let (name, rows) = rows(card);
    // rozdělení na stránky
    let mut pages: Vec<Vec<&Row>> = vec![Vec::new()];
    let mut y = MARGIN;
    let bottom = PAGE_H - MARGIN - FOOTER;
    for row in &rows {
        let h = row.height();
        // nadpis oddílu nezůstane sám na konci stránky
        let need = if matches!(row, Row::Section(_)) {
            h + 50.0
        } else {
            h
        };
        if y + need > bottom && !pages.last().is_some_and(|p| p.is_empty()) {
            pages.push(Vec::new());
            y = MARGIN + 30.0;
        }
        pages.last_mut().expect("stránka").push(row);
        y += h;
    }
    let total = pages.len();
    let width = PAGE_W - 2.0 * MARGIN;
    let line = |out: &mut String, x1: f32, x2: f32, y: f32| {
        out.push_str(&format!(
            r##"<line x1="{x1}" y1="{y}" x2="{x2}" y2="{y}" stroke="#b8bcc4" stroke-width="0.8" stroke-dasharray="2 2"/>"##
        ));
    };
    pages
        .iter()
        .enumerate()
        .map(|(i, rows)| {
            let mut out = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{PAGE_W}" height="{PAGE_H}" viewBox="0 0 {PAGE_W} {PAGE_H}" font-family="{FONT_FAMILY}"><rect width="{PAGE_W}" height="{PAGE_H}" fill="#ffffff"/>"##
            );
            let mut y = MARGIN;
            if i > 0 {
                out.push_str(&format!(
                    r##"<text x="{MARGIN}" y="{}" font-size="11" fill="#6b717b">{}</text>"##,
                    y + 4.0,
                    esc(&fit(&tr!("form.continued", title = tr!("form.title_of", name = name)), width, 11.0))
                ));
                y += 30.0;
            }
            for row in rows {
                let x = MARGIN;
                match row {
                    Row::Title(t) => {
                        out.push_str(&format!(
                            r##"<text x="{x}" y="{}" font-size="22" font-weight="bold" fill="#1d2025">{}</text>"##,
                            y + 22.0,
                            esc(&fit(t, width, 22.0))
                        ));
                    }
                    Row::Section(t) => {
                        out.push_str(&format!(
                            r##"<text x="{x}" y="{}" font-size="13" font-weight="bold" fill="#2f5fb3">{}</text><line x1="{x}" y1="{}" x2="{}" y2="{}" stroke="#2f5fb3" stroke-width="0.8"/>"##,
                            y + 20.0,
                            esc(t),
                            y + 24.0,
                            x + width,
                            y + 24.0
                        ));
                    }
                    Row::Field(label, value) => {
                        let base = y + 17.0;
                        out.push_str(&format!(
                            r##"<text x="{x}" y="{base}" font-size="11" fill="#6b717b">{}</text>"##,
                            esc(label)
                        ));
                        out.push_str(&format!(
                            r##"<text x="{}" y="{base}" font-size="12.5" fill="#1d2025">{}</text>"##,
                            x + VALUE_X,
                            esc(&fit(value, width - VALUE_X, 12.5))
                        ));
                        line(&mut out, x + VALUE_X - 4.0, x + width, base + 4.0);
                    }
                    Row::Pair(l1, v1, l2, v2) => {
                        let base = y + 17.0;
                        let mid = x + VALUE_X + (width - VALUE_X) * 0.42;
                        let x2 = mid + 50.0;
                        out.push_str(&format!(
                            r##"<text x="{x}" y="{base}" font-size="11" fill="#6b717b">{}</text><text x="{}" y="{base}" font-size="12.5" fill="#1d2025">{}</text>"##,
                            esc(l1),
                            x + VALUE_X,
                            esc(&fit(v1, mid - x - VALUE_X - 10.0, 12.5))
                        ));
                        line(&mut out, x + VALUE_X - 4.0, mid - 8.0, base + 4.0);
                        out.push_str(&format!(
                            r##"<text x="{}" y="{base}" font-size="11" fill="#6b717b">{}</text><text x="{x2}" y="{base}" font-size="12.5" fill="#1d2025">{}</text>"##,
                            mid,
                            esc(l2),
                            esc(&fit(v2, x + width - x2, 12.5))
                        ));
                        line(&mut out, x2 - 4.0, x + width, base + 4.0);
                    }
                    Row::Item(t) => {
                        let base = y + 16.0;
                        out.push_str(&format!(
                            r##"<text x="{}" y="{base}" font-size="12.5" fill="#1d2025">{}</text>"##,
                            x + 12.0,
                            esc(&fit(t, width - 12.0, 12.5))
                        ));
                        line(&mut out, x + 8.0, x + width, base + 4.0);
                    }
                    Row::Gap(_) => {}
                }
                y += row.height();
            }
            let mut foot = String::from("Atavia 2");
            if let Some(f) = filled {
                foot.push_str(&tr!("form.filled", percent = f));
            }
            if total > 1 {
                foot.push_str(&tr!("form.page", page = i + 1, total = total));
            }
            out.push_str(&format!(
                r##"<text x="{MARGIN}" y="{}" font-size="9" fill="#8a8f98">{}</text></svg>"##,
                PAGE_H - MARGIN + 10.0,
                esc(&foot)
            ));
            out
        })
        .collect()
}

/// Nechá nejvýš `count` stránek a řekne, zda nějaké vypadly.
fn beginning(mut pages: Vec<String>, count: usize) -> (Vec<String>, bool) {
    let more = pages.len() > count;
    pages.truncate(count);
    (pages, more)
}

impl Store {
    /// Stránky formulářů pro vybrané osoby (prázdný seznam, když žádná osoba nevyhovuje).
    pub fn person_forms(&self, selection: FormSelection) -> Result<Vec<String>, StoreError> {
        Ok(self.person_forms_beginning(selection, usize::MAX)?.0)
    }

    /// Prvních `count` stránek formulářů a zda jsou i další. Načítá jen osoby, které se na ně
    /// vejdou, takže náhled nečeká na celý rodokmen.
    pub fn person_forms_beginning(
        &self,
        selection: FormSelection,
        count: usize,
    ) -> Result<(Vec<String>, bool), StoreError> {
        if selection == FormSelection::Blank {
            return Ok(beginning(form_pages(None, None), count));
        }
        let summaries = self.person_summaries()?;
        let ids: Vec<(PersonId, u8)> = match selection {
            FormSelection::Blank => Vec::new(),
            FormSelection::Person { id } => summaries
                .iter()
                .filter(|s| s.id == id)
                .map(|s| (s.id, s.filled))
                .collect(),
            FormSelection::All => summaries.iter().map(|s| (s.id, s.filled)).collect(),
            FormSelection::Below { percent } => summaries
                .iter()
                .filter(|s| s.filled < percent)
                .map(|s| (s.id, s.filled))
                .collect(),
        };
        let mut pages = Vec::new();
        for (id, filled) in ids {
            if pages.len() > count {
                break;
            }
            if let Some(card) = self.person_card(id)? {
                pages.extend(form_pages(Some(&card), Some(filled)));
            }
        }
        Ok(beginning(pages, count))
    }

    /// Počet osob, pro které by se formulář vytvořil (pro náhled ve volbách).
    pub fn person_forms_count(&self, selection: FormSelection) -> Result<usize, StoreError> {
        let s = self.person_summaries()?;
        Ok(match selection {
            FormSelection::Blank => 1,
            FormSelection::Person { id } => s.iter().filter(|p| p.id == id).count(),
            FormSelection::All => s.len(),
            FormSelection::Below { percent } => s.iter().filter(|p| p.filled < percent).count(),
        })
    }
}
