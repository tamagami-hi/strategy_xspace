use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::Setting;
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::added::{Added, Adds, NoLine};
use ssp_core::whatif::alike::{LEAST_PAST_DAYS, enough_past};
use ssp_core::whatif::cloud::{Columns, Edges, Grid, edges, edges_beside, grid};
use ssp_core::whatif::events::{Explained, explained};
use ssp_core::whatif::how_many::paths_for;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::lines::nearest;
use ssp_core::whatif::paths::{Dice, Paths, paths};
use ssp_core::whatif::picture::near_the_index;
use ssp_core::whatif::price::{Contract, Pricer};
use ssp_core::whatif::priced::{Expected, NotPriced, expected};
use ssp_core::whatif::rule::InYear;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::start::Start;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::turns::{DaysThatTurn, NotCounted, days_that_turn};
use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const LINES: usize = 3;
const THREADS: usize = 2;
const MOST_CHARTS_HELD: usize = 48;
const AN_HOUR: usize = 60;
pub const AN_HOUR_SECONDS: u64 = AN_HOUR as u64 * MINUTE;
const PAISE: f64 = 100.0;
const LOCKED: &str = "locked";
const NO_STRIKE: &str = "no_smile";
pub const NOT_LISTED: &str = "not_in_day";
const SETTLING: &str = "part_of_the_settlement_is_known";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    Spot,
    AtmStraddle,
    HeldStraddle,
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
pub struct Base {
    pub known: Arc<Known>,
    pub paths: Paths,
    pub edges: Edges,
    pub lines: [usize; LINES],
    pub alike: Option<usize>,
    pub turns: Result<DaysThatTurn, NotCounted>,
    pub explained: Vec<Explained>,
    pub expected: Result<Expected, NotPriced>,
    pub(super) charts: Mutex<BTreeMap<Of, Charted>>,
}

#[derive(Debug)]
pub struct Picture {
    pub base: Arc<Base>,
    pub added: Option<Result<Added, &'static str>>,
}

impl Deref for Picture {
    type Target = Base;

    fn deref(&self) -> &Base {
        &self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub edges: Edges,
    pub grid: Grid,
    pub lines: [Vec<f32>; LINES],
    pub added: Option<Vec<f32>>,
    pub beyond: bool,
    pub without: usize,
}

pub type Charted = Result<Arc<Chart>, &'static str>;

pub fn rule_of<'a>(installed: &'a Installed, known: &Known) -> Result<InYear<'a>, NotKnown> {
    let rule = installed.rule.for_day(known.date());
    rule.ok_or(NotKnown::NoRule)
}

fn drawn_paths(
    installed: &Installed,
    (start, seed): (&Start, u64),
    known: &Known,
) -> Result<Paths, NotKnown> {
    let left = known.hours().close.saturating_sub(known.second()) / MINUTE;
    let dice = Dice {
        seed,
        paths: paths_for(left as usize),
        least_past_days: LEAST_PAST_DAYS,
    };
    let rule = rule_of(installed, known)?;
    paths(known, &start.behind, &rule, dice)
}

fn added(
    installed: &Installed,
    setting: &Setting,
    (known, paths): (&Known, &Paths),
) -> Option<Result<Added, &'static str>> {
    let line = setting.line.as_ref()?;
    let is_open = |day| installed.answered.may_start(installed.ground.index(), day);
    if line.day().is_some_and(|day| !is_open(day)) {
        return Some(Err(LOCKED));
    }
    let found = || {
        let wanted = line.wanted().map_err(|(path, _)| path)?;
        let dialled = rule_of(installed, known).map_err(NotKnown::name)?;
        let adds = Adds {
            known,
            behind: &setting.start.behind,
            dialled: &dialled,
            paths,
        };
        adds.line(wanted).map_err(NoLine::name)
    };
    Some(found())
}

