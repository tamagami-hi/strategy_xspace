use super::brokerage::{Brokerage, Plan, brokerage};
use super::freeze::Slicing;
use super::units::{E18, NANO, ceil_div};
use crate::exchange::Exchange;
use crate::results::fills::{ChargeComponents, Side};
use crate::results::trades::OptionType;
use crate::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, in_force,
};
use time::Date;

pub const TRADE_COMPONENTS: [ChargeComponent; 7] = [
    ChargeComponent::Stt,
    ChargeComponent::SttOnExercise,
    ChargeComponent::ExchangeTxn,
    ChargeComponent::SebiFee,
    ChargeComponent::StampDuty,
    ChargeComponent::Ipft,
    ChargeComponent::Clearing,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    pub date: Date,
    pub exchange: Exchange,
    pub kind: InstrumentKind,
    pub side: Side,
    pub price_nano: i128,
    pub quantity: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settlement {
    pub date: Date,
    pub exchange: Exchange,
    pub kind: InstrumentKind,
    pub holder: Side,
    pub cash_paise: i64,
    pub quantity: i64,
    pub delivery: Option<Delivery>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    pub side: Side,
    pub price_paise: i64,
}

impl Delivery {
    pub fn of(
        kind: InstrumentKind,
        option_type: OptionType,
        holder: Side,
        spot_paise: i64,
        intrinsic_paise: i64,
    ) -> Option<Self> {
        if kind != InstrumentKind::StockOption || intrinsic_paise <= 0 {
            return None;
        }
        let side = match option_type {
            OptionType::Ce => holder,
            OptionType::Pe => holder.opposite(),
        };
        Some(Self {
            side,
            price_paise: spot_paise,
        })
    }

    pub fn of_future(kind: InstrumentKind, holder: Side, settlement_paise: i64) -> Option<Self> {
        (kind == InstrumentKind::StockFuture).then_some(Self {
            side: holder,
            price_paise: settlement_paise,
        })
    }
}

pub fn charge_settlement(tables: &Tables<'_>, settlement: &Settlement) -> Charged {
    let (side, price_paise) = match settlement.delivery {
        Some(delivery) => (delivery.side, delivery.price_paise),
        None => (settlement.holder, settlement.cash_paise),
    };
    let trade = Trade {
        date: settlement.date,
        exchange: settlement.exchange,
        kind: settlement.kind,
        side,
        price_nano: i128::from(price_paise) * NANO,
        quantity: settlement.quantity,
    };
    let exercised = settlement.kind == InstrumentKind::IndexOption
        && settlement.holder == Side::Buy
        && settlement.cash_paise > 0;
    let levied = |component: ChargeComponent| match (component, settlement.delivery) {
        (ChargeComponent::Stt, delivery) => delivery.is_some(),
        (ChargeComponent::SttOnExercise, _) => exercised,
        (_, Some(_)) => true,
        (_, None) => settlement.kind != InstrumentKind::StockOption,
    };
    let mut used = Vec::new();
    let mut unknown = Vec::new();
    let mut exact = [Some(0); 8];
    for (slot, component) in ChargeComponent::ALL.into_iter().enumerate() {
        if !levied(component) {
            continue;
        }
        exact[slot] = match levy(
            tables.charges,
            &trade,
            component,
            &[ChargeBasis::SettlementValue],
            &mut used,
        ) {
            Levy::NotLevied => Some(0),
            Levy::Row(row) if row.rate_ppb == 0 => Some(0),
            Levy::Row(row) => trade
                .turnover_nano()
                .and_then(|turnover| turnover.checked_mul(i128::from(row.rate_ppb))),
            Levy::Unknown => None,
        };
        if exact[slot].is_none() {
            unknown.push(component.name());
        }
    }
    let exact_e27 = exact
        .into_iter()
        .try_fold(0i128, |sum, part| sum.checked_add(part?.checked_mul(NANO)?));
    let [
        stt,
        stt_on_exercise,
        exchange_txn,
        sebi_fee,
        stamp_duty,
        ipft,
        clearing,
        gst,
    ] = exact.map(nano);
    Charged {
        components: ChargeComponents {
            stt,
            stt_on_exercise,
            exchange_txn,
            sebi_fee,
            stamp_duty,
            ipft,
            clearing,
            brokerage: Some(0),
            gst,
        },
        exact_e27,
        unknown,
        unverified: used.iter().any(|(_, verified)| !verified),
        rows: used.into_iter().map(|(row, _)| row).collect(),
        brokerage_row: None,
        brokerage_slicing: None,
    }
}

impl Trade {
    pub fn turnover_nano(&self) -> Option<i128> {
        self.price_nano.checked_mul(i128::from(self.quantity))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tables<'a> {
    pub charges: &'a [ChargeRow],
    pub plan: Option<Plan<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charged {
    pub components: ChargeComponents,
    pub exact_e27: Option<i128>,
    pub unknown: Vec<&'static str>,
    pub unverified: bool,
    pub rows: Vec<i64>,
    pub brokerage_row: Option<i64>,
    pub brokerage_slicing: Option<Slicing>,
}

impl Charged {
    pub fn brokerage_floor(&self) -> bool {
        self.brokerage_slicing
            .is_some_and(|slicing| slicing.is_floor())
    }
}

enum Levy<'a> {
    NotLevied,
    Row(&'a ChargeRow),
    Unknown,
}

fn levy<'a>(
    rows: &'a [ChargeRow],
    trade: &Trade,
    component: ChargeComponent,
    bases: &[ChargeBasis],
    used: &mut Vec<(i64, bool)>,
) -> Levy<'a> {
    let side = match trade.side {
        Side::Buy => ChargeSide::Buy,
        Side::Sell => ChargeSide::Sell,
    };
    let applies = |row: &ChargeRow| {
        row.exchange == trade.exchange
            && row.instrument_kind == trade.kind
            && row.component == component
            && (row.side == side || row.side == ChargeSide::Both)
            && bases.contains(&row.basis)
    };
    if !rows.iter().any(applies) {
        return Levy::NotLevied;
    }
    match in_force(rows, applies, |row| row.effective_from, trade.date) {
        Some(row) => {
            used.push((row.id, row.verified));
            Levy::Row(row)
        }
        None => Levy::Unknown,
    }
}

fn nano(e18: Option<i128>) -> Option<i128> {
    e18.map(|value| ceil_div(value, NANO))
}

pub fn charge(tables: &Tables<'_>, trade: &Trade) -> Charged {
    let mut used = Vec::new();
    let mut unknown = Vec::new();
    let turnover = trade.turnover_nano();
    let trade_bases = [ChargeBasis::PremiumTurnover, ChargeBasis::Turnover];
    let mut exact = [None; 7];
    for (slot, component) in TRADE_COMPONENTS.into_iter().enumerate() {
        exact[slot] = match levy(tables.charges, trade, component, &trade_bases, &mut used) {
            Levy::NotLevied => Some(0),
            Levy::Row(row) => {
                turnover.and_then(|turnover| i128::from(row.rate_ppb).checked_mul(turnover))
            }
            Levy::Unknown => None,
        };
        if exact[slot].is_none() {
            unknown.push(component.name());
        }
    }
    let mut brokerage_row = None;
    let mut brokerage_slicing = None;
    let mut brokerage_unverified = false;
    let charged = brokerage(
        tables.plan,
        trade.kind,
        trade.date,
        trade.price_nano,
        trade.quantity,
    );
    let brokerage_e18 = match charged {
        Brokerage::None => Some(0),
        Brokerage::Charged {
            e18,
            row,
            verified,
            slicing,
        } => {
            let freeze_unverified = slicing
                .and_then(|slicing| slicing.freeze)
                .is_some_and(|freeze| !freeze.verified);
            brokerage_row = Some(row);
            brokerage_slicing = slicing;
            brokerage_unverified = !verified || freeze_unverified;
            Some(e18)
        }
        Brokerage::Unknown => None,
    };
    if brokerage_e18.is_none() {
        unknown.push("brokerage");
    }
    let gst_e27 = gst(tables.charges, trade, &exact, brokerage_e18, &mut used);
    if gst_e27.is_none() {
        unknown.push(ChargeComponent::Gst.name());
    }
    let parts = exact.iter().copied().chain([brokerage_e18]);
    let exact_e27 = parts
        .map(|part| part.and_then(|e18| e18.checked_mul(NANO)))
        .chain([gst_e27])
        .try_fold(0i128, |total, part| total.checked_add(part?));
    let [
        stt,
        stt_on_exercise,
        exchange_txn,
        sebi_fee,
        stamp_duty,
        ipft,
        clearing,
    ] = exact.map(nano);
    Charged {
        components: ChargeComponents {
            stt,
            stt_on_exercise,
            exchange_txn,
            sebi_fee,
            stamp_duty,
            ipft,
            clearing,
            brokerage: nano(brokerage_e18),
            gst: gst_e27.map(|e27| ceil_div(e27, E18)),
        },
        exact_e27,
        unknown,
        unverified: brokerage_unverified || used.iter().any(|(_, verified)| !verified),
        rows: used.into_iter().map(|(row, _)| row).collect(),
        brokerage_row,
        brokerage_slicing,
    }
}

fn gst(
    rows: &[ChargeRow],
    trade: &Trade,
    exact: &[Option<i128>; 7],
    brokerage_e18: Option<i128>,
    used: &mut Vec<(i64, bool)>,
) -> Option<i128> {
    let row = match levy(
        rows,
        trade,
        ChargeComponent::Gst,
        &[ChargeBasis::Charges],
        used,
    ) {
        Levy::NotLevied => return Some(0),
        Levy::Row(row) => row,
        Levy::Unknown => return None,
    };
    let named = row.applies_to.as_deref().unwrap_or_default();
    let base = TRADE_COMPONENTS
        .iter()
        .zip(exact)
        .filter(|(component, _)| named.contains(component))
        .map(|(_, part)| *part)
        .chain([brokerage_e18])
        .try_fold(0i128, |total, part| total.checked_add(part?))?;
    i128::from(row.rate_ppb).checked_mul(base)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/charges.rs"]
mod tests;
