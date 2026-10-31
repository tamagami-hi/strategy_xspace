use crate::archive::chain::header::{TAG_HEADER, date_field, field};
use crate::archive::error::FileError;
use crate::archive::layout::MatrixKind;
use crate::archive::wire::Wire;
use time::Date;

pub const SCHEMA_MATRIX: u32 = 1;
pub const MAX_FUTURES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixFuture {
    pub token: u64,
    pub expiry: Date,
    pub lot_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixRow {
    pub symbol: String,
    pub spot_token: u64,
    pub lot_size: Option<u32>,
    pub futures: Vec<MatrixFuture>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixHeader {
    pub trading_date: Date,
    pub tickvault_rate: f64,
    pub rows: Vec<MatrixRow>,
}

impl MatrixHeader {
    pub fn check_path(&self, date: Date) -> Result<(), FileError> {
        if self.trading_date != date {
            return Err(FileError::HeaderMismatch {
                field: "trading_date",
                found: self.trading_date.to_string(),
                expected: date.to_string(),
            });
        }
        Ok(())
    }
}

pub fn parse_header(kind: MatrixKind, payload: &[u8]) -> Result<MatrixHeader, FileError> {
    let mut wire = Wire::new(payload);
    if wire.u32() != Ok(TAG_HEADER) {
        return Err(FileError::NoHeader);
    }
    let schema_version = field(wire.u32(), "schema_version")?;
    if schema_version != SCHEMA_MATRIX {
        return Err(FileError::UnknownSchema(schema_version));
    }
    let trading_date = date_field(&mut wire, "trading_date")?;
    let tickvault_rate = field(wire.f64(), "risk_free_rate")?;
    let count = field(wire.u64(), "rows")?;
    let mut rows = Vec::new();
    for _ in 0..count {
        rows.push(parse_row(kind, &mut wire)?);
    }
    if wire.remaining() > 0 {
        return Err(FileError::BadHeader("trailing bytes"));
    }
    Ok(MatrixHeader {
        trading_date,
        tickvault_rate,
        rows,
    })
}

fn parse_row(kind: MatrixKind, wire: &mut Wire<'_>) -> Result<MatrixRow, FileError> {
    let (symbol, spot_token, lot_size) = match kind {
        MatrixKind::Stocks => {
            let symbol = field(wire.string(), "tradingsymbol")?;
            field(wire.string(), "name")?;
            let spot_token = field(wire.u64(), "spot_token")?;
            let lot_size = field(wire.u32(), "lot_size")?;
            (symbol, spot_token, Some(lot_size))
        }
        MatrixKind::IndexFno => {
            let symbol = field(wire.string(), "underlying")?;
            field(wire.string(), "spot_symbol")?;
            let spot_token = field(wire.u64(), "spot_token")?;
            (symbol, spot_token, None)
        }
    };
    let count = field(wire.u64(), "futures")?;
    if count > MAX_FUTURES as u64 {
        return Err(FileError::BadHeader("futures"));
    }
    let mut futures = Vec::new();
    for _ in 0..count {
        let token = field(wire.u64(), "future_token")?;
        let expiry = date_field(wire, "expiry")?;
        let lot_size = field(wire.u32(), "future_lot_size")?;
        futures.push(MatrixFuture {
            token,
            expiry,
            lot_size,
        });
    }
    Ok(MatrixRow {
        symbol: symbol.to_string(),
        spot_token,
        lot_size,
        futures,
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/header.rs"]
mod tests;
