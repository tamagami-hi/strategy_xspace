use crate::archive::chain::columns::Side;
use crate::clock::unix_second;
use crate::whatif::average::Moment;
use crate::whatif::cut::{Cut, Point};
use crate::whatif::judge::{Judged, Missed};
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::MINUTE;
use crate::whatif::still::Still;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use time::macros::time;
use time::{Date, Time};

pub const RULES: [(&str, Rule); 2] = [("m", Rule::Moves), ("k", Rule::Keeps)];
pub const NEAR: [usize; 2] = [0, 1];
const HEIGHTS_OUT: RangeInclusive<f64> = 1.0..=2.0;
const LAST_ON_AN_EXPIRY: Time = time!(15:15);
const HOUR: u64 = 3600;
const STILL_EVERY: u64 = 300;
const STILL_AT_ITS_END: f64 = 0.0005;
const STILL_ALL_ALONG: f64 = 0.0015;
const SIDES: [Side; 2] = [Side::Call, Side::Put];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Morning,
    Midday,
    Afternoon,
    Last,
}

impl Part {
    pub const ALL: [Self; 4] = [Self::Morning, Self::Midday, Self::Afternoon, Self::Last];

    pub fn name(self) -> &'static str {
        match self {
            Self::Morning => "09:30_to_11:20",
            Self::Midday => "11:20_to_13:25",
            Self::Afternoon => "13:25_to_15:00",
            Self::Last => "15:00_to_the_last_minute",
        }
    }

    fn of(self, day: &Judged) -> Option<(u64, u64)> {
        let at = |time| unix_second(day.day.date, time);
        let (from, to) = match self {
            Self::Morning => (at(time!(9:30)), at(time!(11:20))),
            Self::Midday => (at(time!(11:20)), at(time!(13:25))),
            Self::Afternoon => (at(time!(13:25)), at(time!(15:00))),
            Self::Last => (at(time!(15:00)), last_minute(day)),
        };
        (from < to && to <= last_minute(day)).then_some((from, to))
    }
}

