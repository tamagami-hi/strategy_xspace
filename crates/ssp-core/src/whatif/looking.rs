use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::error::CandleFileError;
use crate::candles::replay_day::CandleReplayDay;
use crate::tables::SessionRow;
use crate::whatif::answered::Answered;
use crate::whatif::days::{Index, LOCKED_TO, Lock, TradingDays};
use crate::whatif::judge::NoDay;
use crate::whatif::known::Evening;
use crate::whatif::lock::{OpenedDay, Permit, spot_of, vix_of};
use crate::whatif::openings::Opened;
use crate::whatif::recorded::Recorded;
use crate::whatif::spot::{Hours, Minutes};
use crate::whatif::walk::Walk;
use std::path::Path;
use time::Date;
use time::macros::date;

const TO_LOOK_AT: [Date; 2] = [date!(2026 - 10 - 27), date!(2026 - 12 - 22)];
const EVENING_BEFORE_OCTOBER_S_DAY: Date = date!(2026 - 10 - 26);
const INDEX_AND_VIX_FROM: Date = date!(2026 - 12 - 18);
const INDEX_AND_VIX_TO: Date = date!(2026 - 12 - 24);
const WEEK: usize = 5;
const TRADED: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToLookAt {
    index: Index,
    date: Date,
}

#[derive(Debug, Clone, Copy)]
pub enum Asks<'a> {
    ToLook,
    ToJudge,
    ToStart(&'a Answered),
    ToStartLater(LaterDay),
    Opened(&'a Opened),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaterDay {
    index: Index,
    date: Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexLent {
    index: Index,
    date: Date,
}

impl ToLookAt {
    pub fn day(index: Index, date: Date) -> Option<Self> {
        let may = Self::is_named(index, date) || Lock::on(index, date).is_none();
        may.then_some(Self { index, date })
    }

    pub fn is_named(index: Index, date: Date) -> bool {
        index == Index::Nifty && TO_LOOK_AT.contains(&date)
    }

    pub fn opened(day: &OpenedDay<'_>) -> Self {
        Self {
            index: day.index(),
            date: day.date(),
        }
    }

    pub fn date(self) -> Date {
        self.date
    }

    fn underlying(self) -> Result<Underlying, String> {
        Underlying::from_name(self.index.name()).ok_or("no_such_index".to_string())
    }

    pub fn by_the_minute(self, candles: &Path) -> Result<CandleReplayDay, String> {
        let day = CandleReplayDay::open_index(candles, self.underlying()?, self.date, &TRADED[..1]);
        day.map_err(|error| error.to_string())
    }

    pub fn by_the_second(self, archive: &Path) -> Result<DayColumns, String> {
        let day = DayColumns::open(archive, self.underlying()?, self.date, &TRADED);
        day.map_err(|error| error.to_string())
    }
}

impl LaterDay {
    pub fn of(index: Index, date: Date) -> Option<Self> {
        let is_later = index == Index::Nifty && date > LOCKED_TO;
        is_later.then_some(Self { index, date })
    }
}

fn opens(opened: &Opened, index: Index, date: Date) -> bool {
    let question = opened.question();
    question.index() == index && question.covers(date)
}

impl Asks<'_> {
    pub fn may_start(self, index: Index, date: Date) -> bool {
        match self {
            Self::ToLook => ToLookAt::day(index, date).is_some(),
            Self::ToJudge => Lock::on(index, date).is_none(),
            Self::ToStart(answered) => answered.may_start(index, date),
            Self::ToStartLater(day) => (day.index, day.date) == (index, date),
            Self::Opened(opened) => opens(opened, index, date),
        }
    }
}

impl IndexLent {
    pub fn of(index: Index, date: Date, asks: Asks<'_>) -> Option<Self> {
        let last_week = (INDEX_AND_VIX_FROM..=INDEX_AND_VIX_TO).contains(&date);
        let lent = match asks {
            Asks::ToLook => {
                index == Index::Nifty && (last_week || date == EVENING_BEFORE_OCTOBER_S_DAY)
            }
            Asks::ToStartLater(_) => index == Index::Nifty && last_week,
            Asks::ToJudge => false,
            Asks::ToStart(answered) => answered.may_start(index, date),
            Asks::Opened(opened) => opens(opened, index, date),
        };
        let may = lent || Lock::on(index, date).is_none();
        may.then_some(Self { index, date })
    }

    pub fn index(self) -> Index {
        self.index
    }

    pub fn date(self) -> Date {
        self.date
    }

    fn read(self, root: &Path) -> Result<[Minutes; 2], String> {
        let named = |what: &str, error: CandleFileError| {
            format!("{} of {}: {}", what, self.date, error.kind())
        };
        let spot = spot_of(root, &self).map_err(|error| named("the index", error))?;
        let vix = vix_of(root, &self).map_err(|error| named("India VIX", error))?;
        Ok([&spot, &vix].map(Minutes::of_candles))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Folders<'a> {
    pub candles: &'a Path,
    pub recorder: Option<&'a Path>,
    pub asks: Asks<'a>,
}

impl<'a> Folders<'a> {
    pub fn of_candles(candles: &'a Path, asks: Asks<'a>) -> Self {
        Self {
            candles,
            recorder: None,
            asks,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaysBefore {
    pub evening: Evening,
    pub week: Vec<Walk>,
    pub recorded: Option<Recorded>,
}

fn evening_of(hours: Hours, date: Date, [index, vix]: &[Minutes; 2]) -> Option<Evening> {
    let index = hours.last_index(date, index)?;
    let (_, vix) = hours.last_word(vix)?;
    Some(Evening { index, vix })
}

pub fn days_before(
    folders: Folders<'_>,
    (index, date): (Index, Date),
    trading: &TradingDays,
    sessions: &[SessionRow],
) -> Result<DaysBefore, String> {
    let last = trading.before(date);
    let last = last.ok_or_else(|| format!("the trading day before {date} is not known"))?;
    let earlier = trading.dates().iter().rev();
    let earlier = earlier.skip_while(|held| **held >= date).take(WEEK);
    let mut dates: Vec<Date> = earlier.copied().collect();
    dates.reverse();
    let (mut week, mut evening, mut recorded) = (Vec::new(), None, None);
    let mut nor = String::new();
    for held in dates {
        let hours = Hours::of(sessions, index, held);
        let hours = hours.ok_or_else(|| format!("{}: {held}", NoDay::NoSession.name()))?;
        let lent = IndexLent::of(index, held, folders.asks);
        let read = lent
            .ok_or_else(|| format!("{held} is shut"))
            .and_then(|lent| lent.read(folders.candles));
        let is_whole = |read: &[Minutes; 2]| evening_of(hours, held, read).is_some();
        let recorder = folders.recorder.filter(|_| held == last);
        if let Some((archive, lent)) = recorder.zip(lent)
            && !read.as_ref().is_ok_and(is_whole)
        {
            match Recorded::read(archive, lent, hours) {
                Ok(day) => recorded = Some(day),
                Err(why) => nor = format!("; {why}"),
            }
        }
        let read = recorded
            .as_ref()
            .map(|day| day.minutes.clone())
            .map_or(read, Ok);
        let minutes = match read {
            Ok(read) => read,
            Err(why) if held == last => return Err(why + &nor),
            Err(_) => {
                evening = None;
                continue;
            }
        };
        let told: Option<Evening> = evening;
        let until = (held, hours.open, hours.close);
        week.push(Walk::along(
            until,
            minutes.each_ref(),
            told.map(|told| told.vix),
        ));
        evening = evening_of(hours, held, &minutes);
    }
    let evening = evening.ok_or_else(|| format!("the evening of {last} is not whole{nor}"))?;
    Ok(DaysBefore {
        evening,
        week,
        recorded,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/looking.rs"]
mod tests;
