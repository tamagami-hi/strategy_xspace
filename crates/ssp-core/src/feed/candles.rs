use super::address::{Origin, is_india_vix};
use super::candle_pages::{CandleRow, DayRows, day_start_ms};
use super::field::Field;
use super::series::{Asked, Range, Row, Value};
use super::{Feed, FeedError};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::header::ist_date;
use crate::clock::unix_second;
use crate::instrument::{InstrumentKey, Kind};
use crate::tables::{Segment, SessionRow, session_in_force};
use crate::view::bars::{Bar, Sample, Timeframe, day_bars};
use std::collections::BTreeSet;
use std::num::NonZeroU16;
use time::Date;

const DAY_MS: u64 = 86_400_000;
const MINUTES: [(&str, u16, i64); 7] = [
    ("1m", 1, 31),
    ("3m", 3, 100),
    ("5m", 5, 100),
    ("10m", 10, 100),
    ("15m", 15, 100),
    ("30m", 30, 365),
    ("60m", 60, 365),
];
const SESSION_SPAN_DAYS: i64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandleFrame {
    pub timeframe: Timeframe,
    pub span_days: i64,
}

impl CandleFrame {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        if text == "1d" {
            return Ok(Self {
                timeframe: Timeframe::Session,
                span_days: SESSION_SPAN_DAYS,
            });
        }
        MINUTES
            .iter()
            .find(|(name, _, _)| *name == text)
            .and_then(|(_, minutes, span_days)| {
                Some(Self {
                    timeframe: Timeframe::Minutes(NonZeroU16::new(*minutes)?),
                    span_days: *span_days,
                })
            })
            .ok_or_else(|| FeedError::BadTimeframe(format!("{text} is not a timeframe")))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candle {
    pub instrument: usize,
    pub bar: Bar,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candles {
    pub rows: Vec<Candle>,
    pub axis_untrusted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandleQuery {
    pub frame: CandleFrame,
    pub from_ms: u64,
    pub to_ms: u64,
    pub allow_untrusted: bool,
}

fn fields_of(key: &InstrumentKey, origin: Origin) -> Vec<Field> {
    match (key.kind(), origin) {
        _ if is_india_vix(key) => vec![Field::Vix],
        (Kind::Idx, Origin::Chain(_)) => vec![Field::SpotPrice],
        _ => vec![
            Field::Column(Column::Price(PriceField::Ltp)),
            Field::Column(Column::Quantity(QuantityField::Volume)),
        ],
    }
}

fn sample_of(row: &Row) -> Sample {
    let price = match row.values.first() {
        Some(Some(Value::Price(price))) => Some(*price),
        _ => None,
    };
    let volume = match row.values.get(1) {
        Some(Some(Value::Quantity(volume))) => Some(*volume),
        _ => None,
    };
    Sample {
        second: row.timestamp_ms / 1000,
        ltp: price,
        volume,
    }
}

fn dates_of(from_ms: u64, to_ms: u64) -> Result<(Date, Date), FeedError> {
    let date = |ms| ist_date(ms).ok_or_else(|| FeedError::BadTime(format!("{ms} is out of range")));
    if from_ms >= to_ms {
        return Err(FeedError::BadTime("from is not before to".to_string()));
    }
    Ok((date(from_ms)?, date(to_ms)?))
}

fn close_of(key: &InstrumentKey, date: Date, sessions: &[SessionRow]) -> Result<u64, FeedError> {
    let row = session_in_force(sessions, key.venue(), Segment::Fo, date)
        .ok_or_else(|| FeedError::Unconfigured(format!("no session in force on {date}")))?;
    Ok(unix_second(date, row.close))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedPlan {
    groups: Vec<(Origin, Vec<usize>, BTreeSet<Date>)>,
}

impl DerivedPlan {
    pub fn dates(&self) -> Vec<Date> {
        let all: BTreeSet<Date> = self
            .groups
            .iter()
            .flat_map(|(_, _, dates)| dates.iter().copied())
            .collect();
        all.into_iter().collect()
    }
}

fn row_of(instrument: usize, bar: &Bar) -> CandleRow {
    CandleRow {
        instrument,
        ts_open_ms: bar.start * 1000,
        ts_close_ms: bar.end * 1000,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
        oi: None,
        gapped: Some(bar.gapped),
        partial: Some(bar.partial),
        built: None,
        greeks: [None; 5],
    }
}

impl Feed {
    pub fn derived_plan(
        &self,
        instruments: &[(InstrumentKey, Origin)],
        query: CandleQuery,
    ) -> Result<DerivedPlan, FeedError> {
        let (from, to) = dates_of(query.from_ms, query.to_ms)?;
        if (to - from).whole_days() >= query.frame.span_days {
            return Err(FeedError::SpanTooLarge(format!(
                "candles: at most {} days per request",
                query.frame.span_days
            )));
        }
        let mut groups: Vec<(Origin, Vec<usize>, BTreeSet<Date>)> = Vec::new();
        for (at, (_, origin)) in instruments.iter().enumerate() {
            match groups.iter_mut().find(|(held, _, _)| held == origin) {
                Some((_, members, _)) => members.push(at),
                None => {
                    let days = self.days(*origin, from, to)?;
                    let dates = days.into_iter().map(|day| day.date).collect();
                    groups.push((*origin, vec![at], dates));
                }
            }
        }
        Ok(DerivedPlan { groups })
    }

    pub fn derived_day(
        &self,
        instruments: &[(InstrumentKey, Origin)],
        plan: &DerivedPlan,
        date: Date,
        query: CandleQuery,
        sessions: &[SessionRow],
    ) -> Result<DayRows, FeedError> {
        let mut day = DayRows::default();
        let start = day_start_ms(date);
        let range = Range {
            from_ms: start,
            to_ms: start + DAY_MS - 1,
            allow_untrusted: query.allow_untrusted,
        };
        for (origin, members, dates) in &plan.groups {
            if !dates.contains(&date) {
                continue;
            }
            let group: Vec<Asked> = members
                .iter()
                .map(|at| {
                    let key = instruments[*at].0;
                    Asked {
                        key,
                        origin: *origin,
                        fields: fields_of(&key, *origin),
                    }
                })
                .collect();
            let read = self.read(&group, range)?;
            day.axis_untrusted |= read.axis_untrusted;
            for (place, at) in members.iter().enumerate() {
                let close = close_of(&instruments[*at].0, date, sessions)?;
                let mine = read.rows.iter().filter(|row| row.instrument == place);
                let bars = day_bars(date, query.frame.timeframe, close, mine.map(sample_of));
                day.rows.extend(bars.iter().map(|bar| row_of(*at, bar)));
            }
        }
        day.rows.sort_by_key(CandleRow::position);
        Ok(day)
    }

    pub fn candles(
        &self,
        instruments: &[(InstrumentKey, Origin)],
        query: CandleQuery,
        sessions: &[SessionRow],
    ) -> Result<Candles, FeedError> {
        let plan = self.derived_plan(instruments, query)?;
        let mut candles = Candles::default();
        for date in plan.dates() {
            let day = self.derived_day(instruments, &plan, date, query, sessions)?;
            candles.axis_untrusted |= day.axis_untrusted;
            let (from_second, to_second) = (query.from_ms / 1000, query.to_ms / 1000);
            let bars = day.rows.iter().map(|row| Candle {
                instrument: row.instrument,
                bar: Bar {
                    start: row.ts_open_ms / 1000,
                    end: row.ts_close_ms / 1000,
                    open: row.open,
                    high: row.high,
                    low: row.low,
                    close: row.close,
                    volume: row.volume,
                    gapped: row.gapped.unwrap_or_default(),
                    partial: row.partial.unwrap_or_default(),
                },
            });
            candles.rows.extend(
                bars.filter(|candle| candle.bar.end > from_second && candle.bar.end <= to_second),
            );
        }
        candles
            .rows
            .sort_by_key(|candle| (candle.bar.start, candle.instrument));
        Ok(candles)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candles.rs"]
mod tests;
