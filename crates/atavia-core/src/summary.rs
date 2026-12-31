//! Textová shrnutí osoby a svatby (jako v Ancestry 1): údaje, délka života
//! a manželství, znamení zvěrokruhu, příbuzní, bydliště, vzdělání, povolání.

use crate::calendar::age::{Years, earlier, ends, single, years_of};
use crate::card::{CardEvent, PersonCard, PersonRef, Union};
use crate::date::{GenDate, PartialDate};
use crate::edit::now_iso;
use crate::model::{FamilyId, NameKind, PersonId};
use crate::store::{Store, StoreError};
use crate::web::site::parent_label;

/// „otec neznámý“; je-li zapsaný jiný než vlastní otec, „vlastní otec neznámý“.
pub(crate) fn unknown_father(card: &PersonCard) -> String {
    if card.parents.iter().any(|f| f.father.is_some()) {
        tr!("summary.own_father_unknown")
    } else {
        tr!("summary.father_unknown")
    }
}

fn today() -> PartialDate {
    let s = now_iso();
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i32>().ok());
    PartialDate {
        year: n(0, 4).unwrap_or(2000),
        month: n(5, 7).map(|m| m as u8),
        day: n(8, 10).map(|d| d as u8),
    }
}

fn days_in_month(year: i32, month: u8) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

/// Doba mezi dvěma daty: „72 let, 3 měsíce a 5 dní“, při neúplných datech jen roky.
pub fn duration(from: PartialDate, to: PartialDate) -> Option<String> {
    if to.sort_key() < from.sort_key() {
        return None;
    }
    match (from.month, from.day, to.month, to.day) {
        (Some(m1), Some(d1), Some(m2), Some(d2)) => {
            let mut years = (to.year - from.year) as i64;
            let mut months = m2 as i64 - m1 as i64;
            let mut days = d2 as i64 - d1 as i64;
            if days < 0 {
                months -= 1;
                let (py, pm) = if m2 == 1 {
                    (to.year - 1, 12)
                } else {
                    (to.year, m2 - 1)
                };
                days += days_in_month(py, pm);
            }
            if months < 0 {
                years -= 1;
                months += 12;
            }
            let mut parts = vec![trn!("time.years", years)];
            if months > 0 {
                parts.push(trn!("time.months", months));
            }
            if days > 0 {
                parts.push(trn!("time.days", days));
            }
            Some(crate::i18n::join_and(parts))
        }
        _ => {
            let years = (to.year - from.year) as i64;
            Some(tr!("time.about", time = trn!("time.years", years)))
        }
    }
}

/// Doba mezi dvěma daty, z nichž některé může být rozmezí: „35–44 let“.
/// „před“ a „po“ dávají jen jednu hranici: „nejméně 41 let“.
fn duration_between(start: &GenDate, end: &GenDate) -> Option<String> {
    if !start.one_sided()
        && !end.one_sided()
        && let (Some(a), Some(b)) = (single(start.ends()?), single(end.ends()?))
    {
        return duration(a, b);
    }
    let whole = |a: PartialDate, b: PartialDate| {
        if b.sort_key() < a.sort_key() {
            return None;
        }
        let before = matches!((a.month, b.month), (Some(m1), Some(m2))
            if (m2, b.day.unwrap_or(31)) < (m1, a.day.unwrap_or(1)));
        Some(i64::from(b.year - a.year) - i64::from(before))
    };
    years_of(start, end, whole).map(Years::text)
}

/// Znamení zvěrokruhu podle dne a měsíce narození.
pub fn zodiac(month: u8, day: u8) -> String {
    const SIGNS: [(u8, u8, &str); 12] = [
        (1, 20, "capricorn"),
        (2, 19, "aquarius"),
        (3, 21, "pisces"),
        (4, 21, "aries"),
        (5, 22, "taurus"),
        (6, 22, "gemini"),
        (7, 23, "cancer"),
        (8, 23, "leo"),
        (9, 23, "virgo"),
        (10, 24, "libra"),
        (11, 23, "scorpio"),
        (12, 22, "sagittarius"),
    ];
    let (m, until, sign) = SIGNS[(month.clamp(1, 12) - 1) as usize];
    let sign = if day < until {
        sign
    } else {
        SIGNS[(m % 12) as usize].2
    };
    crate::i18n::text_opt(&format!("zodiac.{sign}"))
        .unwrap_or(sign)
        .to_string()
}

