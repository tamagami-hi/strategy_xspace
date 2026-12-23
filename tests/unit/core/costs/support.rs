#[path = "seed_rows.rs"]
pub mod seed_rows;

use crate::costs::brokerage::Plan;
use crate::costs::charges::{Tables, Trade};
use crate::costs::freeze::{FreezeRow, Freezes};
use crate::exchange::Exchange;
use crate::results::fills::Side;
use crate::tables::{
    BrokeragePlanRow, ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind,
    LotSizeRow,
};
use std::sync::OnceLock;
use time::Date;
use time::macros::date;

pub const NANO: i128 = 1_000_000_000;

type Seed = (ChargeComponent, ChargeSide, ChargeBasis, i64, &'static str);

fn seeds(exchange: Exchange, kind: InstrumentKind) -> Vec<Seed> {
    use ChargeBasis::{Charges, PremiumTurnover, SettlementValue, Turnover};
    use ChargeComponent::{ExchangeTxn, Gst, Ipft, SebiFee, StampDuty, Stt, SttOnExercise};
    use ChargeSide::{Both, Buy, Sell};
    let option = kind == InstrumentKind::IndexOption;
    let basis = if option { PremiumTurnover } else { Turnover };
    let mut rows = vec![
        (
            Stt,
            Sell,
            basis,
            if option { 1_000_000 } else { 200_000 },
            "2024-10-01",
        ),
        (
            Stt,
            Sell,
            basis,
            if option { 1_500_000 } else { 500_000 },
            "2026-04-01",
        ),
        (SebiFee, Both, basis, 1_000, "2019-04-01"),
        (
            StampDuty,
            Buy,
            basis,
            if option { 30_000 } else { 20_000 },
            "2020-07-01",
        ),
        (Gst, Both, Charges, 180_000_000, "2024-10-01"),
    ];
    if option {
        rows.push((SttOnExercise, Buy, SettlementValue, 1_250_000, "2024-10-01"));
        rows.push((SttOnExercise, Buy, SettlementValue, 1_500_000, "2026-04-01"));
    }
    match (exchange, option) {
        (Exchange::Nse, true) => rows.extend([
            (ExchangeTxn, Both, basis, 350_300, "2024-10-01"),
            (Ipft, Both, basis, 5_000, "2024-10-01"),
            (ExchangeTxn, Both, basis, 355_299, "2026-03-01"),
            (Ipft, Both, basis, 1, "2026-03-01"),
        ]),
        (Exchange::Nse, false) => rows.extend([
            (ExchangeTxn, Both, basis, 17_300, "2024-10-01"),
            (Ipft, Both, basis, 1_000, "2024-10-01"),
            (ExchangeTxn, Both, basis, 18_299, "2026-03-01"),
            (Ipft, Both, basis, 1, "2026-03-01"),
        ]),
        (Exchange::Bse, true) => rows.push((ExchangeTxn, Both, basis, 325_000, "2024-10-01")),
        (Exchange::Bse, false) => rows.push((ExchangeTxn, Both, basis, 0, "2024-10-01")),
    }
    rows
}

pub fn day(text: &str) -> Date {
    Date::parse(
        text,
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .unwrap()
}

pub fn seeded_charges() -> &'static [ChargeRow] {
    static ROWS: OnceLock<Vec<ChargeRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut rows = Vec::new();
        for exchange in [Exchange::Nse, Exchange::Bse] {
            for kind in [InstrumentKind::IndexOption, InstrumentKind::IndexFuture] {
                for (component, side, basis, rate_ppb, from) in seeds(exchange, kind) {
                    let applies_to = (component == ChargeComponent::Gst).then(|| {
                        vec![
                            ChargeComponent::ExchangeTxn,
                            ChargeComponent::SebiFee,
                            ChargeComponent::Ipft,
                            ChargeComponent::Clearing,
                        ]
                    });
                    rows.push(ChargeRow {
                        id: rows.len() as i64 + 1,
                        exchange,
                        instrument_kind: kind,
                        component,
                        side,
                        basis,
                        rate_ppb,
                        applies_to,
                        effective_from: day(from),
                        verified: false,
                    });
                }
            }
        }
        rows
    })
}

pub fn plans() -> &'static [BrokeragePlanRow] {
    static ROWS: OnceLock<Vec<BrokeragePlanRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        vec![
            BrokeragePlanRow {
                id: 7,
                name: "flat 20".to_string(),
                instrument_kind: InstrumentKind::IndexOption,
                per_order_paise: Some(2_000),
                pct_ppb: None,
                cap_paise: None,
                effective_from: date!(2024 - 01 - 01),
                verified: true,
            },
            BrokeragePlanRow {
                id: 8,
                name: "flat 20".to_string(),
                instrument_kind: InstrumentKind::IndexFuture,
                per_order_paise: Some(2_000),
                pct_ppb: Some(300_000),
                cap_paise: None,
                effective_from: date!(2024 - 01 - 01),
                verified: true,
            },
        ]
    })
}

pub fn tables(plan: bool) -> Tables<'static> {
    Tables {
        charges: seeded_charges(),
        plan: plan.then(|| Plan {
            name: "flat 20",
            rows: plans(),
            freezes: Freezes::NONE,
        }),
    }
}

pub fn freezes() -> &'static [FreezeRow] {
    static ROWS: OnceLock<Vec<FreezeRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        vec![
            FreezeRow {
                id: 31,
                underlying: "NIFTY".to_string(),
                instrument_kind: InstrumentKind::IndexOption,
                freeze_qty: 1_800,
                effective_from: date!(2026 - 07 - 01),
                verified: false,
            },
            FreezeRow {
                id: 32,
                underlying: "NIFTY".to_string(),
                instrument_kind: InstrumentKind::IndexOption,
                freeze_qty: 3_510,
                effective_from: date!(2026 - 10 - 05),
                verified: true,
            },
        ]
    })
}

pub fn frozen(underlying: &'static str) -> Tables<'static> {
    Tables {
        charges: seeded_charges(),
        plan: Some(Plan {
            name: "flat 20",
            rows: plans(),
            freezes: Freezes {
                underlying,
                rows: freezes(),
            },
        }),
    }
}

pub fn trade(
    on: Date,
    exchange: Exchange,
    kind: InstrumentKind,
    side: Side,
    paise: i64,
    quantity: i64,
) -> Trade {
    Trade {
        date: on,
        exchange,
        kind,
        side,
        price_nano: i128::from(paise) * NANO,
        quantity,
    }
}

pub fn lots() -> Vec<LotSizeRow> {
    [
        ("NIFTY", 75, date!(2025 - 01 - 02)),
        ("NIFTY", 65, date!(2026 - 01 - 06)),
        ("SENSEX", 20, date!(2025 - 01 - 07)),
        ("SENSEX", 25, date!(2027 - 01 - 01)),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (underlying, lot_size, first_expiry))| LotSizeRow {
        id: index as i64 + 1,
        underlying: underlying.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size,
        first_expiry,
        verified: underlying == "NIFTY",
    })
    .collect()
}
