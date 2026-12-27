use crate::archive::chain::columns::Side;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::cloud::Columns;
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{Mark, Named, edges, ranges};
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
const TICKS_IN_A_RUPEE: f64 = 20.0;
const BOTH: &str = "0_or_1_day_left";
const LEFT: [&str; 2] = ["expiry_day", "1_day_left"];

#[derive(Debug, Clone, PartialEq)]
pub struct PricedSeen {
    pub date: Date,
    pub days_left: usize,
    pub stands: [[Option<Stands>; ENDS.len()]; PRICED.len()],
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

pub fn priced_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<Result<PricedSeen, NotKnown>> {
    let days_left = start.known.day().days_left;
    (days_left <= MOST_DAYS_LEFT).then(|| {
        let (known, spots) = (start.known, start.paths.spots());
        let pricer = Pricer::new(known, start.behind, start.paths, start.dialled)?;
        let mut dice = SplitMix64::new(known.second());
        let last = spots.minutes() - 1;
        let ends = ENDS.map(|(_, minutes)| match minutes {
            None => Some(last),
            Some(minutes) => Some(minutes).filter(|minutes| *minutes < last),
        });
        let came = ends.map(|minute| {
            let ends = known.second() + minute? as u64 * MINUTE;
            start.day.traded(known.hours().open, ends)
        });
        let stands = legs(start).map(|legs| {
            let mut sum: Vec<f32> = Vec::new();
            for contract in &legs {
                let priced = pricer.contract(*contract).values;
                match sum.is_empty() {
                    true => sum = priced,
                    false => sum
                        .iter_mut()
                        .zip(priced)
                        .for_each(|(sum, more)| *sum += more),
                }
            }
            std::array::from_fn(|end| {
                let (minute, prices) = ends[end].zip(came[end].as_ref())?;
                let real = legs.iter().map(|leg| prices.price(leg.side, leg.strike));
                let real: f64 = real.sum::<Option<f64>>().filter(|_| !legs.is_empty())?;
                let drawn = drawn(&sum, (&spots, minute));
                Some(Stands::among(drawn.into_iter(), ticks(real)).untied(&mut dice))
            })
        });
        Ok(PricedSeen {
            date: known.date(),
            days_left,
            stands,
        })
    })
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
