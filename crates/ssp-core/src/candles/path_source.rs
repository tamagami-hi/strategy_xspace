use crate::archive::layout::Underlying;
use crate::archive::matrix::day::MatrixDay;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::candles::built::built_bars;
use crate::candles::calendar::Unclassified;
use crate::candles::cells::CandleCells;
use crate::candles::delta::CandleDelta;
use crate::candles::error::CandleFileError;
use crate::candles::iv::{CandleIv, EntryIvForm, IvForm};
use crate::candles::minutes::CandleMinutes;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::path::PathOrder;
use crate::candles::path_day::{FrameGrid, off_grid, walked_columns};
use crate::candles::read::{ChainDay, read_chain};
use crate::candles::replay_day::{ReadChain, equity_symbol};
use crate::candles::share_scale::ShareScale;
use crate::candles::stock_vix::CandleVix;
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens, unix_second, within_budget};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::splits::Unscaled;
use crate::tables::{InstrumentKind, SessionRow, session_for};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathDayError {
    #[error("no candle chain file for {name} on {date}, which a run with legs reads")]
    NoChain { name: String, date: Date },
    #[error(
        "no {symbol} candle in the EQUITY file of {date}, which a run with an equity leg reads"
    )]
    NoEquity { symbol: String, date: Date },
    #[error("no candle futures file for {name} on {date}, which a run with a future leg reads")]
    NoFutures { name: String, date: Date },
    #[error("{file} is refused: {error}")]
    Refused {
        file: String,
        error: CandleFileError,
    },
    #[error("{file} holds a candle that does not start on the {minutes}-minute grid from 09:15")]
    OffGrid { file: String, minutes: u32 },
    #[error(transparent)]
    TwoScales(Unscaled),
}

impl PathDayError {
    pub fn is_two_scales(&self) -> bool {
        matches!(self, Self::TwoScales(_))
    }

