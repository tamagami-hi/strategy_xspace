use crate::archive::chain::columns::Side;
use crate::whatif::bends::LENGTHS;
use crate::whatif::cut::{Cut, cut};
use crate::whatif::errors::{DayErrors, Dialled, Distance, Hour, SIMPLE, errors_seen, time_value};
use crate::whatif::form::{After, Dial, Key, Shape, Way};
use crate::whatif::grown::Grown;
use crate::whatif::growth::gone;
use crate::whatif::hour_before::HourBefore;
use crate::whatif::judge::{Contract, Judged, Pair};
use crate::whatif::later_forward::Gains;
use crate::whatif::later_usual::Line;
use crate::whatif::make::Ruled;
use crate::whatif::nights::{Evening, Morning, evening, morning};
use crate::whatif::rule::InYear;
use crate::whatif::rules::Alone;
use crate::whatif::usual::SmilesOfDay;
use std::collections::BTreeMap;
use time::Date;

pub const SHARED: usize = SIMPLE;
pub const ITS_OWN: usize = SIMPLE + 1;
pub const ONE_LINE: usize = SIMPLE + 2;
pub const EACH_ITS_OWN: usize = SIMPLE + 3;
pub const TOLD: usize = SIMPLE + 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Later {
    Two,
    Three,
    FourOrMore,
}

impl Later {
    pub const ALL: [Self; 3] = [Self::Two, Self::Three, Self::FourOrMore];

    pub fn of(days_left: usize) -> Option<Self> {
        match days_left {
            0 | 1 => None,
            2 => Some(Self::Two),
            3 => Some(Self::Three),
            _ => Some(Self::FourOrMore),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Two => "2",
            Self::Three => "3",
            Self::FourOrMore => "4_or_more",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Numbers<'a> {
    pub shared: InYear<'a>,
    pub its_own: Option<Ruled<'a>>,
    pub lines: [Option<Ruled<'a>>; Line::ALL.len()],
}

pub struct First<'a> {
    of: [Option<Ruled<'a>>; Line::ALL.len() + 1],
    shared: InYear<'a>,
}

impl<'a> First<'a> {
    pub fn of(rule: Option<Ruled<'a>>, shared: InYear<'a>) -> Self {
        let of = [None, None, rule];
        Self { of, shared }
    }

    fn asked<T>(&self, of: impl Fn(&dyn Dialled) -> Option<T>) -> Option<T> {
        let mut held = self.of.iter().flatten();
        held.find_map(|held| of(held)).or_else(|| of(&self.shared))
    }
}

impl<'a> Numbers<'a> {
    fn first(&self, of: [Option<Ruled<'a>>; Line::ALL.len() + 1]) -> First<'a> {
        let shared = self.shared;
        First { of, shared }
    }
}

impl Dialled for First<'_> {
    fn shape(&self) -> Shape {
        self.shared.shape()
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        self.asked(|dialled| dialled.alone(key))
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        self.asked(|dialled| dialled.dial(key))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub after: After,
    pub way: Way,
    pub is_a_put: bool,
    pub distance: Distance,
    pub hour: Hour,
    pub before: Option<HourBefore>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sums {
    pub options: u32,
    pub time_value: f64,
    pub signed: [f64; TOLD],
    pub missed: [f64; TOLD],
}

impl Sums {
    pub fn add(&mut self, other: &Self) {
        self.options += other.options;
        self.time_value += other.time_value;
        for rule in 0..TOLD {
            self.signed[rule] += other.signed[rule];
            self.missed[rule] += other.missed[rule];
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaterDay {
    pub errors: DayErrors,
    pub cells: BTreeMap<Place, Sums>,
    pub gains: Gains,
}

pub fn later_day(day: &Judged, start_every: u64, numbers: Numbers<'_>) -> LaterDay {
    let mut cells: BTreeMap<Place, Sums> = BTreeMap::new();
    let Numbers {
        its_own,
        lines: [one, each],
        ..
    } = numbers;
    let first = [
        numbers.first([None, None, its_own]),
        numbers.first([None, one, its_own]),
        numbers.first([each, one, its_own]),
    ];
    let [its_own, one, each] = &first;
    let dialled: [&dyn Dialled; TOLD - SIMPLE] = [&numbers.shared, its_own, one, each];
    let mut before: BTreeMap<u64, Option<HourBefore>> = BTreeMap::new();
    let mut gained: BTreeMap<(After, u64), (Way, f64)> = BTreeMap::new();
    let seen = |pair: &Pair<'_>, contract: &Contract, prices: &[f64]| {
        let before = before.entry(pair.start);
        let gain = (pair.key.way, pair.ahead.beyond_the_index());
        gained.insert((pair.key.after, pair.start), gain);
        let place = Place {
            after: pair.key.after,
            way: pair.key.way,
            is_a_put: contract.side == Side::Put,
            distance: Distance::of(contract.distance),
            hour: Hour::of(pair.start - day.hours.open),
            before: *before.or_insert_with(|| HourBefore::of(day, pair.start)),
        };
        let off: [f64; TOLD] = std::array::from_fn(|rule| prices[rule] - contract.real);
        cells.entry(place).or_default().add(&Sums {
            options: 1,
            time_value: time_value(contract, pair.ahead.strike_at(0.0)),
            signed: off,
            missed: off.map(f64::abs),
        });
    };
    let errors = errors_seen(day, day.starts(start_every), &dialled, seen);
    let mut gains = Gains::new();
    for ((after, _), (way, points)) in gained {
        let (starts, sum) = gains.entry((after, way)).or_default();
        *starts += 1;
        *sum += points;
    }
    LaterDay {
        errors,
        cells,
        gains,
    }
}

#[derive(Debug, Clone)]
pub struct Bending {
    pub date: Date,
    pub days_left: usize,
    pub by_day: Grown,
    pub smiles: SmilesOfDay,
    pub evening: Option<Evening>,
    pub morning: Option<Morning>,
}

pub fn bending(day: &Judged, start_every: u64) -> Bending {
    let (mut by_day, mut smiles) = (Grown::default(), SmilesOfDay::default());
    let starts = day.starts(start_every);
    for start in starts.filter(|start| day.is_before_the_average(*start)) {
        let Ok(then) = day.cut(start) else {
            continue;
        };
        smiles.add(&then);
        let ends = LENGTHS.map(|after| after.end(start, day.hours.close));
        let ends = ends.into_iter().flatten();
        let ends = ends.filter(|end| day.is_before_the_average(*end));
        for now in ends.filter_map(|end| day.cut(end).ok()) {
            by_day.add(&then, &now);
        }
    }
    Bending {
        date: day.day.date,
        days_left: day.day.days_left,
        by_day,
        smiles,
        evening: evening(day),
        morning: morning(day),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfTheNight {
    pub grown: Grown,
    pub gone: f64,
    pub bends: Option<[f64; 2]>,
}

fn bend(cut: &Cut) -> Option<f64> {
    let sides = cut.at(-cut.height)? + cut.at(cut.height)?;
    Some(sides / 2.0 / cut.height - 1.0)
}

pub fn over_the_night(evening: &Evening, morning: &Morning) -> Option<OfTheNight> {
    let to = evening.timed.moment(&morning.minutes, morning.second)?;
    let (then, now) = (&evening.cut, cut(&morning.prices, to).ok()?);
    let mut grown = Grown::default();
    grown.add(then, &now);
    Some(OfTheNight {
        grown,
        gone: gone(now.moment.tau) - gone(then.moment.tau),
        bends: bend(then).zip(bend(&now)).map(|(then, now)| [then, now]),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/later.rs"]
pub(crate) mod tests;
