use crate::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    pub size: i32,
    pub verified: bool,
    pub row: i64,
}

pub fn lot_size(
    rows: &[LotSizeRow],
    underlying: &str,
    kind: InstrumentKind,
    contract_expiry: Date,
) -> Option<Lot> {
    lot_size_in_force(rows, underlying, kind, contract_expiry).map(|row| Lot {
        size: row.lot_size,
        verified: row.verified,
        row: row.id,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/lots.rs"]
mod tests;