fn last_minute(day: &Judged) -> u64 {
    match day.day.days_left {
        0 => (day.hours.close).min(unix_second(day.day.date, LAST_ON_AN_EXPIRY)),
        _ => day.hours.close,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strikes {
    AtTheMoney,
    FurtherOut,
}

impl Strikes {
    pub const ALL: [Self; 2] = [Self::AtTheMoney, Self::FurtherOut];

    pub fn name(self) -> &'static str {
        match self {
            Self::AtTheMoney => "at_the_money",
            Self::FurtherOut => "further_out",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sums {
    pub options: u32,
    pub time_value: f64,
    pub lost: f64,
    pub movement: f64,
    pub lean: f64,
    pub errors: [f64; RULES.len()],
    pub as_traded: [f64; RULES.len()],
    pub time: [f64; RULES.len()],
}

impl Sums {
    fn add(&mut self, option: Self) {
        self.options += option.options;
        self.time_value += option.time_value;
        self.lost += option.lost;
        self.lean += option.lean;
        for rule in 0..RULES.len() {
            self.errors[rule] += option.errors[rule];
            self.as_traded[rule] += option.as_traded[rule];
            self.time[rule] += option.time[rule];
        }
    }
}

pub type Cells = BTreeMap<(Part, Strikes), Sums>;

#[derive(Debug, Clone, PartialEq)]
pub struct DecayOfDay {
    pub date: Date,
    pub days_left: usize,
    pub parts: Cells,
    pub still_hours: Cells,
    pub missed: Missed,
}

pub fn decay_of(day: &Judged) -> DecayOfDay {
    let mut found = DecayOfDay {
        date: day.day.date,
        days_left: day.day.days_left,
        parts: Cells::new(),
        still_hours: Cells::new(),
        missed: day.unread.clone(),
    };
    for part in Part::ALL {
        let Some((from, to)) = part.of(day) else {
            continue;
        };
        let held = passed(day, (from, to), &mut found.missed).into_iter();
        found
            .parts
            .extend(held.map(|(at, sums)| ((part, at), sums)));
        if let Some(from) = still_hour(day, (from, to)) {
            let held = passed(day, (from, from + HOUR), &mut Missed::new()).into_iter();
            let held = held.map(|(at, sums)| ((part, at), sums));
            found.still_hours.extend(held);
        }
    }
    found
}

fn still_hour(day: &Judged, (from, to): (u64, u64)) -> Option<u64> {
    let last = last_minute(day);
    let is_still = |start: &u64| {
        let Some(level) = day.minutes.at(*start) else {
            return false;
        };
        let off = |price: f64| (price / level - 1.0).abs();
        let end = day.minutes.at(start + HOUR);
        let path = day.minutes.within(*start, start + HOUR);
        let every_minute = path.clone().count() as u64 == HOUR / MINUTE;
        every_minute
            && end.is_some_and(|end| off(end) <= STILL_AT_ITS_END)
            && path
                .map(|(_, price)| off(price))
                .all(|off| off <= STILL_ALL_ALONG)
    };
    let mut starts = (from..to).step_by(STILL_EVERY as usize);
    starts.find(|start| start + HOUR <= last && is_still(start))
}

fn passed(day: &Judged, (from, to): (u64, u64), missed: &mut Missed) -> BTreeMap<Strikes, Sums> {
    let mut miss = |reason: String| *missed.entry(reason).or_default() += 1;
    let mut found = BTreeMap::new();
    let (start, end) = match (day.cut(from), day.cut(to)) {
        (Ok(start), Ok(end)) => (start, end),
        (Err(reason), _) => {
            miss(format!("start_{reason}"));
            return found;
        }
        (_, Err(reason)) => {
            miss(format!("end_{reason}"));
            return found;
        }
    };
    let (Some(then), Some(now)) = (day.prices(from), day.prices(to)) else {
        return found;
    };
    let standing = day.timed().standing(&start, to);
    let smooth = (smoothed(&start, &start), smoothed(&end, &start));
    let moved = Ahead::at_forward(&start, end.moment, end.forward);
    let option = |side: Side, strike: f64| -> Option<Sums> {
        let (before, after) = (then.price(side, strike)?, now.price(side, strike)?);
        let errors = put_back((&start, &end), standing, side, strike)?;
        let [lean, _] = put_back((&smooth.0, &smooth.1), standing, side, strike)?;
        let mut sums = Sums {
            options: 1,
            time_value: Still::new(&start, Rule::Moves).premium(side, strike)?.time,
            lost: before - after,
            movement: moved.movement(),
            lean,
            errors,
            ..Sums::default()
        };
        for (at, (_, rule)) in RULES.into_iter().enumerate() {
            let predicted = moved.price(side, strike, moved.sigma(strike, rule)?)?;
            sums.as_traded[at] = after - predicted;
            sums.time[at] = Still::new(&start, rule).takes(standing, side, strike)?;
        }
        Some(sums)
    };
    let settles_at = start.settles_at();
    let nearest = then.strikes.iter().copied().min_by(|a, b| {
        let away = |strike: &f64| (strike - settles_at).abs();
        away(a).total_cmp(&away(b))
    });
    let pair = nearest.map(|strike| SIDES.map(|side| option(side, strike)));
    match pair {
        Some([Some(mut call), Some(put)]) => {
            call.add(put);
            found.insert(Strikes::AtTheMoney, call);
        }
        _ => miss("no_pair_at_the_money".to_string()),
    }
    let mut out = Sums {
        movement: moved.movement(),
        ..Sums::default()
    };
    for strike in then.strikes.iter().copied() {
        let heights = start.place(strike).map(|x| x.abs() / start.height);
        if heights.is_some_and(|heights| HEIGHTS_OUT.contains(&heights)) {
            let side = SIDES[usize::from(strike < settles_at)];
            if let Some(sums) = option(side, strike) {
                out.add(sums);
            }
        }
    }
    match out.options {
        0 => miss("nothing_further_out".to_string()),
        _ => {
            found.insert(Strikes::FurtherOut, out);
        }
    }
    found
}

fn put_back(
    (start, end): (&Cut, &Cut),
    standing: Moment,
    side: Side,
    strike: f64,
) -> Option<[f64; RULES.len()]> {
    let stood = Ahead::new(start, standing);
    let off = |real: f64, rule: Rule| {
        let price = |sigma| stood.price(side, strike, sigma);
        Some(price(real)? - price(stood.sigma(strike, rule)?)?)
    };
    let same_heights = end.at(standing.place(strike, start.forward)?)?;
    let its_own = end.at(end.place(strike)?)?;
    Some([off(same_heights, RULES[0].1)?, off(its_own, RULES[1].1)?])
}

fn smoothed(read: &Cut, from: &Cut) -> Cut {
    let bend = from.curve.unwrap_or(0.0) / from.height.powi(2);
    let smile = |x: f64| from.height + from.tilt * x + bend * x * x;
    let points = read.points.iter().map(|point| Point {
        sigma: smile(point.x),
        ..*point
    });
    Cut {
        points: points.filter(|point| point.sigma > 0.0).collect(),
        ..read.clone()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/decay.rs"]
pub(crate) mod tests;
