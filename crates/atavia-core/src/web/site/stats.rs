//! Statistika rodokmenu pro web (jen z údajů, které smějí na web).

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::calendar::StatPerson;
use crate::calendar::YearCalendar;
use crate::calendar::age::{Age, Moment};
use crate::calendar::births::{BirthPeriod, Births, birth_year, compute as count_births};
use crate::calendar::child_mortality::ChildDeath;
use crate::calendar::gregorian::{month_name, weekday_name};
use crate::calendar::highlights::{Ranked, Side, day_exists};
use crate::calendar::pedigree;
use crate::calendar::stats::{MAX_AGE, MAX_LIVING_AGE};
use crate::date::{GenDate, PartialDate};
use crate::model::{PersonId, Sex};

use super::MapProvider;
use super::fan;
use super::html::{h, map_link, person_link, person_name_link};
use super::model::{Model, Person, exact};
use crate::calendar::age::{ends, single};

/// Věk v celých letech mezi dvěma daty (bez měsíců se počítá jen z roků).
pub(crate) fn age(from: PartialDate, to: PartialDate) -> Option<i32> {
    let mut y = to.year - from.year;
    if let (Some(fm), Some(tm)) = (from.month, to.month)
        && (tm, to.day.unwrap_or(31)) < (fm, from.day.unwrap_or(1))
    {
        y -= 1;
    }
    (y >= 0).then_some(y)
}

/// Den v týdnu (0 = pondělí) podle gregoriánského kalendáře.
pub(crate) fn weekday(y: i32, m: u8, d: u8) -> usize {
    // počet dní od 1. 1. 1970 (algoritmus „days from civil“)
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    // 1. 1. 1970 byl čtvrtek
    (days + 3).rem_euclid(7) as usize
}

/// Datum hlavní události z očištěných údajů jako bod pro výpočet věku.
fn moment(date: Option<&str>) -> Option<Moment> {
    Moment::of(&GenDate::parse_legacy(date?)?)
}

/// Datum, které není rozmezí ani „před“ nebo „po“ (průměry z nich by byly nesmyslné).
fn known(text: &str) -> Option<PartialDate> {
    let date = GenDate::parse_legacy(text)?;
    if date.one_sided() {
        return None;
    }
    single(date.ends()?)
}

fn birth(p: &Person) -> Option<PartialDate> {
    p.card.person.birth.as_deref().and_then(known)
}

fn death(p: &Person) -> Option<PartialDate> {
    p.card.person.death.as_deref().and_then(known)
}

/// Nejdelší řada rodič → dítě mezi osobami na webu.
fn generations(m: &Model) -> usize {
    fn depth(
        m: &Model,
        id: PersonId,
        memo: &mut HashMap<PersonId, usize>,
        stack: &mut HashSet<PersonId>,
    ) -> usize {
        if let Some(&d) = memo.get(&id) {
            return d;
        }
        if !stack.insert(id) {
            return 0; // zacyklená data
        }
        let mut best = 0;
        if let Some(p) = m.person(id) {
            for u in &p.card.unions {
                for c in &u.children {
                    best = best.max(depth(m, c.id, memo, stack));
                }
            }
        }
        stack.remove(&id);
        memo.insert(id, best + 1);
        best + 1
    }
    let mut memo = HashMap::new();
    let mut stack = HashSet::new();
    m.people
        .iter()
        .map(|p| depth(m, p.id(), &mut memo, &mut stack))
        .max()
        .unwrap_or(0)
}

fn top_names<'a>(names: impl Iterator<Item = &'a str>, n: usize) -> Vec<(String, usize)> {
    let mut count: HashMap<String, usize> = HashMap::new();
    for name in names {
        let name = name.trim();
        if !name.is_empty() {
            *count.entry(name.to_string()).or_default() += 1;
        }
    }
    let mut v: Vec<_> = count.into_iter().filter(|(_, c)| *c > 1).collect();
    v.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| super::super::data::cmp_cs(&a.0, &b.0))
    });
    v.truncate(n);
    v
}

