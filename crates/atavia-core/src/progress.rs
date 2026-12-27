//! Postup dlouhé práce (web, kniha rodu): kolik je hotovo a jestli nemá práce skončit.

use std::cell::Cell;
use std::io::{Error, ErrorKind, Result};

use crate::store::StoreError;

/// Krok práce a jeho díl ukazatele, zhruba podle času.
pub trait Weighted: Copy + PartialEq {
    fn weight(self) -> f64;
}

/// Dostává krok a hotový díl celé práce (0 až 1); vrátí-li `false`, práce skončí.
type Report<'a, S> = &'a dyn Fn(S, f64) -> bool;

/// Ukazatel přes všechny kroky, které práci čekají.
pub struct Progress<'a, S> {
    steps: Vec<S>,
    report: Report<'a, S>,
    last: Cell<f64>,
}

impl<'a, S: Weighted> Progress<'a, S> {
    pub fn new(steps: &[S], report: Report<'a, S>) -> Self {
        Self {
            steps: steps.to_vec(),
            report,
            last: Cell::new(0.0),
        }
    }

    /// Bez ukazatele.
    pub fn none() -> Progress<'static, S> {
        Progress::new(&[], &|_, _| true)
    }

    /// Z kroku `step` je hotovo `done` z `total`. Přerušenou práci ukončí chybou `Interrupted`.
    pub fn at(&self, step: S, done: usize, total: usize) -> Result<()> {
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
    pub(crate) fn store(
        &self,
        step: S,
        done: usize,
        total: usize,
    ) -> std::result::Result<(), StoreError> {
        Ok(self.at(step, done, total)?)
    }
}
