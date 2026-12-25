use crate::calendar::market::is_trading_day;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::{CandleDay, Rows, read_candles};
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::expr::Bar;
use crate::tables::HolidayRow;
use crate::view::bars::BAR_ORIGIN;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub date: Date,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Earlier {
    pub bars: Vec<Bar>,
    pub missing: Option<Missing>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailySpots {
    lookback: usize,
    sessions: BTreeMap<Date, Result<Bar, String>>,
    unlisted: Vec<Date>,
    first: Option<Date>,
    last: Option<Date>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyView<'a> {
    spots: &'a DailySpots,
    lookback: usize,
}

impl DailySpots {
    pub fn read(
        root: &Path,
        (name, exchange): (&str, Exchange),
        (dates, lookback): (&[Date], usize),
        holidays: &[HolidayRow],
        stop: &AtomicBool,
    ) -> Option<Self> {
        let mut sessions = BTreeMap::new();
        if let (Some(first), Some(last)) = (dates.first(), dates.last()) {
            let before = |date: Date| sessions_back(date, exchange, holidays);
            let within = before(*last).take_while(|date| date >= first);
            for date in within.chain(before(*first).take(lookback)) {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                sessions.insert(date, session_bar(root, (name, exchange), date));
            }
        }
        let unlisted =
            sessions
                .keys()
                .next()
                .zip(dates.last())
                .map_or_else(Vec::new, |(first, last)| {
                    std::iter::successors(Some(*first), |day| day.next_day())
                        .take_while(|day| day < last)
                        .filter(|day| !sessions.contains_key(day))
                        .filter(|day| {
                            root.join(spot_place(name, exchange, *day).relative())
                                .is_file()
                        })
                        .collect()
                });
        Some(Self {
            lookback,
            sessions,
            unlisted,
            first: dates.first().copied(),
            last: dates.last().copied(),
        })
    }

    pub fn view(&self, lookback: usize) -> DailyView<'_> {
        DailyView {
            spots: self,
            lookback,
        }
    }

    pub fn label(&self) -> Option<String> {
        self.view(self.lookback).label()
    }

    pub fn lookback(&self) -> usize {
        self.lookback
    }

    pub fn before(&self, date: Date) -> Earlier {
        self.view(self.lookback).before(date)
    }
}

impl DailyView<'_> {
    fn first_session(&self, first: Date) -> Option<Date> {
        let sessions = &self.spots.sessions;
        match self.lookback.checked_sub(1) {
            Some(back) => sessions.range(..first).rev().nth(back),
            None => sessions.range(first..).next(),
        }
        .map(|(date, _)| *date)
    }

    pub fn label(&self) -> Option<String> {
        self.label_between(self.spots.first?, self.spots.last?)
    }

    pub fn label_between(&self, first: Date, last: Date) -> Option<String> {
        let from = self.first_session(first);
        let days: Vec<String> = self
            .spots
            .unlisted
            .iter()
            .filter(|day| from.is_some_and(|from| **day >= from) && **day < last)
            .map(Date::to_string)
            .collect();
        (!days.is_empty()).then(|| format!(
            "1d bars are the sessions of the exchange's calendar: the candles also hold {}, which it lists as none (Admin → Holidays takes a full weekend session)",
            days.join(", ")
        ))
    }

    pub fn lookback(&self) -> usize {
        self.lookback
    }

    pub fn before(&self, date: Date) -> Earlier {
        let mut earlier = Earlier::default();
        let sessions = self.spots.sessions.range(..date).rev();
        for (session, read) in sessions.take(self.lookback) {
            match read {
                Ok(bar) => earlier.bars.push(*bar),
                Err(why) => {
                    earlier.missing = Some(Missing {
                        date: *session,
                        why: why.clone(),
                    });
                    break;
                }
            }
        }
        earlier.bars.reverse();
        earlier
    }
}

fn sessions_back(
    date: Date,
    exchange: Exchange,
    holidays: &[HolidayRow],
) -> impl Iterator<Item = Date> + '_ {
    std::iter::successors(date.previous_day(), |day| day.previous_day())
        .filter(move |day| is_trading_day(holidays, exchange, *day))
}

fn spot_place(name: &str, exchange: Exchange, date: Date) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment: Segment::Index,
        exchange,
        folder: Some(folder_name(name)),
        date,
    }
}

fn session_bar(root: &Path, (name, exchange): (&str, Exchange), date: Date) -> Result<Bar, String> {
    let place = spot_place(name, exchange, date);
    if !root.join(place.relative()).is_file() {
        return Err(format!(
            "no 1-minute spot candle file for {name}, and the calendar lists no holiday that day"
        ));
    }
    let day = read_candles(root, &place, Rows::All).map_err(|error| error.to_string())?;
    let bar = bar_of(&day);
    let bar = bar.ok_or_else(|| format!("no 1-minute spot candle of {name} from 09:15"))?;
    match [bar.open, bar.high, bar.low, bar.close].contains(&0) {
        true => Err(format!("a 1-minute spot candle of {name} has a price of 0")),
        false => Ok(bar),
    }
}

fn bar_of(day: &CandleDay) -> Option<Bar> {
    let origin = unix_second(day.place.date, BAR_ORIGIN);
    let minutes = day
        .reading
        .frames
        .iter()
        .enumerate()
        .filter_map(|(frame, minute)| Some((day.close_second(frame), minute.cells.first()?)))
        .filter(|(end, cell)| *end > origin && cell.exists());
    minutes.fold(None, |bar: Option<Bar>, (end, cell)| {
        let (open, high, low) = bar.map_or((cell.open, cell.high, cell.low), |bar| {
            (bar.open, bar.high.max(cell.high), bar.low.min(cell.low))
        });
        Some(Bar {
            end,
            open,
            high,
            low,
            close: cell.close,
            volume: None,
        })
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/daily.rs"]
mod tests;
