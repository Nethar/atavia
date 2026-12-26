//! Postup ukládání webu: kolik je hotovo a jestli nemá práce skončit.

use std::cell::Cell;
use std::io::{Error, ErrorKind, Result};

use serde::Serialize;

use crate::store::StoreError;

/// Co se právě dělá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Sestavení stránek osob, svazků a médií.
    Pages,
    /// Čtení fotek a souborů z rodokmenu.
    Media,
    /// Šifrování zaheslovaného webu.
    Encrypt,
    /// Skládání archivu ZIP nebo jednoho souboru.
    Pack,
    /// Zápis na disk.
    Write,
}

impl Step {
    /// Díl ukazatele, zhruba podle času.
    fn weight(self) -> f64 {
        match self {
            Step::Pages => 4.0,
            Step::Media => 1.0,
            Step::Encrypt | Step::Pack => 3.0,
            Step::Write => 2.0,
        }
    }
}

/// Dostává krok a hotový díl celé práce (0 až 1); vrátí-li `false`, práce skončí.
type Report<'a> = &'a dyn Fn(Step, f64) -> bool;

/// Ukazatel přes všechny kroky, které uložení čekají.
pub struct Progress<'a> {
    steps: Vec<Step>,
    report: Report<'a>,
    last: Cell<f64>,
}

impl<'a> Progress<'a> {
    pub fn new(steps: &[Step], report: Report<'a>) -> Self {
        Self {
            steps: steps.to_vec(),
            report,
            last: Cell::new(0.0),
        }
    }

    /// Bez ukazatele.
    pub fn none() -> Progress<'static> {
        Progress::new(&[], &|_, _| true)
    }

    /// Z kroku `step` je hotovo `done` z `total`. Přerušenou práci ukončí chybou `Interrupted`.
    pub fn at(&self, step: Step, done: usize, total: usize) -> Result<()> {
        let all: f64 = self.steps.iter().map(|s| s.weight()).sum();
        let before = self.steps.iter().take_while(|s| **s != step);
        let part = done as f64 / total.max(1) as f64;
        let now = (before.map(|s| s.weight()).sum::<f64>() + step.weight() * part) / all.max(1.0);
        // ukazatel se nikdy nevrací
        self.last.set(self.last.get().max(now.min(1.0)));
        if (self.report)(step, self.last.get()) {
            Ok(())
        } else {
            Err(Error::from(ErrorKind::Interrupted))
        }
    }

    /// Totéž pro práci s rodokmenem.
    pub(super) fn store(
        &self,
        step: Step,
        done: usize,
        total: usize,
    ) -> std::result::Result<(), StoreError> {
        Ok(self.at(step, done, total)?)
    }
}
