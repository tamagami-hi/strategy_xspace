use super::*;
use crate::replay::book::{Contract, Order};
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::costs::freeze::FreezeRow;
use ssp_core::costs::lots::Lot;
use ssp_core::instrument::InstrumentKey;
use ssp_core::tables::{ChargeBasis, ChargeComponent, ChargeSide};
use time::macros::date;

const DAY: Date = date!(2026 - 08 - 27);
const LOT: Lot = Lot {
    size: 65,
    verified: false,
    row: 1,
};

fn rate(
    component: ChargeComponent,
    side: ChargeSide,
    basis: ChargeBasis,
    rate_ppb: i64,
) -> ChargeRow {
    ChargeRow {
        id: rate_ppb,
        exchange: Exchange::Nse,
        instrument_kind: InstrumentKind::IndexOption,
        component,
        side,
        basis,
        rate_ppb,
        applies_to: (component == ChargeComponent::Gst).then(Vec::new),
        effective_from: date!(2024 - 01 - 01),
        verified: false,
    }
}

fn rows() -> Vec<ChargeRow> {
    vec![
        rate(
            ChargeComponent::Stt,
            ChargeSide::Sell,
            ChargeBasis::PremiumTurnover,
            1_000_000,
        ),
        rate(
            ChargeComponent::Gst,
            ChargeSide::Both,
            ChargeBasis::Charges,
            180_000_000,
        ),
    ]
}

fn flat(from: Date) -> BookPlan {
    BookPlan {
        id: 7,
        name: "Flat".to_string(),
        rows: vec![BrokeragePlanRow {
            id: 1,
            name: "Flat".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            per_order_paise: Some(2_000),
            pct_ppb: None,
            cap_paise: None,
            effective_from: from,
            verified: false,
        }],
    }
}

fn order(side: Side, lots: i64) -> Order {
    Order {
        instrument: Instrument {
            expiry: date!(2026 - 09 - 01),
            contract: Contract::Option {
                side: ChainSide::Call,
                strike_paise: 2_450_000,
            },
        },
        key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-09-01:2450000:CE").unwrap(),
        side,
        lots,
        lot: LOT,
    }
}

fn index_option(_: &Instrument) -> Option<InstrumentKind> {
    Some(InstrumentKind::IndexOption)
}

fn charged(book: &ManualBook, plan: Option<BookPlan>) -> BookCharges {
    charged_with(book, plan, Vec::new())
}

fn charged_with(book: &ManualBook, plan: Option<BookPlan>, freezes: Vec<FreezeRow>) -> BookCharges {
    let rows = rows();
    let market = ChargeMarket {
        date: DAY,
        underlying: "NIFTY",
        exchange: Some(Exchange::Nse),
        charges: &rows,
    };
    charges_of(book, &market, &Charging { plan, freezes }, index_option)
}

fn freeze(freeze_qty: i64) -> FreezeRow {
    FreezeRow {
        id: 3,
        underlying: "NIFTY".to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        freeze_qty,
        effective_from: date!(2026 - 01 - 01),
        verified: true,
    }
}

#[test]
fn an_order_above_the_freeze_pays_brokerage_for_each_slice() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    let sliced = charged_with(&book, Some(flat(date!(2026 - 01 - 01))), vec![freeze(50)]);
    assert_eq!(sliced.paise, Some(650 + 2 * (2_000 + 360)));
    assert!(!sliced.brokerage_floor);
}

#[test]
fn with_no_freeze_in_force_the_brokerage_is_a_floor() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    let plan = Some(flat(date!(2026 - 01 - 01)));
    let floored = charged_with(&book, plan.clone(), Vec::new());
    assert_eq!(floored.paise, Some(650 + 2_000 + 360));
    assert!(floored.brokerage_floor);
    let view = charges_view(
        &Charging {
            plan,
            freezes: Vec::new(),
        },
        &floored,
        Some(0),
    );
    assert_eq!(view["brokerage_at_least"], json!(true));
    assert!(!charged(&book, None).brokerage_floor);
}

#[test]
fn a_sale_and_its_buy_back_pay_stt_on_the_sale_and_a_plan_s_brokerage_and_gst_on_each() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    book.place(&order(Side::Buy, 1), 20, 8_000).unwrap();
    let sale = 650 + 2_000 + 360;
    let buy_back = 2_000 + 360;
    let with_plan = charged(&book, Some(flat(date!(2026 - 01 - 01))));
    assert_eq!(with_plan.paise, Some(sale + buy_back));
    assert!(with_plan.unknown.is_empty(), "{:?}", with_plan.unknown);
    let excl = charged(&book, None);
    assert_eq!(excl.paise, Some(650));
}

#[test]
fn one_order_that_closes_two_legs_pays_one_order_s_brokerage() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    book.place(&order(Side::Sell, 1), 11, 10_000).unwrap();
    book.place(&order(Side::Buy, 2), 20, 8_000).unwrap();
    let paise = charged(&book, Some(flat(date!(2026 - 01 - 01)))).paise;
    assert_eq!(paise, Some(2 * 650 + 3 * (2_000 + 360)));
}

#[test]
fn a_plan_with_no_row_in_force_leaves_the_charges_unknown_and_says_why() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    let late = charged(&book, Some(flat(date!(2026 - 09 - 01))));
    assert_eq!(late.paise, None);
    assert_eq!(
        late.unknown,
        vec![
            "brokerage: Flat has no row in force for index options on 2026-08-27".to_string(),
            "gst: unknown with the brokerage it is charged on".to_string(),
        ]
    );
}

#[test]
fn an_underlying_with_no_exchange_has_unknown_charges() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 1), 10, 10_000).unwrap();
    let rows = rows();
    let market = ChargeMarket {
        date: DAY,
        underlying: "NIFTY",
        exchange: None,
        charges: &rows,
    };
    let unknown = charges_of(&book, &market, &Charging::default(), index_option);
    assert_eq!(unknown.paise, None);
    assert_eq!(
        unknown.unknown,
        vec!["the underlying has no exchange classified".to_string()]
    );
}

#[test]
fn an_equity_order_is_one_order_and_its_brokerage_is_no_floor() {
    let mut book = ManualBook::default();
    book.place(&order(Side::Sell, 400), 10, 10_000).unwrap();
    let plan = BookPlan {
        rows: vec![BrokeragePlanRow {
            instrument_kind: InstrumentKind::EquityIntraday,
            ..flat(date!(2026 - 01 - 01)).rows[0].clone()
        }],
        ..flat(date!(2026 - 01 - 01))
    };
    let charging = Charging {
        plan: Some(plan),
        freezes: vec![freeze(50)],
    };
    let rows = rows();
    let market = ChargeMarket {
        date: DAY,
        underlying: "NIFTY",
        exchange: Some(Exchange::Nse),
        charges: &rows,
    };
    let equity = |_: &Instrument| Some(InstrumentKind::EquityIntraday);
    let charged = charges_of(&book, &market, &charging, equity);
    assert_eq!(charged.paise, Some(2_000));
    assert!(!charged.brokerage_floor);
    let view = charges_view(&charging, &charged, Some(0));
    assert_eq!(view["brokerage_at_least"], json!(false));
}