    pub fn is_failure(&self) -> bool {
        matches!(
            self,
            Self::Refused {
                error: CandleFileError::Read(_),
                ..
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walked {
    pub iv: Option<IvForm>,
    pub entry_iv: Option<EntryIvForm>,
    pub grid: FrameGrid,
    pub path: PathOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSource {
    root: PathBuf,
    underlying: Underlying,
    exchange: Exchange,
    kind: UnderlyingKind,
    order: PathOrder,
    timeframe: Timeframe,
    iv: Option<IvForm>,
    entry_iv: Option<EntryIvForm>,
    delta: bool,
    minutes: bool,
    vix: bool,
    day_budget_bytes: usize,
    sessions: Arc<[SessionRow]>,
    share: Option<ShareScale>,
}

impl PathSource {
    pub fn new(
        root: PathBuf,
        underlying: Underlying,
        order: PathOrder,
    ) -> Result<Self, Unclassified> {
        Self::of_kind(root, (underlying, UnderlyingKind::Index), order)
    }

    pub fn of_stock(
        root: PathBuf,
        underlying: Underlying,
        order: PathOrder,
    ) -> Result<Self, Unclassified> {
        Self::of_kind(root, (underlying, UnderlyingKind::Stock), order)
    }

    fn of_kind(
        root: PathBuf,
        (underlying, kind): (Underlying, UnderlyingKind),
        order: PathOrder,
    ) -> Result<Self, Unclassified> {
        let name = underlying.name();
        let exchange = exchange_of(kind, name).ok_or_else(|| Unclassified {
            name: name.to_string(),
        })?;
        Ok(Self {
            root,
            underlying,
            exchange,
            kind,
            order,
            timeframe: Timeframe::MINUTE,
            iv: None,
            entry_iv: None,
            delta: false,
            minutes: false,
            vix: false,
            day_budget_bytes: DAY_BUDGET_BYTES,
            sessions: Arc::from([]),
            share: None,
        })
    }

    pub fn with_iv(self, iv: Option<IvForm>) -> Self {
        Self { iv, ..self }
    }

    pub fn with_entry_iv(self, entry_iv: Option<EntryIvForm>) -> Self {
        Self { entry_iv, ..self }
    }

    pub fn with_delta(self, delta: bool) -> Self {
        Self { delta, ..self }
    }

    pub fn with_minutes(self, minutes: bool) -> Self {
        Self { minutes, ..self }
    }

    pub fn with_vix(self, vix: bool) -> Self {
        Self { vix, ..self }
    }

    pub fn with_budget(self, day_budget_bytes: usize) -> Self {
        Self {
            day_budget_bytes,
            ..self
        }
    }

    pub fn with_sessions(self, sessions: Arc<[SessionRow]>) -> Self {
        Self { sessions, ..self }
    }

    pub fn with_share(self, share: Option<ShareScale>) -> Self {
        Self { share, ..self }
    }

    pub fn day_budget_bytes(&self) -> usize {
        self.day_budget_bytes
    }

    pub fn at(self, timeframe: Timeframe) -> Self {
        Self { timeframe, ..self }
    }

    pub fn timeframe(&self) -> Timeframe {
        self.timeframe
    }

    pub fn grid(&self) -> FrameGrid {
        FrameGrid::of(self.timeframe)
    }

    pub fn grid_of(&self, day: &ChainDay) -> FrameGrid {
        self.grid().closing_at(self.close_of(day))
    }

    fn close_of(&self, day: &ChainDay) -> Option<u64> {
        let (date, kind) = (day.place.date, InstrumentKind::option_on(self.kind));
        let row = session_for(&self.sessions, self.exchange, kind, date)?;
        let close = row.close_for(kind, Some(day.header.expiry_date), date);
        Some(unix_second(date, close))
    }

    pub fn underlying(&self) -> Underlying {
        self.underlying
    }

    pub fn order(&self) -> PathOrder {
        self.order
    }

    pub fn iv(&self) -> Option<IvForm> {
        self.iv
    }

    pub fn walk(&self, day: &ChainDay) -> SourceDays {
        self.walk_beside(day, Vec::new())
    }

    pub fn walk_beside(&self, day: &ChainDay, matrices: Vec<MatrixDay>) -> SourceDays {
        let grid = self.grid_of(day);
        let columns = walked_columns(day, self.underlying, self.order, grid);
        let columns = columns.of_underlying_kind(self.kind);
        let walked = SourceDays::new(day.place.date, Some(columns), matrices);
        let walked = match &day.built {
            Some(built) => walked.with_built(built.clone()),
            None => walked,
        };
        let reads_fyers =
            self.iv == Some(IvForm::Fyers) || self.entry_iv == Some(EntryIvForm::Fyers);
        let walked = match reads_fyers {
            true => walked.with_candle_iv(CandleIv::of(day)),
            false => walked,
        };
        let walked = match self.delta {
            true => walked.with_candle_delta(CandleDelta::of(day, grid)),
            false => walked,
        };
        let walked = match self.minutes {
            true => walked.with_candle_minutes(CandleMinutes::of(day)),
            false => walked,
        };
        walked.with_walked(Walked {
            iv: self.iv,
            entry_iv: self.entry_iv,
            grid,
            path: self.order,
        })
    }

    pub fn place(&self, date: Date) -> Place {
        chain_place_at(self.timeframe, self.exchange, self.underlying, date)
    }

    pub fn read(&self, date: Date) -> Result<ChainDay, PathDayError> {
        if self.timeframe == Timeframe::MINUTE {
            return self.read_at(Timeframe::MINUTE, date);
        }
        match self.read_at(Timeframe::MINUTE, date) {
            Ok(minutes) => {
                let close = self.close_of(&minutes);
                Ok(built_bars(&minutes, self.timeframe, close))
            }
            Err(PathDayError::NoChain { .. }) => self.read_at(self.timeframe, date),
            Err(error) => Err(error),
        }
    }

    pub fn read_shared(&self, date: Date, read: ReadChain) -> Result<ChainDay, PathDayError> {
        let place = chain_place_at(Timeframe::MINUTE, self.exchange, self.underlying, date);
        if read.place != place {
            return self.read(date);
        }
        let minutes = self.checked(
            read.day,
            place.relative().display().to_string(),
            Timeframe::MINUTE,
        )?;
        match self.timeframe == Timeframe::MINUTE {
            true => Ok(minutes),
            false => {
                let close = self.close_of(&minutes);
                Ok(built_bars(&minutes, self.timeframe, close))
            }
        }
    }

    fn checked(
        &self,
        day: ChainDay,
        file: String,
        timeframe: Timeframe,
    ) -> Result<ChainDay, PathDayError> {
        self.spot_named(&day)
            .map_err(|error| PathDayError::Refused {
                file: file.clone(),
                error,
            })?;
        if off_grid(&day) {
            let minutes = timeframe.minutes();
            return Err(PathDayError::OffGrid { file, minutes });
        }
        Ok(day)
    }

    fn read_at(&self, timeframe: Timeframe, date: Date) -> Result<ChainDay, PathDayError> {
        let place = chain_place_at(timeframe, self.exchange, self.underlying, date);
        let relative = place.relative();
        let listed = fs::metadata(self.root.join(&relative));
        if matches!(&listed, Err(error) if error.kind() == ErrorKind::NotFound) {
            return Err(PathDayError::NoChain {
                name: self.underlying.name().to_string(),
                date,
            });
        }
        let file = relative.display().to_string();
        let refused = |error| PathDayError::Refused {
            file: file.clone(),
            error,
        };
        let day = read_chain(&self.root, &place).map_err(refused)?;
        self.scaled(self.checked(day, file, timeframe)?)
    }

    fn scaled(&self, day: ChainDay) -> Result<ChainDay, PathDayError> {
        let Some(share) = &self.share else {
            return Ok(day);
        };
        let frames = day.reading.frames.iter();
        let opens = frames.filter_map(|frame| Some((frame.timestamp_ms, frame.spot.open()?)));
        let Some(scale) = share.on(day.place.date, opens)? else {
            return Ok(day);
        };
        Ok(ChainDay {
            scale: Some(scale),
            ..scale.traded.chain(day)
        })
    }
}

impl PathSource {
    fn spot_named(&self, day: &ChainDay) -> Result<(), CandleFileError> {
        let expected = equity_symbol(self.exchange, self.underlying.name());
        match self.kind != UnderlyingKind::Stock || day.header.spot_symbol == expected {
            true => Ok(()),
            false => Err(CandleFileError::NotATradingsymbol {
                found: day.header.spot_symbol.clone(),
                expected,
            }),
        }
    }
}

pub fn chain_place(exchange: Exchange, underlying: Underlying, date: Date) -> Place {
    chain_place_at(Timeframe::MINUTE, exchange, underlying, date)
}

pub fn chain_place_at(
    timeframe: Timeframe,
    exchange: Exchange,
    underlying: Underlying,
    date: Date,
) -> Place {
    Place {
        timeframe,
        segment: Segment::Chain,
        exchange,
        folder: Some(folder_name(underlying.name())),
        date,
    }
}

impl Opens for PathSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let day = self.read(date)?;
        self.opened(date, day)
    }
}

impl PathSource {
    pub fn opened(&self, date: Date, day: ChainDay) -> Result<SourceDays, ClockError> {
        let walked = self.walk(&day);
        let walked = match self.vix {
            true => {
                let read = (self.timeframe, self.close_of(&day));
                let vix = CandleVix::read(&self.root, date, read, self.order)?;
                walked.with_candle_vix(vix.unwrap_or_default())
            }
            false => walked,
        };
        within_budget(walked.heap_bytes(), self.day_budget_bytes)?;
        Ok(walked.with_candle_cells(CandleCells::Chain(day)))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path_source.rs"]
mod tests;