fn bars(title: &str, labels: &[String], counts: &[usize]) -> String {
    let max = counts.iter().copied().max().unwrap_or(0).max(1);
    let total: usize = counts.iter().sum();
    if total == 0 {
        return String::new();
    }
    let mut s = format!(
        r#"<section class="card"><h2>{}</h2><div class="bars">"#,
        h(title)
    );
    for (l, &c) in labels.iter().zip(counts) {
        let _ = write!(
            s,
            r#"<div class="bar"><span class="label">{}</span><span class="track"><span class="fill" style="width:{}%"></span></span><span class="count">{c}</span></div>"#,
            h(l),
            c * 100 / max
        );
    }
    s.push_str("</div></section>");
    s
}

/// Osoba s nejvyšším (`max`) nebo nejnižším věkem; při shodě zůstává první.
fn record<'a>(best: &mut Option<(Age, &'a Person)>, age: Age, person: &'a Person, max: bool) {
    if best.as_ref().is_none_or(|(b, _)| age.rank(b, max).is_lt()) {
        *best = Some((age, person));
    }
}

fn avg(v: &[i32]) -> Option<String> {
    (!v.is_empty()).then(|| {
        let a = v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64;
        tr!(
            "web.stats.avg_years",
            n = format!("{a:.1}").replace('.', crate::i18n::text("common.decimal_point"))
        )
    })
}

/// Žebříček: text položky (už jako HTML) a počet.
fn ranking(title: &str, rows: Vec<(String, String)>) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut s = format!(
        r#"<section class="card"><h2>{}</h2><ol class="names">"#,
        h(title)
    );
    for (text, count) in rows {
        let _ = write!(
            s,
            r#"<li>{text} <span class="years">{}</span></li>"#,
            h(&count)
        );
    }
    s.push_str("</ol></section>");
    s
}

/// Odkazy na osoby se jménem bez roků.
fn links(m: &Model, persons: &[StatPerson]) -> Vec<String> {
    persons
        .iter()
        .filter_map(|p| m.person(p.id))
        .map(|p| person_name_link(&p.card.person))
        .collect()
}

/// Čtyři krajní místa s osobami, které tam mají událost.
fn extremes(m: &Model, maps: MapProvider) -> String {
    /// Kolik osob je vidět rovnou, ostatní se rozbalí.
    const SHOWN: usize = 6;
    if m.highlights.extremes.is_empty() {
        return String::new();
    }
    let mut s = format!(
        r#"<h2 class="section">{}</h2><div class="extremes">"#,
        h(&tr!("web.stats.extremes"))
    );
    for e in &m.highlights.extremes {
        let side = match e.side {
            Side::North => tr!("web.stats.northernmost"),
            Side::South => tr!("web.stats.southernmost"),
            Side::East => tr!("web.stats.easternmost"),
            Side::West => tr!("web.stats.westernmost"),
        };
        let people = links(m, &e.persons);
        let (shown, rest) = people.split_at(people.len().min(SHOWN));
        let _ = write!(
            s,
            r#"<section class="card"><p class="kicker">{}</p><h3>{}{}</h3><p class="note">{}</p><p>{}</p>"#,
            h(&side),
            h(&e.place),
            map_link(&e.place, Some((e.lat, e.lon)), maps),
            h(&e.area.join(" · ")),
            shown.join(", ")
        );
        if !rest.is_empty() {
            let unlisted = e.count - people.len();
            let _ = write!(
                s,
                "<details><summary>{}</summary><p>{}{}</p></details>",
                h(&trn!("web.stats.more", e.count - SHOWN)),
                rest.join(", "),
                if unlisted > 0 {
                    format!(" {}", h(&trn!("web.stats.more", unlisted)))
                } else {
                    String::new()
                }
            );
        }
        s.push_str("</section>");
    }
    s.push_str("</div>");
    s
}

