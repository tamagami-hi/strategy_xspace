use crate::candles::calendar::Calendar;
use crate::candles::names::Segment;
use crate::whatif::clock::{LeastDays, Past};
use crate::whatif::days::{FreeSpot, Index, LeftOut as NotListed, Lock, TradingDays, free_spots};
use crate::whatif::held::Tables;
use crate::whatif::inputs::{Files, sized};
use crate::whatif::judge::{Missed, NoDay, add_missed, refused};
use crate::whatif::lock::{Permit, place, spot_of, vix_of, vix_place};
use crate::whatif::measure::LeftOut;
use crate::whatif::past_day::PastDay;
use crate::whatif::spot::{Hours, Minutes};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use time::Date;

const NIGHT_NOT_HELD: &str = "night_not_held";
const STOOD_STILL: &str = "index_stood_still";

pub(super) struct Learned {
    pub(super) past: Past,
    pub(super) evenings: BTreeMap<Date, f64>,
    pub(super) files: Files,
    pub(super) left_out: LeftOut,
    pub(super) nights_left_out: LeftOut,
    pub(super) missed: Missed,
}

pub(super) fn learned(
    root: &Path,
    (index, calendar, trading): (Index, &Calendar, &TradingDays),
    tables: Tables<'_>,
    least_days: LeastDays,
    threads: usize,
) -> Learned {
    let spots = free_spots(index, calendar, trading);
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
    let mut missed = Missed::new();
    for spot in read.values() {
        add_missed(&mut missed, &spot.missed);
    }
    let files = calendar.days.iter().filter(|day| day.spot);
    let files: Vec<Date> = files.map(|day| day.date).collect();
    let mut missing = trading.missing(&files);
    missing.retain(|date| Lock::on(index, *date).is_none());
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
        missed,
    }
}

struct Spot {
    index: Index,
    minutes: Result<Minutes, String>,
    vix: Option<f64>,
    files: Files,
    missed: Missed,
}

impl Spot {
    fn read(root: &Path, spot: &FreeSpot, tables: Tables<'_>) -> Self {
        let day = spot_of(root, spot).map_err(|error| error.kind().to_string());
        let evening = Evening::read(root, spot, tables);
        let mut missed = evening.missed;
        if let Ok(day) = &day {
            add_missed(&mut missed, &refused("index_frame", &day.reading));
        }
        let index = sized(root, &place(spot, Segment::Index, spot.index()));
        Self {
            index: spot.index(),
            minutes: day.map(|day| Minutes::of_candles(&day)),
            vix: evening.vix,
            files: index.into_iter().chain(evening.file).collect(),
            missed,
        }
    }

    fn past_day(
        &self,
        date: Date,
        evening: Option<(Date, Option<&Spot>)>,
        tables: Tables<'_>,
    ) -> Result<PastDay, String> {
        let minutes = self.minutes.as_ref().map_err(String::clone)?;
        let hours_of = |date| Hours::of(tables.sessions, self.index, date);
        let hours = hours_of(date).ok_or(NoDay::NoSession.name())?;
        if !hours.are_mostly_held(minutes) {
            return Err(NoDay::ShortSession.name().to_string());
        }
        if hours.hold_a_standstill(minutes) {
            return Err(STOOD_STILL.to_string());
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

pub(super) struct Evening {
    pub(super) vix: Option<f64>,
    pub(super) file: Option<(PathBuf, u64)>,
    pub(super) missed: Missed,
}

impl Evening {
    pub(super) fn read(root: &Path, permit: &impl Permit, tables: Tables<'_>) -> Self {
        let day = vix_of(root, permit).ok();
        let hours = Hours::of(tables.sessions, permit.index().clock_index(), permit.date());
        let last = day.as_ref().zip(hours);
        let last = last.and_then(|(day, hours)| hours.last_word(&Minutes::of_candles(day)));
        let read = day.as_ref().map(|day| refused("vix_frame", &day.reading));
        Self {
            vix: last.map(|(_, vix)| vix),
            file: sized(root, &vix_place(permit)),
            missed: read.unwrap_or_default(),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/spots.rs"]
mod tests;
