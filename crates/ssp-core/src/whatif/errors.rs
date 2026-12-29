use crate::archive::chain::columns::Side;
use crate::whatif::fast::{FAST, FASTER, largest_in_the_next_hour, largest_within_an_hour};
use crate::whatif::form::{After, Dial, Key, Shape, Way};
use crate::whatif::judge::{Contract, FIRST_START, JUDGED_WITHIN, Judged, Missed, OUTSIDE, Pair};
use crate::whatif::rules::{Alone, Rule};
use serde::Serialize;
use std::collections::BTreeMap;
use time::Date;

const MORNING_ENDS: u64 = 105 * 60;
const NOON_ENDS: u64 = 255 * 60;
pub(super) const FAR_FROM: f64 = 0.01;
pub const NO_DIAL: &str = "pair_no_dial";
pub const MOVES: usize = 0;
pub const KEEPS: usize = 1;
pub const SIMPLE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hour {
    Morning,
    Noon,
    Afternoon,
}

impl Hour {
    pub const ALL: [Self; 3] = [Self::Morning, Self::Noon, Self::Afternoon];

    pub(super) fn of(since_open: u64) -> Self {
        match since_open {
            ..MORNING_ENDS => Self::Morning,
            MORNING_ENDS..=NOON_ENDS => Self::Noon,
            _ => Self::Afternoon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Morning => "before_11_00",
            Self::Noon => "to_13_30",
            Self::Afternoon => "after_13_30",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Distance {
    Near,
    Middle,
    Far,
    Beyond,
}

impl Distance {
    pub const JUDGED: [Self; 3] = [Self::Near, Self::Middle, Self::Far];

    pub(super) fn of(distance: f64) -> Self {
        match distance {
            d if d < 0.005 => Self::Near,
            d if d <= FAR_FROM => Self::Middle,
            d if d <= JUDGED_WITHIN => Self::Far,
            _ => Self::Beyond,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Near => "below_half_a_percent",
            Self::Middle => "to_1_percent",
            Self::Far => "to_3_percent",
            Self::Beyond => "beyond_3_percent",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: Key,
    pub hour: Hour,
    pub distance: Distance,
    pub settled: bool,
    pub options: u32,
    pub errors: Vec<f64>,
}

impl Row {
    pub fn is_judged(&self) -> bool {
        self.distance != Distance::Beyond
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Priced {
    pub options: u32,
    pub real: f64,
    pub time_value: f64,
    pub predicted: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fast {
    pub way: Way,
    pub after: After,
    pub start: u64,
    pub settled: bool,
    pub options: u32,
    pub errors: Vec<f64>,
    pub settles_at: f64,
    pub near: Priced,
    pub far_puts: Priced,
    pub far_calls: Priced,
}

pub(super) fn time_value(contract: &Contract, settles_at: f64) -> f64 {
    let above = settles_at - contract.strike;
    let worth = match contract.side {
        Side::Call => above.max(0.0),
        Side::Put => (-above).max(0.0),
    };
    contract.real - worth
}

impl Priced {
    pub(super) fn add(&mut self, contract: &Contract, settles_at: f64, prices: &[f64]) {
        self.options += 1;
        self.real += contract.real;
        self.time_value += time_value(contract, settles_at);
        self.predicted.resize(prices.len(), 0.0);
        for (sum, price) in self.predicted.iter_mut().zip(prices) {
            *sum += price;
        }
    }
}

impl Fast {
    fn at(pair: &Pair<'_>, rules: usize) -> Self {
        Self {
            way: pair.key.way,
            after: pair.key.after,
            start: pair.start,
            settled: pair.ahead.is_settled(),
            options: 0,
            errors: vec![0.0; rules],
            settles_at: pair.ahead.strike_at(0.0),
            near: Priced::default(),
            far_puts: Priced::default(),
            far_calls: Priced::default(),
        }
    }

    fn add(&mut self, contract: &Contract, distance: Distance, prices: &[f64]) {
        self.options += 1;
        for (sum, price) in self.errors.iter_mut().zip(prices) {
            *sum += (price - contract.real).abs();
        }
        let sums = match (distance, contract.side) {
            (Distance::Near | Distance::Middle, _) => &mut self.near,
            (Distance::Far, Side::Put) => &mut self.far_puts,
            (Distance::Far, Side::Call) => &mut self.far_calls,
            (Distance::Beyond, _) => return,
        };
        sums.add(contract, self.settles_at, prices);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayErrors {
    pub date: Date,
    pub days_left: usize,
    pub vix: f64,
    pub largest: [f64; Way::ALL.len()],
    pub gaps: [Option<f64>; 2],
    pub rows: Vec<Row>,
    pub fast: Vec<Fast>,
    pub missed: Missed,
}

impl DayErrors {
    pub fn is_fast(&self, way: Way) -> bool {
        self.largest[way as usize] >= FAST
    }

    pub fn means(&self, wanted: impl Fn(&Row) -> bool) -> Option<Vec<f64>> {
        let mut options = 0;
        let mut sums: Vec<f64> = Vec::new();
        for row in self.rows.iter().filter(|row| wanted(row)) {
            options += row.options;
            sums.resize(row.errors.len(), 0.0);
            for (sum, error) in sums.iter_mut().zip(&row.errors) {
                *sum += error;
            }
        }
        let count = f64::from(options);
        (options > 0).then(|| sums.into_iter().map(|sum| sum / count).collect())
    }

    pub(super) fn of_rules(&self, columns: &[usize]) -> Self {
        let of = |values: &[f64]| columns.iter().map(|column| values[*column]).collect();
        let priced = |priced: &Priced| Priced {
            predicted: match priced.options {
                0 => Vec::new(),
                _ => of(&priced.predicted),
            },
            ..priced.clone()
        };
        let mut day = self.clone();
        for row in &mut day.rows {
            row.errors = of(&row.errors);
        }
        for fast in &mut day.fast {
            fast.errors = of(&fast.errors);
            for part in [&mut fast.near, &mut fast.far_puts, &mut fast.far_calls] {
                *part = priced(part);
            }
        }
        day
    }

    pub fn is_faster(&self, way: Way) -> bool {
        self.largest[way as usize] >= FASTER
    }
}

pub trait Dialled: Sync {
    fn shape(&self) -> Shape;

    fn alone(&self, key: Key) -> Option<Alone>;

    fn dial(&self, key: Key) -> Option<Dial>;

    fn rule(&self, key: Key, _minutes: f64, vix: f64, usual_days: f64) -> Option<Rule> {
        let answer = self.dial(key)?.at(vix, usual_days);
        Some(self.shape().timed(self.alone(key)?, answer))
    }
}

type Place = (Key, Hour, Distance, bool);

fn gap(day: &Judged, second: u64) -> Option<f64> {
    let cut = day.cut(second).ok()?;
    Some(cut.forward - cut.moment.index)
}

pub fn day_errors(day: &Judged, start_every: u64, dialled: &[&dyn Dialled]) -> DayErrors {
    errors_at(day, day.starts(start_every), dialled)
}

pub fn errors_at(
    day: &Judged,
    starts_at: impl Iterator<Item = u64>,
    dialled: &[&dyn Dialled],
) -> DayErrors {
    errors_seen(day, starts_at, dialled, |_, _, _| {})
}

pub(super) fn errors_seen(
    day: &Judged,
    starts_at: impl Iterator<Item = u64>,
    dialled: &[&dyn Dialled],
    mut seen: impl FnMut(&Pair<'_>, &Contract, &[f64]),
) -> DayErrors {
    let mut missed = day.unread.clone();
    let (mut unpriced, mut without, mut outside) = (0, 0, 0);
    let mut rows: BTreeMap<Place, (u32, Vec<f64>)> = BTreeMap::new();
    let mut starts: Vec<Fast> = Vec::new();
    day.each_pair_from(starts_at, &mut missed, |pair| {
        let usual_days = pair.ahead.usual_days();
        let chosen = dialled
            .iter()
            .map(|dialled| dialled.rule(pair.key, pair.minutes, day.vix, usual_days));
        let simple = [Some(Rule::Moves), Some(Rule::Keeps)];
        let rules: Option<Vec<Rule>> = simple.into_iter().chain(chosen).collect();
        let Some(rules) = rules else {
            without += 1;
            return;
        };
        let hour = Hour::of(pair.start - day.hours.open);
        let mut start = Fast::at(pair, rules.len());
        let (every, few): (Vec<&Contract>, Vec<&Contract>) = pair
            .contracts
            .iter()
            .partition(|contract| contract.reads.are_for_every_rule());
        outside += few.len() as u64;
        for contract in every {
            let sigma = |rule: &Rule| contract.reads.sigma(*rule).unwrap_or(f64::NAN);
            let sigmas: Vec<f64> = rules.iter().map(sigma).collect();
            unpriced += sigmas.iter().filter(|sigma| **sigma <= 0.0).count() as u64;
            let prices = contract.premiums.at_each(&sigmas);
            let distance = Distance::of(contract.distance);
            let (options, errors) = rows
                .entry((pair.key, hour, distance, start.settled))
                .or_insert_with(|| (0, vec![0.0; rules.len()]));
            *options += 1;
            for (sum, price) in errors.iter_mut().zip(&prices) {
                *sum += (price - contract.real).abs();
            }
            if distance != Distance::Beyond {
                seen(pair, contract, &prices);
                start.add(contract, distance, &prices);
            }
        }
        if start.options > 0 {
            starts.push(start);
        }
    });
    for (reason, count) in [
        (NO_DIAL, without),
        ("price_no_volatility", unpriced),
        (OUTSIDE, outside),
    ] {
        if count > 0 {
            *missed.entry(reason.to_string()).or_default() += count;
        }
    }
    let largest = Way::ALL.map(|way| largest_within_an_hour(&day.minutes, day.hours, way));
    let fast = Way::ALL
        .into_iter()
        .filter(|way| largest[*way as usize] >= FAST)
        .flat_map(|way| judged_start(day, &starts, way))
        .collect();
    DayErrors {
        date: day.day.date,
        days_left: day.day.days_left,
        vix: day.vix,
        largest,
        gaps: [day.hours.open + FIRST_START, day.hours.close].map(|second| gap(day, second)),
        rows: rows
            .into_iter()
            .map(|((key, hour, distance, settled), (options, errors))| Row {
                key,
                hour,
                distance,
                settled,
                options,
                errors,
            })
            .collect(),
        fast,
        missed,
    }
}

fn judged_start(day: &Judged, starts: &[Fast], way: Way) -> Vec<Fast> {
    let ahead = |start: u64| largest_in_the_next_hour(&day.minutes, start, way).unwrap_or(0.0);
    let hours = starts.iter().filter(|start| start.after == After::Sixty);
    let first_largest = hours.reduce(|best, start| match ahead(start.start) > ahead(best.start) {
        true => start,
        false => best,
    });
    let Some(chosen) = first_largest.map(|start| start.start) else {
        return Vec::new();
    };
    starts
        .iter()
        .filter(|start| start.start == chosen)
        .map(|start| Fast {
            way,
            ..start.clone()
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/errors.rs"]
mod tests;