/// Kalendář roku s přepínačem Narození / Svatby / Úmrtí. Přepínání i jména u políček
/// (najetí myší, klepnutí) jsou jen v CSS, takže fungují i v jednom souboru bez skriptů.
fn year_calendar(m: &Model) -> String {
    let hl = &m.highlights;
    let all = [
        ("births", tr!("web.stats.births"), &hl.births),
        ("weddings", tr!("web.stats.weddings"), &hl.weddings),
        ("deaths", tr!("web.stats.deaths"), &hl.deaths),
    ];
    let Some(first) = all.iter().position(|(_, _, c)| c.total > 0) else {
        return String::new();
    };
    let mut s = format!(
        r#"<section class="card year-cal"><h2>{}</h2><p class="note">{}</p><p class="year-switch">"#,
        h(&tr!("web.stats.year_calendar")),
        h(&tr!("web.stats.year_calendar_note"))
    );
    for (i, (code, label, _)) in all.iter().enumerate() {
        let _ = write!(
            s,
            r#"<label><input type="radio" name="year-calendar" value="{code}"{}> {}</label>"#,
            if i == first { " checked" } else { "" },
            h(label)
        );
    }
    s.push_str("</p>");
    for (code, label, calendar) in all {
        let _ = write!(
            s,
            r#"<div class="year-panel {code}">{}</div>"#,
            year_table(m, &label, calendar)
        );
    }
    s.push_str("</section>");
    s
}

