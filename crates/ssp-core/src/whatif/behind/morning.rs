use super::Behind;
use crate::whatif::past_table::DayThen;
use crate::whatif::size::{Usual, half_log};
use crate::whatif::walk::{FIRST_MOVE, Walk, Walks};

const READ: usize = 2;
const WIDTH: f64 = 1.5;
const MOST_DAYS: f64 = 3.0;
const TRADING_DAYS: f64 = 250.0;
const SINCE: usize = FIRST_MOVE - 1;

type Began = [Option<f64>; READ];

#[derive(Debug)]
pub(super) struct Mornings {
    expire: Vec<bool>,
    usual: [Usual; 2],
}

fn spread(values: &[f64]) -> f64 {
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let squares = values.iter().map(|value| (value - mean).powi(2));
    (squares.sum::<f64>() / count).sqrt()
}

fn likeness(now: &Began, then: &Began, widths: [f64; READ]) -> f64 {
    let mut apart = 0.0;
    for ((now, then), width) in now.iter().zip(then).zip(widths) {
        match (now, then) {
            (None, _) => {}
            (Some(_), None) => return 0.0,
            (Some(now), Some(then)) if width > 0.0 => apart += ((now - then) / width).powi(2),
            _ => {}
        }
    }
    (-apart / 2.0).exp()
}

impl Mornings {
    pub(super) fn of<'a>(walks: &Walks, days: impl Iterator<Item = DayThen<'a>>) -> Self {
        let expire: Vec<bool> = days.map(|day| day.days_left() == 0).collect();
        let usual = [false, true]
            .map(|expires| Usual::of_those(walks.days(), |place| expire[place] == expires));
        Self { expire, usual }
    }

    fn began(
        &self,
        (walk, evening): (&Walk, Option<f64>),
        (at, vix): (usize, f64),
        expires: bool,
    ) -> Began {
        let usual = self.usual[usize::from(expires)].between(SINCE, at);
        let expected = vix * vix * usual;
        let size = (expected > 0.0).then(|| half_log(walk.squares(SINCE, at) / expected));
        let a_day = vix / TRADING_DAYS.sqrt();
        let way = evening.map(|evening| (walk.logs()[at] - evening) / a_day);
        [size, way.map(|way| way.clamp(-MOST_DAYS, MOST_DAYS))]
    }
}

impl Behind {
    pub(in crate::whatif) fn like_this_morning(
        &self,
        so_far: &Walk,
        evening: f64,
        vix: f64,
    ) -> Option<Vec<f64>> {
        let mornings = self.mornings.as_ref()?;
        let (at, days) = (so_far.last(), self.walks.days());
        let today = (so_far, Some(evening.ln()));
        let now = mornings.began(today, (at, vix), self.day.days_left == 0);
        let of = |(place, walk): (usize, &Walk)| {
            let Some(vix) = walk.vix(at).filter(|_| at <= walk.last()) else {
                return [None; READ];
            };
            let evening = self.walks.day_before(place);
            let evening = evening.map(|walk| walk.logs()[walk.last()]);
            mornings.began((walk, evening), (at, vix), mornings.expire[place])
        };
        let then: Vec<Began> = days.iter().enumerate().map(of).collect();
        let known = |then: &Began| {
            now.iter()
                .zip(then)
                .all(|(now, then)| now.is_none() || then.is_some())
        };
        let holds = |walk: &Walk| walk.holds(at, self.close()) && !walk.stood_still();
        let whole = days.iter().zip(&then);
        let whole = whole.filter(|(walk, then)| holds(walk) && known(then));
        let whole: Vec<&Began> = whole.map(|(_, then)| then).collect();
        let widths = std::array::from_fn(|of| {
            let each: Vec<f64> = whole.iter().filter_map(|then| then[of]).collect();
            WIDTH * spread(&each)
        });
        let like = then.iter().map(|then| likeness(&now, then, widths));
        Some(like.collect())
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/behind_morning.rs"]
pub(crate) mod tests;
