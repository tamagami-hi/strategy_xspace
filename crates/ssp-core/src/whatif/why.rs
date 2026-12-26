use crate::whatif::average::Settling;
use crate::whatif::behind::Behind;
use crate::whatif::cut::{Cut, cut};
use crate::whatif::forces::{Shares, Stand, shares};
use crate::whatif::known::Known;
use crate::whatif::peak::stand;
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{Contract, Pricer, shown_paise};
use crate::whatif::spot::MINUTE;

const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub changed: Option<i64>,
    pub index: i64,
    pub index_beyond_delta: i64,
    pub time: i64,
    pub volatility: Option<i64>,
    pub smile: Option<i64>,
    pub futures_gap: i64,
    pub left_over: Option<i64>,
}

fn paise(rupees: f64) -> i64 {
    (rupees * PAISE).round() as i64
}

impl Parts {
    fn each(told: &Shares, changed: Option<i64>) -> Self {
        Self {
            changed,
            index: paise(told.index),
            index_beyond_delta: paise(told.gamma),
            time: paise(told.time),
            volatility: Some(paise(told.volatility)),
            smile: Some(paise(told.smile)),
            futures_gap: paise(told.futures_gap),
            left_over: None,
        }
    }

    fn told(&self) -> i64 {
        let apart = [self.volatility, self.smile].into_iter().flatten();
        self.index + self.time + self.futures_gap + apart.sum::<i64>()
    }

    fn of_a_line(told: &Shares, changed: i64) -> Self {
        let each = Self::each(told, Some(changed));
        let rest = changed - each.told();
        Self {
            volatility: each.volatility.map(|part| part + rest),
            left_over: Some(0),
            ..each
        }
    }

    fn of_the_day(told: &Shares, changed: Option<i64>) -> Self {
        let each = Self::each(told, changed);
        Self {
            left_over: changed.map(|changed| changed - each.told()),
            ..each
        }
    }

    fn one_with_time(told: &Shares, changed: i64, left_over: i64) -> Self {
        let each = Self::each(told, Some(changed));
        Self {
            time: changed - each.index - each.futures_gap - left_over,
            volatility: None,
            smile: None,
            left_over: Some(left_over),
            ..each
        }
    }
}

struct Sums<'a> {
    legs: &'a [Contract],
    last: Option<(Vec<Stand>, Shares)>,
}

impl<'a> Sums<'a> {
    fn of(legs: &'a [Contract]) -> Self {
        Self { legs, last: None }
    }

    fn with(&mut self, stands: Vec<Stand>) -> Option<Shares> {
        let so_far = match &self.last {
            None => Shares::default(),
            Some((before, so_far)) => {
                let mut steps = self.legs.iter().zip(before.iter().zip(&stands));
                steps.try_fold(*so_far, |sum, (leg, (from, to))| {
                    Some(sum.plus(shares(*leg, from, to)?))
                })?
            }
        };
        self.last = Some((stands, so_far));
        Some(so_far)
    }
}

type Told = Option<(Shares, f64)>;

fn along(pricer: &Pricer<'_>, legs: &[Contract], (path, until): (usize, usize)) -> Vec<Told> {
    let mut sums = Sums::of(legs);
    let mut beside = vec![0.0; legs.len()];
    let mut height = f64::NAN;
    let price = |minute: usize| -> f64 {
        let at = [pricer.path_at(path, minute)];
        legs.iter()
            .map(|leg| pricer.each(*leg, minute, &at)[0])
            .sum()
    };
    let told = |minute: usize| {
        let moment = pricer.moment(path, minute)?;
        let price = Some(price(minute)).filter(|price| !price.is_nan())?;
        if moment.tau > 0.0 {
            height = pricer.path_at(path, minute).height;
        }
        let stands = legs.iter().zip(&mut beside).map(|(leg, beside)| {
            let sigma = pricer.sigma(leg.strike, path, minute);
            *beside = sigma.map_or(*beside, |sigma| sigma - height);
            Stand {
                moment,
                gap: pricer.carried(path, minute),
                height,
                beside: *beside,
            }
        });
        Some((sums.with(stands.collect())?, price))
    };
    let told: Vec<Told> = (0..=until).map(told).collect();
    match told.first() {
        Some(Some(_)) => told,
        _ => vec![None; until + 1],
    }
}

pub fn on_a_line(
    pricer: &Pricer<'_>,
    legs: &[Contract],
    (path, until): (usize, usize),
) -> Vec<Option<Parts>> {
    let told = along(pricer, legs, (path, until));
    let start = told[0].map(|(_, price)| shown_paise(price));
    let parts = |told: Told| {
        let (told, price) = told?;
        Some(Parts::of_a_line(&told, shown_paise(price) - start?))
    };
    told.into_iter().map(parts).collect()
}

pub fn on_the_day(
    day: &impl PlayedDay,
    (known, later): (&Known, &Known),
    behind: &Behind,
    legs: &[Contract],
) -> Vec<Option<Parts>> {
    let open = known.hours().open;
    let read = |cut: &Cut| -> Option<Vec<Stand>> {
        let level = cut.level_beyond();
        legs.iter().map(|leg| stand(&level, leg.strike)).collect()
    };
    let mut sums = Sums::of(legs);
    let (mut start, mut left_over) = (None, 0);
    let told = |ends: u64| {
        let prices = day.traded(open, ends)?;
        let moment = behind.moment(later.index(), ends)?;
        let real = legs.iter().map(|leg| prices.price(leg.side, leg.strike));
        let real = real.sum::<Option<f64>>().map(paise);
        let first = ends == known.second();
        let apart = first || moment.settling == Settling::Whole;
        let stands = match (apart, &sums.last) {
            (true, _) => read(&cut(&prices, moment).ok()?)?,
            (false, Some((last, _))) => last.iter().map(|last| Stand { moment, ..*last }).collect(),
            (false, None) => return None,
        };
        let told = sums.with(stands)?;
        if first {
            start = real;
        }
        let changed = real.zip(start).map(|(real, start)| real - start);
        let parts = match apart {
            true => Parts::of_the_day(&told, changed),
            false => Parts::one_with_time(&told, changed?, left_over),
        };
        left_over = parts.left_over.unwrap_or(left_over);
        Some(parts)
    };
    let minutes = (known.second()..=later.second()).step_by(MINUTE as usize);
    let told: Vec<Option<Parts>> = minutes.map(told).collect();
    match told.first() {
        Some(Some(_)) => told,
        _ => vec![None; told.len()],
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/why.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/why_wandering.rs"]
mod wandering_tests;
