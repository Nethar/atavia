//! Převod rodokmenu ze staré verze ([`LegacyTree`]) do nového souboru.

use std::collections::HashMap;

use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};

use crate::date::GenDate;
use crate::legacy::{LegacyMediaKind, LegacyPeriod, LegacyPerson, LegacyTree, UNKNOWN_PERSON};
use crate::model::{ChildRelation, EventKind, Name, NameKind, PersonId, UnionKind};
use crate::store::{Store, StoreError, insert_names};

/// Výsledek převodu.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub format: String,
    pub saved_by: String,
    pub people: usize,
    pub families: usize,
    pub events: usize,
    pub media: usize,
    pub groups: usize,
    #[serde(default)]
    pub views: usize,
    pub warnings: Vec<String>,
    /// Kolik osob má v souboru GEDCOM vlastní číslo (`REFN`).
    #[serde(skip)]
    pub numbered: usize,
}

/// Převede datum a čas uložení „d.m.yyyy h:mm:ss“ (nebo americké „m/d/yyyy h:mm:ss AM“) na ISO 8601.
pub(crate) fn legacy_timestamp(s: &str) -> Option<String> {
    let s = s.trim();
    let (date, time) = s.split_once(' ').unwrap_or((s, ""));
    let (d, m, y) = if date.contains('/') {
        let mut it = date.split('/');
        let (m, d, y) = (it.next()?, it.next()?, it.next()?);
        (d, m, y)
    } else {
        let mut it = date.split('.');
        (it.next()?, it.next()?, it.next()?)
    };
    let (d, m, y): (u32, u32, i32) = (
        d.trim().parse().ok()?,
        m.trim().parse().ok()?,
        y.trim().parse().ok()?,
    );
    let mut t = time.split_whitespace();
    let hms = t.next().unwrap_or("0:00:00");
    let pm = t.next().is_some_and(|x| x.eq_ignore_ascii_case("PM"));
    let mut parts = hms.split(':').map(|p| p.parse::<u32>().unwrap_or(0));
    let mut h = parts.next().unwrap_or(0);
    let (mi, se) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    if pm && h < 12 {
        h += 12;
    }
    Some(format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{se:02}"))
}

pub(crate) struct Writer<'a> {
    pub(crate) tx: Transaction<'a>,
    pub(crate) places: HashMap<String, i64>,
    pub(crate) events: usize,
    /// Počet již zapsaných událostí osoby nebo rodiny (pořadí v souboru).
    pub(crate) positions: HashMap<(Option<PersonId>, Option<i64>), i64>,
    /// Upozornění vzniklá při zápisu (rozporné souřadnice míst …).
    pub(crate) warnings: Vec<String>,
}

