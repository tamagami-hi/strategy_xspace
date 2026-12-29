use crate::whatif::days::{Index, LOCKED_TO, LeftOut, Lock};
use crate::whatif::size::{InParts, SHORTEST_LEFT, SizeFormula, Stand};
use crate::whatif::walk::{Walk, Walks};
use time::Date;

const LOCKED: &str = "locked";
pub const ENOUGH: usize = 30;
pub const STARTS: [usize; 6] = [5, 10, 15, 20, 25, ENOUGH];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlySeen {
    pub date: Date,
    pub at: usize,
    pub came: f64,
    pub told: InParts,
}

impl EarlySeen {
    pub fn miss(&self, share: f64) -> f64 {
        self.came - self.told.rest - share * self.told.today
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Weight {
    AsItIs,
    Held(f64),
    Nothing,
}

impl Weight {
    pub const ASKED: [Self; 6] = [
        Self::AsItIs,
        Self::Held(15.0),
        Self::Held(30.0),
        Self::Held(60.0),
        Self::Held(120.0),
        Self::Nothing,
    ];

    pub fn name(self) -> String {
        match self {
            Self::AsItIs => "as_it_is".to_string(),
            Self::Held(minutes) => format!("held_back_by_{minutes}"),
            Self::Nothing => "nothing".to_string(),
        }
    }

    pub fn share(self, at: usize) -> f64 {
        let of = |held: f64, minutes: usize| minutes as f64 / (minutes as f64 + held);
        match self {
            _ if at >= ENOUGH => 1.0,
            Self::AsItIs => 1.0,
            Self::Held(held) => of(held, at) / of(held, ENOUGH),
            Self::Nothing => 0.0,
        }
    }
}

pub fn why_not_read(index: Index, date: Date) -> Option<&'static str> {
    match Lock::on(index, date) {
        Some(_) => Some(LOCKED),
        None => (date > LOCKED_TO).then(|| LeftOut::NeverJudged.name()),
    }
}

pub fn early_seen(
    before: &Walks,
    (day, week): (&Walk, Option<&[Walk]>),
    close: usize,
) -> Option<Vec<EarlySeen>> {
    let formula = SizeFormula::made(before, close, week.is_some())?;
    let lately = week.and_then(|week| formula.usual().lately(week));
    let to = close.min(day.last());
    let seen = STARTS.into_iter().filter_map(|at| {
        let vix = day.vix(at).filter(|_| at + SHORTEST_LEFT <= to)?;
        let stand = Stand {
            logs: day.logs(),
            at,
            vix,
            lately,
        };
        Some(EarlySeen {
            date: day.date,
            at,
            came: formula.came(day, (at, to), vix),
            told: formula.in_parts(&stand),
        })
    });
    Some(seen.collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/early.rs"]
mod tests;
