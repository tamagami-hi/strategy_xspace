use super::units::E18;
use crate::tables::{BrokeragePlanRow, InstrumentKind, brokerage_in_force};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan<'a> {
    pub name: &'a str,
    pub rows: &'a [BrokeragePlanRow],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brokerage {
    None,
    Charged { e18: i128, row: i64, verified: bool },
    Unknown,
}

pub fn per_order(row: &BrokeragePlanRow, turnover_nano: i128) -> Option<i128> {
    let flat = row.per_order_paise.map(|paise| i128::from(paise) * E18);
    let share = match row.pct_ppb {
        None => None,
        Some(ppb) => Some(i128::from(ppb).checked_mul(turnover_nano)?),
    };
    let capped = match (share, row.cap_paise) {
        (Some(share), Some(cap)) => Some(share.min(i128::from(cap) * E18)),
        (share, _) => share,
    };
    match (flat, capped) {
        (Some(flat), None) => Some(flat),
        (None, Some(capped)) => Some(capped),
        (Some(flat), Some(capped)) => Some(flat.min(capped)),
        (None, None) => None,
    }
}

pub fn brokerage(
    plan: Option<Plan<'_>>,
    kind: InstrumentKind,
    date: Date,
    turnover_nano: i128,
) -> Brokerage {
    let Some(plan) = plan else {
        return Brokerage::None;
    };
    let Some(row) = brokerage_in_force(plan.rows, plan.name, kind, date) else {
        return Brokerage::Unknown;
    };
    match per_order(row, turnover_nano) {
        Some(e18) => Brokerage::Charged {
            e18,
            row: row.id,
            verified: row.verified,
        },
        None => Brokerage::Unknown,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/brokerage.rs"]
mod tests;
