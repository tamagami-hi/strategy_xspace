use super::freeze::{Freezes, Slicing};
use super::units::E18;
use crate::tables::{BrokeragePlanRow, InstrumentKind, Segment, brokerage_in_force};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan<'a> {
    pub name: &'a str,
    pub rows: &'a [BrokeragePlanRow],
    pub freezes: Freezes<'a>,
}

impl<'a> Plan<'a> {
    pub fn of(
        plan: Option<&'a (String, Vec<BrokeragePlanRow>)>,
        freezes: Freezes<'a>,
    ) -> Option<Self> {
        plan.map(|(name, rows)| Self {
            name,
            rows,
            freezes,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brokerage {
    None,
    Charged {
        e18: i128,
        row: i64,
        verified: bool,
        slicing: Option<Slicing>,
    },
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

fn sliced(
    row: &BrokeragePlanRow,
    slicing: &Slicing,
    price_nano: i128,
    quantity: i64,
) -> Option<i128> {
    slicing
        .slices(quantity)
        .into_iter()
        .filter(|(orders, _)| *orders > 0)
        .try_fold(0i128, |total, (orders, each)| {
            let turnover = price_nano.checked_mul(i128::from(each))?;
            let part = per_order(row, turnover)?.checked_mul(i128::from(orders))?;
            total.checked_add(part)
        })
}

pub fn brokerage(
    plan: Option<Plan<'_>>,
    kind: InstrumentKind,
    date: Date,
    price_nano: i128,
    quantity: i64,
) -> Brokerage {
    let Some(plan) = plan else {
        return Brokerage::None;
    };
    let Some(row) = brokerage_in_force(plan.rows, plan.name, kind, date) else {
        return Brokerage::Unknown;
    };
    let slicing = match kind.segment() {
        Segment::Fo => Some(plan.freezes.slicing(kind, date, quantity)),
        Segment::Cm => None,
    };
    let orders = slicing.unwrap_or(Slicing::UNKNOWN);
    match sliced(row, &orders, price_nano, quantity) {
        Some(e18) => Brokerage::Charged {
            e18,
            row: row.id,
            verified: row.verified,
            slicing,
        },
        None => Brokerage::Unknown,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/brokerage.rs"]
mod tests;
