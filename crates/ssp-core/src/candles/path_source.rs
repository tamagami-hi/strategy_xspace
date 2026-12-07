use crate::archive::layout::Underlying;
use crate::candles::calendar::Unclassified;
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::path::PathOrder;
use crate::candles::path_day::path_columns;
use crate::candles::read::{ChainDay, read_chain};
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathDayError {
    #[error("no candle chain file for {name} on {date}, which a run with legs reads")]
    NoChain { name: String, date: Date },
    #[error("{file} is refused: {error}")]
    Refused {
        file: String,
        error: CandleFileError,
    },
}

impl PathDayError {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSource {
    root: PathBuf,
    underlying: Underlying,
    exchange: Exchange,
    order: PathOrder,
}

impl PathSource {
    pub fn new(
        root: PathBuf,
        underlying: Underlying,
        order: PathOrder,
    ) -> Result<Self, Unclassified> {
        let name = underlying.name();
        let exchange = exchange_of(UnderlyingKind::Index, name).ok_or_else(|| Unclassified {
            name: name.to_string(),
        })?;
        Ok(Self {
            root,
            underlying,
            exchange,
            order,
        })
    }

    pub fn place(&self, date: Date) -> Place {
        Place {
            timeframe: Timeframe::MINUTE,
            segment: Segment::Chain,
            exchange: self.exchange,
            folder: Some(folder_name(self.underlying.name())),
            date,
        }
    }

    pub fn read(&self, date: Date) -> Result<ChainDay, PathDayError> {
        let place = self.place(date);
        let relative = place.relative();
        let listed = fs::metadata(self.root.join(&relative));
        if matches!(&listed, Err(error) if error.kind() == ErrorKind::NotFound) {
            return Err(PathDayError::NoChain {
                name: self.underlying.name().to_string(),
                date,
            });
        }
        read_chain(&self.root, &place).map_err(|error| PathDayError::Refused {
            file: relative.display().to_string(),
            error,
        })
    }
}

impl Opens for PathSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let day = self.read(date)?;
        let columns = path_columns(&day, self.underlying, self.order);
        Ok(SourceDays::new(date, Some(columns), Vec::new()))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path_source.rs"]
mod tests;
