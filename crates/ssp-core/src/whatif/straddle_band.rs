use crate::archive::chain::columns::Side;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::behind::Behind;
use crate::whatif::days::Index;
use crate::whatif::errors::Dialled;
use crate::whatif::how_many::{dice_at, seed_of_day};
use crate::whatif::judging::{self, DECIDES};
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::luck::Stands;
use crate::whatif::paths::{Paths, paths};
use crate::whatif::picture::at_the_money;
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::priced_seen::{MOST_DAYS_LEFT, drawn, on_the_paths, ticks};
use crate::whatif::spot::MINUTE;
use crate::whatif::start::Start;
use crate::whatif::watch::Under;
use time::Date;

pub const BAND_FROM: usize = DECIDES;
pub const LAST_DAYS: usize = 20;
pub const TOO_FEW_INSIDE: usize = 13;
const AN_HOUR: usize = 60;
const A_SIDE: usize = 20;
const MORE_DAYS_LEFT: &str = "more_than_1_day_left";
const NO_STRADDLE: &str = "no_straddle_at_the_start";
const NO_PRICE: &str = "no_price_an_hour_later";

pub fn an_hour_on<D: PlayedDay>(
    (day, known): (&D, &Known),
    (behind, paths): (&Behind, &Paths),
    dialled: &dyn Dialled,
) -> Result<Stands, &'static str> {
    let strike = at_the_money(known).ok_or(NO_STRADDLE)?;
    let legs = [Side::Call, Side::Put].map(|side| Contract { side, strike });
    let ends = known.second() + AN_HOUR as u64 * MINUTE;
    let is_there = AN_HOUR + 1 < paths.minutes();
    let traded = is_there.then(|| day.traded(known.hours().open, ends));
    let traded = traded.flatten().ok_or(NO_PRICE)?;
    let real = legs.iter().map(|leg| traded.price(leg.side, leg.strike));
    let real = real.sum::<Option<f64>>().ok_or(NO_PRICE)?;
    let pricer = Pricer::new(known, behind, paths, dialled);
    let pricer = pricer.map_err(NotKnown::name)?;
    let drawn = drawn(&on_the_paths(&pricer, &legs), (&paths.spots(), AN_HOUR));
    let stands = Stands::among(drawn.into_iter(), ticks(real));
    let first = SplitMix64::new(known.second()).next_u64();
    Ok(stands.untied(&mut SplitMix64::new(first)))
}

pub fn is_inside(stands: Stands) -> bool {
    stands.is_within(A_SIDE)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandDay {
    pub date: Date,
    pub days_left: u16,
    pub under: Under,
    pub found: Result<Stands, String>,
}

pub fn band_day<D: PlayedDay>(
    day: &D,
    start: &Start,
    (index, dialled): (Index, &dyn Dialled),
    under: &Under,
) -> BandDay {
    let found = || {
        if start.day.days_left > MOST_DAYS_LEFT {
            return Err(MORE_DAYS_LEFT);
        }
        let second = start.hours().open + BAND_FROM as u64 * MINUTE;
        let known = start.known(day, second).map_err(NotKnown::name)?;
        let seed = seed_of_day(index.name(), day.date());
        let dice = dice_at(&known, start.behind.form, seed);
        let paths = paths(&known, &start.behind, dialled, dice).map_err(NotKnown::name)?;
        an_hour_on((day, &known), (&start.behind, &paths), dialled)
    };
    BandDay {
        date: day.date(),
        days_left: start.day.days_left as u16,
        under: under.clone(),
        found: found().map_err(str::to_string),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandSeen {
    pub date: Date,
    pub from: usize,
    pub days_left: usize,
    pub found: Result<Stands, &'static str>,
}

pub fn band_seen<D: PlayedDay>(start: &judging::Start<'_, D>) -> Option<BandSeen> {
    let days_left = start.known.day().days_left;
    (days_left <= MOST_DAYS_LEFT).then(|| BandSeen {
        date: start.known.date(),
        from: start.paths.from,
        days_left,
        found: an_hour_on(
            (start.day, start.known),
            (start.behind, start.paths),
            start.dialled,
        ),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LastDays {
    pub counted: usize,
    pub inside: usize,
}

impl LastDays {
    pub fn of(inside: &[bool]) -> Self {
        let last = &inside[inside.len().saturating_sub(LAST_DAYS)..];
        Self {
            counted: last.len(),
            inside: last.iter().filter(|inside| **inside).count(),
        }
    }

    pub fn warns(self) -> bool {
        self.counted == LAST_DAYS && self.inside <= TOO_FEW_INSIDE
    }
}

pub fn after_each_day(rows: &[BandDay], version: &str) -> Vec<(Date, LastDays)> {
    let its = rows.iter().filter(|row| row.under.version == version);
    let mut counted: Vec<(Date, bool)> = its
        .filter_map(|row| Some((row.date, is_inside(*row.found.as_ref().ok()?))))
        .collect();
    counted.sort_by_key(|(date, _)| *date);
    let inside: Vec<bool> = counted.iter().map(|(_, inside)| *inside).collect();
    let days = counted.iter().enumerate();
    days.map(|(at, (date, _))| (*date, LastDays::of(&inside[..=at])))
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/straddle_band.rs"]
mod tests;
