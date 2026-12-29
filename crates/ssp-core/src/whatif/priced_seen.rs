use crate::archive::chain::columns::Side;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::cloud::Columns;
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{Mark, Named, edges, ranges};
use crate::whatif::paths::Paths;
use crate::whatif::picture::{at_the_money, further_out};
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::spot::MINUTE;
use time::Date;

pub const PRICED: [&str; 5] = [
    "straddle",
    "put_1_below",
    "put_2_below",
    "call_1_above",
    "call_2_above",
];
pub const ENDS: [(&str, Option<usize>); 2] = [("60_minutes", Some(60)), ("close", None)];
const OUT: [(Side, f64); 4] = [
    (Side::Put, 0.01),
    (Side::Put, 0.02),
    (Side::Call, 0.01),
    (Side::Call, 0.02),
];
pub const MOST_DAYS_LEFT: usize = 1;
const CLOSE: usize = ENDS.len() - 1;
const TICKS_IN_A_RUPEE: f64 = 20.0;
pub const EXPIRY_DAY_CLOSES_BY: &str = "the_settlement";
pub const BOTH: &str = "0_or_1_day_left";
pub const LEFT: [&str; 2] = ["expiry_day", "1_day_left"];
pub const WENT: [&str; 2] = ["the_index_fell", "the_index_rose"];

#[derive(Debug, Clone, PartialEq)]
pub struct PricedSeen {
    pub date: Date,
    pub days_left: usize,
    pub stands: [[Option<Stands>; ENDS.len()]; PRICED.len()],
    pub ticks: [[Option<Ticks>; ENDS.len()]; PRICED.len()],
}

fn ticks(rupees: f64) -> f64 {
    (rupees * TICKS_IN_A_RUPEE).round().max(1.0)
}

