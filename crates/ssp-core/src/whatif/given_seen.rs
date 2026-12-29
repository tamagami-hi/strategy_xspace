use crate::whatif::given::{HOUR, Learnt, Refused, given, hours_then};
use crate::whatif::given_right::{Hours, a_right_tool_holds};
use crate::whatif::judging::Start;
use crate::whatif::luck::{Stands, miss};
use crate::whatif::mark::{Mark, Named, ranges};
use crate::whatif::mover::Mover;
use crate::whatif::shares::{BANKS, HEAVIEST};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use time::Date;

const RANGES: [&str; 2] = ["given_90", "given_half"];
pub(super) const LARGE_FROM: f64 = 2.0;
const NOT_KNOWN: &str = "the_real_hour_is_not_whole";
const SIZES: [&str; 2] = ["all_moves", "moves_of_2_usual_hours_or_more"];
pub const PLACES: [&str; HEAVIEST + 1] = [
    "the_heaviest",
    "the_second",
    "the_third",
    "the_fourth",
    "the_fifth",
    "the_banks",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HourHeld {
    pub usual_hours: f64,
    pub knowing: Stands,
    pub without: Stands,
    pub misses: [f64; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct GivenSeen {
    pub date: Date,
    pub place: usize,
    pub start: usize,
    pub found: Result<HourHeld, &'static str>,
}

pub type LearntOf = BTreeMap<String, Option<Learnt>>;

pub fn placed(movers: &[Mover], date: Date) -> Vec<(usize, &Mover)> {
    let weight = |mover: &&Mover| mover.weight(date).unwrap_or(0.0);
    let is_the_banks = |mover: &&Mover| mover.name == BANKS;
    let mut shares: Vec<&Mover> = movers.iter().filter(|mover| !is_the_banks(mover)).collect();
    shares.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    let shares = shares.into_iter().take(HEAVIEST).enumerate();
    let banks = movers.iter().find(is_the_banks);
    shares.chain(banks.map(|banks| (HEAVIEST, banks))).collect()
}

pub fn given_seen<D>(
    start: &Start<'_, D>,
    movers: &[Mover],
    learnt: &mut LearntOf,
) -> Vec<GivenSeen> {
    let date = start.known.date();
    let placed = placed(movers, date).into_iter();
    let each = placed.map(|(place, mover)| {
        let numbers = learnt
            .entry(mover.name.clone())
            .or_insert_with(|| Learnt::of(&hours_then(start.behind, mover)));
        GivenSeen {
            date,
            place,
            start: start.paths.from,
            found: held(start, mover, numbers.as_ref()),
        }
    });
    each.collect()
}

fn held<D>(
    start: &Start<'_, D>,
    mover: &Mover,
    learnt: Option<&Learnt>,
) -> Result<HourHeld, &'static str> {
    let (paths, date) = (start.paths, start.known.date());
    let way = start.way.column();
    let level = |minute: usize| f64::from(way.at(minute)[0]);
    let hour = (paths.from, paths.from + HOUR);
    let moved = mover.moved(date, hour).ok_or(Refused::NoPrices.name())?;
    if paths.minutes() <= HOUR || level(HOUR).is_nan() {
        return Err(NOT_KNOWN);
    }
    let real = (level(HOUR) / level(0)).ln();
    let around = (start.known, start.behind);
    let found = given(around, paths, (mover, learnt), moved).map_err(Refused::name)?;
    let ends = found.ends.iter();
    let mut knowing: Vec<f64> = ends.zip(&found.by).map(|(ends, by)| ends + by).collect();
    let mut without = found.ends;
    Ok(HourHeld {
        usual_hours: found.usual_hours,
        knowing: Stands::among(knowing.iter().copied(), real),
        without: Stands::among(without.iter().copied(), real),
        misses: [&mut knowing, &mut without].map(|values| miss(values, real)),
    })
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

struct OfASize {
    holds: bool,
    holds_without: bool,
    told: Value,
}

pub(super) fn marks_of((place, large): (usize, bool), stands: &[Stands]) -> Vec<Mark> {
    let named = Named {
        what: SIZES[usize::from(large)],
        group: PLACES[place],
        all: !large,
    };
    ranges(RANGES, named, stands)
}

fn of_a_size(place: usize, large: bool, hours: &[(Date, &HourHeld)]) -> OfASize {
    let hours = hours.iter().map(|(_, hour)| *hour);
    let is_asked = |hour: &&HourHeld| !large || hour.usual_hours.abs() >= LARGE_FROM;
    let hours: Vec<&HourHeld> = hours.filter(is_asked).collect();
    let marks = |of: fn(&HourHeld) -> Stands| {
        let stands: Vec<Stands> = hours.iter().map(|hour| of(hour)).collect();
        marks_of((place, large), &stands)
    };
    let (knowing, without) = (marks(|hour| hour.knowing), marks(|hour| hour.without));
    let json_of = |marks: &[Mark]| marks.iter().map(Mark::json).collect::<Vec<Value>>();
    let misses = [0, 1].map(|of| mean(hours.iter().map(|hour| hour.misses[of])));
    let less = misses[0].zip(misses[1]);
    OfASize {
        holds: all_hold(&knowing),
        holds_without: all_hold(&without),
        told: json!({
            "days": hours.len(),
            "knowing": json_of(&knowing),
            "without_the_knowledge": json_of(&without),
            "misses_less_by": less.map(|(with, without)| 1.0 - with / without),
        }),
    }
}

pub(super) fn all_hold(marks: &[Mark]) -> bool {
    !marks.is_empty() && marks.iter().all(|mark| mark.passes)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoldsAt {
    pub tested: Vec<usize>,
    pub shares: Vec<usize>,
    pub banks: Vec<usize>,
}

impl HoldsAt {
    pub fn joined(self, other: Self) -> Self {
        let both = |of: Vec<usize>, more: Vec<usize>| {
            let mut both = [of, more].concat();
            both.sort_unstable();
            both
        };
        Self {
            tested: both(self.tested, other.tested),
            shares: both(self.shares, other.shares),
            banks: both(self.banks, other.banks),
        }
    }
}

pub fn given_told(seen: &[GivenSeen], from: &[usize]) -> (Value, HoldsAt) {
    if seen.is_empty() {
        return (json!("no shares given"), HoldsAt::default());
    }
    let mut starts = Map::new();
    let mut holds = HoldsAt {
        tested: from.to_vec(),
        ..HoldsAt::default()
    };
    for start in from.iter().copied() {
        let mut each = Map::new();
        let mut hold = [true; PLACES.len()];
        let mut held: Vec<Hours<'_>> = Vec::new();
        for (place, name) in PLACES.iter().enumerate() {
            let its = seen
                .iter()
                .filter(|seen| (seen.start, seen.place) == (start, place));
            let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
            let mut hours = Vec::new();
            for seen in its {
                match &seen.found {
                    Ok(hour) => hours.push((seen.date, hour)),
                    Err(why) => *refused.entry(why).or_default() += 1,
                }
            }
            let [all, large] = [false, true].map(|large| of_a_size(place, large, &hours));
            let adds = !large.holds_without;
            hold[place] = all.holds && large.holds && adds;
            let mut told = Map::new();
            told.insert("refused".to_string(), json!(refused));
            told.insert("holds".to_string(), json!(hold[place]));
            told.insert("fails_without_the_knowledge".to_string(), json!(adds));
            told.insert(SIZES[0].to_string(), all.told);
            told.insert(SIZES[1].to_string(), large.told);
            each.insert(name.to_string(), Value::Object(told));
            held.push(Hours { place, days: hours });
        }
        let (shares, banks) = held.split_at(HEAVIEST);
        let right = json!({
            "the_shares": a_right_tool_holds(shares),
            "the_banks": a_right_tool_holds(banks),
        });
        each.insert("a_right_tool_holds_it".to_string(), right);
        if hold[..HEAVIEST].iter().all(|holds| *holds) {
            holds.shares.push(start);
        }
        if hold[HEAVIEST] {
            holds.banks.push(start);
        }
        starts.insert(start.to_string(), Value::Object(each));
    }
    let offered = json!({"shares": holds.shares, "banks": holds.banks});
    (json!({"offered_at": offered, "starts": starts}), holds)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/given_seen.rs"]
pub(crate) mod tests;
