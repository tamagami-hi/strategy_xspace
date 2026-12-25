use super::*;
use crate::replay::book_trades::trades_of;
use crate::replay::futures::{Asked as FuturesAsked, NoFutures, futures_of};
use crate::replay::margin::manual_book;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::layout::Underlying;
use ssp_core::view::atm::atm_of;
use std::path::Path;
use std::sync::Arc;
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
        priced: Priced::Chain,
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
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
    for (underlying, kind, size) in [
        ("M&M", UnderlyingKind::Stock, 200),
        ("NIFTY", UnderlyingKind::Index, 65),
        ("SENSEX50", UnderlyingKind::Index, 20),
    ] {
        let manual = Manual::new(rows_of(underlying, kind));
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
    let Contract::Option { side, strike_paise } = instrument.contract else {
        panic!("this file sells options");
    };
    crate::replay::book::Order {
        instrument,
        key: option_key("NIFTY", instrument.expiry, strike_paise, side).unwrap(),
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
    let mut manual = Manual::new(rows_of("NIFTY", UnderlyingKind::Index));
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

const CHAIN_EXPIRY: Date = date!(2026 - 11 - 03);
const TEN_FIFTEEN: u64 = 1_793_249_100;

fn chain() -> View {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    let day = DayColumns::open(&root, nifty, DAY, &ltp).unwrap();
    let mut view = View::new(Arc::new(day));
    view.advance(TEN_FIFTEEN);
    view
}

fn atm_call(view: &View) -> Instrument {
    let snapshot = view.latest().unwrap();
    let (day, frame) = (snapshot.columns(), snapshot.frame());
    let strikes = day.strikes(frame);
    let atm = atm_of(strikes, day.spot(frame).unwrap()).unwrap();
    Instrument {
        expiry: CHAIN_EXPIRY,
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise: strikes[atm],
        },
    }
}

fn index_rows(underlying: &str) -> ManualRows {
    let mut rows = rows_of(underlying, UnderlyingKind::Index);
    rows.lot_sizes = vec![
        lot_row(4, underlying, InstrumentKind::IndexOption, 65),
        lot_row(5, underlying, InstrumentKind::IndexFuture, 65),
        lot_row(6, underlying, InstrumentKind::StockFuture, 200),
    ];
    rows
}

fn place(manual: &mut Manual, view: &View, instrument: Instrument) -> Result<Value, Refusal> {
    let asked = Asked {
        instrument,
        side: Side::Sell,
        lots: 1,
        second: None,
        key: None,
    };
    manual.serve((view, None), &[], TEN_FIFTEEN, BookAsked::Place(asked))
}

fn on_futures(underlying: &str, kind: UnderlyingKind) -> Manual {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs/regular");
    let mut rows = index_rows(underlying);
    rows.kind = kind;
    rows.futures = futures_of(FuturesAsked {
        archive: &archive,
        store: None,
        kind: match kind {
            UnderlyingKind::Index => MatrixKind::IndexFno,
            UnderlyingKind::Stock => MatrixKind::Stocks,
        },
        symbol: underlying,
        date: DAY,
    });
    Manual::new(rows)
}

fn future(expiry: Date) -> Instrument {
    Instrument {
        expiry,
        contract: Contract::Future,
    }
}

fn leg_keys(manual: &Manual) -> Vec<String> {
    let book = manual.book_at(TEN_FIFTEEN);
    book.legs().iter().map(|leg| leg.key.to_string()).collect()
}

#[test]
fn a_manual_leg_carries_its_key_into_the_book_s_trades() {
    let view = chain();
    let mut manual = Manual::new(index_rows("NIFTY"));
    let call = atm_call(&view);
    place(&mut manual, &view, call).unwrap();
    let Contract::Option { strike_paise, .. } = call.contract else {
        unreachable!();
    };
    let expected = format!("OPT:NFO:NIFTY:2026-11-03:{strike_paise}:CE");
    assert_eq!(leg_keys(&manual), std::slice::from_ref(&expected));
    let book = manual.book_at(TEN_FIFTEEN);
    let traded: Vec<String> = trades_of(&book, "NIFTY", DAY)
        .iter()
        .map(|trade| trade.key.to_string())
        .collect();
    assert_eq!(traded, std::slice::from_ref(&expected));
    let margined = manual_book(&manual, TEN_FIFTEEN).unwrap();
    let rows: Vec<String> = margined.trades.iter().map(|t| t.key.to_string()).collect();
    assert_eq!(rows, [expected]);
    let off_the_axis = Instrument {
        expiry: CHAIN_EXPIRY,
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise: strike_paise + 1,
        },
    };
    let refused = place(&mut manual, &view, off_the_axis).unwrap_err();
    assert_eq!(refused.code(), "not_in_day");
}

#[test]
fn every_placed_leg_carries_its_key() {
    let view = chain();
    let mut option = Manual::new(index_rows("NIFTY"));
    let call = atm_call(&view);
    place(&mut option, &view, call).unwrap();
    let Contract::Option { strike_paise, .. } = call.contract else {
        unreachable!();
    };
    assert_eq!(
        leg_keys(&option),
        [format!("OPT:NFO:NIFTY:2026-11-03:{strike_paise}:CE")]
    );
    let mut index = on_futures("NIFTY", UnderlyingKind::Index);
    place(&mut index, &view, future(EXPIRY)).unwrap();
    assert_eq!(leg_keys(&index), ["FUT:NFO:NIFTY:2026-11-24"]);
    let mut stock = on_futures("M&M", UnderlyingKind::Stock);
    place(&mut stock, &view, future(EXPIRY)).unwrap();
    assert_eq!(leg_keys(&stock), ["SFUT:NFO:M&M:2026-11-24"]);
}

#[test]
fn an_order_whose_key_cannot_be_made_is_order_refused_naming_the_key_error() {
    let view = chain();
    let sixteen_bytes = "ABCDEFGHIJKLMNOP";
    let mut manual = Manual::new(index_rows(sixteen_bytes));
    let call = atm_call(&view);
    let refused = place(&mut manual, &view, call).unwrap_err();
    assert_eq!(refused.code(), "key_out_of_range");
    assert!(
        refused
            .words()
            .starts_with("the order's instrument has no key: "),
        "{}",
        refused.words()
    );
    assert!(manual.book_at(TEN_FIFTEEN).legs().is_empty());
}

#[test]
fn an_undone_leg_is_gone_from_the_book_its_trades_and_its_figures_with_nothing_realised() {
    let view = chain();
    let mut manual = Manual::new(index_rows("NIFTY"));
    let call = atm_call(&view);
    place(&mut manual, &view, call).unwrap();
    let book = manual
        .serve((&view, None), &[], TEN_FIFTEEN, BookAsked::Undo(1))
        .unwrap();
    assert_eq!(book["legs"], serde_json::json!([]), "{book}");
    assert_eq!(book["realised_paise"], 0, "{book}");
    assert_eq!(book["unrealised_paise"], 0, "{book}");
    assert_eq!(book["total_paise"], 0, "{book}");
    assert_eq!(book["refused"], serde_json::json!([]), "{book}");
    let held = manual.book_at(TEN_FIFTEEN);
    assert!(held.legs().is_empty());
    assert!(trades_of(&held, "NIFTY", DAY).is_empty());
    let again = manual.serve((&view, None), &[], TEN_FIFTEEN, BookAsked::Undo(1));
    let refused = again.unwrap_err();
    assert_eq!(refused.code(), "no_leg");
    assert_eq!(refused.words(), "the book holds no leg 1 at 10:15:00");
}
