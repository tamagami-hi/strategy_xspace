use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::support::fixtures;
use crate::backtest::support::golden::key_text;
use crate::clock::Opens;
use crate::clock::sources::{ChainSource, MatrixSource, SourceDays, Sources};
use crate::registry::log::read_log;
use crate::registry::support::three_roots;
use crate::registry::table::Registry;
use std::path::Path;
use std::sync::Arc;
use time::macros::date;

const FIRST: u64 = 1_793_245_500;

fn golden() -> Registry {
    read_log(&std::fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry
}

fn opened(root: &Path, chain: bool) -> Arc<SourceDays> {
    let matrix = |kind, symbols: &[&str]| MatrixSource {
        kind,
        symbols: symbols.iter().map(|s| s.to_string()).collect(),
        columns: WIRE_ORDER.to_vec(),
    };
    Arc::new(
        Sources {
            archive: root.into(),
            chain: chain.then(|| ChainSource {
                underlying: Underlying::from_name("NIFTY").unwrap(),
                columns: WIRE_ORDER.to_vec(),
            }),
            matrices: vec![
                matrix(MatrixKind::IndexFno, &["NIFTY", "SENSEX"]),
                matrix(MatrixKind::Stocks, &["M&M", "ABB", "RELIANCE", "ZYDUSLIFE"]),
            ],
            day_budget_bytes: 160 * 1024 * 1024,
        }
        .open(date!(2026 - 10 - 29))
        .unwrap(),
    )
}

fn instrument(ids: &Registry, spelling: &str, contract: Contract) -> Instrument {
    let (id, key) = ids
        .keys()
        .find(|(_, key)| key.spelling() == spelling)
        .unwrap();
    let key = InstrumentKey::parse(&key_text(key)).unwrap();
    let intraday = matches!(contract, Contract::EquityIntraday { .. });
    let built = Instrument::new(id, key, intraday).unwrap();
    assert_eq!(built.contract, contract, "{spelling}");
    built
}

fn future(ids: &Registry, symbol: &str, expiry: Date, stock: bool) -> Instrument {
    instrument(
        ids,
        &format!("FUT:NFO:{symbol}:{expiry}"),
        if stock {
            Contract::StockFuture {
                symbol: symbol.into(),
                expiry,
                exchange: crate::exchange::Exchange::Nse,
            }
        } else {
            Contract::IndexFuture {
                symbol: symbol.into(),
                expiry,
            }
        },
    )
}

fn equity(ids: &Registry, symbol: &str) -> Instrument {
    instrument(
        ids,
        &format!("EQ:NSE:{symbol}"),
        Contract::EquityIntraday {
            symbol: symbol.into(),
        },
    )
}

fn written(second: u64, ltp: i64, bid: i64, qty: u64) -> Quote {
    Quote {
        second,
        ltp: Some(ltp),
        bid: Some(bid),
        ask: Some(bid + 10),
        bid_qty: qty,
        ask_qty: qty + 1,
        oi: None,
        volume: Some(qty - 6_000_000_000),
    }
}

#[test]
fn matrix_equity_and_each_future_month_use_the_codec_written_cells_and_golden_ids() {
    let root = three_roots();
    let ids = golden();
    let mut view = View::new(opened(root.path(), true));
    view.advance(FIRST);
    assert_eq!(equity(&ids, "M&M").security_id, 269);
    assert_eq!(
        future(&ids, "NIFTY", date!(2026 - 11 - 24), false).security_id,
        261
    );
    assert_eq!(
        Quotes::at(&view, &equity(&ids, "M&M"), FIRST),
        Some(written(FIRST, 100_101_000, 500_101_000, 8_000_101_000))
    );
    for (expiry, ltp, bid, qty) in [
        (
            date!(2026 - 11 - 24),
            110_101_000,
            510_101_000,
            8_010_101_000,
        ),
        (
            date!(2026 - 12 - 29),
            120_101_000,
            520_101_000,
            8_020_101_000,
        ),
        (
            date!(2027 - 01 - 26),
            130_101_000,
            530_101_000,
            8_030_101_000,
        ),
    ] {
        for (symbol, stock) in [("NIFTY", false), ("M&M", true)] {
            let contract = future(&ids, symbol, expiry, stock);
            assert_eq!(
                Quotes::at(&view, &contract, FIRST),
                Some(written(FIRST, ltp, bid, qty)),
                "{symbol} {expiry}"
            );
        }
    }
    let sensex = instrument(
        &ids,
        "FUT:BFO:SENSEX:2026-11-26",
        Contract::IndexFuture {
            symbol: "SENSEX".into(),
            expiry: date!(2026 - 11 - 26),
        },
    );
    assert_eq!(
        Quotes::at(&view, &sensex, FIRST),
        Some(written(FIRST, 110_301_000, 510_301_000, 8_010_301_000))
    );
}

#[test]
fn matrix_contracts_never_borrow_another_key_symbol_expiry_or_source() {
    let root = three_roots();
    let ids = golden();
    let mut view = View::new(opened(root.path(), false));
    view.advance(FIRST + 2);
    let good = future(&ids, "NIFTY", date!(2026 - 11 - 24), false);
    assert!(Quotes::at(&view, &good, FIRST).is_some());
    let wrong = [
        Instrument {
            key: InstrumentKey::parse("FUT:NFO:BANKNIFTY:2026-11-24").unwrap(),
            ..good.clone()
        },
        Instrument {
            contract: Contract::IndexFuture {
                symbol: "NIFTY".into(),
                expiry: date!(2026 - 12 - 29),
            },
            ..good.clone()
        },
        Instrument {
            contract: Contract::IndexFuture {
                symbol: "SENSEX".into(),
                expiry: date!(2026 - 11 - 24),
            },
            ..good.clone()
        },
        Instrument {
            contract: Contract::StockFuture {
                symbol: "NIFTY".into(),
                expiry: date!(2026 - 11 - 24),
                exchange: crate::exchange::Exchange::Nse,
            },
            ..good
        },
    ];
    for contract in wrong {
        assert_eq!(Quotes::at(&view, &contract, FIRST), None);
        assert_eq!(Quotes::latest(&view, &contract), None);
    }
}

#[test]
fn matrix_quotes_keep_their_own_source_second_through_gaps_rewinds_and_day_boundaries() {
    let root = three_roots();
    let ids = golden();
    let mut view = View::new(opened(root.path(), true));
    let contract = future(&ids, "NIFTY", date!(2026 - 12 - 29), false);
    view.advance(FIRST + 6);
    assert_eq!(
        Quotes::latest(&view, &contract),
        Some(written(FIRST + 2, 120_103_000, 520_103_000, 8_020_103_000))
    );
    for now in [FIRST - 1, FIRST, FIRST + 1, FIRST + 8, FIRST + 86_400] {
        view.advance(now);
        assert_eq!(
            Quotes::latest(&view, &contract).map(|q| q.second),
            (now >= FIRST).then_some(now.min(FIRST + 2))
        );
        assert_eq!(Quotes::at(&view, &contract, now + 1), None);
        assert_eq!(Quotes::at(&view, &contract, FIRST + 3), None);
        assert_eq!(Quotes::at(&view, &contract, FIRST - 86_400), None);
    }
}

#[test]
fn matrix_rows_move_without_retargeting_a_fixed_contract_and_unknown_prices_stay_null() {
    let root = three_roots();
    let ids = golden();
    let mut view = View::new(opened(root.path(), false));
    let mm = future(&ids, "M&M", date!(2026 - 11 - 24), true);
    let abb = equity(&ids, "ABB");
    view.advance(FIRST + 6);
    for (offset, mark) in [(0, 1), (1, 2), (2, 4), (3, 5), (4, 6), (5, 7), (6, 8)] {
        let mut expected = written(
            FIRST + offset,
            110_100_000 + mark * 1_000,
            510_100_000 + mark * 1_000,
            8_010_100_000 + mark as u64 * 1_000,
        );
        if offset == 1 {
            expected.volume = Some(0);
        }
        assert_eq!(Quotes::at(&view, &mm, FIRST + offset), Some(expected));
        assert_eq!(
            Quotes::at(&view, &abb, FIRST + offset).is_some(),
            (2..=4).contains(&offset)
        );
    }
    let reliance = Quotes::at(&view, &equity(&ids, "RELIANCE"), FIRST + 1);
    assert!(reliance.is_some());
    assert_eq!(reliance.unwrap().ltp, None);
    assert_eq!(Quotes::latest(&view, &abb), None);
}

#[test]
fn a_fixed_future_follows_its_expiry_after_a_slot_roll_and_fills_only_its_own_source() {
    use crate::costs::charges::Tables;
    use crate::costs::lots::Lot;
    use crate::results::fills::FillReason;
    use crate::sim::book::Sim;
    use crate::sim::fill::Model;
    use crate::sim::order::{Context, Order};
    let ids = golden();
    let source = Sources {
        archive: fixtures().join("matrix_bridge"),
        chain: None,
        matrices: vec![MatrixSource {
            kind: MatrixKind::Stocks,
            symbols: vec!["M&M".into(), "ABB".into(), "RELIANCE".into()],
            columns: WIRE_ORDER.to_vec(),
        }],
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let mut view = View::new(Arc::new(source.open(date!(2026 - 10 - 29)).unwrap()));
    let contract = future(&ids, "M&M", date!(2026 - 12 - 29), true);
    let expired_slot = future(&ids, "M&M", date!(2026 - 11 - 24), true);
    view.advance(FIRST + 4);
    assert_eq!(
        Quotes::at(&view, &contract, FIRST),
        Some(written(FIRST, 120_111_000, 520_111_000, 8_020_111_000))
    );
    let rolled = Quotes::at(&view, &contract, FIRST + 2);
    assert_eq!(
        rolled,
        Some(Quote {
            second: FIRST + 2,
            ltp: Some(110_112_000),
            bid: Some(510_112_000),
            ask: Some(510_112_010),
            bid_qty: 0,
            ask_qty: 0,
            oi: None,
            volume: Some(2_010_112_000),
        })
    );
    assert_eq!(Quotes::at(&view, &expired_slot, FIRST + 2), None);
    assert_eq!(Quotes::latest(&view, &expired_slot), None);
    for second in [FIRST + 1, FIRST + 3] {
        assert_eq!(Quotes::at(&view, &contract, second), None);
    }
    let mut sim = Sim::new(
        Context {
            date: date!(2026 - 10 - 29),
            exchange: crate::exchange::Exchange::Nse,
            close_second: FIRST + 10,
            tables: Tables {
                charges: &[],
                plan: None,
            },
            model: Model::NEXT_TOUCH,
        },
        "M&M",
        1,
        1,
    );
    view.advance(FIRST);
    sim.decide(
        &view,
        FIRST,
        Order {
            leg: 0,
            instrument: contract,
            side: Side::Sell,
            lots: 1,
            lot: Lot {
                size: 2,
                verified: true,
                row: 1,
            },
            reason: FillReason::Entry,
            re_entry_count: 0,
            vix: None,
        },
    )
    .unwrap();
    view.advance(FIRST + 1);
    sim.fill_pending(&view, FIRST + 1);
    assert_eq!(sim.fill_count(), 0);
    view.advance(FIRST + 2);
    sim.fill_pending(&view, FIRST + 2);
    assert_eq!(sim.fills()[0].fill_price, 510_112_000);
    assert_eq!(sim.fills()[0].fill_delay_seconds, 1);
    assert_eq!(sim.fills()[0].displayed_qty, Some(0));
    assert!(sim.fills()[0].exceeded_displayed_qty);
    sim.exit(&view, FIRST + 2, 0, FillReason::TimeExit).unwrap();
    view.advance(FIRST + 3);
    sim.fill_pending(&view, FIRST + 3);
    assert_eq!(sim.fill_count(), 1);
    view.advance(FIRST + 4);
    sim.fill_pending(&view, FIRST + 4);
    let day = sim.close_day();
    assert_eq!(day.trades[0].gross_pnl, Some(-2_020));
    assert_eq!(
        (day.trades[0].option_type, day.trades[0].strike),
        (None, None)
    );
    assert_eq!(day.trades[0].expiry, Some(date!(2026 - 12 - 29)));
}

#[test]
fn a_stock_future_keyed_on_the_other_exchange_is_not_quoted() {
    let root = three_roots();
    let ids = golden();
    let mut view = View::new(opened(root.path(), false));
    view.advance(FIRST);
    let nse = future(&ids, "M&M", date!(2026 - 11 - 24), true);
    assert!(Quotes::at(&view, &nse, FIRST).is_some());
    let key = InstrumentKey::parse("SFUT:BFO:M&M:2026-11-24").unwrap();
    let bse = Instrument::new(nse.security_id, key, false).unwrap();
    assert_eq!(
        bse.contract,
        Contract::StockFuture {
            symbol: "M&M".into(),
            expiry: date!(2026 - 11 - 24),
            exchange: crate::exchange::Exchange::Bse,
        }
    );
    assert_eq!(Quotes::at(&view, &bse, FIRST), None);
    assert_eq!(Quotes::latest(&view, &bse), None);
}
