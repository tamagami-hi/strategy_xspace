use crate::archive::chain::columns::Side;
use crate::whatif::behind::Behind;
use crate::whatif::cloud::{Columns, Edges, edges, edges_beside};
use crate::whatif::errors::Dialled;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::lines::{Row, nearest, row};
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::price::{Contract, Priced, Pricer, in_paise, nearest_listed};
use crate::whatif::threads::spread;
use crate::whatif::turns::{DaysThatTurn, NotCounted, days_that_turn};
use std::time::{Duration, Instant};

pub const LINES: [&str; 3] = ["lower", "normal", "upper"];
const FURTHER_OUT: [f64; 2] = [0.01, 0.02];

#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub contract: Contract,
    pub last: Option<f64>,
    pub priced: Priced,
    pub edges: Edges,
    pub means: Vec<f32>,
    pub beyond_from: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub path: usize,
    pub index: Row,
    pub straddle: Option<Row>,
}

#[derive(Debug)]
pub struct Picture {
    pub dice: Dice,
    pub paths: Paths,
    pub edges: Edges,
    pub lines: Vec<Line>,
    pub strike: Option<f64>,
    pub options: Vec<Drawn>,
    pub turns: Result<DaysThatTurn, NotCounted>,
    pub took: [Duration; 2],
}

pub fn at_the_money(known: &Known) -> Option<f64> {
    let (prices, forward) = (known.prices(), known.cut().forward);
    let both = |strike: f64| [Side::Call, Side::Put].map(|side| prices.price(side, strike));
    let priced = prices.strikes.iter().copied();
    let priced = priced.filter(|strike| both(*strike).iter().all(Option::is_some));
    priced.min_by(|a, b| (a - forward).abs().total_cmp(&(b - forward).abs()))
}

pub fn near_the_index(known: &Known) -> Option<f64> {
    let listed = in_paise(&known.prices().strikes);
    nearest_listed(&listed, known.moment().index)
}

pub fn near_the_forward(known: &Known) -> Option<f64> {
    let listed = in_paise(&known.prices().strikes);
    nearest_listed(&listed, known.cut().forward)
}

pub fn further_out(known: &Known, side: Side, out: f64) -> Option<Contract> {
    let sign = match side {
        Side::Put => -1.0,
        Side::Call => 1.0,
    };
    let wanted = known.cut().forward * (1.0 + sign * out);
    let prices = known.prices();
    let priced = prices.strikes.iter().copied();
    let priced = priced.filter(|strike| prices.price(side, *strike).is_some());
    let nearest = priced.min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()));
    nearest.map(|strike| Contract { side, strike })
}

pub fn asked(known: &Known) -> Vec<Contract> {
    let mut asked = Vec::new();
    let near = at_the_money(known);
    let money = near.map(|strike| [Side::Call, Side::Put].map(|side| Contract { side, strike }));
    asked.extend(money.into_iter().flatten());
    for side in [Side::Put, Side::Call] {
        for out in FURTHER_OUT {
            let found = further_out(known, side, out);
            asked.extend(found.filter(|found| !asked.contains(found)));
        }
    }
    asked
}

fn means(columns: &Columns<'_>) -> Vec<f32> {
    let of = |minute| {
        let values = columns.at(minute).iter();
        let sum: f64 = values.map(|value| f64::from(*value)).sum();
        (sum / columns.paths() as f64) as f32
    };
    (0..columns.minutes()).map(of).collect()
}

pub fn picture(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    (dice, contracts, threads): (Dice, &[Contract], usize),
) -> Result<Picture, NotKnown> {
    let began = Instant::now();
    let drawn = paths(known, behind, dialled, dice)?;
    let spots = drawn.spots();
    let around = edges(&spots);
    let chosen = nearest(&spots, &around);
    let first = began.elapsed();
    let began = Instant::now();
    let pricer = Pricer::new(known, behind, &drawn, dialled)?;
    let strike = at_the_money(known);
    let options = spread(threads, contracts, |contract| {
        let priced = pricer.contract(*contract);
        Drawn {
            contract: *contract,
            last: known.prices().price(contract.side, contract.strike),
            edges: edges_beside(&priced.columns(), &spots),
            means: means(&priced.columns()),
            beyond_from: pricer.beyond_from(contract.strike),
            priced,
        }
    });
    let straddle = |path: usize| {
        let strike = strike?;
        let of = |side| {
            let drawn = options.iter();
            let mut drawn = drawn.filter(|drawn| drawn.contract == Contract { side, strike });
            Some(drawn.next()?.priced.columns().path(path))
        };
        let (call, put) = (of(Side::Call)?, of(Side::Put)?);
        let sum = call.iter().zip(&put).map(|(call, put)| call + put);
        row(&sum.collect::<Vec<f32>>())
    };
    let line = |path: usize| {
        Some(Line {
            path,
            index: row(&spots.path(path))?,
            straddle: straddle(path),
        })
    };
    Ok(Picture {
        dice,
        lines: chosen.into_iter().filter_map(line).collect(),
        edges: around,
        strike,
        turns: days_that_turn(known, behind, &drawn),
        took: [first, began.elapsed()],
        paths: drawn,
        options,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/picture.rs"]
pub(crate) mod tests;
