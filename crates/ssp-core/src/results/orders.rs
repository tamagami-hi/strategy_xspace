use super::ResultsError;
use super::json::read_json;
use crate::costs::freeze::Slicing;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

pub const BROKERAGE_ORDERS_FILE: &str = "brokerage_orders.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerageOrders {
    pub fills: BTreeMap<u32, Slicing>,
}

impl BrokerageOrders {
    pub fn read(folder: &Path) -> Result<Option<Self>, ResultsError> {
        match read_json(&folder.join(BROKERAGE_ORDERS_FILE)) {
            Err(ResultsError::Io(error)) if error.kind() == ErrorKind::NotFound => Ok(None),
            read => read.map(Some),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/orders.rs"]
mod tests;
