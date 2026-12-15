use super::*;
use crate::replay::futures::NoFutures;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 24);

fn lot_row(id: i64, underlying: &str, kind: InstrumentKind, lot_size: i32) -> LotSizeRow {
    LotSizeRow {
        id,
        underlying: underlying.to_string(),
        instrument_kind: kind,
        lot_size,
        first_expiry: date!(2026 - 10 - 01),
        verified: false,
    }
}

fn rows_of(underlying: &str, kind: UnderlyingKind) -> ManualRows {
    ManualRows {
        underlying: underlying.to_string(),
        kind,
        date: DAY,
        exchange: Some(Exchange::Nse),
        sessions: Vec::new(),
        holidays: Vec::new(),
        lot_sizes: vec![
            lot_row(1, "M&M", InstrumentKind::StockOption, 200),
            lot_row(2, "NIFTY", InstrumentKind::IndexOption, 65),
            lot_row(3, "SENSEX50", InstrumentKind::IndexOption, 20),
        ],
        rates: Vec::new(),
        charges: Vec::new(),
        futures: Futures::Missing(NoFutures::NoFile {
            folder: "STOCKS",
            date: DAY,
        }),
        pricing: OptionPricing::NoChain,
    }
}

fn call() -> Instrument {
    Instrument {
        expiry: EXPIRY,
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise: 360_000,
        },
    }
}

#[test]
fn an_option_s_lot_is_its_underlying_s_kind_as_the_replay_knows_it_not_as_its_name_reads() {
    let registry = Registry::default();
    for (underlying, kind, size) in [
        ("M&M", UnderlyingKind::Stock, 200),
        ("NIFTY", UnderlyingKind::Index, 65),
        ("SENSEX50", UnderlyingKind::Index, 20),
    ] {
        let manual = Manual::new(rows_of(underlying, kind), &registry);
        let lot = manual.lot_of(&call(), 1);
        assert_eq!(lot.map(|lot| lot.size), Ok(size), "{underlying}");
    }
}

fn put() -> Instrument {
    Instrument {
        expiry: EXPIRY,
        contract: Contract::Option {
            side: ChainSide::Put,
            strike_paise: 340_000,
        },
    }
}

fn sold(instrument: Instrument) -> crate::replay::book::Order {
    crate::replay::book::Order {
        instrument,
        security_id: None,
        side: Side::Sell,
        lots: 1,
        lot: Lot {
            size: 65,
            verified: false,
            row: 2,
        },
    }
}

#[test]
fn a_strike_entered_after_the_second_is_neither_held_nor_priced_for_the_chain_at_it() {
    let registry = Registry::default();
    let mut manual = Manual::new(rows_of("NIFTY", UnderlyingKind::Index), &registry);
    manual.book.place(&sold(call()), 10, 10_000).unwrap();
    manual.book.place(&sold(put()), 20, 9_000).unwrap();
    let held = manual.held_legs(15, 15);
    let ids: Vec<u16> = held.iter().map(|held| held.leg.id).collect();
    assert_eq!(ids, [1]);
    let options = crate::replay::alert_market::options_held(&manual, 15);
    assert_eq!(options, [(ChainSide::Call, 360_000)]);
    let both = manual.held_legs(20, 15);
    assert_eq!(both.len(), 2);
}
