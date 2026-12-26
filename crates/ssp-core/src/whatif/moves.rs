use crate::whatif::average::Settling;
use crate::whatif::behind::Behind;
use crate::whatif::errors::Dialled;
use crate::whatif::known::Known;
use crate::whatif::paths::{Paths, today};
use crate::whatif::price::{Contract, PathAt, Pricer};
use crate::whatif::priced::NotPriced;

pub const INDEX_PERCENT: [f64; 11] = [-8.0, -5.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 5.0, 8.0];
pub const VOLATILITY_TIMES: [f64; 5] = [0.8, 1.0, 1.25, 1.5, 2.0];
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub price: Option<f64>,
    pub beyond: bool,
}

pub type Table = [[Cell; INDEX_PERCENT.len()]; VOLATILITY_TIMES.len()];

pub fn on_a_line(
    pricer: &Pricer<'_>,
    of: Contract,
    (path, minute): (usize, usize),
) -> Result<Table, NotPriced> {
    let now = pricer.path_at(path, minute);
    if now.spot.is_nan() {
        return Err(NotPriced::Halted);
    }
    let goes = INDEX_PERCENT.map(|percent| 1.0 + percent / PERCENT);
    Ok(VOLATILITY_TIMES.map(|times| {
        let moved = goes.map(|goes| PathAt {
            spot: now.spot * goes,
            height: now.height * times,
            grown: now.grown * times,
            ..now
        });
        let prices = pricer.each(of, minute, &moved);
        std::array::from_fn(|at| Cell {
            price: Some(prices[at]).filter(|price| !price.is_nan()),
            beyond: pricer.is_beyond(of.strike / goes[at]),
        })
    }))
}

pub fn on_the_day(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    of: Contract,
) -> Result<Table, NotPriced> {
    let (now, height) = (known.moment(), known.cut().height);
    if now.settling != Settling::Whole {
        return Err(NotPriced::SettlementBegun);
    }
    let stands = [now.index, height, 1.0].map(|value| vec![value as f32]);
    let paths = Paths::of(today(known).last(), 1, stands);
    let pricer = Pricer::new(known, behind, &paths, dialled)?;
    on_a_line(&pricer, of, (0, 0))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/moves.rs"]
mod tests;
