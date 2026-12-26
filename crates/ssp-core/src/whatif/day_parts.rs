use crate::clock::unix_second;
use crate::whatif::cells::priced;
use crate::whatif::errors::{Dialled, Distance};
use crate::whatif::form::{After, Way};
use crate::whatif::judge::{Judged, Missed};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Time;
use time::macros::time;

const A_LITTLE: f64 = 0.0025;
const A_LOT: f64 = 0.005;
const LENGTHS: [After; 3] = [After::Fifteen, After::Sixty, After::Long];
const OF_THE_CONDITION: [After; 2] = [After::Sixty, After::Long];
const ABOUT: &str = "expiry days alone, options 1 to 3% away, nothing that is settled, by when the \
    interval starts, up to and with each hour named; shown, and it decides nothing. The index's \
    real move is fed in, and an option that one of the two rules cannot price is out for both. \
    left_over: the real price less the one told, on the mean of the options, in rupees; above \
    nothing the rule told too little. off_by: how far off single prices are, whichever way, on \
    the mean. after 60_and_135: the two lengths that single predictions are judged by, together. \
    by_how_far_the_index_moved: the same once more, by the index's way from the start of the \
    interval to its end; the measuring has no cells for the size of a move, so these are its \
    first: under 0.25%, 0.25 to 0.5% and over 0.5%, down and up apart";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Starts {
    Morning,
    Midday,
    Afternoon,
}

impl Starts {
    const ALL: [Self; 3] = [Self::Morning, Self::Midday, Self::Afternoon];

    fn until(self) -> Time {
        match self {
            Self::Morning => time!(11:20),
            Self::Midday => time!(13:25),
            Self::Afternoon => time!(14:50),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Morning => "to_11:20",
            Self::Midday => "to_13:25",
            Self::Afternoon => "to_14:50",
        }
    }

    fn of(day: &Judged, start: u64) -> Option<Self> {
        let holds = |part: &Self| start <= unix_second(day.day.date, part.until());
        Self::ALL.into_iter().find(holds)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Small,
    Middle,
    Large,
}

impl Size {
    const ALL: [Self; 3] = [Self::Small, Self::Middle, Self::Large];

    fn of(moved: f64) -> Self {
        match moved.abs() {
            size if size < A_LITTLE => Self::Small,
            size if size <= A_LOT => Self::Middle,
            _ => Self::Large,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Small => "under_0.25%",
            Self::Middle => "0.25_to_0.5%",
            Self::Large => "over_0.5%",
        }
    }
}

type Place = (Starts, After, Way, Size);

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Told {
    pub options: u32,
    pub real: f64,
    pub left_over: [f64; 2],
    pub off_by: [f64; 2],
}

pub type DayParts = BTreeMap<Place, Told>;

impl Told {
    fn add(&mut self, other: &Self) {
        self.options += other.options;
        self.real += other.real;
        for rule in 0..self.off_by.len() {
            self.left_over[rule] += other.left_over[rule];
            self.off_by[rule] += other.off_by[rule];
        }
    }
}

pub fn day_parts(day: &Judged, start_every: u64, rules: [&dyn Dialled; 2]) -> DayParts {
    let mut found = DayParts::new();
    if day.day.days_left > 0 {
        return found;
    }
    day.each_pair(start_every, &mut Missed::new(), |pair| {
        let is_asked = LENGTHS.contains(&pair.key.after) && !pair.ahead.is_settled();
        let Some(starts) = Starts::of(day, pair.start).filter(|_| is_asked) else {
            return;
        };
        let usual_days = pair.ahead.usual_days();
        let [today, new] = rules.map(|held| held.rule(pair.key, pair.minutes, day.vix, usual_days));
        let Some(rules) = today.zip(new) else {
            return;
        };
        let size = Size::of(pair.ahead.movement().exp_m1());
        let place = (starts, pair.key.after, pair.key.way, size);
        let far = pair.contracts.iter();
        for contract in far.filter(|held| Distance::of(held.distance) == Distance::Far) {
            let left_over = [rules.0, rules.1].map(|rule| contract.real - priced(contract, rule));
            if left_over.iter().any(|left| left.is_nan()) {
                continue;
            }
            found.entry(place).or_default().add(&Told {
                options: 1,
                real: contract.real,
                left_over,
                off_by: left_over.map(f64::abs),
            });
        }
    });
    found
}

fn row(days: &[DayParts], starts: Starts, lengths: &[After], cell: Option<(Way, Size)>) -> Value {
    let mut all = Told::default();
    let mut held = 0_usize;
    for day in days {
        let mut of_the_day = Told::default();
        for ((at, after, way, size), told) in day {
            let is_in = cell.is_none_or(|cell| cell == (*way, *size));
            if *at == starts && lengths.contains(after) && is_in {
                of_the_day.add(told);
            }
        }
        held += usize::from(of_the_day.options > 0);
        all.add(&of_the_day);
    }
    let mean = |sum: f64| (all.options > 0).then(|| sum / f64::from(all.options));
    let both = |[today, new]: [f64; 2]| json!({"today": mean(today), "new": mean(new)});
    let names: Vec<&str> = lengths.iter().map(|after| after.name()).collect();
    let mut row = json!({
        "starts": starts.name(),
        "after": names.join("_and_"),
        "days": held,
        "options": all.options,
        "real_price": mean(all.real),
        "left_over": both(all.left_over),
        "off_by": both(all.off_by),
    });
    if let Some((way, size)) = cell {
        row["index"] = json!(way.name());
        row["moved"] = json!(size.name());
    }
    row
}

pub fn day_parts_json(days: &[DayParts]) -> Value {
    let apart = LENGTHS.map(|after| vec![after]).into_iter();
    let lengths: Vec<Vec<After>> = std::iter::once(OF_THE_CONDITION.to_vec())
        .chain(apart)
        .collect();
    let (mut by_part, mut by_move) = (Vec::new(), Vec::new());
    for starts in Starts::ALL {
        for lengths in &lengths {
            by_part.push(row(days, starts, lengths, None));
            for way in Way::ALL {
                let cells = Size::ALL.map(|size| row(days, starts, lengths, Some((way, size))));
                by_move.extend(cells);
            }
        }
    }
    json!({
        "about": ABOUT,
        "by_part_of_the_day": by_part,
        "by_how_far_the_index_moved": by_move,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/day_parts.rs"]
mod tests;
