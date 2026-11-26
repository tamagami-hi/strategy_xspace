use crate::replay::grid::MILLIS;
use crate::replay::series::{Refused, held_strike};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::greeks::frame_pricing;
use ssp_core::registry::table::Registry;
use ssp_core::tables::{RiskFreeRateRow, SessionRow};
use ssp_core::view::{Snapshot, View};
use std::sync::Arc;

const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IvOf {
    Atm,
    Option { side: Side, strike: i64 },
}

pub struct Pricing<'a> {
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
}

pub fn iv_asked(day: &DayColumns, of: &str, strike: Option<i64>) -> Option<Result<IvOf, Refused>> {
    let option = |side| held_strike(day, strike).map(|strike| IvOf::Option { side, strike });
    match of {
        "atm_iv" => Some(Ok(IvOf::Atm)),
        "ce_iv" => Some(option(Side::Call)),
        "pe_iv" => Some(option(Side::Put)),
        _ => None,
    }
}

fn iv_at(snapshot: &Snapshot<'_>, of: IvOf, pricing: &Pricing<'_>) -> Option<i64> {
    let priced = frame_pricing(snapshot, pricing.rates, pricing.sessions).ok()?;
    let iv = match of {
        IvOf::Atm => priced.atm_iv(snapshot)?,
        IvOf::Option { side, strike } => {
            let position = snapshot.strikes().binary_search(&strike).ok()?;
            priced.greeks(snapshot, side, position).ok()?.iv
        }
    };
    Some((iv * HUNDREDTHS_OF_A_PERCENT).round() as i64)
}

fn atm_strike(snapshot: &Snapshot<'_>) -> Option<i64> {
    snapshot.atm().map(|position| snapshot.strikes()[position])
}

pub fn iv_view(quotes: DayColumns, registry: &Registry, of: IvOf, pricing: &Pricing<'_>) -> Value {
    if quotes.is_empty() {
        return json!({ "from_ts": null, "after": [], "value": [] });
    }
    let quotes = Arc::new(quotes);
    let first = quotes.second(0);
    let after: Vec<u64> = (0..quotes.len())
        .map(|frame| quotes.second(frame) - first)
        .collect();
    let mut view = View::new(Arc::clone(&quotes), registry);
    view.advance(quotes.second(quotes.len() - 1));
    let snapshots: Vec<Snapshot<'_>> = view.captured().collect();
    let value: Vec<Option<i64>> = snapshots
        .iter()
        .map(|snapshot| iv_at(snapshot, of, pricing))
        .collect();
    let mut answer = json!({ "from_ts": first * MILLIS, "after": after, "value": value });
    if of == IvOf::Atm {
        let strikes: Vec<Option<i64>> = snapshots.iter().map(atm_strike).collect();
        answer["strike"] = json!(strikes);
    }
    answer
}
