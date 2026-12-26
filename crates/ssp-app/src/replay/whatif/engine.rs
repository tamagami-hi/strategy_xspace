use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::Setting;
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::alike::{LEAST_PAST_DAYS, enough_past};
use ssp_core::whatif::cloud::{Columns, Edges, Grid, edges, grid};
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::lines::nearest;
use ssp_core::whatif::paths::{Dice, Paths, paths};
use ssp_core::whatif::picture::at_the_money;
use ssp_core::whatif::price::{Contract, Pricer};
use ssp_core::whatif::rule::InYear;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::turns::{DaysThatTurn, days_that_turn};
use std::sync::Arc;

pub const PATHS: usize = 2_000;
pub const LINES: usize = 3;
const THREADS: usize = 2;
const AN_HOUR: usize = 60;
pub const AN_HOUR_SECONDS: u64 = AN_HOUR as u64 * MINUTE;
const PAISE: f64 = 100.0;
const NO_STRIKE: &str = "no_smile";
pub const NOT_LISTED: &str = "not_in_day";
const SETTLING: &str = "part_of_the_settlement_is_known";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    Spot,
    AtmStraddle,
    AtmIv,
    FuturesGap,
    Call(i64),
    Put(i64),
    Straddle(i64),
}

pub fn contract_of(side: Side, strike_paise: i64) -> Contract {
    Contract {
        side,
        strike: strike_paise as f64 / PAISE,
    }
}

#[derive(Debug)]
pub struct Picture {
    pub known: Arc<Known>,
    pub paths: Paths,
    pub edges: Edges,
    pub lines: [usize; LINES],
    pub alike: Option<usize>,
    pub turns: Option<DaysThatTurn>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub edges: Edges,
    pub grid: Grid,
    pub lines: [Vec<f32>; LINES],
    pub beyond: bool,
    pub without: usize,
}

pub type Charted = Result<Arc<Chart>, &'static str>;

pub fn rule_of<'a>(installed: &'a Installed, known: &Known) -> Result<InYear<'a>, NotKnown> {
    let rule = installed.rule.for_day(known.date());
    rule.ok_or(NotKnown::NoRule)
}

fn drawn_paths(installed: &Installed, setting: &Setting, known: &Known) -> Result<Paths, NotKnown> {
    let dice = Dice {
        seed: setting.seed,
        paths: PATHS,
        least_past_days: LEAST_PAST_DAYS,
    };
    let rule = rule_of(installed, known)?;
    paths(known, &setting.start.behind, &rule, dice)
}

pub fn draw(
    installed: &Installed,
    setting: &Setting,
    known: Arc<Known>,
) -> Result<Picture, NotKnown> {
    let paths = drawn_paths(installed, setting, &known)?;
    let around = edges(&paths.spots());
    let alike = match enough_past(&known, &installed.table, &setting.start.trading) {
        Ok(count) | Err(NotKnown::FewPastDays(count)) => Some(count),
        Err(_) => None,
    };
    Ok(Picture {
        lines: nearest(&paths.spots(), &around),
        edges: around,
        turns: days_that_turn(&known, &setting.start.behind, &paths).ok(),
        known,
        paths,
        alike,
    })
}

pub fn trace(installed: &Installed, setting: &Setting, known: &Known) -> Option<[f32; 2]> {
    let paths = drawn_paths(installed, setting, known).ok()?;
    an_hour_on(&edges(&paths.spots()))
}

pub fn an_hour_on(edges: &Edges) -> Option<[f32; 2]> {
    Some([*edges.lower.get(AN_HOUR)?, *edges.upper.get(AN_HOUR)?])
}

fn chart(columns: &Columns<'_>, picture: &Picture, (beyond, without): (bool, usize)) -> Chart {
    let edges = edges(columns);
    Chart {
        grid: grid(columns, &edges),
        lines: picture.lines.map(|path| columns.path(path)),
        edges,
        beyond,
        without,
    }
}

fn option(picture: &Picture, pricer: &Pricer<'_>, contract: Contract) -> Chart {
    let priced = pricer.contract(contract);
    let beyond = (priced.beyond, priced.unpriced);
    chart(&priced.columns(), picture, beyond)
}

fn straddle(picture: &Picture, pricer: &Pricer<'_>, strike: f64) -> Chart {
    let [mut both, put] =
        [Side::Call, Side::Put].map(|side| pricer.contract(Contract { side, strike }));
    for (sum, put) in both.values.iter_mut().zip(&put.values) {
        *sum += put;
    }
    let without = picture.paths.without(&both.values);
    let beyond = (both.beyond || put.beyond, without);
    chart(&both.columns(), picture, beyond)
}