fn year_table(m: &Model, label: &str, c: &YearCalendar) -> String {
    /// Kolik záznamů ukáže bublina u políčka (další jen počtem).
    const SHOWN: usize = 20;
    // nejplnější měsíc a den v měsíci se zvýrazní
    let total = |n: usize, all: &[usize]| {
        let max = n > 0 && all.iter().all(|o| *o <= n);
        format!(
            r#"<td class="sum{}">{n}</td>"#,
            if max { " max" } else { "" }
        )
    };
    let mut s = format!(
        r#"<div class="year-scroll"><table class="year"><caption>{}</caption><thead><tr><th></th>"#,
        h(label)
    );
    for day in 1..=31 {
        let _ = write!(s, r#"<th scope="col">{day}</th>"#);
    }
    s.push_str(r#"<th scope="col">Σ</th></tr></thead><tbody>"#);
    for month in 1..=12u8 {
        let _ = write!(s, r#"<tr><th scope="row">{}</th>"#, h(&month_name(month)));
        for day in 1..=31u8 {
            if !day_exists(month, day) {
                s.push_str(r#"<td class="no">×</td>"#);
                continue;
            }
            let Some(d) = c.day(month, day) else {
                s.push_str("<td></td>");
                continue;
            };
            let _ = write!(
                s,
                r#"<td class="l{}" tabindex="0">{}<span class="tip"><b>{}</b>"#,
                d.level,
                d.count,
                h(&tr!(
                    "date.day_month",
                    day = day,
                    month = crate::i18n::indexed("month_of", month as usize)
                ))
            );
            for e in d.entries.iter().take(SHOWN) {
                let _ = write!(
                    s,
                    "<span>{} ({})</span>",
                    links(m, &e.persons).join(", "),
                    e.year
                );
            }
            if d.count > SHOWN {
                let _ = write!(
                    s,
                    "<span>{}</span>",
                    h(&trn!("web.stats.more", d.count - SHOWN))
                );
            }
            s.push_str("</span></td>");
        }
        s.push_str(&total(c.months[month as usize - 1], &c.months));
        s.push_str("</tr>");
    }
    s.push_str(r#"</tbody><tfoot><tr><th scope="row">Σ</th>"#);
    for n in &c.month_days {
        s.push_str(&total(*n, &c.month_days));
    }
    let percent = format!("{:.1}", c.days.len() as f64 * 100.0 / 366.0)
        .replace('.', crate::i18n::text("common.decimal_point"));
    let _ = write!(
        s,
        r#"<td class="sum">{}</td></tr></tfoot></table></div><p class="note filled">{}</p>"#,
        c.total,
        h(&trn!(
            "web.stats.days_filled",
            c.days.len(),
            percent = percent
        ))
    );
    s
}

/// Procenta s jedním desetinným místem („61,3“); nepatrný podíl se nezaokrouhlí na nulu.
fn percent_text(percent: f64) -> String {
    let point = crate::i18n::text("common.decimal_point");
    if percent > 0.0 && percent < 0.1 {
        return format!("< 0{point}1");
    }
    // polovina se zaokrouhluje nahoru jako v programu
    let text = format!("{:.1}", (percent * 10.0).round() / 10.0);
    text.strip_suffix(".0").unwrap_or(&text).replace('.', point)
}

/// Dětská úmrtnost: počty s procenty, po rozbalení odkazy na zemřelé děti.
fn child_mortality(m: &Model) -> String {
    let data = &m.highlights.child_mortality;
    if data.total == 0 {
        return String::new();
    }
    let mut s = format!(
        r#"<section class="card child-mortality"><h2>{}</h2>"#,
        h(&tr!("web.stats.child_mortality"))
    );
    let groups: [(String, &[ChildDeath]); 2] = [
        (tr!("web.stats.died_infant"), &data.infants),
        (tr!("web.stats.died_child"), &data.children),
    ];
    for (label, dead) in groups {
        let percent = percent_text(pedigree::percent(dead.len() as u64, data.total as u64));
        let head = format!(
            r#"{}: <strong>{}</strong> ({})"#,
            h(&label),
            dead.len(),
            h(&tr!("web.stats.percent", n = percent))
        );
        if dead.is_empty() {
            let _ = write!(s, "<p>{head}</p>");
            continue;
        }
        let _ = write!(s, r#"<details><summary>{head}</summary><ul>"#);
        for c in dead {
            if let Some(p) = m.person(c.person.id) {
                let _ = write!(
                    s,
                    r#"<li>{} <span class="years">· {}</span></li>"#,
                    person_link(&p.card.person),
                    h(&c.age)
                );
            }
        }
        s.push_str("</ul></details>");
    }
    let _ = write!(
        s,
        r#"<p class="note">{}</p></section>"#,
        h(&trn!("web.stats.child_mortality_note", data.total))
    );
    s
}

/// Zaplněnost vývodu hlavní osoby: souhrnná čísla, vějíř a pruhy po generacích. Počítá se jen z osob na webu.
fn pedigree_fill(m: &Model, main: Option<PersonId>) -> String {
    let Some(root) = main.and_then(|id| m.person(id)) else {
        return String::new();
    };
    let parents = |id| {
        let person = m.person(id);
        let family = person.and_then(super::pages::own_parents);
        pedigree::Parents {
            known: [
                family.and_then(|f| f.own_father()).map(|p| p.id),
                family.and_then(|f| f.own_mother()).map(|p| p.id),
            ],
            father_unknown: person.is_some_and(|p| p.card.father_unknown),
        }
    };
    let Ok(fill) = pedigree::compute(root.id(), |id| {
        Ok::<_, std::convert::Infallible>(parents(id))
    });
    if fill.generations.is_empty() {
        return String::new();
    }
    // vějíř má o generaci víc, než je známo, aby bylo vidět, kde se dá pokračovat
    let shown = (fill.generations.len() as u32 + 1).min(fan::MAX_GENERATIONS);
    let (known, expected) = fill
        .generations
        .iter()
        .chain(&fill.next)
        .filter(|g| g.generation <= shown)
        .fold((0, 0), |(k, e), g| (k + g.known, e + g.expected));
    let people = fill.known - fill.repeated;
    let mut s = format!(
        r#"<section class="card pedigree-fill"><h2>{}</h2><p>{}</p><p class="coverage-totals"><span><strong>{people}</strong> {}</span><span><strong>{}</strong> {} <small>({})</small></span></p>"#,
        h(&tr!("web.stats.pedigree")),
        person_link(&root.card.person),
        h(&trn!("web.stats.pedigree_people", people as i64)),
        h(&tr!(
            "web.stats.percent",
            n = percent_text(pedigree::percent(known, expected))
        )),
        h(&tr!("web.stats.pedigree_up_to", n = shown)),
        h(&tr!(
            "web.stats.pedigree_possible",
            known = known,
            expected = expected
        )),
    );
    s.push_str(&fan::coverage_fan(root.id(), shown, parents, |id| {
        m.person(id).map(|p| &p.card.person)
    }));
    s.push_str(r#"<div class="bars">"#);
    for g in &fill.generations {
        let label = match g.generation {
            1 => tr!("web.stats.parents"),
            2 => tr!("web.stats.grandparents"),
            3 => tr!("web.stats.great_grandparents"),
            n => tr!("bio.generation", n = n),
        };
        let percent = pedigree::percent(g.known, g.expected);
        let _ = write!(
            s,
            r#"<div class="bar"><span class="label">{}</span><span class="track"><span class="fill" style="width:{percent:.2}%"></span></span><span class="count">{}</span><span class="known">{}</span></div>"#,
            h(&label),
            h(&tr!("web.stats.percent", n = percent_text(percent))),
            h(&tr!(
                "web.stats.pedigree_known",
                known = g.known,
                expected = g.expected
            )),
        );
    }
    s.push_str("</div>");
    if fill.repeated > 0 {
        let _ = write!(
            s,
            r#"<p class="note">{}</p>"#,
            h(&trn!("web.stats.pedigree_repeated", fill.repeated as i64))
        );
    }
    s.push_str("</section>");
    s
}

/// Graf narození s přepínačem Po desetiletích / Po stoletích (jen v CSS jako kalendář roku).
fn births_chart(m: &Model) -> String {
    let years: Vec<i32> = m
        .people
        .iter()
        .filter_map(|p| p.card.person.birth.as_deref())
        .filter_map(|t| birth_year(GenDate::parse_legacy(t)?))
        .collect();
    let Births {
        decades,
        centuries,
        total,
    } = count_births(&years);
    if total == 0 {
        return String::new();
    }
    let mut s = format!(
        r#"<section class="card births-chart"><h2>{}</h2><p class="year-switch">"#,
        h(&tr!("web.stats.births"))
    );
    let all = [
        ("decades", tr!("web.stats.by_decade"), decades),
        ("centuries", tr!("web.stats.by_century"), centuries),
    ];
    for (i, (code, label, _)) in all.iter().enumerate() {
        let _ = write!(
            s,
            r#"<label><input type="radio" name="births-chart" value="{code}"{}> {}</label>"#,
            if i == 0 { " checked" } else { "" },
            h(label)
        );
    }
    s.push_str("</p>");
    for (code, label, periods) in &all {
        let _ = write!(
            s,
            r#"<div class="birth-columns {code}" role="group" aria-label="{}" tabindex="0">{}</div>"#,
            h(label),
            columns(periods)
        );
    }
    s.push_str("</section>");
    s
}

fn columns(periods: &[BirthPeriod]) -> String {
    let max = periods.iter().map(|p| p.count).max().unwrap_or(0).max(1);
    let mut s = String::new();
    for p in periods {
        let _ = write!(
            s,
            r#"<div class="birth-column" title="{}: {}"><span class="count">{}</span><span class="fill" style="--share:{:.3}"></span><span class="label">{}</span></div>"#,
            h(&p.title),
            p.count,
            if p.count > 0 {
                p.count.to_string()
            } else {
                String::new()
            },
            p.count as f64 / max as f64,
            h(&p.label)
        );
    }
    s
}

/// Svatby a rodiče: rekordy po skupinách v jedné tabulce, aby sloupce lícovaly.
fn family_records(m: &Model) -> String {
    if m.highlights.family_records.is_empty() {
        return String::new();
    }
    let mut s = format!(
        r#"<section class="card family-records"><h2>{}</h2><table>"#,
        h(&tr!("stats.family_records"))
    );
    for g in &m.highlights.family_records {
        let _ = write!(
            s,
            r#"<tbody><tr class="group"><th colspan="3" scope="rowgroup">{} <span class="years">{}</span></th></tr>"#,
            h(&g.title),
            h(&g.note)
        );
        for r in &g.records {
            let _ = write!(
                s,
                r#"<tr><th scope="row">{}</th><td>{}</td><td>{}</td></tr>"#,
                h(&r.label),
                links(m, &r.persons).join(", "),
                h(&r.value)
            );
        }
        s.push_str("</tbody>");
    }
    s.push_str("</table></section>");
    s
}

/// Obsah stránky statistiky.
pub(crate) fn render(m: &Model, maps: MapProvider, main: Option<PersonId>) -> String {
    let mut s = format!(
        r#"<h1>{}</h1><div class="people-stats">"#,
        h(&tr!("web.stats.title"))
    );
    let count = |f: &dyn Fn(&Person) -> bool| m.people.iter().filter(|p| f(p)).count();
    let men = count(&|p| p.summary.sex == Sex::Male);
    let women = count(&|p| p.summary.sex == Sex::Female);
    let living = count(&|p| p.living);
    let _ = write!(
        s,
        r#"<section class="card everyone"><h2>{}</h2><dl class="facts">
<dt>{}</dt><dd>{}</dd>
<dt>{}</dt><dd>{}</dd>
<dt>{}</dt><dd>{}</dd>
<dt>{}</dt><dd>{}</dd>
<dt>{}</dt><dd>{}</dd>
</dl></section>"#,
        h(&tr!("web.stats.people")),
        h(&tr!("web.stats.total")),
        tr!("web.stats.with_living", n = m.people.len(), living = living),
        h(&tr!("stats.men")),
        tr!(
            "web.stats.with_living",
            n = men,
            living = count(&|p| p.living && p.summary.sex == Sex::Male)
        ),
        h(&tr!("stats.women")),
        tr!(
            "web.stats.with_living",
            n = women,
            living = count(&|p| p.living && p.summary.sex == Sex::Female)
        ),
        h(&tr!("web.stats.generations")),
        generations(m),
        h(&tr!("web.stats.unions")),
        m.families.len(),
    );

    // věk a délka života
    for (sex, title) in [
        (Sex::Male, tr!("stats.men")),
        (Sex::Female, tr!("stats.women")),
    ] {
        let mut oldest_dead = None;
        let mut youngest_dead = None;
        let mut oldest_living = None;
        let mut lifespans = Vec::new();
        let mut first_marriage = Vec::new();
        let mut first_child = Vec::new();
        let mut most_children: Option<(usize, &Person)> = None;
        for p in m.people.iter().filter(|p| p.summary.sex == sex) {
            let r = &p.card.person;
            if let Some(b) = moment(r.birth.as_deref()) {
                if let Some(d) = moment(r.death.as_deref()) {
                    if let Some(a) = Age::between(b, d).filter(|a| a.years <= MAX_AGE) {
                        record(&mut oldest_dead, a, p, true);
                        record(&mut youngest_dead, a, p, false);
                    }
                } else if p.recorded_living
                    && let Some(a) = Age::between(b, Moment::exact(m.today))
                    // bez úmrtí a starší: nejspíš jen není zapsané
                    && f64::from(a.years) < MAX_LIVING_AGE
                {
                    record(&mut oldest_living, a, p, true);
                }
            }
            let b = birth(p);
            if let Some(b) = b {
                if let Some(a) = death(p).and_then(|d| age(b, d)) {
                    lifespans.push(a);
                }
                let marriages = p
                    .card
                    .unions
                    .iter()
                    .flat_map(|u| u.events.iter())
                    .filter(|e| e.kind == "marriage")
                    .filter_map(|e| known(&e.date))
                    .min();
                if let Some(a) = marriages.and_then(|d| age(b, d)) {
                    first_marriage.push(a);
                }
                let child = p
                    .card
                    .unions
                    .iter()
                    .flat_map(|u| u.children.iter())
                    .filter_map(|c| c.birth.as_deref().and_then(known))
                    .min();
                if let Some(a) = child.and_then(|d| age(b, d)) {
                    first_child.push(a);
                }
            }
            let n: usize = p.card.unions.iter().map(|u| u.children.len()).sum();
            if n > most_children.map_or(0, |(most, _)| most) {
                most_children = Some((n, p));
            }
        }
        let mut rows = String::new();
        let mut row = |label: &str, value: String| {
            let _ = write!(rows, "<dt>{}</dt><dd>{value}</dd>", h(label));
        };
        let who = |p: &Person, text: String| format!("{text} – {}", person_link(&p.card.person));
        if let Some((a, p)) = oldest_dead {
            row(&tr!("web.stats.oldest_dead"), who(p, h(&a.short())));
        }
        if let Some((a, p)) =
            youngest_dead.filter(|(_, y)| oldest_dead.is_some_and(|(_, o)| o.id() != y.id()))
        {
            row(&tr!("web.stats.youngest_dead"), who(p, h(&a.short())));
        }
        if let Some((a, p)) = oldest_living {
            row(&tr!("web.stats.oldest_living"), who(p, h(&a.short())));
        }
        if let Some(a) = avg(&lifespans) {
            row(&tr!("web.stats.avg_lifespan"), a);
        }
        if let Some(a) = avg(&first_marriage) {
            row(&tr!("web.stats.avg_first_marriage"), a);
        }
        if let Some(a) = avg(&first_child) {
            row(&tr!("web.stats.avg_first_child"), a);
        }
        if let Some((n, p)) = most_children {
            row(&tr!("stats.most_children"), who(p, n.to_string()));
        }
        if !rows.is_empty() {
            let _ = write!(
                s,
                r#"<section class="card"><h2>{}</h2><dl class="facts">{rows}</dl></section>"#,
                h(&title)
            );
        }
    }

    s.push_str("</div>");
    s.push_str(&family_records(m));
    s.push_str(r#"<div class="grid">"#);

    let hl = &m.highlights;
    let surnames: Vec<Ranked> = top_names(m.people.iter().map(|p| p.surname()), 10)
        .into_iter()
        .map(|(name, count)| Ranked { name, count })
        .collect();
    for (title, rows) in [
        (tr!("web.stats.common_surnames"), &surnames),
        (tr!("web.stats.common_male"), &hl.male_names),
        (tr!("web.stats.common_female"), &hl.female_names),
        (tr!("web.stats.common_occupations"), &hl.occupations),
    ] {
        let items = rows
            .iter()
            .map(|r| (h(&r.name), format!("{}×", r.count)))
            .collect();
        s.push_str(&ranking(&title, items));
    }
    let families = hl
        .large_families
        .iter()
        .map(|f| {
            (
                links(m, &f.partners).join(", "),
                trn!("stats.children", f.children),
            )
        })
        .collect();
    s.push_str(&ranking(&tr!("web.stats.large_families"), families));
    s.push_str("</div>");
    s.push_str(&pedigree_fill(m, main));
    s.push_str(&extremes(m, maps));
    s.push_str(&child_mortality(m));
    s.push_str(&births_chart(m));
    s.push_str(&year_calendar(m));
    s.push_str(r#"<div class="grid">"#);

    // měsíce a dny v týdnu
    let mut by_month = [[0usize; 12]; 3];
    let mut by_day = [[0usize; 7]; 3];
    let mut add = |kind: usize, text: &str| {
        // měsíc bývá známý i u nečitelného roku („28.4.19xx“)
        if let Some((d, to)) = ends(text)
            && d.month == to.month
            && let Some(mo) = d.month
            && (1..=12).contains(&mo)
        {
            by_month[kind][mo as usize - 1] += 1;
        }
        if let Some(d) = exact(text) {
            by_day[kind][weekday(d.year, d.month.unwrap_or(1), d.day.unwrap_or(1))] += 1;
        }
    };
    for p in &m.people {
        if let Some(b) = &p.card.person.birth {
            add(0, b);
        }
        if let Some(d) = &p.card.person.death {
            add(1, d);
        }
    }
    for f in m.families.values() {
        for e in f.events.iter().filter(|e| e.kind == "marriage") {
            add(2, &e.date);
        }
    }
    let months: Vec<String> = (1..=12).map(month_name).collect();
    let days: Vec<String> = (0..7).map(weekday_name).collect();
    let titles = [
        (
            tr!("web.stats.births_by_month"),
            tr!("web.stats.births_by_weekday"),
        ),
        (
            tr!("web.stats.deaths_by_month"),
            tr!("web.stats.deaths_by_weekday"),
        ),
        (
            tr!("web.stats.marriages_by_month"),
            tr!("web.stats.marriages_by_weekday"),
        ),
    ];
    for (i, (by_m, by_d)) in titles.iter().enumerate() {
        s.push_str(&bars(by_m, &months, &by_month[i]));
        s.push_str(&bars(by_d, &days, &by_day[i]));
    }
    s.push_str("</div>");
    let _ = write!(s, r#"<p class="note">{}</p>"#, h(&tr!("web.stats.note")));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_and_weekdays() {
        assert_eq!(
            age(PartialDate::ymd(1900, 5, 10), PartialDate::ymd(1950, 5, 9)),
            Some(49)
        );
        assert_eq!(
            age(PartialDate::ymd(1900, 5, 10), PartialDate::ymd(1950, 5, 10)),
            Some(50)
        );
        assert_eq!(age(PartialDate::year(1900), PartialDate::year(1899)), None);
        // 17. 12. 2026 je čtvrtek, 1. 1. 1900 pondělí, 29. 2. 2000 úterý
        assert_eq!(weekday(2026, 12, 17), 3);
        assert_eq!(weekday(1900, 1, 1), 0);
        assert_eq!(weekday(2000, 2, 29), 1);
    }
}
