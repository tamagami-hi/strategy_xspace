use super::FeedError;
use super::page::Position;
use crate::archive::chain::header::IST;
use std::collections::BTreeSet;
use time::Date;

pub const DAY_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CandleRow {
    pub instrument: usize,
    pub ts_open_ms: u64,
    pub ts_close_ms: u64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: Option<u64>,
    pub oi: Option<u64>,
    pub gapped: Option<u32>,
    pub partial: Option<bool>,
    pub built: Option<bool>,
    pub greeks: [Option<f64>; 5],
}

impl CandleRow {
    pub fn position(&self) -> Position {
        Position {
            timestamp_ms: self.ts_open_ms,
            instrument: self.instrument,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DayRows {
    pub rows: Vec<CandleRow>,
    pub refused_frames: u64,
    pub axis_untrusted: bool,
    pub day_files: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageAsk {
    pub from_ms: u64,
    pub to_ms: u64,
    pub after: Option<Position>,
    pub rows: usize,
    pub bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Limit,
    Time,
}

impl Cut {
    pub fn name(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::Time => "time",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CandlePage {
    pub rows: Vec<CandleRow>,
    pub next: Option<Position>,
    pub cut: Option<Cut>,
    pub refused_frames: u64,
    pub axis_untrusted: bool,
    pub day_files: BTreeSet<String>,
}

pub fn day_start_ms(date: Date) -> u64 {
    let start = date.midnight().assume_offset(IST).unix_timestamp() * 1000;
    u64::try_from(start).unwrap_or(0)
}

pub fn day_end_ms(date: Date) -> u64 {
    day_start_ms(date) + DAY_MS - 1
}

pub fn walk(
    dates: &[Date],
    ask: PageAsk,
    row_bytes: &dyn Fn(&CandleRow) -> usize,
    is_late: &dyn Fn() -> bool,
    mut day: impl FnMut(Date) -> Result<DayRows, FeedError>,
) -> Result<CandlePage, FeedError> {
    let after = ask.after;
    let left: Vec<Date> = dates
        .iter()
        .copied()
        .filter(|date| after.is_none_or(|after| day_end_ms(*date) > after.timestamp_ms))
        .collect();
    let mut page = CandlePage::default();
    let mut held = 0usize;
    for (at, date) in left.iter().enumerate() {
        let read = day(*date)?;
        page.refused_frames += read.refused_frames;
        page.axis_untrusted |= read.axis_untrusted;
        page.day_files.extend(read.day_files);
        let mut today = false;
        for row in read.rows {
            let closed = row.ts_close_ms > ask.from_ms && row.ts_close_ms <= ask.to_ms;
            if !closed || after.is_some_and(|after| row.position() <= after) {
                continue;
            }
            if page.rows.len() >= ask.rows || held >= ask.bytes {
                page.next = match today {
                    true => page.rows.last().map(CandleRow::position),
                    false => Some(Position {
                        timestamp_ms: day_start_ms(*date) - 1,
                        instrument: usize::MAX,
                    }),
                };
                page.cut = Some(Cut::Limit);
                return Ok(page);
            }
            held = held.saturating_add(row_bytes(&row));
            page.rows.push(row);
            today = true;
        }
        if at + 1 < left.len() && is_late() {
            page.next = Some(Position {
                timestamp_ms: day_end_ms(*date),
                instrument: usize::MAX,
            });
            page.cut = Some(Cut::Time);
            return Ok(page);
        }
    }
    Ok(page)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_pages.rs"]
mod tests;
