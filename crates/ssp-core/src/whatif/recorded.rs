use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::whatif::looking::IndexLent;
use crate::whatif::pivots::Pivots;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use std::path::Path;
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pub date: Date,
    pub minutes: [Minutes; 2],
    pub pivots: Option<Pivots>,
}

impl Recorded {
    pub fn read(archive: &Path, lent: IndexLent, hours: Hours) -> Result<Self, String> {
        let date = lent.date();
        let underlying = Underlying::from_name(lent.index().name()).ok_or("no_such_index")?;
        let day = DayColumns::open(archive, underlying, date, &[])
            .map_err(|error| format!("the recorder's {date}: {error}"))?;
        let ends = hours.auction_ends(date).unwrap_or(hours.close);
        let minutes = (hours.open + MINUTE..=ends).step_by(MINUTE as usize);
        let closes = minutes.map(|ends| (ends, day.closes(ends)));
        let closes: Vec<_> = closes.collect();
        let is_whole = closes.iter().all(|(_, of)| of.index.is_some());
        let opened = day.opened(hours.open).map(|level| (hours.open, level));
        let index = closes.iter().filter_map(|(at, of)| Some((*at, of.index?)));
        let vix = closes.iter().filter_map(|(at, of)| Some((*at, of.vix?)));
        Ok(Self {
            date,
            minutes: [
                Minutes::of_closes(index).opening(opened),
                Minutes::of_closes(vix),
            ],
            pivots: pivots(&day, (hours.open, ends)).filter(|_| is_whole),
        })
    }
}

fn pivots(day: &DayColumns, (open, ends): (u64, u64)) -> Option<Pivots> {
    let within = |frame: &usize| (open..ends).contains(&day.second(*frame));
    let levels = (0..day.len()).filter(within);
    let levels = levels.filter_map(|frame| day.spot(frame).filter(|paise| *paise > 0));
    let levels: Vec<i64> = levels.collect();
    let [high, low] = [levels.iter().max()?, levels.iter().min()?];
    let of = [*high, *low, *levels.last()?].map(|paise| paise as f64);
    Some(Pivots::of(day.date(), of))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/recorded.rs"]
mod tests;
