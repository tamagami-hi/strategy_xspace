use crate::archive::error::{FileError, FrameRefusal};
use crate::archive::layout::{Underlying, parse_date};
use crate::archive::wire::{Wire, WireError};
use time::macros::offset;
use time::{Date, OffsetDateTime, UtcOffset};

pub const TAG_HEADER: u32 = 0;
pub const TAG_DATA: u32 = 1;
pub const SCHEMA_HEADER_AXIS: u32 = 1;
pub const SCHEMA_FRAME_AXIS: u32 = 2;
pub const MAX_STRIKES_PER_FRAME: usize = 101;
pub const IST: UtcOffset = offset!(+5:30);

#[derive(Debug, Clone, PartialEq)]
pub struct ChainHeader {
    pub schema_version: u32,
    pub trading_date: Date,
    pub underlying: String,
    pub expiry_date: Date,
    pub tickvault_rate: f64,
    pub header_axis: Option<Vec<i64>>,
}

impl ChainHeader {
    pub fn check_path(&self, underlying: Underlying, date: Date) -> Result<(), FileError> {
        if self.trading_date != date {
            return Err(FileError::HeaderMismatch {
                field: "trading_date",
                found: self.trading_date.to_string(),
                expected: date.to_string(),
            });
        }
        if self.underlying != underlying.name() {
            return Err(FileError::HeaderMismatch {
                field: "underlying",
                found: self.underlying.clone(),
                expected: underlying.name().to_string(),
            });
        }
        Ok(())
    }
}

pub fn schema_version(payload: &[u8]) -> Option<u32> {
    let mut wire = Wire::new(payload);
    (wire.u32().ok()? == TAG_HEADER)
        .then(|| wire.u32().ok())
        .flatten()
}

pub fn parse_header(payload: &[u8]) -> Result<ChainHeader, FileError> {
    let mut wire = Wire::new(payload);
    if wire.u32() != Ok(TAG_HEADER) {
        return Err(FileError::NoHeader);
    }
    let schema_version = field(wire.u32(), "schema_version")?;
    if schema_version != SCHEMA_HEADER_AXIS && schema_version != SCHEMA_FRAME_AXIS {
        return Err(FileError::UnknownSchema(schema_version));
    }
    let trading_date = date_field(&mut wire, "trading_date")?;
    let underlying = field(wire.string(), "underlying")?.to_string();
    let expiry_date = date_field(&mut wire, "expiry_date")?;
    let tickvault_rate = field(wire.f64(), "risk_free_rate")?;
    let header_axis = match schema_version {
        SCHEMA_HEADER_AXIS => {
            let strikes = field(wire.vector(), "strikes")?;
            let axis: Vec<i64> = (0..strikes.len()).map(|i| strikes.i64(i)).collect();
            check_axis(axis.len(), |i| axis[i]).map_err(FileError::BadHeaderAxis)?;
            Some(axis)
        }
        _ => None,
    };
    if wire.remaining() > 0 {
        return Err(FileError::BadHeader("trailing bytes"));
    }
    Ok(ChainHeader {
        schema_version,
        trading_date,
        underlying,
        expiry_date,
        tickvault_rate,
        header_axis,
    })
}

pub fn check_axis(width: usize, strike: impl Fn(usize) -> i64) -> Result<(), FrameRefusal> {
    if width == 0 {
        return Err(FrameRefusal::AxisEmpty);
    }
    if width > MAX_STRIKES_PER_FRAME {
        return Err(FrameRefusal::AxisTooWide);
    }
    if strike(0) <= 0 {
        return Err(FrameRefusal::AxisNotPositive);
    }
    if (1..width).any(|i| strike(i - 1) >= strike(i)) {
        return Err(FrameRefusal::AxisNotAscending);
    }
    Ok(())
}

pub fn ist_date(timestamp_ms: u64) -> Option<Date> {
    let nanos = i128::from(timestamp_ms) * 1_000_000;
    let moment = OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()?;
    Some(moment.to_offset(IST).date())
}

pub(crate) fn field<T>(value: Result<T, WireError>, name: &'static str) -> Result<T, FileError> {
    value.map_err(|_| FileError::BadHeader(name))
}

pub(crate) fn date_field(wire: &mut Wire<'_>, name: &'static str) -> Result<Date, FileError> {
    let text = field(wire.string(), name)?;
    parse_date(text).ok_or(FileError::BadHeader(name))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/header.rs"]
mod tests;
