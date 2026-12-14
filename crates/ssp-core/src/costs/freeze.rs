use crate::tables::{InstrumentKind, in_force};
use serde::{Deserialize, Serialize};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeRow {
    pub id: i64,
    pub underlying: String,
    pub instrument_kind: InstrumentKind,
    pub freeze_qty: i64,
    pub effective_from: Date,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freezes<'a> {
    pub underlying: &'a str,
    pub rows: &'a [FreezeRow],
}

impl<'a> Freezes<'a> {
    pub fn of(underlying: &'a str, rows: &'a [FreezeRow]) -> Self {
        Self { underlying, rows }
    }
}

impl Freezes<'_> {
    pub const NONE: Freezes<'static> = Freezes {
        underlying: "",
        rows: &[],
    };

    pub fn in_force(&self, kind: InstrumentKind, date: Date) -> Option<&FreezeRow> {
        in_force(
            self.rows,
            |row| row.underlying == self.underlying && row.instrument_kind == kind,
            |row| row.effective_from,
            date,
        )
    }

    pub fn slicing(&self, kind: InstrumentKind, date: Date, quantity: i64) -> Slicing {
        match self.in_force(kind, date) {
            Some(row) => Slicing::by(row, quantity),
            None => Slicing::UNKNOWN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freeze {
    pub qty: i64,
    pub row: i64,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slicing {
    pub orders: i64,
    pub freeze: Option<Freeze>,
}

impl Slicing {
    pub const UNKNOWN: Self = Self {
        orders: 1,
        freeze: None,
    };

    pub fn by(row: &FreezeRow, quantity: i64) -> Self {
        if row.freeze_qty <= 0 {
            return Self::UNKNOWN;
        }
        let freeze = Freeze {
            qty: row.freeze_qty,
            row: row.id,
            verified: row.verified,
        };
        let orders = match quantity > freeze.qty {
            true => {
                quantity.div_euclid(freeze.qty) + i64::from(quantity.rem_euclid(freeze.qty) != 0)
            }
            false => 1,
        };
        Self {
            orders,
            freeze: Some(freeze),
        }
    }

    pub fn is_floor(&self) -> bool {
        self.freeze.is_none()
    }

    pub fn slices(&self, quantity: i64) -> [(i64, i64); 2] {
        match self.freeze {
            Some(freeze) if quantity > freeze.qty => {
                let full = quantity.div_euclid(freeze.qty);
                let rest = quantity.rem_euclid(freeze.qty);
                [(full, freeze.qty), (i64::from(rest != 0), rest)]
            }
            _ => [(1, quantity), (0, 0)],
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/freeze.rs"]
mod tests;