fn first<'a>(events: &'a [CardEvent], kind: &str) -> Option<&'a CardEvent> {
    events
        .iter()
        .filter(|e| e.kind == kind)
        .max_by_key(|e| e.primary)
}

fn detail(e: &CardEvent, kind: &str) -> Vec<String> {
    e.details
        .iter()
        .filter(|d| {
            (d.kind == kind || kind == "witnesses" && d.kind == "witness")
                && !d.value.trim().is_empty()
        })
        .map(|d| d.value.trim().to_string())
        .collect()
}

fn with_life(p: &PersonRef) -> String {
    let year = |s: &Option<String>| s.as_deref().and_then(GenDate::shown_year);
    match (year(&p.birth), year(&p.death)) {
        (None, None) => p.name.clone(),
        (Some(b), None) => format!("{} (* {b})", p.name),
        (None, Some(d)) => format!("{} († {d})", p.name),
        (Some(b), Some(d)) => format!("{} ({})", p.name, GenDate::year_span(&b, &d)),
    }
}

fn date_place(e: &CardEvent) -> String {
    [e.date.trim(), e.place.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Konec soužití: rozvod, úmrtí dřív zesnulého partnera, nebo dnešek.
fn union_end(u: &Union, me: &PersonRef) -> Option<GenDate> {
    if let Some(d) = first(&u.events, "divorce").and_then(|e| GenDate::parse_legacy(&e.date)) {
        return Some(d);
    }
    if u.kind == "divorced" {
        return None;
    }
    let death = |p: &PersonRef| p.death.as_deref().and_then(GenDate::parse_legacy);
    let partner = u.partner.as_ref();
    let mine = if me.living { None } else { death(me) };
    let theirs = match partner {
        Some(p) if !p.living => death(p),
        _ => None,
    };
    let my_dead = !me.living;
    let their_dead = partner.is_some_and(|p| !p.living);
    match (my_dead, their_dead) {
        (false, false) => Some(GenDate::exact(today())),
        (true, true) => match (mine, theirs) {
            (Some(a), Some(b)) => earlier(a, b),
            _ => None,
        },
        (true, false) => mine,
        (false, true) => theirs,
    }
}

fn union_lines(u: &Union, me: &PersonRef, out: &mut Vec<String>) {
    let name = u
        .partner
        .as_ref()
        .map(with_life)
        .unwrap_or_else(|| tr!("common.unknown_partner"));
    let wedding = first(&u.events, "marriage");
    let mut line = format!("   {name}");
    if let Some(w) = wedding.filter(|w| !w.date.trim().is_empty()) {
        let dates = match first(&u.events, "divorce").filter(|d| !d.date.trim().is_empty()) {
            Some(d) => tr!(
                "summary.married_divorced",
                married = w.date.trim(),
                divorced = d.date.trim()
            ),
            None => tr!("summary.married", date = w.date.trim()),
        };
        line += &format!(" ({dates})");
    }
    out.push(line);
    if let (Some(start), Some(end)) = (
        wedding.and_then(|w| GenDate::parse_legacy(&w.date)),
        union_end(u, me),
    ) && let Some(d) = duration_between(&start, &end)
    {
        let still =
            u.kind != "divorced" && me.living && u.partner.as_ref().is_some_and(|p| p.living);
        out.push(format!("      {}", marriage_length(&d, still)));
    }
}

fn section(out: &mut Vec<String>, title: &str, lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    out.push(format!("{title}:"));
    out.extend(lines.into_iter().map(|l| format!("   {l}")));
    out.push(String::new());
}

/// „délka manželství: 40 let, trvá dodnes“
fn marriage_length(d: &str, still: bool) -> String {
    if still {
        tr!("summary.marriage_length_still", time = d)
    } else {
        tr!("summary.marriage_length", time = d)
    }
}

fn person_text(card: &PersonCard) -> String {
    let p = &card.person;
    let sex = Some(p.sex);
    let mut out = vec![p.name.clone()];
    let primary_given = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Primary)
        .map(|n| n.given.trim())
        .unwrap_or_default();
    // s rodným příjmením ve jménu se vypíše příjmení po sňatku
    let current = p.surname.trim();
    let birth_shown = crate::names::birth_surnames()
        && !current.is_empty()
        && !p.birth_surname.trim().is_empty()
        && current != p.birth_surname.trim();
    if birth_shown {
        // „příjmení po sňatku“ jen u vdané ženy, jinak „pozdější příjmení“
        let sex = sex.filter(|_| p.wedded);
        out.push(trs!("summary.married_name", sex, name = current));
    }
    for n in &card.names {
        let full = format!("{} {}", n.given, n.surname).trim().to_string();
        match n.kind {
            // rodné příjmení; křestní jméno jen tehdy, když se liší od současného
            NameKind::Birth
                if !n.surname.trim().is_empty()
                    && (n.given.trim().is_empty() || n.given.trim() == primary_given) =>
            {
                out.push(tr!("summary.birth_name", name = n.surname.trim()))
            }
            NameKind::Birth if !full.is_empty() => out.push(tr!("summary.birth_name", name = full)),
            NameKind::Nickname if !full.is_empty() => {
                out.push(tr!("summary.nickname", name = full))
            }
            _ => {}
        }
    }
    out.push(String::new());

    let mut life = Vec::new();
    let birth = first(&card.events, "birth");
    if let Some(b) = birth.filter(|b| !date_place(b).is_empty()) {
        life.push(trs!("summary.born", sex, what = date_place(b)));
        // den a měsíc stačí i bez celého roku („28.4.19xx“)
        if let Some((from, to)) = ends(&b.date)
            && (from.month, from.day) == (to.month, to.day)
            && let (Some(m), Some(d)) = (from.month, from.day)
        {
            life.push(tr!("summary.zodiac", sign = zodiac(m, d)));
        }
    }
    if let Some(b) = first(&card.events, "baptism").filter(|b| !date_place(b).is_empty()) {
        life.push(trs!("summary.baptized", sex, what = date_place(b)));
    }
    let death = first(&card.events, "death");
    if !p.living {
        if let Some(d) = death {
            let mut line = trs!("summary.died", sex, what = date_place(d));
            let cause = detail(d, "cause");
            if !cause.is_empty() {
                line += &format!(" ({})", cause.join(", "));
            }
            if !date_place(d).is_empty() || !cause.is_empty() {
                life.push(line);
            }
        }
        if let Some(b) = first(&card.events, "burial").filter(|b| !date_place(b).is_empty()) {
            life.push(trs!("summary.buried", sex, what = date_place(b)));
        }
    }
    let start = birth.and_then(|b| GenDate::parse_legacy(&b.date));
    let end = if p.living {
        Some(GenDate::exact(today()))
    } else {
        death.and_then(|d| GenDate::parse_legacy(&d.date))
    };
    if let (Some(s), Some(e)) = (start, end)
        && let Some(d) = duration_between(&s, &e)
    {
        life.push(if p.living {
            tr!("summary.age", time = d)
        } else {
            tr!("summary.lifespan", time = d)
        });
    }
    if !life.is_empty() {
        out.extend(life);
        out.push(String::new());
    }

    let mut lines = Vec::new();
    if card.father_unknown {
        lines.push(unknown_father(card));
    }
    // rodič zapsaný ve dvou rodinách (vlastní matka a otčím) jen jednou
    let mut listed = Vec::new();
    for fam in &card.parents {
        for (key, relation, parent) in [
            ("summary.father", &fam.father_relation, &fam.father),
            ("summary.mother", &fam.mother_relation, &fam.mother),
        ] {
            let Some(r) = parent.as_ref().filter(|r| !listed.contains(&r.id)) else {
                continue;
            };
            listed.push(r.id);
            lines.push(match (parent_label(relation, r.sex), key) {
                (Some(label), _) => format!("{label}: {}", with_life(r)),
                (None, "summary.father") => tr!("summary.father", name = with_life(r)),
                (None, _) => tr!("summary.mother", name = with_life(r)),
            });
        }
    }
    if !lines.is_empty() {
        out.extend(lines);
        out.push(String::new());
    }
    if let Some(fam) = card.parents.first() {
        section(
            &mut out,
            &tr!("summary.siblings"),
            fam.siblings.iter().map(with_life).collect(),
        );
        section(
            &mut out,
            &tr!("summary.half_siblings"),
            fam.paternal_half_siblings
                .iter()
                .map(|s| tr!("summary.paternal", name = with_life(s)))
                .chain(
                    fam.maternal_half_siblings
                        .iter()
                        .map(|s| tr!("summary.maternal", name = with_life(s))),
                )
                .collect(),
        );
    }

    if !card.unions.is_empty() {
        out.push(format!("{}:", tr!("summary.partners")));
        for u in &card.unions {
            union_lines(u, p, &mut out);
        }
        out.push(String::new());
    }
    section(
        &mut out,
        &tr!("summary.children"),
        card.unions
            .iter()
            .flat_map(|u| u.children.iter())
            .map(with_life)
            .collect(),
    );

    for (kind, title) in [
        ("residence", tr!("summary.residence")),
        ("education", tr!("summary.education")),
        ("occupation", tr!("summary.occupation")),
    ] {
        let lines = card
            .events
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| {
                let what = [e.description.trim(), e.place.trim()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                if e.date.trim().is_empty() {
                    what
                } else {
                    format!("{what} ({})", e.date.trim())
                }
            })
            .filter(|s| !s.is_empty())
            .collect();
        section(&mut out, &title, lines);
    }

    let mut other = Vec::new();
    for at in &card.attributes {
        if !p.living && matches!(at.kind.as_str(), "email" | "phone" | "web") {
            continue;
        }
        let label = at.label.clone().unwrap_or_else(|| {
            crate::i18n::text_opt(&format!("summary.attr.{}", at.kind))
                .unwrap_or(&at.kind)
                .to_string()
        });
        other.push(format!("{label}: {}", at.value));
    }
    if let Some(b) = first(&card.events, "baptism") {
        let godparents = detail(b, "godparent");
        if !godparents.is_empty() {
            other.push(tr!("summary.godparents", names = godparents.join(", ")));
        }
    }
    // biřmování a popisy událostí („Křest: Josef“), které v přehledu života nahoře nejsou
    for kind in ["birth", "baptism", "confirmation", "death", "burial"] {
        if let Some(e) = first(&card.events, kind) {
            let when = if kind == "confirmation" {
                date_place(e)
            } else {
                String::new()
            };
            let what: Vec<&str> = [when.as_str(), e.description.trim()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if !what.is_empty() {
                let label = crate::i18n::event_label(kind);
                other.push(format!("{label}: {}", what.join(", ")));
            }
        }
    }
    // osoby u narození, křtu, biřmování, úmrtí a pohřbu (porodní bába, kdo křtil, biřmoval …)
    for (event, role, key) in [
        ("birth", "midwife", "summary.midwife"),
        ("baptism", "officiant", "summary.baptized_by"),
        ("confirmation", "officiant", "summary.confirmed_by"),
        ("death", "last_rites", "summary.last_rites"),
        ("burial", "officiant", "summary.buried_by"),
    ] {
        if let Some(e) = first(&card.events, event) {
            let names = detail(e, role);
            if !names.is_empty() {
                other.push(crate::i18n::fill(
                    crate::i18n::text(key),
                    &[("names", &names.join(", "))],
                ));
            }
        }
    }
    if !other.is_empty() {
        out.extend(other);
        out.push(String::new());
    }
    for (kind, title) in [
        ("registry", tr!("summary.registry")),
        ("note", tr!("summary.notes")),
    ] {
        let texts: Vec<&str> = card
            .notes
            .iter()
            .filter(|n| n.kind == kind && !n.text.trim().is_empty())
            .map(|n| n.text.trim())
            .collect();
        if !texts.is_empty() {
            out.push(format!("{title}:"));
            out.extend(texts.into_iter().map(String::from));
            out.push(String::new());
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

impl Store {
    /// Textové shrnutí osoby (k uložení nebo vytištění).
    pub fn person_summary_text(&self, id: PersonId) -> Result<Option<String>, StoreError> {
        Ok(self.person_card(id)?.map(|c| person_text(&c)))
    }

    /// Textové shrnutí svatby či svazku z pohledu osoby `person`.
    pub fn union_summary_text(
        &self,
        person: PersonId,
        family: FamilyId,
    ) -> Result<Option<String>, StoreError> {
        let Some(card) = self.person_card(person)? else {
            return Ok(None);
        };
        let Some(u) = card.unions.iter().find(|u| u.family_id == family) else {
            return Ok(None);
        };
        let me = &card.person;
        let partner = u.partner.as_ref();
        let mut out = vec![tr!(
            "summary.couple",
            a = with_life(me),
            b = partner
                .map(with_life)
                .unwrap_or_else(|| tr!("common.unknown_partner"))
        )];
        out.push(String::new());
        out.push(match u.kind.as_str() {
            "married" => tr!("summary.kind_married"),
            "divorced" => tr!("summary.kind_divorced"),
            _ => tr!("summary.kind_partners"),
        });
        if let Some(w) = first(&u.events, "marriage") {
            if !date_place(w).is_empty() {
                out.push(tr!("summary.wedding", what = date_place(w)));
            }
            let officiant = detail(w, "officiant");
            if !officiant.is_empty() {
                out.push(tr!("summary.officiant", names = officiant.join(", ")));
            }
            let witnesses = detail(w, "witnesses");
            if !witnesses.is_empty() {
                out.push(tr!(
                    "summary.witnesses",
                    names = crate::witness::join(&witnesses)
                ));
            }
        }
        if let Some(d) = first(&u.events, "divorce").filter(|d| !date_place(d).is_empty()) {
            out.push(tr!("summary.divorce", what = date_place(d)));
        }
        if let (Some(start), Some(end)) = (
            first(&u.events, "marriage").and_then(|w| GenDate::parse_legacy(&w.date)),
            union_end(u, me),
        ) && let Some(d) = duration_between(&start, &end)
        {
            let still = u.kind != "divorced" && me.living && partner.is_some_and(|p| p.living);
            out.push(marriage_length(&d, still));
        }
        out.push(String::new());
        if u.children.is_empty() {
            out.push(tr!("summary.no_children"));
        } else {
            out.push(tr!("summary.common_children", n = u.children.len()));
            out.extend(u.children.iter().map(|c| format!("   {}", with_life(c))));
        }
        Ok(Some(out.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_signs() {
        assert_eq!(
            duration(PartialDate::ymd(1900, 3, 15), PartialDate::ymd(1972, 6, 20)).unwrap(),
            "72 let, 3 měsíce a 5 dní"
        );
        assert_eq!(
            duration(PartialDate::ymd(2000, 1, 31), PartialDate::ymd(2001, 1, 31)).unwrap(),
            "1 rok"
        );
        assert_eq!(
            duration(PartialDate::year(1900), PartialDate::year(1950)).unwrap(),
            "asi 50 let"
        );
        assert!(duration(PartialDate::year(1950), PartialDate::year(1900)).is_none());
        assert_eq!(zodiac(3, 15), "Ryby");
        assert_eq!(zodiac(3, 21), "Beran");
        assert_eq!(zodiac(12, 25), "Kozoroh");
        assert_eq!(zodiac(1, 19), "Kozoroh");
        assert_eq!(zodiac(1, 20), "Vodnář");
    }
}
