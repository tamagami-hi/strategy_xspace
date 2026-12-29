use crate::whatif::alike::LEAST_PAST_DAYS;
use crate::whatif::behind::Form;
use crate::whatif::days::Index;
use crate::whatif::known::Known;
use crate::whatif::paths::Dice;
use crate::whatif::spot::MINUTE;
use time::Date;

pub const THROWN_AS: u32 = 1;
const SEEDS_OF_A_DAY: u64 = Index::ALL.len() as u64;
const MOST: usize = 5_000;
const LEAST: usize = 2_000;
const WHOLE_DAY: usize = 375;
const STEP: usize = 100;

pub fn paths_for(form: Form, minutes_left: usize) -> usize {
    if form.whole {
        return LEAST;
    }
    let as_the_time = MOST * minutes_left / WHOLE_DAY;
    (as_the_time / STEP * STEP).clamp(LEAST, MOST)
}

pub fn dice_at(known: &Known, form: Form, seed: u64) -> Dice {
    let left = known.hours().close.saturating_sub(known.second()) / MINUTE;
    Dice {
        seed,
        paths: paths_for(form, left as usize),
        least_past_days: LEAST_PAST_DAYS,
    }
}

pub fn seed_of_day(index: &str, date: Date) -> u64 {
    let mut names = Index::ALL.iter().zip(0..);
    let at = names.find(|(held, _)| held.name() == index);
    let day = u64::from(date.to_julian_day().unsigned_abs());
    day * SEEDS_OF_A_DAY + at.map_or(0, |(_, at)| at)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/how_many.rs"]
mod tests;
