use crate::archive::chain::columns::Side;
use crate::whatif::by_week::{ByWeek, middle_98};
use crate::whatif::judging::Start;
use crate::whatif::picture::near_the_index;
use crate::whatif::spot::MINUTE;
use serde_json::{Map, Value, json};
use time::Date;

pub const PAYS_FROM: [usize; 4] = [5, 75, 165, 285];
const WITHIN: f64 = 0.10;
const CHOSEN_UNTIL: i32 = 2022;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaysSeen {
    pub date: Date,
    pub start: usize,
    pub strike: f64,
    pub paths: f64,
    pub paid: f64,
    pub price: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Right,
    Fault,
    NotKnown,
}

impl Word {
    pub fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Fault => "a_fault",
            Self::NotKnown => "not_known",
        }
    }
}

pub fn pays_seen<D>(start: &Start<'_, D>) -> Option<PaysSeen> {
    let (from, to) = start.behind.averaged()?;
    let second = start.known.second();
    let strike = near_the_index(start.known)?;
    let minutes = (from + MINUTE..=to).step_by(MINUTE as usize);
    let minutes = minutes.map(|ends| {
        ends.checked_sub(second)
            .map(|left| (left / MINUTE) as usize)
    });
    let minutes: Vec<usize> = minutes.collect::<Option<_>>()?;
    let payoff = |level: &dyn Fn(usize) -> f64| {
        let sum: f64 = minutes.iter().map(|minute| level(*minute)).sum();
        (sum / minutes.len() as f64 - strike).abs()
    };
    let (real, spots) = (start.way.column(), start.paths.spots());
    let paid = payoff(&|minute| f64::from(real.at(minute)[0]));
    let each = (0..spots.paths()).map(|path| payoff(&|minute| f64::from(spots.at(minute)[path])));
    let each: Vec<f64> = each.filter(|payoff| !payoff.is_nan()).collect();
    let index = start.known.moment().index;
    let prices = start.known.prices();
    let price = [Side::Call, Side::Put].map(|side| prices.price(side, strike));
    let [call, put] = price;
    (!paid.is_nan() && !each.is_empty()).then(|| PaysSeen {
        date: start.known.date(),
        start: start.paths.from,
        strike,
        paths: each.iter().sum::<f64>() / each.len() as f64 / index,
        paid: paid / index,
        price: call.zip(put).map(|(call, put)| (call + put) / index),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paid {
    pub over_the_paths: f64,
    pub middle_98: [f64; 2],
}

impl Paid {
    pub fn of(days: &[&PaysSeen]) -> Option<Self> {
        let weeks = ByWeek::of(days.iter().map(|day| day.date));
        let paid: Vec<f64> = days.iter().map(|day| day.paid).collect();
        let paths: Vec<f64> = days.iter().map(|day| day.paths).collect();
        let over = |[paid, paths]: [f64; 2]| paid / paths;
        let redrawn = weeks.redrawn([&paid, &paths]).into_iter().map(over);
        Some(Self {
            over_the_paths: over([paid.iter().sum(), paths.iter().sum()]),
            middle_98: middle_98(redrawn.collect())?,
        })
    }

    pub fn word(self) -> Word {
        let [low, high] = self.middle_98;
        match (self.over_the_paths - 1.0).abs() <= WITHIN {
            true => Word::Right,
            false if low <= 1.0 && 1.0 <= high => Word::NotKnown,
            false => Word::Fault,
        }
    }
}

fn table(days: &[&PaysSeen]) -> Value {
    let paid = Paid::of(days);
    let priced: Vec<(f64, &PaysSeen)> = days
        .iter()
        .filter_map(|day| Some((day.price?, *day)))
        .collect();
    let of_the_priced = |of: &dyn Fn(&(f64, &PaysSeen)) -> f64| priced.iter().map(of).sum::<f64>();
    let price = of_the_priced(&|(price, _)| *price);
    let beside = |sum: f64| (!priced.is_empty()).then(|| sum / price);
    json!({
        "days": days.len(),
        "paid_out_over_the_paths": paid.map(|paid| paid.over_the_paths),
        "middle_98_of_100": paid.map(|paid| paid.middle_98),
        "days_with_a_price": priced.len(),
        "paid_out_over_the_price": beside(of_the_priced(&|(_, day)| day.paid)),
        "paths_over_the_price": beside(of_the_priced(&|(_, day)| day.paths)),
    })
}

pub fn pays_json(seen: &[PaysSeen]) -> Value {
    let mut passes = !seen.is_empty();
    let mut starts = Map::new();
    for start in PAYS_FROM {
        let days: Vec<&PaysSeen> = seen.iter().filter(|day| day.start == start).collect();
        let word = Paid::of(&days).map(Paid::word);
        passes &= word.is_some_and(|word| word != Word::Fault);
        let of = |holds: &dyn Fn(i32) -> bool| {
            let days = days.iter().copied();
            let days: Vec<&PaysSeen> = days.filter(|day| holds(day.date.year())).collect();
            table(&days)
        };
        let minute = 9 * 60 + 15 + start;
        starts.insert(
            format!("{:02}:{:02}", minute / 60, minute % 60),
            json!({
                "word": word.map(Word::name),
                "all_days": table(&days),
                "up_to_2022": of(&|year| year <= CHOSEN_UNTIL),
                "after_2022": of(&|year| year > CHOSEN_UNTIL),
            }),
        );
    }
    json!({"passes": passes, "starts": starts})
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/pays.rs"]
mod tests;
