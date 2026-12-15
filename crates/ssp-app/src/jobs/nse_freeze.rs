use crate::jobs::lot_master::whole_lot;
use ssp_core::tables::InstrumentKind;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TRADE_QTY: &str = "MaxTradQty";
pub const BID_INTERVAL: &str = "BidIntrvl";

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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct NseTicks {
    pub paise: BTreeMap<FreezeKey, i64>,
    pub unknown: BTreeSet<FreezeKey>,
}

#[derive(Debug, Default)]
pub struct KindReading(BTreeMap<FreezeKey, BTreeSet<Option<i64>>>);

const MOST_ZEROS: usize = 9;

pub fn freeze_of(max_trade_qty: &str) -> Option<i64> {
    nse_whole(max_trade_qty)
        .filter(|quantity| *quantity >= 2)
        .map(|quantity| i64::from(quantity) - 1)
}

pub fn tick_of(bid_interval: &str) -> Option<i64> {
    nse_whole(bid_interval).map(i64::from)
}

fn nse_whole(text: &str) -> Option<i32> {
    match text.split_once(['E', 'e']) {
        None => whole_lot(text),
        Some((mantissa, exponent)) => scaled(mantissa, exponent.parse().ok()?),
    }
}

fn scaled(mantissa: &str, exponent: i32) -> Option<i32> {
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if whole.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let shift = i64::from(exponent) - i64::try_from(fraction.len()).ok()?;
    let kept = match usize::try_from(shift) {
        Ok(zeros) if zeros <= MOST_ZEROS => format!("{digits}{}", "0".repeat(zeros)),
        Ok(_) => return None,
        Err(_) => {
            let cut = digits.len().checked_sub(usize::try_from(-shift).ok()?)?;
            let (kept, dropped) = digits.split_at(cut);
            if dropped.bytes().any(|digit| digit != b'0') {
                return None;
            }
            kept.to_string()
        }
    };
    whole_lot(&kept)
}

impl KindReading {
    pub fn hold(&mut self, key: FreezeKey, value: Option<i64>) {
        self.0.entry(key).or_default().insert(value);
    }

    fn split(self) -> (BTreeMap<FreezeKey, i64>, BTreeSet<FreezeKey>) {
        let mut known = BTreeMap::new();
        let mut unknown = BTreeSet::new();
        for (key, found) in self.0 {
            match found.into_iter().collect::<Vec<_>>().as_slice() {
                [Some(value)] => {
                    known.insert(key, *value);
                }
                _ => {
                    unknown.insert(key);
                }
            }
        }
        (known, unknown)
    }

    pub fn freezes(self) -> NseFreezes {
        let (quantities, unknown) = self.split();
        NseFreezes {
            quantities,
            unknown,
        }
    }

    pub fn ticks(self) -> NseTicks {
        let (paise, unknown) = self.split();
        NseTicks { paise, unknown }
    }
}

pub fn keys_view(keys: &BTreeSet<FreezeKey>) -> Vec<serde_json::Value> {
    keys.iter()
        .map(|key| {
            serde_json::json!({
                "underlying": key.underlying,
                "instrument_kind": key.kind.name(),
            })
        })
        .collect()
}

impl NseFreezes {
    pub fn unknown_view(&self) -> Vec<serde_json::Value> {
        keys_view(&self.unknown)
    }
}