pub fn base(
    installed: &Installed,
    (start, seed): (&Start, u64),
    known: Arc<Known>,
) -> Result<Base, NotKnown> {
    let paths = drawn_paths(installed, (start, seed), &known)?;
    let around = edges(&paths.spots());
    let alike = match enough_past(&known, &installed.table, &start.trading) {
        Ok(count) | Err(NotKnown::FewPastDays(count)) => Some(count),
        Err(_) => None,
    };
    Ok(Base {
        lines: nearest(&paths.spots(), &around),
        edges: around,
        expected: expected(&known, &start.behind, &paths, LEAST_PAST_DAYS),
        turns: days_that_turn(&known, &start.behind, &paths),
        explained: explained(
            &known,
            start.earlier(&installed.table),
            (&paths, &start.behind),
        ),
        charts: Mutex::default(),
        known,
        paths,
        alike,
    })
}

pub fn with_its_line(installed: &Installed, setting: &Setting, base: Arc<Base>) -> Picture {
    Picture {
        added: added(installed, setting, (&base.known, &base.paths)),
        base,
    }
}

pub fn trace(installed: &Installed, setting: &Setting, known: &Known) -> Option<[f32; 2]> {
    let paths = drawn_paths(installed, (&setting.start, setting.seed), known).ok()?;
    an_hour_on(&edges(&paths.spots()))
}

pub fn an_hour_on(edges: &Edges) -> Option<[f32; 2]> {
    Some([*edges.lower.get(AN_HOUR)?, *edges.upper.get(AN_HOUR)?])
}

struct On<'a> {
    setting: &'a Setting,
    known: &'a Known,
    paths: &'a Paths,
    pricer: Result<Pricer<'a>, NotKnown>,
}

struct Values {
    each: Vec<f32>,
    beyond: bool,
}

fn chart(columns: &Columns<'_>, picture: &Base, beyond: bool) -> Chart {
    let edges = edges_beside(columns, &picture.paths.spots());
    Chart {
        grid: grid(columns, &edges),
        lines: picture.lines.map(|path| columns.path(path)),
        added: None,
        without: 0,
        edges,
        beyond,
    }
}

impl<'a> On<'a> {
    fn new(
        installed: &Installed,
        setting: &'a Setting,
        (known, paths): (&'a Known, &'a Paths),
    ) -> Self {
        Self {
            pricer: pricer(installed, setting, (known, paths)),
            setting,
            known,
            paths,
        }
    }

    fn along(&self, value: impl Fn(usize, usize) -> f64) -> Values {
        let of = |minute| (0..self.paths.count).map(move |path| (minute, path));
        let places = (0..self.paths.minutes()).flat_map(of);
        let each = places.map(|(minute, path)| value(minute, path) as f32);
        Values {
            each: each.collect(),
            beyond: false,
        }
    }

    fn volatility(&self) -> Values {
        let (behind, paths) = (&self.setting.start.behind, self.paths);
        let yearly = |minute: usize| {
            let ends = self.known.second() + minute as u64 * MINUTE;
            (behind.left(paths.from + minute) / behind.years(ends)).sqrt()
        };
        let yearly: Vec<f64> = (0..paths.minutes()).map(yearly).collect();
        self.along(|minute, path| f64::from(paths.height(minute)[path]) * yearly[minute])
    }