fn drawn(prices: &[f32], (paths, minute): (&Columns<'_>, usize)) -> Vec<f64> {
    let index = paths.at(minute);
    let of = |(path, index): (usize, &f32)| {
        let at = |minute: usize| prices[minute * paths.paths() + path];
        let now = at(minute);
        if !now.is_nan() {
            return ticks(f64::from(now));
        }
        let known = (0..minute).map(at).rfind(|price| !price.is_nan());
        match known {
            Some(last) if index.is_nan() && last < at(0) => f64::NEG_INFINITY,
            Some(_) if index.is_nan() => f64::INFINITY,
            _ => f64::NAN,
        }
    };
    index.iter().enumerate().map(of).collect()
}

fn legs<D>(start: &Start<'_, D>) -> [Vec<Contract>; PRICED.len()] {
    let mut legs: [Vec<Contract>; PRICED.len()] = Default::default();
    if let Some(strike) = at_the_money(start.known) {
        legs[0] = [Side::Call, Side::Put]
            .map(|side| Contract { side, strike })
            .to_vec();
    }
    for (legs, (side, out)) in legs[1..].iter_mut().zip(OUT) {
        legs.extend(further_out(start.known, side, out));
    }
    legs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClosesBy {
    Settlement,
    LastTrade,
}

struct Real {
    minutes: [Option<usize>; ENDS.len()],
    ticks: [[Option<f64>; ENDS.len()]; PRICED.len()],
}

fn settled<D>(
    start: &Start<'_, D>,
    legs: &[Vec<Contract>; PRICED.len()],
) -> Option<[Option<f64>; PRICED.len()]> {
    let way = start.way.column().path(0);
    let whole = vec![1.0; way.len()];
    let real = Paths::of(start.paths.from, 1, [way, whole.clone(), whole]);
    let pricer = Pricer::new(start.known, start.behind, &real, start.dialled).ok()?;
    let of = |of: usize| {
        let worth = on_the_paths(&pricer, &legs[of]).last().copied()?;
        (!worth.is_nan()).then(|| ticks(f64::from(worth)))
    };
    Some(std::array::from_fn(of))
}

fn real<D: PlayedDay>(
    start: &Start<'_, D>,
    legs: &[Vec<Contract>; PRICED.len()],
    by: ClosesBy,
) -> Real {
    let known = start.known;
    let settles = by == ClosesBy::Settlement && known.day().days_left == 0;
    let last = start.paths.minutes() - 1;
    let minutes = ENDS.map(|(_, minutes)| match minutes {
        None => Some(last),
        Some(minutes) => Some(minutes).filter(|minutes| *minutes < last),
    });
    let traded = |end: usize| {
        let ends = known.second() + minutes[end]? as u64 * MINUTE;
        let is_asked = end != CLOSE || !settles;
        is_asked.then(|| start.day.traded(known.hours().open, ends))?
    };
    let came: [_; ENDS.len()] = std::array::from_fn(traded);
    let settled = settles.then(|| settled(start, legs)).flatten();
    let ticks = std::array::from_fn(|of: usize| {
        let legs = &legs[of];
        std::array::from_fn(|end: usize| {
            if settles && end == CLOSE {
                return settled?[of];
            }
            let prices = came[end].as_ref()?;
            let real = legs.iter().map(|leg| prices.price(leg.side, leg.strike));
            let real: f64 = real.sum::<Option<f64>>().filter(|_| !legs.is_empty())?;
            Some(ticks(real))
        })
    });
    Real { minutes, ticks }
}

fn on_the_paths(pricer: &Pricer<'_>, legs: &[Contract]) -> Vec<f32> {
    let mut sum: Vec<f32> = Vec::new();
    for contract in legs {
        let priced = pricer.contract(*contract).values;
        match sum.is_empty() {
            true => sum = priced,
            false => sum
                .iter_mut()
                .zip(priced)
                .for_each(|(sum, more)| *sum += more),
        }
    }
    sum
}

pub fn priced_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<Result<PricedSeen, NotKnown>> {
    let days_left = start.known.day().days_left;
    (days_left <= MOST_DAYS_LEFT).then(|| priced_on(start, start.paths))
}

pub fn priced_on<D: PlayedDay>(
    start: &Start<'_, D>,
    paths: &Paths,
) -> Result<PricedSeen, NotKnown> {
    let (known, spots) = (start.known, paths.spots());
    let pricer = Pricer::new(known, start.behind, paths, start.dialled)?;
    let mut dice = SplitMix64::new(known.second());
    let legs = legs(start);
    let real = real(start, &legs, ClosesBy::Settlement);
    let mut seen = PricedSeen {
        date: known.date(),
        days_left: known.day().days_left,
        stands: Default::default(),
        ticks: Default::default(),
    };
    for (of, legs) in legs.iter().enumerate() {
        let sum = on_the_paths(&pricer, legs);
        for end in 0..ENDS.len() {
            let Some((minute, real)) = real.minutes[end].zip(real.ticks[of][end]) else {
                continue;
            };
            let drawn = drawn(&sum, (&spots, minute));
            let stands = Stands::among(drawn.iter().copied(), real);
            seen.stands[of][end] = Some(stands.untied(&mut dice));
            seen.ticks[of][end] = Ticks::beside(drawn, real);
        }
    }
    Ok(seen)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ticks {
    pub real: f64,
    pub middle: f64,
}

impl Ticks {
    fn beside(mut drawn: Vec<f64>, real: f64) -> Option<Self> {
        drawn.retain(|price| !price.is_nan());
        drawn.sort_by(f64::total_cmp);
        let middle = *drawn.get(drawn.len() / 2)?;
        Some(Self { real, middle })
    }

    pub fn rupees_over(self) -> f64 {
        (self.real - self.middle) / TICKS_IN_A_RUPEE
    }
}

pub fn ticks_seen<D: PlayedDay>(
    start: &Start<'_, D>,
) -> Result<[Option<Ticks>; PRICED.len()], NotKnown> {
    let pricer = Pricer::new(start.known, start.behind, start.paths, start.dialled)?;
    let legs = legs(start);
    let real = real(start, &legs, ClosesBy::LastTrade);
    let of = |of: usize| {
        let (minute, real) = real.minutes[CLOSE].zip(real.ticks[of][CLOSE])?;
        let sum = on_the_paths(&pricer, &legs[of]);
        Ticks::beside(drawn(&sum, (&start.paths.spots(), minute)), real)
    };
    Ok(std::array::from_fn(of))
}

pub fn priced_marks(seen: &[PricedSeen]) -> Vec<Mark> {
    let groups = [
        (BOTH, None),
        (LEFT[0], Some(0)),
        (LEFT[1], Some(MOST_DAYS_LEFT)),
    ];
    let mut marks = Vec::new();
    for (group, left) in groups {
        let days = || {
            let days = seen.iter();
            days.filter(move |day| left.is_none_or(|left| day.days_left == left))
        };
        for (of, priced) in PRICED.iter().enumerate() {
            for (end, (name, _)) in ENDS.iter().enumerate() {
                let stands: Vec<Stands> = days().filter_map(|day| day.stands[of][end]).collect();
                let what = format!("{priced} at {name}");
                let named = Named {
                    what: &what,
                    group,
                    all: left.is_none(),
                };
                marks.extend(ranges(["C1", "C2"], named, &stands));
                marks.extend(edges("C3", named, &stands));
            }
        }
    }
    marks
}

fn judging(marks: &[Mark]) -> impl Iterator<Item = &Mark> {
    marks.iter().filter(|mark| mark.group == BOTH)
}

pub fn holds(marks: &[Mark]) -> bool {
    judging(marks).all(|mark| mark.passes)
}

pub fn watched(marks: &[Mark]) -> usize {
    judging(marks).filter(|mark| mark.is_to_watch()).count()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/priced_seen.rs"]
mod tests;
