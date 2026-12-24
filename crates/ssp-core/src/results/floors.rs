use super::ResultsError;
use super::fills::{Fill, Side};
use super::json::read_json;
use crate::costs::ticks::{NSE_FINE_TICK_PAISE, OPTION_TICK_PAISE, TickSource};
use crate::tables::InstrumentKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

pub const SALE_FLOORS_FILE: &str = "sale_floors.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillFloor {
    pub tick_paise: i64,
    pub source: TickSource,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleFloors {
    pub floors: BTreeMap<u32, FillFloor>,
}

impl SaleFloors {
    pub fn read(folder: &Path) -> Result<Self, ResultsError> {
        match read_json(&folder.join(SALE_FLOORS_FILE)) {
            Err(ResultsError::Io(error)) if error.kind() == ErrorKind::NotFound => {
                Ok(Self::default())
            }
            read => read,
        }
    }

    pub fn tick_of(&self, fill: &Fill, kind: InstrumentKind) -> Option<i64> {
        let recorded = self.floors.get(&fill.fill_id);
        match kind {
            InstrumentKind::IndexFuture | InstrumentKind::StockFuture => {
                recorded.map(|floor| floor.tick_paise)
            }
            InstrumentKind::IndexOption => {
                Some(recorded.map_or(OPTION_TICK_PAISE, |floor| floor.tick_paise))
            }
            InstrumentKind::StockOption => {
                Some(recorded.map_or(NSE_FINE_TICK_PAISE, |floor| floor.tick_paise))
            }
            InstrumentKind::Equity
            | InstrumentKind::EquityIntraday
            | InstrumentKind::EquityDelivery => None,
        }
    }

    pub fn floor(&self, fill: &Fill, kind: InstrumentKind) -> Option<i64> {
        let floored = fill.side == Side::Sell && kind.is_option();
        Some(
            self.tick_of(fill, kind)
                .filter(|_| floored)?
                .min(fill.fill_price),
        )
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/floors.rs"]
mod tests;