fn along(picture: &Picture, value: impl Fn(usize, usize) -> f64) -> Chart {
    let paths = &picture.paths;
    let of = |minute| (0..paths.count).map(move |path| (minute, path));
    let places = (0..paths.minutes()).flat_map(of);
    let values: Vec<f32> = places
        .map(|(minute, path)| value(minute, path) as f32)
        .collect();
    let without = paths.without(&values);
    chart(
        &Columns::of(paths.count, &values),
        picture,
        (false, without),
    )
}

fn volatility(setting: &Setting, picture: &Picture) -> Chart {
    let (behind, paths) = (&setting.start.behind, &picture.paths);
    let second = picture.known.second();
    let yearly = |minute: usize| {
        let ends = second + minute as u64 * MINUTE;
        (behind.left(paths.from + minute) / behind.years(ends)).sqrt()
    };
    let yearly: Vec<f64> = (0..paths.minutes()).map(yearly).collect();
    along(picture, |minute, path| {
        f64::from(paths.height(minute)[path]) * yearly[minute]
    })
}

fn gap(picture: &Picture) -> Option<Chart> {
    let cut = picture.known.cut();
    cut.forward_gap?;
    let above = cut.forward / cut.moment.index - 1.0;
    let paths = &picture.paths;
    Some(along(picture, |minute, path| {
        f64::from(paths.spot(minute)[path]) * above
    }))
}

pub fn pricer<'a>(
    installed: &Installed,
    setting: &Setting,
    picture: &'a Picture,
) -> Result<Pricer<'a>, NotKnown> {
    let rule = rule_of(installed, &picture.known)?;
    let behind = &setting.start.behind;
    Pricer::new(&picture.known, behind, &picture.paths, &rule)
}

pub fn charts(
    installed: &Installed,
    setting: &Setting,
    picture: &Picture,
    asked: &[Of],
) -> Vec<(Of, Charted)> {
    let known = &picture.known;
    let pricer = pricer(installed, setting, picture);
    let of = |of: &Of| {
        match of {
            Of::Spot => return Ok(chart(&picture.paths.spots(), picture, (false, 0))),
            Of::AtmIv => return Ok(volatility(setting, picture)),
            Of::FuturesGap => return gap(picture).ok_or(SETTLING),
            _ => {}
        }
        let listed = |strike: i64| known.prices().lists(strike as f64 / PAISE);
        if let Of::Call(strike) | Of::Put(strike) | Of::Straddle(strike) = of
            && !listed(*strike)
        {
            return Err(NOT_LISTED);
        }
        let pricer = pricer.as_ref().map_err(|why| why.name())?;
        let option = |side, strike| option(picture, pricer, contract_of(side, strike));
        match of {
            Of::Call(strike) => Ok(option(Side::Call, *strike)),
            Of::Put(strike) => Ok(option(Side::Put, *strike)),
            Of::Straddle(strike) => Ok(straddle(picture, pricer, *strike as f64 / PAISE)),
            Of::Spot | Of::AtmStraddle | Of::AtmIv | Of::FuturesGap => {
                let strike = at_the_money(known).ok_or(NO_STRIKE)?;
                Ok(straddle(picture, pricer, strike))
            }
        }
    };
    spread(THREADS, asked, |asked| (*asked, of(asked).map(Arc::new)))
}

pub fn near(picture: &Picture, second: u64, spot: f64) -> Option<(usize, usize)> {
    let since = second.checked_sub(picture.known.second())?;
    let (minute, part) = ((since / MINUTE) as usize, (since % MINUTE) as f32);
    let next = minute + usize::from(part > 0.0);
    if next >= picture.paths.minutes() {
        return None;
    }
    let (now, next) = (picture.paths.spot(minute), picture.paths.spot(next));
    let part = part / MINUTE as f32;
    let along = now.iter().zip(next);
    let along = along.map(|(now, next)| {
        if part > 0.0 {
            now + (next - now) * part
        } else {
            *now
        }
    });
    let known = along.enumerate().filter(|(_, level)| !level.is_nan());
    let levels: Vec<(usize, f32)> = known.collect();
    let spot = spot as f32;
    let below = levels.iter().filter(|(_, level)| *level < spot).count();
    let away = |level: &(usize, f32)| (level.1 - spot).abs();
    let nearest = levels.iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
    Some((below, nearest.0))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/engine.rs"]
mod tests;
