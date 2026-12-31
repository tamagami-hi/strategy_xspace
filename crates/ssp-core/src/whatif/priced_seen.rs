use crate::archive::chain::columns::Side;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::cloud::Columns;
use crate::whatif::judging::Start;
use crate::whatif::known::{Known, NotKnown};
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

impl PricedSeen {
    pub fn where_read(mut self, real: &Self) -> Self {
        for of in 0..PRICED.len() {
            for end in 0..ENDS.len() {
                if real.stands[of][end].is_none() {
                    (self.stands[of][end], self.ticks[of][end]) = (None, None);
                }
            }
        }
        self
    }
}

pub(super) fn ticks(rupees: f64) -> f64 {
    (rupees * TICKS_IN_A_RUPEE).round().max(1.0)
}

pub(super) fn drawn(prices: &[f32], (paths, minute): (&Columns<'_>, usize)) -> Vec<f64> {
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

pub(super) fn minutes_asked(paths: &Paths) -> [Option<usize>; ENDS.len()] {
    let last = paths.minutes() - 1;
    ENDS.map(|(_, minutes)| match minutes {
        None => Some(last),
        Some(minutes) => Some(minutes).filter(|minutes| *minutes < last),
    })
}

fn real<D: PlayedDay>(
    start: &Start<'_, D>,
    legs: &[Vec<Contract>; PRICED.len()],
    by: ClosesBy,
) -> Real {
    let known = start.known;
    let settles = by == ClosesBy::Settlement && known.day().days_left == 0;
    let minutes = minutes_asked(start.paths);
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

pub(super) fn on_the_paths(pricer: &Pricer<'_>, legs: &[Contract]) -> Vec<f32> {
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

struct Ties([[SplitMix64; ENDS.len()]; PRICED.len()]);

impl Ties {
    fn of(known: &Known) -> Self {
        let mut seeds = SplitMix64::new(known.second());
        let mut own = || SplitMix64::new(seeds.next_u64());
        Self(std::array::from_fn(|_| std::array::from_fn(|_| own())))
    }
}

struct LegsDrawn<'a> {
    spots: Columns<'a>,
    sums: [Vec<f32>; PRICED.len()],
}

impl<'a> LegsDrawn<'a> {
    fn of<D>(
        start: &Start<'_, D>,
        legs: &[Vec<Contract>; PRICED.len()],
        paths: &'a Paths,
    ) -> Result<Self, NotKnown> {
        let pricer = Pricer::new(start.known, start.behind, paths, start.dialled)?;
        Ok(Self {
            spots: paths.spots(),
            sums: legs.each_ref().map(|legs| on_the_paths(&pricer, legs)),
        })
    }

    fn at(&self, of: usize, minute: usize) -> Vec<f64> {
        drawn(&self.sums[of], (&self.spots, minute))
    }

    fn beside(&self, known: &Known, real: &Real, ties: &mut Ties) -> PricedSeen {
        let mut seen = PricedSeen {
            date: known.date(),
            days_left: known.day().days_left,
            stands: Default::default(),
            ticks: Default::default(),
        };
        for of in 0..PRICED.len() {
            for end in 0..ENDS.len() {
                let Some((minute, real)) = real.minutes[end].zip(real.ticks[of][end]) else {
                    continue;
                };
                let drawn = self.at(of, minute);
                let stands = Stands::among(drawn.iter().copied(), real);
                seen.stands[of][end] = Some(stands.untied(&mut ties.0[of][end]));
                seen.ticks[of][end] = Ticks::beside(drawn, real);
            }
        }
        seen
    }
}

pub fn priced_on<D: PlayedDay>(
    start: &Start<'_, D>,
    paths: &Paths,
) -> Result<PricedSeen, NotKnown> {
    let legs = legs(start);
    let drawn = LegsDrawn::of(start, &legs, paths)?;
    let real = real(start, &legs, ClosesBy::Settlement);
    let mut ties = Ties::of(start.known);
    Ok(drawn.beside(start.known, &real, &mut ties))
}

pub fn priced_against<D>(
    start: &Start<'_, D>,
    truths: &Paths,
) -> Result<Vec<PricedSeen>, NotKnown> {
    let legs = legs(start);
    let drawn = LegsDrawn::of(start, &legs, start.paths)?;
    let came = LegsDrawn::of(start, &legs, truths)?;
    let minutes = minutes_asked(start.paths);
    let came: [[Vec<f64>; ENDS.len()]; PRICED.len()] = std::array::from_fn(|of| {
        minutes.map(|minute| {
            let minute = minute.filter(|_| !legs[of].is_empty());
            minute.map_or(Vec::new(), |minute| came.at(of, minute))
        })
    });
    let mut ties = Ties::of(start.known);
    let beside = |path: usize| {
        let ticks = came.each_ref().map(|ends| {
            let ends = ends.each_ref();
            ends.map(|came| came.get(path).copied().filter(|ticks| ticks.is_finite()))
        });
        drawn.beside(start.known, &Real { minutes, ticks }, &mut ties)
    };
    Ok((0..truths.count).map(beside).collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ticks {
    pub real: f64,
    pub middle: f64,
    pub apart: f64,
}

impl Ticks {
    fn beside(mut drawn: Vec<f64>, real: f64) -> Option<Self> {
        drawn.retain(|price| !price.is_nan());
        drawn.sort_by(f64::total_cmp);
        let middle = *drawn.get(drawn.len() / 2)?;
        let away = drawn.iter().map(|price| (price - middle).abs());
        let away: Vec<f64> = away.filter(|away| away.is_finite()).collect();
        Some(Self {
            real,
            middle,
            apart: away.iter().sum::<f64>() / away.len() as f64,
        })
    }

    pub fn rupees_apart(self) -> f64 {
        self.apart / TICKS_IN_A_RUPEE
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

pub fn marks_of((group, all): (&'static str, bool), days: &[&PricedSeen]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (of, priced) in PRICED.iter().enumerate() {
        for (end, (name, _)) in ENDS.iter().enumerate() {
            let stands = days.iter().filter_map(|day| day.stands[of][end]);
            let stands: Vec<Stands> = stands.collect();
            let what = format!("{priced} at {name}");
            let named = Named {
                what: &what,
                group,
                all,
            };
            marks.extend(ranges(["C1", "C2"], named, &stands));
            marks.extend(edges("C3", named, &stands));
        }
    }
    marks
}

pub fn priced_marks(seen: &[PricedSeen]) -> Vec<Mark> {
    let groups = [
        (BOTH, None),
        (LEFT[0], Some(0)),
        (LEFT[1], Some(MOST_DAYS_LEFT)),
    ];
    let of = |(group, left): (&'static str, Option<usize>)| {
        let is_its = |day: &&PricedSeen| left.is_none_or(|left| day.days_left == left);
        let days: Vec<&PricedSeen> = seen.iter().filter(is_its).collect();
        marks_of((group, left.is_none()), &days)
    };
    groups.into_iter().flat_map(of).collect()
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
