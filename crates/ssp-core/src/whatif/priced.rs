use crate::whatif::average::Settling;
use crate::whatif::behind::Behind;
use crate::whatif::cloud::placed;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::{Paths, today};

const EVERY: usize = 5;
const PERCENT: f64 = 100.0;
const DAYS_OF_A_HUNDRED: usize = 95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotPriced {
    #[error(transparent)]
    NotKnown(#[from] NotKnown),
    #[error("part of the settlement is known, so what is left of a price says no volatility")]
    SettlementBegun,
    #[error("no minute has come after the one that is drawn from")]
    NotReachedYet,
    #[error("the line has no level at that minute: trading was halted")]
    Halted,
    #[error("less of the day is left than the size of a day's rest was made for")]
    LittleLeft,
}

impl NotPriced {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotKnown(why) => why.name(),
            Self::SettlementBegun => "part_of_the_settlement_is_known",
            Self::NotReachedYet => "not_reached_yet",
            Self::Halted => "halted",
            Self::LittleLeft => "under_30_minutes_left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expected {
    pub options: f64,
    pub half_of_the_paths: f64,
    pub further_apart: Result<bool, NotPriced>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PricedIn {
    pub priced: f64,
    pub moved: f64,
}

impl PricedIn {
    pub fn times(self) -> f64 {
        self.moved / self.priced
    }
}

fn priced(known: &Known, behind: &Behind, (from, until): (usize, usize)) -> Result<f64, NotPriced> {
    match known.moment().settling {
        Settling::Whole => Ok(known.cut().height * behind.between(from, until).sqrt()),
        Settling::Part { .. } => Err(NotPriced::SettlementBegun),
    }
}

pub fn expected(
    known: &Known,
    behind: &Behind,
    paths: &Paths,
    least_past_days: usize,
) -> Result<Expected, NotPriced> {
    let options = priced(known, behind, (paths.from, behind.close()))?;
    Ok(Expected {
        options,
        half_of_the_paths: half_of(paths),
        further_apart: further_apart((known, options), behind, least_past_days),
    })
}

fn half_of(paths: &Paths) -> f64 {
    let ended = paths.spots().stood_by(paths.minutes() - 1);
    let moved = ended.iter().zip(paths.spot(0));
    let mut moved: Vec<f32> = moved
        .map(|(end, start)| (end / start - 1.0).abs())
        .collect();
    let half = (moved.len() - 1) / 2;
    f64::from(placed(&mut moved, half))
}

fn further_apart(
    (known, options): (&Known, f64),
    behind: &Behind,
    least_past_days: usize,
) -> Result<bool, NotPriced> {
    let apart = |(priced, expected): (f64, f64)| (priced / expected).ln().abs();
    let so_far = today(known);
    let vix = known.india_vix().ok_or(NotKnown::NoVix)? / PERCENT;
    let from = so_far.last();
    let rest = behind.rest_of_the_day(from);
    let rest = rest.ok_or(NotPriced::LittleLeft)?;
    let now = apart((options, behind.expected(&rest, &so_far, vix)));
    let alike = behind.alike().iter();
    let then = alike.filter_map(|then| behind.priced_and_expected(&rest, then, from));
    let then: Vec<f64> = then.map(apart).collect();
    if then.len() < least_past_days {
        return Err(NotKnown::FewPastDays(then.len()).into());
    }
    let closer = then.iter().filter(|then| **then < now).count();
    Ok(100 * closer >= DAYS_OF_A_HUNDRED * then.len())
}

pub fn priced_in(known: &Known, behind: &Behind, levels: &[f32]) -> Result<PricedIn, NotPriced> {
    let ends = levels.iter().rposition(|level| !level.is_nan());
    let ends = ends.filter(|ends| *ends > 0);
    let ends = ends.ok_or(NotPriced::NotReachedYet)?;
    let marks = (0..ends).step_by(EVERY).chain([ends]);
    let logs: Vec<f64> = marks.map(|at| f64::from(levels[at]).ln()).collect();
    if logs.iter().any(|log| log.is_nan()) {
        return Err(NotKnown::NoIndex.into());
    }
    let squares = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
    let from = today(known).last();
    Ok(PricedIn {
        priced: priced(known, behind, (from, from + ends))?,
        moved: squares.sum::<f64>().sqrt(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/priced.rs"]
mod tests;
