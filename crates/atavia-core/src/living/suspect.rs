//! Osoby označené jako žijící, které podle dat příbuzných už žít nemůžou.
//!
//! Osoba s vlastním datem narození se podle příbuzných neposuzuje: rozhoduje její věk
//! (viz `check.living_too_old`).

use rusqlite::{OptionalExtension, params};

use super::*;
use crate::edit::EventData;
use crate::kin::{BloodRel, RelName, relationship_name};

/// Od koho se k události příbuzného dojde: od osoby samé, jejího partnera (a druhu svazku),
/// rodiče nebo sourozence.
enum Base {
    Own,
    Partner(PersonId, FamilyId),
    Parent,
    Sibling,
}

/// Výsledek hromadného odškrtnutí „žijící“.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NotLivingReport {
    pub changed: usize,
    /// Uzamčené osoby se nemění.
    pub skipped_locked: usize,
}

impl Estimate<'_> {
    /// Odhady s neuloženými událostmi osoby `id` z formuláře.
    pub(crate) fn with_events(self, id: PersonId, events: &[EventData]) -> Self {
        let dated = |birth: bool| {
            Dated::earliest(
                events
                    .iter()
                    .filter(|e| !birth || matches!(e.kind.as_str(), "birth" | "baptism"))
                    .map(|e| (e.kind.clone(), e.date.clone())),
            )
        };
        self.births.borrow_mut().insert(id, dated(true));
        self.events.borrow_mut().insert(id, dated(false));
        self
    }

    /// Proč žijící osoba `id` (pohlaví `sex`) nejspíš už nežije; `None` = nic tomu nenasvědčuje.
    pub(crate) fn suspect(&self, id: PersonId, sex: Sex) -> Result<Option<String>, StoreError> {
        if self.birth(id)?.is_some() {
            return Ok(None);
        }
        let Some((bound, base)) = self.existing_born_by(id)? else {
            return Ok(None);
        };
        if !self.is_long_ago(bound.year, false)
            && !(self.is_long_ago(bound.year, true) && self.has_dead_child(id)?)
        {
            return Ok(None);
        }
        let reason = self.reason(&bound, &base)?;
        Ok(Some(trs!("check.living_but", Some(sex), reason = reason)))
    }

    /// Osoba bez data narození: podle sebe, potomků, partnerů, rodičů a sourozenců.
    fn existing_born_by(&self, id: PersonId) -> Result<Option<(Bound, Base)>, StoreError> {
        let mut found = Vec::new();
        found.extend(self.born_by(id)?.map(|b| (b, Base::Own)));
        for &f in self.unions(id)?.iter() {
            for p in self.family_partner_ids(f)?.into_iter().filter(|&p| p != id) {
                let born = self.born_by(p)?.map(|b| b.shift(PEER_GAP));
                found.extend(born.map(|b| (b, Base::Partner(p, f))));
            }
        }
        if let Some(link) = relation::own_link(&self.store.conn, id)? {
            for p in link.partners().filter(|&p| link.is_own(p)) {
                found.extend(self.child_of_born_by(p)?.map(|b| (b, Base::Parent)));
            }
            for (c, _) in self.family_children(link.family)?.iter() {
                if *c != id {
                    let born = self.born_by(*c)?.map(|b| b.shift(PEER_GAP));
                    found.extend(born.map(|b| (b, Base::Sibling)));
                }
            }
        }
        // při shodě první, tedy nejbližší
        Ok(found.into_iter().min_by_key(|(b, _)| b.year))
    }

    fn has_dead_child(&self, id: PersonId) -> Result<bool, StoreError> {
        for &f in self.unions(id)?.iter() {
            for (c, link) in self.family_children(f)?.iter() {
                if link.is_own(id) && !self.is_living(*c)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// „syn Josef Novák se narodil 1871“
    fn reason(&self, bound: &Bound, base: &Base) -> Result<String, StoreError> {
        let event = &bound.event;
        let label = crate::i18n::event_label(&event.kind);
        if matches!(base, Base::Own) && bound.down == 0 {
            return Ok(tr!(
                "check.living_reason.own",
                event = label,
                when = years(&event.date, false)
            ));
        }
        let person = self.store.person_ref(bound.person)?;
        let sex = person.as_ref().map_or(Sex::Unknown, |p| p.sex);
        let name = person
            .map(|p| p.name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| tr!("common.no_name"));
        let relation = relationship_name(&self.relation(bound, base, sex)?);
        let who = format!("{relation} {name}");
        let when = years(&event.date, true);
        let sex = Some(sex);
        Ok(match event.kind.as_str() {
            "birth" => trs!("check.living_reason.birth", sex, who = who, when = when),
            "baptism" => trs!("check.living_reason.baptism", sex, who = who, when = when),
            "death" => trs!("check.living_reason.death", sex, who = who, when = when),
            _ => tr!(
                "check.living_reason.event",
                who = who,
                event = label,
                when = years(&event.date, false)
            ),
        })
    }

    /// Čím je osoba, které událost patří, posuzované osobě.
    fn relation(&self, bound: &Bound, base: &Base, sex: Sex) -> Result<RelName, StoreError> {
        let blood = |ga: u32, gb: u32| BloodRel {
            ga,
            gb,
            sex,
            half: false,
            side: None,
        };
        Ok(match *base {
            Base::Own => RelName::Blood(blood(0, bound.down)),
            Base::Parent => RelName::Blood(blood(1, bound.down)),
            Base::Sibling => RelName::Blood(blood(1, 1 + bound.down)),
            Base::Partner(partner, family) => {
                let kind = self.store.conn.query_row(
                    "SELECT kind FROM family WHERE id = ?1",
                    [family],
                    |r| r.get(0),
                )?;
                if bound.down == 0 {
                    RelName::Partner { kind, sex }
                } else {
                    let partner_sex = self.store.person_ref(partner)?;
                    RelName::PartnersRelative {
                        rel: blood(0, bound.down),
                        partner_kind: kind,
                        partner_sex: partner_sex.map_or(Sex::Unknown, |p| p.sex),
                    }
                }
            }
        })
    }
}

/// Rok události i s upřesněním („okolo 1871“). `sentence`: ve větě, třeba anglicky „in 1871“.
fn years(text: &str, sentence: bool) -> String {
    let plain = |year: i32| {
        if sentence {
            tr!("check.living_reason.year", year = year)
        } else {
            year.to_string()
        }
    };
    match GenDate::parse_legacy(text) {
        Some(GenDate::Single { date, qualifier }) => match qualifier {
            DateQualifier::About | DateQualifier::Estimated => {
                tr!("gdate.about", date = date.year)
            }
            DateQualifier::Before => tr!("gdate.before", date = date.year),
            _ => plain(date.year),
        },
        Some(GenDate::Between { from, to }) if from.year != to.year => {
            tr!("gdate.between", from = from.year, to = to.year)
        }
        Some(GenDate::Between { to, .. }) => plain(to.year),
        Some(GenDate::Period { from, to }) => {
            from.or(to).map_or_else(String::new, |d| plain(d.year))
        }
        _ => text.trim().to_string(),
    }
}

impl Store {
    /// Odškrtne „žijící“ všem zadaným osobám jedním krokem historie.
    pub fn mark_not_living(&mut self, ids: &[PersonId]) -> Result<NotLivingReport, StoreError> {
        let label = match ids {
            [id] => {
                let name = self.person_ref(*id)?.map(|p| p.name).unwrap_or_default();
                format!("{} {name}", tr!("history.not_living"))
            }
            _ => trn!("history.not_living_n", ids.len()),
        };
        self.edit(label.trim_end(), |c| {
            let mut report = NotLivingReport::default();
            for id in ids {
                let locked: Option<bool> = c
                    .query_row(
                        "SELECT locked FROM person WHERE id = ?1 AND living",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?;
                match locked {
                    Some(true) => report.skipped_locked += 1,
                    Some(false) => {
                        c.execute(
                            "UPDATE person SET living = 0, changed_at = ?2 WHERE id = ?1",
                            params![id, crate::edit::now_iso()],
                        )?;
                        report.changed += 1;
                    }
                    None => {}
                }
            }
            Ok(report)
        })
    }
}
