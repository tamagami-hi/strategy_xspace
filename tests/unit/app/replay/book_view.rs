use super::*;
use crate::replay::book::{Contract, Order, Placed};
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::costs::lots::Lot;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::Side;
use time::macros::date;

const ORDERED: u64 = 1_788_000_300;

fn ordered() -> Order {
    Order {
        instrument: Instrument {
            expiry: date!(2026 - 09 - 01),
            contract: Contract::Option {
                side: ChainSide::Call,
                strike_paise: 2_450_000,
            },
        },
        key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-09-01:2450000:CE").unwrap(),
        side: Side::Buy,
        lots: 1,
        lot: Lot {
            size: 65,
            verified: false,
            row: 1,
        },
    }
}

fn filled_aged(age: u64) -> Value {
    let order = ordered();
    let placed = Placed {
        closed: Vec::new(),
        opened: Some(1),
    };
    let filled = Filled {
        order: &order,
        placed: &placed,
        second: ORDERED,
        price_paise: 10_170,
        price_ms: (ORDERED - age) * MILLIS,
    };
    fill_view(&filled, json!({}))
}

#[test]
fn a_fill_whose_price_is_more_than_five_seconds_old_carries_a_warning_and_still_fills() {
    let filled = filled_aged(6);
    assert_eq!(filled["price_age_seconds"], 6);
    assert_eq!(filled["opened_leg"], 1);
    let words = format!(
        "the price is 6 s old, from {}, more than 5 s before the order",
        clock(ORDERED - 6)
    );
    assert_eq!(filled["price_warning"], json!(words));
}

#[test]
fn a_fill_whose_price_is_five_seconds_old_or_newer_carries_no_warning() {
    for age in [0, 1, 5] {
        let filled = filled_aged(age);
        assert_eq!(filled["price_age_seconds"], age);
        assert_eq!(filled["price_warning"], Value::Null, "age {age}");
    }
}

#[test]
fn the_book_s_instrument_names_its_key_and_underlying() {
    let filled = filled_aged(0);
    let instrument = &filled["instrument"];
    assert_eq!(instrument["key"], "OPT:NFO:NIFTY:2026-09-01:2450000:CE");
    assert_eq!(instrument["underlying"], "NIFTY");
    assert_eq!(instrument["kind"], "CE");
    assert_eq!(instrument["expiry"], "2026-09-01");
    assert_eq!(instrument["strike_paise"], 2_450_000);
    let order = ordered();
    let refused = instrument_view(&order.instrument, "NIFTY", None);
    assert_eq!(refused["key"], Value::Null);
    assert_eq!(refused["underlying"], "NIFTY");
}
