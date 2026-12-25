use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::backtest::scaled_days::ScaledDays;
use crate::candles::iv::{CandleIv, IvForm};
use crate::candles::names::Timeframe;
use crate::candles::path_source::{PathDayError, chain_place};
use crate::candles::read::{ChainDay, read_chain};
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens, within_budget};
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::holding::{Contract, Holding};
use crate::exposure::minute_quotes::{QuotedMinutes, quoted_matrices};
use crate::results::daily::DataSource;
use crate::results::view::ViewDay;
use std::collections::BTreeSet;
use std::path::PathBuf;
use time::Date;

pub const NO_MINUTE_FILE: &str = "no_minute_file";
pub const MINUTE_DAY_NOT_OPENED: &str = "minute_day_not_opened";
pub const NOT_IN_CHAIN_FILE: &str = "not_in_chain_file";
pub const NO_IV_FORM: &str = "no_iv_form";
pub const NO_CANDLE_FOLDER: &str = "no_candle_folder";
const MILLIS: u64 = 1000;
const COLUMNS: [Column; 1] = [Column::Price(PriceField::Ltp)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MinuteBasis {
    pub folder: bool,
    pub iv: Option<IvForm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinuteDays {
    pub root: PathBuf,
    pub exchange: Exchange,
    pub underlying: Option<Underlying>,
    pub kind: UnderlyingKind,
    pub options: bool,
    pub quoted: Vec<QuotedMinutes>,
    pub iv: Option<IvForm>,
    pub dates: BTreeSet<Date>,
    pub share_scales: Vec<ScaledDays>,
}

impl MinuteDays {
    pub fn holds(&self, date: Date) -> bool {
        self.dates.contains(&date)
    }

    pub fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let chain = match self.options {
            true => Some(self.chain(date)?),
            false => None,
        };
        let traded = ScaledDays::traded_on(&self.share_scales, date);
        let matrices = quoted_matrices(&self.root, date, (&self.quoted, traded))?;
        let (columns, iv) = chain.unzip();
        let opened = SourceDays::new(date, columns, matrices);
        let opened = match iv.flatten() {
            Some(iv) => opened.with_candle_iv(iv),
            None => opened,
        };
        within_budget(opened.heap_bytes(), DAY_BUDGET_BYTES)?;
        Ok(opened)
    }

    fn chain(&self, date: Date) -> Result<(DayColumns, Option<CandleIv>), PathDayError> {
        let name = self
            .underlying
            .map(|underlying| underlying.name().to_string());
        let missing = || PathDayError::NoChain {
            name: name.clone().unwrap_or_default(),
            date,
        };
        let underlying = self.underlying.ok_or_else(missing)?;
        let place = chain_place(self.exchange, underlying, date);
        let relative = place.relative();
        if !self.root.join(&relative).is_file() {
            return Err(missing());
        }
        let day = read_chain(&self.root, &place).map_err(|error| PathDayError::Refused {
            file: relative.display().to_string(),
            error,
        })?;
        let day = match ScaledDays::traded_on(&self.share_scales, date) {
            Some(traded) => traded.chain(day),
            None => day,
        };
        let iv = (self.iv == Some(IvForm::Fyers)).then(|| CandleIv::of(&day));
        let columns = minute_columns(&day, underlying).of_underlying_kind(self.kind);
        Ok((columns, iv))
    }
}

pub fn minute_columns(day: &ChainDay, underlying: Underlying) -> DayColumns {
    let frames = &day.reading.frames;
    let identity = ChainIdentity {
        underlying,
        date: day.place.date,
        expiry_date: day.header.expiry_date,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: day.reading.refused_frames(),
    };
    let axis = frames
        .first()
        .map(|frame| frame.strikes.clone())
        .unwrap_or_default();
    let minute = Timeframe::MINUTE;
    let stamps = frames
        .iter()
        .map(|frame| (minute.close_second(frame.timestamp_ms) * MILLIS, 0));
    let mut assembly = DayAssembly::new(identity, &COLUMNS, stamps, &[&axis]);
    assembly.allocate();
    for (at, frame) in frames.iter().enumerate() {
        assembly.set_spot(at, frame.spot.close());
        assembly.set_vix(at, frame.vix.close());
        for (side, cells) in [(Side::Call, &frame.calls), (Side::Put, &frame.puts)] {
            for (position, cell) in cells.iter().enumerate() {
                assembly.set_price(at, side, PriceField::Ltp, position, cell.close());
            }
        }
    }
    assembly.finish()
}

pub struct Mixed<S> {
    pub seconds: S,
    pub minutes: Option<MinuteDays>,
}

impl<S: Opens<Day = SourceDays>> Opens for Mixed<S> {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        match &self.minutes {
            Some(minutes) if minutes.holds(date) => minutes.open(date),
            _ => self.seconds.open(date),
        }
    }
}

pub fn not_opened_reason(error: &ClockError) -> &'static str {
    match error {
        ClockError::Candles(
            PathDayError::NoChain { .. }
            | PathDayError::NoEquity { .. }
            | PathDayError::NoFutures { .. },
        ) => NO_MINUTE_FILE,
        _ => MINUTE_DAY_NOT_OPENED,
    }
}

pub fn minute_dates(days: &[ViewDay]) -> BTreeSet<Date> {
    days.iter()
        .filter(|viewed| viewed.day.data_source == Some(DataSource::Candles))
        .map(|viewed| viewed.day.date)
        .collect()
}

pub fn listed(chain: Option<&DayColumns>, held: &[&Holding]) -> bool {
    let axis = chain.filter(|chain| !chain.is_empty());
    held.iter().all(|holding| match (&holding.contract, axis) {
        (Contract::Option { strike, expiry, .. }, Some(chain)) => {
            chain.expiry_date() == *expiry && chain.strikes(0).contains(strike)
        }
        (Contract::Option { .. }, None) => true,
        (Contract::Quoted { .. }, _) => true,
    })
}
