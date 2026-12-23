pub mod address;
pub mod candle_bars;
pub mod candle_chain;
pub mod candle_files;
pub mod candle_indices;
pub mod candle_keys;
pub mod candle_pages;
pub mod candle_years;
pub mod candles;
pub mod chain;
pub mod days;
pub mod field;
pub mod instruments;
pub mod page;
mod pages;
mod read_archive;
mod read_store;
pub mod series;
pub mod stock_spot;
pub mod time;

use crate::instrument::KeyError;
use crate::store::day_source::StoreAccess;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FeedError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    BadTime(String),
    #[error("{0}")]
    BadTimeframe(String),
    #[error("{0}")]
    UnknownField(String),
    #[error("{0}")]
    Key(#[from] KeyError),
    #[error("{0}")]
    UnknownSecurity(String),
    #[error("{0}")]
    NoData(String),
    #[error("{0}")]
    AxisUntrusted(String),
    #[error("{0}")]
    SpanTooLarge(String),
    #[error("{0}")]
    Unconfigured(String),
    #[error("{0}")]
    SourceRefused(String),
    #[error("{0}")]
    Internal(String),
}

impl FeedError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "bad_request",
            Self::BadTime(_) => "bad_time",
            Self::BadTimeframe(_) => "bad_timeframe",
            Self::UnknownField(_) => "unknown_field",
            Self::Key(error) => error.code(),
            Self::UnknownSecurity(_) => "unknown_security",
            Self::NoData(_) => "no_data",
            Self::AxisUntrusted(_) => "axis_untrusted",
            Self::SpanTooLarge(_) => "span_too_large",
            Self::Unconfigured(_) => "unconfigured",
            Self::SourceRefused(_) => "source_refused",
            Self::Internal(_) => "internal",
        }
    }

    pub fn status(&self) -> u16 {
        match self {
            Self::BadRequest(_)
            | Self::BadTime(_)
            | Self::BadTimeframe(_)
            | Self::UnknownField(_)
            | Self::Key(_) => 400,
            Self::UnknownSecurity(_) | Self::NoData(_) => 404,
            Self::AxisUntrusted(_) => 409,
            Self::SpanTooLarge(_) => 413,
            Self::Unconfigured(_) | Self::SourceRefused(_) => 422,
            Self::Internal(_) => 500,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Feed {
    pub archive: PathBuf,
    pub store: Option<StoreAccess>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/mod.rs"]
mod tests;