    fn gap(&self) -> Result<Values, &'static str> {
        self.known.cut().forward_gap.ok_or(SETTLING)?;
        let pricer = self.pricer.as_ref().map_err(|why| why.name())?;
        Ok(self.along(|minute, path| {
            let spot = f64::from(self.paths.spot(minute)[path]);
            spot * (pricer.carried(path, minute) - 1.0)
        }))
    }

    fn premiums(&self, legs: &[Contract]) -> Result<Values, &'static str> {
        let pricer = self.pricer.as_ref().map_err(|why| why.name())?;
        let mut priced = legs.iter().map(|leg| pricer.contract(*leg));
        let mut both = priced.next().ok_or(NO_STRIKE)?;
        for other in priced {
            both.beyond |= other.beyond;
            for (sum, other) in both.values.iter_mut().zip(&other.values) {
                *sum += other;
            }
        }
        Ok(Values {
            each: both.values,
            beyond: both.beyond,
        })
    }

    fn values(&self, of: Of) -> Result<Values, &'static str> {
        let both = |strike: f64| [Side::Call, Side::Put].map(|side| Contract { side, strike });
        let listed = |strike: i64| {
            let strike = strike as f64 / PAISE;
            let is_listed = self.known.prices().lists(strike);
            is_listed.then_some(strike).ok_or(NOT_LISTED)
        };
        let one = |side, strike| {
            let strike = listed(strike)?;
            self.premiums(&[Contract { side, strike }])
        };
        match of {
            Of::Spot => Ok(self.along(|minute, path| f64::from(self.paths.spot(minute)[path]))),
            Of::AtmIv => Ok(self.volatility()),
            Of::FuturesGap => self.gap(),
            Of::Call(strike) => one(Side::Call, strike),
            Of::Put(strike) => one(Side::Put, strike),
            Of::Straddle(strike) => self.premiums(&both(listed(strike)?)),
            Of::HeldStraddle => {
                let strike = near_the_index(self.known).ok_or(NO_STRIKE)?;
                self.premiums(&both(strike))
            }
            Of::AtmStraddle => {
                let pricer = self.pricer.as_ref().map_err(|why| why.name())?;
                let listed = &self.known.prices().strikes;
                Ok(Values {
                    each: pricer.rolling_straddle(listed),
                    beyond: false,
                })
            }
        }
    }
}

pub fn pricer<'a>(
    installed: &Installed,
    setting: &Setting,
    (known, paths): (&'a Known, &'a Paths),
) -> Result<Pricer<'a>, NotKnown> {
    let rule = rule_of(installed, known)?;
    Pricer::new(known, &setting.start.behind, paths, &rule)
}

pub fn each_of(
    installed: &Installed,
    setting: &Setting,
    (known, paths): (&Known, &Paths),
    of: Of,
) -> Result<Vec<Vec<f32>>, &'static str> {
    let found = On::new(installed, setting, (known, paths)).values(of)?;
    let columns = Columns::of(paths.count, &found.each);
    Ok((0..paths.count).map(|path| columns.path(path)).collect())
}

impl Base {
    fn held(&self) -> MutexGuard<'_, BTreeMap<Of, Charted>> {
        self.charts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn charted(&self, of: Of, paths: &On<'_>) -> Charted {
        if let Some(held) = self.held().get(&of) {
            return held.clone();
        }
        let made = paths.values(of).map(|found| {
            let columns = Columns::of(self.paths.count, &found.each);
            Arc::new(Chart {
                without: self.paths.without(&found.each),
                ..chart(&columns, self, found.beyond)
            })
        });
        let mut held = self.held();
        if held.len() >= MOST_CHARTS_HELD {
            held.clear();
        }
        held.insert(of, made.clone());
        made
    }
}

pub fn charts(
    installed: &Installed,
    setting: &Setting,
    picture: &Picture,
    asked: &[Of],
) -> Vec<(Of, Charted)> {
    let known = picture.known.as_ref();
    let paths = On::new(installed, setting, (known, &picture.paths));
    let added = picture.added.as_ref().and_then(|added| added.as_ref().ok());
    let added = added.map(|added| On::new(installed, setting, (known, &added.line)));
    let of = |of: Of| {
        let chart = picture.base.charted(of, &paths)?;
        let Some(added) = &added else {
            return Ok(chart);
        };
        Ok(Arc::new(Chart {
            added: Some(added.values(of)?.each),
            ..chart.as_ref().clone()
        }))
    };
    spread(THREADS, asked, |asked| (*asked, of(*asked)))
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
pub(crate) mod tests;
