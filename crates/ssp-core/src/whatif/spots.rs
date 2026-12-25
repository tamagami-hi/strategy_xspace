use crate::candles::calendar::Calendar;
use crate::candles::names::Segment;
use crate::whatif::clock::{LeastDays, Past, PastDay};
use crate::whatif::days::{FreeSpot, Index, LeftOut as NotListed, Lock, TradingDays, free_spots};
use crate::whatif::held::Tables;
use crate::whatif::inputs::{Files, sized};
use crate::whatif::judge::NoDay;
use crate::whatif::lock::{Permit, place, spot_of, vix_of, vix_place};
use crate::whatif::measure::LeftOut;
use crate::whatif::spot::{Hours, Minutes};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

pub(super) const CLOCK_OF: Index = Index::Nifty;
const NIGHT_NOT_HELD: &str = "night_not_held";

pub(super) struct Learned {
    pub(super) past: Past,
    pub(super) evenings: BTreeMap<Date, f64>,
    pub(super) files: Files,
    pub(super) left_out: LeftOut,
    pub(super) nights_left_out: LeftOut,
}

pub(super) fn learned(
    root: &Path,
    (calendar, trading): (&Calendar, &TradingDays),
    tables: Tables<'_>,
    least_days: LeastDays,
    threads: usize,
) -> Learned {
    let spots = free_spots(CLOCK_OF, calendar, trading);
    let read = spread(threads, &spots, |spot| Spot::read(root, spot, tables));
    let read: BTreeMap<Date, Spot> = spots.iter().map(|spot| spot.date()).zip(read).collect();
    let mut left_out = LeftOut::new();
    let mut nights_left_out = LeftOut::new();
    let mut past = Vec::new();
    for (date, spot) in &read {
        let evening = trading.before(*date);
        let evening = evening.map(|date| (date, read.get(&date)));
        match spot.past_day(*date, evening, tables) {
            Ok(day) => {
                if day.night.is_none() {
                    nights_left_out.push((*date, NIGHT_NOT_HELD.to_string()));
                }
                past.push(day);
            }
            Err(reason) => left_out.push((*date, reason)),
        }
    }
    let files = calendar.days.iter().filter(|day| day.spot);
    let files: Vec<Date> = files.map(|day| day.date).collect();
    let mut missing = trading.missing(&files);
    missing.retain(|date| Lock::on(CLOCK_OF, *date).is_none());
    let named = |date| (date, NotListed::DayNotHeld.name().to_string());
    left_out.extend(missing.into_iter().map(named));
    Learned {
        past: Past::new(past, least_days),
        evenings: read
            .iter()
            .filter_map(|(date, spot)| Some((*date, spot.vix?)))
            .collect(),
        files: read.into_values().flat_map(|spot| spot.files).collect(),
        left_out,
        nights_left_out,
    }
}

struct Spot {
    minutes: Result<Minutes, String>,
    vix: Option<f64>,
    files: Files,
}

impl Spot {
    fn read(root: &Path, spot: &FreeSpot, tables: Tables<'_>) -> Self {
        let minutes = spot_of(root, spot)
            .map(|day| Minutes::of_candles(&day))
            .map_err(|error| error.kind().to_string());
        let (vix, file) = vix_at_the_close(root, spot, tables);
        let index = sized(root, &place(spot, Segment::Index, CLOCK_OF));
        Self {
            minutes,
            vix,
            files: index.into_iter().chain(file).collect(),
        }
    }

    fn past_day(
        &self,
        date: Date,
        evening: Option<(Date, Option<&Spot>)>,
        tables: Tables<'_>,
    ) -> Result<PastDay, String> {
        let minutes = self.minutes.as_ref().map_err(String::clone)?;
        let hours_of = |date| Hours::of(tables.sessions, CLOCK_OF, date);
        let hours = hours_of(date).ok_or(NoDay::NoSession.name())?;
        if !hours.are_mostly_held(minutes) {
            return Err(NoDay::ShortSession.name().to_string());
        }
        let (before, evening) = evening.ok_or(NoDay::EveningNotHeld.name())?;
        let evening = evening.ok_or(NoDay::NoVix.name())?;
        let vix = evening.vix.ok_or(NoDay::NoVix.name())?;
        let held = evening.minutes.as_ref().ok().zip(hours_of(before));
        let close = held.and_then(|(minutes, hours)| hours.last_index(before, minutes));
        let close = close.map(|close| (before, close));
        Ok(PastDay::of(date, hours, minutes, vix, close))
    }
}

pub(super) fn vix_at_the_close(
    root: &Path,
    permit: &impl Permit,
    tables: Tables<'_>,
) -> (Option<f64>, Files) {
    let minutes = vix_of(root, permit).map(|day| Minutes::of_candles(&day));
    let hours = Hours::of(tables.sessions, CLOCK_OF, permit.date());
    let last = hours.and_then(|hours| hours.last_word(minutes.as_ref().ok()?));
    let vix = last.map(|(_, vix)| vix);
    (vix, sized(root, &vix_place(permit)).into_iter().collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/spots.rs"]
mod tests;