impl Writer<'_> {
    pub(crate) fn place(&mut self, name: &str) -> Result<Option<i64>, StoreError> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(None);
        }
        if let Some(id) = self.places.get(name) {
            return Ok(Some(*id));
        }
        self.tx
            .execute("INSERT INTO place (name) VALUES (?1)", [name])?;
        let id = self.tx.last_insert_rowid();
        self.places.insert(name.to_string(), id);
        Ok(Some(id))
    }

    /// Doplní místu souřadnice, pokud je ještě nemá (rozšířené soubory .rodz
    /// mají GPS u každé události). Rozpor s dříve zapsanými souřadnicemi
    /// jen ohlásí, platí první.
    pub(crate) fn place_coords(
        &mut self,
        place: &str,
        coords: Option<crate::legacy::Coords>,
    ) -> Result<(), StoreError> {
        let (Some((lat, lon)), Some(id)) = (coords, self.place(place)?) else {
            return Ok(());
        };
        let old: (Option<f64>, Option<f64>) =
            self.tx
                .query_row("SELECT lat, lon FROM place WHERE id = ?1", [id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
        match old {
            (Some(a), Some(b)) => {
                // do ~100 m jde o totéž místo
                if (a - lat).abs() > 0.001 || (b - lon).abs() > 0.001 {
                    let w = tr!(
                        "import.coords_conflict",
                        place = place.trim(),
                        lat = a,
                        lon = b
                    );
                    if !self.warnings.contains(&w) {
                        self.warnings.push(w);
                    }
                }
            }
            _ => {
                self.tx.execute(
                    "UPDATE place SET lat = ?2, lon = ?3 WHERE id = ?1",
                    params![id, lat, lon],
                )?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn event(
        &mut self,
        kind: EventKind,
        person: Option<PersonId>,
        family: Option<i64>,
        date: Option<GenDate>,
        date_text: &str,
        place: &str,
        description: &str,
        primary: bool,
    ) -> Result<i64, StoreError> {
        let place_id = self.place(place)?;
        let json = date
            .as_ref()
            .map(|d| serde_json::to_string(d).expect("datum jde serializovat"));
        let sort_key = date.as_ref().and_then(GenDate::sort_key);
        let counter = self.positions.entry((person, family)).or_insert(0);
        let position = *counter;
        *counter += 1;
        self.tx.execute(
            // pořadí v souboru se zachová jako ruční pořadí (`position`)
            "INSERT INTO event (kind, person_id, family_id, date_text, date_json, sort_key, place_id, description, is_primary, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![kind.code(), person, family, date_text.trim(), json, sort_key, place_id, description.trim(), primary, position],
        )?;
        self.events += 1;
        Ok(self.tx.last_insert_rowid())
    }

    /// Označí událost, že čeká na ověření v prameni; `note` říká, co ověřit.
    pub(crate) fn unverified(&self, event: i64, note: &str) -> Result<(), StoreError> {
        self.tx.execute(
            "UPDATE event SET unverified = 1, verify_note = ?2 WHERE id = ?1",
            params![event, note.trim()],
        )?;
        Ok(())
    }

    /// Zařadí osobu do skupiny; chybějící skupinu založí.
    pub(crate) fn group(&self, person: PersonId, name: &str) -> Result<(), StoreError> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.tx.execute(
            "INSERT INTO person_group (name) SELECT ?1
             WHERE NOT EXISTS (SELECT 1 FROM person_group WHERE name = ?1)",
            [name],
        )?;
        self.tx.execute(
            "INSERT OR IGNORE INTO group_member (group_id, person_id)
             SELECT id, ?2 FROM person_group WHERE name = ?1 ORDER BY id LIMIT 1",
            params![name, person],
        )?;
        Ok(())
    }

    pub(crate) fn detail(&self, event: i64, kind: &str, value: &str) -> Result<(), StoreError> {
        if !value.trim().is_empty() {
            self.tx.execute(
                "INSERT INTO event_detail (event_id, kind, value) VALUES (?1, ?2, ?3)",
                params![event, kind, value.trim()],
            )?;
        }
        Ok(())
    }

    pub(crate) fn attribute(
        &self,
        person: PersonId,
        kind: &str,
        position: usize,
        value: &str,
    ) -> Result<(), StoreError> {
        if !value.trim().is_empty() {
            self.tx.execute(
                "INSERT INTO person_attribute (person_id, kind, position, value) VALUES (?1, ?2, ?3, ?4)",
                params![person, kind, position as i64, value.trim()],
            )?;
        }
        Ok(())
    }

    pub(crate) fn note(
        &self,
        person: PersonId,
        kind: &str,
        lines: &[String],
    ) -> Result<(), StoreError> {
        let text = lines.join("\n");
        if !text.trim().is_empty() {
            self.tx.execute(
                "INSERT INTO note (person_id, kind, text) VALUES (?1, ?2, ?3)",
                params![person, kind, text],
            )?;
        }
        Ok(())
    }

    pub(crate) fn periods(
        &mut self,
        person: PersonId,
        kind: EventKind,
        periods: &[LegacyPeriod],
    ) -> Result<(), StoreError> {
        for p in periods {
            if p.text.trim().is_empty() && p.from.trim().is_empty() && p.to.trim().is_empty() {
                continue;
            }
            let from = GenDate::parse_legacy(&p.from);
            let to = GenDate::parse_legacy(&p.to);
            let single = |d: &Option<GenDate>| match d {
                Some(GenDate::Single { date, .. }) => Some(*date),
                _ => None,
            };
            let date = match (&from, &to) {
                (None, None) => None,
                _ => Some(GenDate::Period {
                    from: single(&from),
                    to: single(&to),
                }),
            };
            let date_text = match (p.from.trim(), p.to.trim()) {
                ("", "") => String::new(),
                (f, "") => format!("od {f}"),
                ("", t) => format!("do {t}"),
                (f, t) => format!("{f} – {t}"),
            };
            // Bydliště je místo, povolání a vzdělání jsou popis.
            let (place, description) = match kind {
                EventKind::Residence => (p.text.as_str(), ""),
                _ => ("", p.text.as_str()),
            };
            self.event(
                kind.clone(),
                Some(person),
                None,
                date,
                &date_text,
                place,
                description,
                p.primary,
            )?;
            self.place_coords(place, p.coords)?;
        }
        Ok(())
    }

    fn person_events(&mut self, id: PersonId, p: &LegacyPerson) -> Result<(), StoreError> {
        if !known(&p.birth_date).is_empty() || !p.birth_place.trim().is_empty() {
            self.event(
                EventKind::Birth,
                Some(id),
                None,
                GenDate::parse_legacy(known(&p.birth_date)),
                known(&p.birth_date),
                &p.birth_place,
                "",
                false,
            )?;
            self.place_coords(&p.birth_place, p.birth_coords)?;
        }
        if !p.christening.trim().is_empty()
            || !p.godparent1.trim().is_empty()
            || !p.godparent2.trim().is_empty()
        {
            // Křest byl ve staré verzi volný text (datum, místo, farnost …).
            let date =
                GenDate::parse_legacy(&p.christening).filter(|d| !matches!(d, GenDate::Text(_)));
            let (date_text, description) = if date.is_some() {
                (p.christening.as_str(), "")
            } else {
                ("", p.christening.as_str())
            };
            let ev = self.event(
                EventKind::Baptism,
                Some(id),
                None,
                date,
                date_text,
                "",
                description,
                false,
            )?;
            self.detail(ev, "godparent", &p.godparent1)?;
            self.detail(ev, "godparent", &p.godparent2)?;
        }
        if !known(&p.death_date).is_empty()
            || !p.death_place.trim().is_empty()
            || !p.death_cause.trim().is_empty()
        {
            let ev = self.event(
                EventKind::Death,
                Some(id),
                None,
                GenDate::parse_legacy(known(&p.death_date)),
                known(&p.death_date),
                &p.death_place,
                "",
                false,
            )?;
            self.detail(ev, "cause", &p.death_cause)?;
            self.place_coords(&p.death_place, p.death_coords)?;
        }
        if !p.burial_place.trim().is_empty() {
            self.event(
                EventKind::Burial,
                Some(id),
                None,
                None,
                "",
                &p.burial_place,
                "",
                false,
            )?;
            self.place_coords(&p.burial_place, p.burial_coords)?;
        }
        self.periods(id, EventKind::Residence, &p.residences)?;
        self.periods(id, EventKind::Occupation, &p.occupations)?;
        self.periods(id, EventKind::Education, &p.educations)?;
        Ok(())
    }
}

/// Datum ze staré verze bez otazníků: Ancestry 1 při přepnutí formátu data zapsalo
/// neznámé datum jako „?“ (i úmrtí žijících osob, které jen nezobrazovalo).
fn known(date: &str) -> &str {
    let t = date.trim();
    if t.chars().all(|c| matches!(c, '?' | '.' | '-' | ' ')) {
        ""
    } else {
        t
    }
}

fn names_of(p: &LegacyPerson) -> Vec<Name> {
    let mut names = vec![Name {
        given: p.first_name.trim().to_string(),
        surname: p.last_name.trim().to_string(),
        prefix_title: p.prefix.trim().to_string(),
        suffix_title: p.suffix.trim().to_string(),
        kind: NameKind::Primary,
    }];
    let birth = p.birth_name.trim();
    if !birth.is_empty() && birth != p.last_name.trim() {
        names.push(Name {
            surname: birth.to_string(),
            kind: NameKind::Birth,
            ..Default::default()
        });
    }
    names
}

impl Store {
    /// Převede rodokmen ze staré verze do tohoto (prázdného) rodokmenu.
    pub fn import_legacy(&mut self, tree: &LegacyTree) -> Result<ImportReport, StoreError> {
        let mut report = ImportReport {
            format: tree.format.to_string(),
            saved_by: tree.saved_by.clone(),
            warnings: tree.warnings.clone(),
            ..Default::default()
        };
        let mut w = Writer {
            tx: self.conn.transaction()?,
            places: HashMap::new(),
            events: 0,
            positions: HashMap::new(),
            warnings: Vec::new(),
        };

        // Média
        let mut media_ids: HashMap<(LegacyMediaKind, i64), i64> = HashMap::new();
        for m in &tree.media {
            let kind = match m.kind {
                LegacyMediaKind::Photo => "photo",
                LegacyMediaKind::Document => "document",
                LegacyMediaKind::File => "file",
            };
            if m.data.is_none() && m.linked_path.is_none() {
                continue; // chybějící soubor, upozornění už je v seznamu
            }
            w.tx.execute(
                "INSERT INTO media (kind, title, year, comment, file_type, linked_path, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![kind, m.name.trim(), m.year.trim(), m.comment.join("\n"), crate::media::paths::safe_ext(&m.file_type), m.linked_path, m.data],
            )?;
            media_ids.insert((m.kind, m.number), w.tx.last_insert_rowid());
        }
        report.media = media_ids.len();

        // Osoby
        let mut ids: HashMap<i64, PersonId> = HashMap::new();
        for p in &tree.people {
            if ids.contains_key(&p.number) {
                report
                    .warnings
                    .push(tr!("import.person_twice", number = p.number));
                continue;
            }
            let portrait = match (&p.head, &p.head_link) {
                (Some(data), _) => {
                    // Ancestry 1 ukládal JPEG, Ncestry i PNG a GIF
                    let ext = if data.starts_with(b"\x89PNG") {
                        "png"
                    } else if data.starts_with(b"GIF8") {
                        "gif"
                    } else {
                        "jpg"
                    };
                    w.tx.execute(
                        "INSERT INTO media (kind, file_type, data) VALUES ('portrait', ?1, ?2)",
                        params![ext, data],
                    )?;
                    Some(w.tx.last_insert_rowid())
                }
                (None, Some(link)) if !link.is_empty() => {
                    w.tx.execute(
                        "INSERT INTO media (kind, linked_path) VALUES ('portrait', ?1)",
                        [link],
                    )?;
                    Some(w.tx.last_insert_rowid())
                }
                _ => None,
            };
            w.tx.execute(
                "INSERT INTO person (sex, living, locked, legacy_number, legacy_id, portrait_media_id, created_at, changed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    if p.male { "M" } else { "F" },
                    p.living,
                    p.locked,
                    p.number,
                    p.id,
                    portrait,
                    legacy_timestamp(&p.insert_date),
                    legacy_timestamp(&p.last_change),
                ],
            )?;
            let id = w.tx.last_insert_rowid();
            ids.insert(p.number, id);
            insert_names(&w.tx, id, &names_of(p))?;
            w.person_events(id, p)?;
            for (kind, values) in [("email", &p.emails), ("phone", &p.phones), ("web", &p.webs)] {
                for (i, v) in values.iter().enumerate() {
                    w.attribute(id, kind, i, v)?;
                }
            }
            w.attribute(id, "religion", 0, &p.religion)?;
            w.attribute(id, "nationality", 0, &p.nationality)?;
            w.attribute(id, "citizenship", 0, &p.citizenship)?;
            for (i, v) in p.user.iter().enumerate() {
                w.attribute(id, &format!("custom{}", i + 1), 0, v)?;
            }
            w.note(id, "note", &p.additional_text)?;
            w.note(id, "registry", &p.registry_text)?;
            for (kind, list) in [
                (LegacyMediaKind::Photo, &p.photos),
                (LegacyMediaKind::Document, &p.documents),
                (LegacyMediaKind::File, &p.files),
            ] {
                for (pos, n) in list.iter().enumerate() {
                    if let Some(m) = media_ids.get(&(kind, *n)) {
                        w.tx.execute(
                            "INSERT OR IGNORE INTO media_link (media_id, person_id, position) VALUES (?1, ?2, ?3)",
                            params![m, id, pos as i64],
                        )?;
                    }
                }
            }
        }
        report.people = ids.len();
        let person = |n: i64| -> Option<PersonId> {
            if n == UNKNOWN_PERSON {
                None
            } else {
                ids.get(&n).copied()
            }
        };

        // Odkaz na osobu, která v souboru není (poškozený soubor): vazba se vynechá.
        let missing = |from: i64, to: i64, warnings: &mut Vec<String>| {
            if to != UNKNOWN_PERSON && !ids.contains_key(&to) {
                warnings.push(tr!("import.missing_person", number = from, missing = to));
            }
        };

        // Partnerské svazky
        let mut families: HashMap<(Option<PersonId>, Option<PersonId>), i64> = HashMap::new();
        for s in &tree.partnerships {
            let (p1, p2) = (person(s.partner1), person(s.partner2));
            if p1.is_none() && p2.is_none() {
                report.warnings.push(tr!("import.union_without_partners"));
                continue;
            }
            if p1 == p2 {
                report
                    .warnings
                    .push(tr!("import.union_with_self", number = s.partner1));
                continue;
            }
            missing(s.partner1, s.partner2, &mut report.warnings);
            missing(s.partner2, s.partner1, &mut report.warnings);
            let kind = match s.kind {
                1 => UnionKind::Married,
                2 => UnionKind::Divorced,
                _ => UnionKind::Partners,
            };
            w.tx.execute(
                "INSERT INTO family (kind, partner1, partner2, position1, position2) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![kind.code(), p1, p2, s.order1, s.order2],
            )?;
            let fam = w.tx.last_insert_rowid();
            families.entry((p1, p2)).or_insert(fam);
            families.entry((p2, p1)).or_insert(fam);
            let has_wedding = !known(&s.wedding_date).is_empty()
                || !s.wedding_place.trim().is_empty()
                || !s.priest.trim().is_empty()
                || !s.witnesses.trim().is_empty();
            if has_wedding || kind != UnionKind::Partners {
                let ev = w.event(
                    EventKind::Marriage,
                    None,
                    Some(fam),
                    GenDate::parse_legacy(known(&s.wedding_date)),
                    known(&s.wedding_date),
                    &s.wedding_place,
                    "",
                    false,
                )?;
                w.place_coords(&s.wedding_place, s.wedding_coords)?;
                w.detail(ev, "officiant", &s.priest)?;
                w.detail(ev, "witnesses", &s.witnesses)?;
            }
            if !known(&s.divorce_date).is_empty() || kind == UnionKind::Divorced {
                w.event(
                    EventKind::Divorce,
                    None,
                    Some(fam),
                    GenDate::parse_legacy(known(&s.divorce_date)),
                    known(&s.divorce_date),
                    "",
                    "",
                    false,
                )?;
            }
        }

        // Děti: ve staré verzi měla osoba přímo otce a matku, nově patří do rodiny rodičů.
        let mut child_pos: HashMap<i64, i64> = HashMap::new();
        for p in &tree.people {
            let Some(&child) = ids.get(&p.number) else {
                continue;
            };
            if p.father == Some(UNKNOWN_PERSON) {
                w.tx.execute(
                    "UPDATE person SET father_unknown = 1 WHERE id = ?1",
                    [child],
                )?;
            }
            for parent in [p.father, p.mother].into_iter().flatten() {
                missing(p.number, parent, &mut report.warnings);
            }
            // vlastní rodič (poškozený soubor) se vynechá
            let not_self = |parent: Option<PersonId>, warnings: &mut Vec<String>| {
                if parent == Some(child) {
                    warnings.push(tr!("import.own_parent", number = p.number));
                    None
                } else {
                    parent
                }
            };
            let father = not_self(p.father.and_then(person), &mut report.warnings);
            let mother = not_self(p.mother.and_then(person), &mut report.warnings);
            if father.is_none() && mother.is_none() {
                continue;
            }
            let fam = match families.get(&(father, mother)) {
                Some(f) => *f,
                None => {
                    w.tx.execute(
                        "INSERT INTO family (kind, partner1, partner2) VALUES ('partners', ?1, ?2)",
                        params![father, mother],
                    )?;
                    let f = w.tx.last_insert_rowid();
                    families.insert((father, mother), f);
                    families.insert((mother, father), f);
                    f
                }
            };
            let pos = child_pos.entry(fam).or_insert(0);
            w.tx.execute(
                "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position) VALUES (?1, ?2, ?3, ?4)",
                params![fam, child, ChildRelation::Birth.code(), *pos],
            )?;
            *pos += 1;
        }
        // Pořadí dětí podle data narození
        w.tx.execute_batch(
            "UPDATE family_child SET position = (
                SELECT count(*) FROM family_child fc2
                LEFT JOIN event e2 ON e2.person_id = fc2.person_id AND e2.kind = 'birth'
                LEFT JOIN event e1 ON e1.person_id = family_child.person_id AND e1.kind = 'birth'
                WHERE fc2.family_id = family_child.family_id
                  AND (coalesce(e2.sort_key, 99999999) < coalesce(e1.sort_key, 99999999)
                       OR (coalesce(e2.sort_key, 99999999) = coalesce(e1.sort_key, 99999999) AND fc2.position < family_child.position))
            )",
        )?;
        report.families =
            w.tx.query_row("SELECT count(*) FROM family", [], |r| r.get::<_, i64>(0))? as usize;

        // Skupiny
        for g in &tree.groups {
            w.tx.execute(
                "INSERT INTO person_group (name) VALUES (?1)",
                [g.name.trim()],
            )?;
            let gid = w.tx.last_insert_rowid();
            for n in &g.members {
                if let Some(pid) = ids.get(n) {
                    w.tx.execute(
                        "INSERT OR IGNORE INTO group_member (group_id, person_id) VALUES (?1, ?2)",
                        params![gid, pid],
                    )?;
                }
            }
        }
        report.groups = tree.groups.len();

        // Uložená zobrazení stromů
        let mut related = std::collections::HashSet::new();
        for p in &tree.people {
            for parent in [p.father, p.mother].into_iter().flatten() {
                related.insert((parent, p.number));
            }
        }
        for u in &tree.partnerships {
            related.insert((u.partner1, u.partner2));
        }
        for (i, v) in tree.views.iter().enumerate() {
            let name = match v.name.trim() {
                "" => tr!("import.view_name", n = i + 1),
                n => n.to_string(),
            };
            let data = crate::views::legacy_view_data(v, &ids, &related);
            w.tx.execute(
                "INSERT INTO tree_view (name, data, created_at, changed_at) VALUES (?1, ?2, NULL, NULL)",
                params![name, data.to_string()],
            )?;
        }
        report.views = tree.views.len();

        // Údaje o rodokmenu
        let g = &tree.general;
        let mut meta = vec![
            ("name", g.name.clone()),
            ("author", g.author.clone()),
            ("created", g.created.clone()),
            ("coworkers", g.coworkers.clone()),
            ("note", g.additional_info.join("\n")),
            (
                "imported_from",
                format!("{} {}", tree.format, tree.saved_by)
                    .trim()
                    .to_string(),
            ),
        ];
        for (i, label) in g.user_labels.iter().enumerate() {
            meta.push((
                [
                    "custom1_label",
                    "custom2_label",
                    "custom3_label",
                    "custom4_label",
                    "custom5_label",
                ][i],
                // výchozí popisek „Uživ.def.:“ není název, údaj zůstane nepojmenovaný
                if crate::person_fields::is_default_label(label) {
                    String::new()
                } else {
                    label.clone()
                },
            ));
        }
        if let Some(active) = g.active_person.and_then(|n| ids.get(&n)) {
            meta.push(("active_person", active.to_string()));
        }
        for (k, v) in meta {
            if !v.trim().is_empty() {
                w.tx.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v.trim()],
                )?;
            }
        }

        report.events = w.events;
        report.warnings.append(&mut w.warnings);
        w.tx.commit()?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_timestamps() {
        assert_eq!(
            legacy_timestamp("17.10.2004 14:05:22").as_deref(),
            Some("2004-10-17T14:05:22")
        );
        assert_eq!(
            legacy_timestamp("10/17/2004 2:05:22 PM").as_deref(),
            Some("2004-10-17T14:05:22")
        );
        assert_eq!(legacy_timestamp(""), None);
    }
}
