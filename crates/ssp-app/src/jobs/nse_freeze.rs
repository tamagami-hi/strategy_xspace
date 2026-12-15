use crate::jobs::lot_master::whole_lot;
use ssp_core::tables::InstrumentKind;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TRADE_QTY: &str = "MaxTradQty";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FreezeKey {
    pub underlying: String,
    pub kind: InstrumentKind,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct NseFreezes {
    pub quantities: BTreeMap<FreezeKey, i64>,
    pub unknown: BTreeSet<FreezeKey>,
}

#[derive(Debug, Default)]
pub struct FreezeReading(BTreeMap<FreezeKey, BTreeSet<Option<i64>>>);

pub fn freeze_of(max_trade_qty: &str) -> Option<i64> {
    whole_lot(max_trade_qty)
        .filter(|quantity| *quantity >= 2)
        .map(|quantity| i64::from(quantity) - 1)
}

impl FreezeReading {
    pub fn hold(&mut self, key: FreezeKey, max_trade_qty: Option<&str>) {
        self.0
            .entry(key)
            .or_default()
            .insert(max_trade_qty.and_then(freeze_of));
    }

    pub fn read(self) -> NseFreezes {
        let mut freezes = NseFreezes::default();
        for (key, found) in self.0 {
            match found.into_iter().collect::<Vec<_>>().as_slice() {
                [Some(quantity)] => {
                    freezes.quantities.insert(key, *quantity);
                }
                _ => {
                    freezes.unknown.insert(key);
                }
            }
        }
        freezes
    }
}

impl NseFreezes {
    pub fn unknown_view(&self) -> Vec<serde_json::Value> {
        self.unknown
            .iter()
            .map(|key| {
                serde_json::json!({
                    "underlying": key.underlying,
                    "instrument_kind": key.kind.name(),
                })
            })
            .collect()
    }
}
