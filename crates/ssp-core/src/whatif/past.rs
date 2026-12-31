use crate::clock::unix_second;
use crate::results::ResultsError;
use crate::results::table::{Columns, Table, at, dates, days_date, field, optional, values};
use crate::whatif::average::Moment;
use crate::whatif::clock::averaged_window;
use crate::whatif::cut::{Prices, cut, implied_forward};
use crate::whatif::days::Day;
use crate::whatif::judge::{Life, Missed};
use crate::whatif::spot::{MINUTE, Minutes};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, Int64Type, UInt16Type};
use std::collections::BTreeMap;
use time::{Date, Time};

pub const PAST_SCHEMA: u32 = 1;
pub const MARK_EVERY: u16 = 5;
const LEAST_STRIKES: usize = 3;
const LEAST_GAPS: usize = 3;
const FURTHEST_FORWARD: f64 = 0.03;
const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smile {
    pub height_left: f64,
    pub tilt: f64,
    pub bend: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PastMinute {
    pub date: Date,
    pub minute: u16,
    pub expiry: Date,
    pub days_left: u16,
    pub spot_paise: Option<i64>,
    pub vix_x100: Option<i64>,
    pub smile: Option<Smile>,
    pub gap: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct DayHeld<'a> {
    pub day: &'a Day,
    pub life: Life,
    pub index: &'a Minutes,
    pub vix: &'a Minutes,
    pub chain: &'a BTreeMap<u64, Prices>,
}

pub fn minute_of(date: Date, second: u64) -> u16 {
    let minutes = second.saturating_sub(unix_second(date, Time::MIDNIGHT)) / MINUTE;
    u16::try_from(minutes).unwrap_or(u16::MAX)
}

impl DayHeld<'_> {
    pub fn rows(&self, missed: &mut Missed) -> Vec<PastMinute> {
        let (date, hours) = (self.day.date, self.life.hours);
        let last = hours.auction_ends(date).unwrap_or(hours.close);
        let of = |minutes: &Minutes, second| {
            let price = match second == hours.open {
                true => minutes.opened(second),
                false => minutes.at(second),
            };
            price.map(|price| (price * PAISE).round() as i64)
        };
        let mut gaps = Vec::new();
        let mut rows = Vec::new();
        for second in (hours.open..=last).step_by(MINUTE as usize) {
            let (mut smile, mut gap) = (None, None);
            if second > hours.open {
                if !self.is_settling(second) {
                    gaps.extend(named(self.gap(second), missed));
                }
                if (second - hours.open).is_multiple_of(u64::from(MARK_EVERY) * MINUTE) {
                    smile = named(self.smile(second), missed);
                    gap = middle(&mut gaps);
                    gaps.clear();
                }
            }
            rows.push(PastMinute {
                date,
                minute: minute_of(date, second),
                expiry: self.day.expiry,
                days_left: u16::try_from(self.day.days_left).unwrap_or(u16::MAX),
                spot_paise: of(self.index, second),
                vix_x100: of(self.vix, second),
                smile,
                gap,
            });
        }
        rows
    }

    fn is_settling(&self, second: u64) -> bool {
        averaged_window(self.day.expiry).is_some_and(|(from, _)| second > from)
    }

    fn read(&self, second: u64) -> Result<(&Prices, Moment), &'static str> {
        let prices = self.chain.get(&second).ok_or("no_frame")?;
        let window = averaged_window(self.day.expiry);
        let life = (self.life.rate, self.life.expires);
        let moment = Moment::without_a_clock(window, self.index, life, second);
        Ok((prices, moment.ok_or("no_index")?))
    }

    fn smile(&self, second: u64) -> Result<Smile, String> {
        let named = |reason: &str| format!("smile_{reason}");
        let (prices, moment) = self.read(second).map_err(named)?;
        let cut = cut(prices, moment).map_err(|reason| named(reason.name()))?;
        Ok(Smile {
            height_left: cut.height * moment.tau.sqrt(),
            tilt: cut.tilt,
            bend: cut.curve.map(|curve| curve / cut.height),
        })
    }

    fn gap(&self, second: u64) -> Result<f64, String> {
        let named = |reason: &str| format!("gap_{reason}");
        let (prices, moment) = self.read(second).map_err(named)?;
        forward_gap(prices, moment).map_err(named)
    }
}

pub fn forward_gap(prices: &Prices, moment: Moment) -> Result<f64, &'static str> {
    let implied =
        implied_forward(prices, (moment.rate * moment.years).exp()).ok_or("no_forward")?;
    if implied.strikes < LEAST_STRIKES {
        return Err("few_strikes");
    }
    let gap = (implied.forward / moment.index).ln();
    match gap.abs() <= FURTHEST_FORWARD {
        true => Ok(gap),
        false => Err("forward_far_from_the_index"),
    }
}

fn named<T>(found: Result<T, String>, missed: &mut Missed) -> Option<T> {
    found
        .map_err(|reason| *missed.entry(reason).or_default() += 1)
        .ok()
}

pub(super) fn middle(gaps: &mut [f64]) -> Option<f64> {
    gaps.sort_by(f64::total_cmp);
    let (low, high) = (gaps.len().checked_sub(1)? / 2, gaps.len() / 2);
    (gaps.len() >= LEAST_GAPS).then(|| (gaps[low] + gaps[high]) / 2.0)
}

impl Table for PastMinute {
    const SCHEMA: u32 = PAST_SCHEMA;

    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("minute", DataType::UInt16, false),
            field("expiry", DataType::Date32, false),
            field("days_left", DataType::UInt16, false),
            field("spot_paise", DataType::Int64, true),
            field("vix_x100", DataType::Int64, true),
            field("height_left", DataType::Float64, true),
            field("tilt", DataType::Float64, true),
            field("bend", DataType::Float64, true),
            field("gap", DataType::Float64, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let of = |read: fn(&Self) -> Option<f64>| optional::<Float64Type, _>(rows.iter().map(read));
        let rows = rows.iter();
        Ok(vec![
            dates(rows.clone().map(|row| row.date)),
            values::<UInt16Type, _>(rows.clone().map(|row| row.minute)),
            dates(rows.clone().map(|row| row.expiry)),
            values::<UInt16Type, _>(rows.clone().map(|row| row.days_left)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.spot_paise)),
            optional::<Int64Type, _>(rows.map(|row| row.vix_x100)),
            of(|row| Some(row.smile?.height_left)),
            of(|row| Some(row.smile?.tilt)),
            of(|row| row.smile?.bend),
            of(|row| row.gap),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, minute) = (columns.dates(), columns.u16());
        let (expiry, days_left) = (columns.dates(), columns.u16());
        let (spot, vix) = (columns.i64(), columns.i64());
        let height_left = columns.primitive::<Float64Type>();
        let tilt = columns.primitive::<Float64Type>();
        let bend = columns.primitive::<Float64Type>();
        let gap = columns.primitive::<Float64Type>();
        (0..columns.rows())
            .map(|row| {
                let read = at(height_left, row).zip(at(tilt, row));
                Ok(PastMinute {
                    date: days_date("date", date.value(row))?,
                    minute: minute.value(row),
                    expiry: days_date("expiry", expiry.value(row))?,
                    days_left: days_left.value(row),
                    spot_paise: at(spot, row),
                    vix_x100: at(vix, row),
                    smile: read.map(|(height_left, tilt)| Smile {
                        height_left,
                        tilt,
                        bend: at(bend, row),
                    }),
                    gap: at(gap, row),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/past.rs"]
pub(crate) mod tests;
