use super::*;
use crate::costs::lots::Lot;
use crate::results::fills::FillReason;
use crate::sim::support::{OPEN, ce, context, order};
use crate::tables::InstrumentKind;

fn pending() -> Pending {
    Pending {
        order: order(ce(), 0, Side::Sell, FillReason::Entry),
        decided: OPEN,
        decision: crate::results::fills::DecisionPrices {
            ltp: Some(10_170),
            bid: Some(10_150),
            ask: Some(10_190),
        },
        opens: true,
        priced: None,
        intent: crate::sim::intent::Intent::Market,
        triggered: None,
        seen_waits: false,
        last_touch: None,
        due: None,
        crossed: false,
        tick: None,
        tick_paise: None,
        met_crossed_touch: false,
    }
}

#[test]
fn a_position_s_p_and_l_carries_its_direction() {
    let (fill, _) = fill_row(
        &context(),
        &pending(),
        Filled {
            second: OPEN + 1,
            price: 10_140,
            displayed: Some(1_800),
            at_decision_touch: false,
            unfilled_at_close: false,
            floored_from: None,
        },
        1,
    );
    let short = Position {
        leg: 0,
        instrument: ce(),
        side: Side::Sell,
        lots: 1,
        lot: Lot {
            size: 65,
            verified: false,
            row: 2,
        },
        quantity: 65,
        entry: fill,
        re_entry_count: 0,
        vix_entry: None,
        last_ltp: None,
        mae: 0,
        mfe: 0,
    };
    assert_eq!(short.direction(), -1);
    assert_eq!(short.pnl_at(10_000), Some(9_100));
    let long = Position {
        side: Side::Buy,
        ..short.clone()
    };
    assert_eq!(long.pnl_at(10_000), Some(-9_100));
    let open = trade_row("NIFTY", &short, None, FillReason::TimeExit, 4);
    assert_eq!(
        (open.exit_ts, open.net_pnl, open.charges),
        (None, None, None)
    );
    assert_eq!(open.trade_id, 4);
}

#[test]
fn an_exit_at_the_last_trade_carries_its_charges_as_a_filled_one_does() {
    let mut exit = pending();
    exit.opens = false;
    let unfilled = Filled {
        second: OPEN + 9,
        price: 11_900,
        displayed: None,
        at_decision_touch: false,
        unfilled_at_close: true,
        floored_from: None,
    };
    let (row, charged) = fill_row(&context(), &exit, unfilled, 2);
    assert_eq!(row.charges, charged.components);
    assert!(row.unfilled_at_close && row.is_charged());
    let at_the_last_trade = row.charges;
    assert_eq!(row.fill_delay_seconds, 8);
    assert_eq!(row.displayed_qty, None);
    let (row, charged) = fill_row(
        &context(),
        &exit,
        Filled {
            unfilled_at_close: false,
            floored_from: None,
            ..unfilled
        },
        3,
    );
    assert_eq!(row.charges, charged.components);
    assert_eq!(row.charges, at_the_last_trade);
    assert!(row.charges.total().is_some());
}

#[test]
fn non_option_fills_read_their_own_kind_rows_and_trades_keep_nullable_metadata() {
    use crate::sim::quote::Contract;
    use crate::tables::{ChargeBasis, ChargeComponent, ChargeRow, ChargeSide};
    use time::macros::date;
    let date = date!(2026 - 10 - 29);
    let kinds = [
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ];
    let rows: Vec<_> = kinds
        .into_iter()
        .enumerate()
        .map(|(i, kind)| ChargeRow {
            id: 101 + i as i64,
            exchange: crate::exchange::Exchange::Nse,
            instrument_kind: kind,
            component: ChargeComponent::ExchangeTxn,
            side: ChargeSide::Both,
            basis: ChargeBasis::Turnover,
            rate_ppb: (i as i64 + 1) * 1_000_000,
            applies_to: None,
            effective_from: date,
            verified: true,
        })
        .collect();
    let contracts = [
        Contract::IndexFuture {
            symbol: "NIFTY".into(),
            expiry: date!(2026 - 11 - 24),
        },
        Contract::StockFuture {
            symbol: "M&M".into(),
            expiry: date!(2026 - 11 - 24),
            exchange: crate::exchange::Exchange::Nse,
        },
        Contract::EquityIntraday {
            symbol: "M&M".into(),
        },
        Contract::EquityDelivery {
            symbol: "M&M".into(),
        },
    ];
    for (i, contract) in contracts.into_iter().enumerate() {
        let context = Context {
            tables: crate::costs::charges::Tables {
                charges: &rows,
                plan: None,
            },
            ..context()
        };
        let mut pending = pending();
        let key = match &contract {
            Contract::IndexFuture { symbol, expiry } => format!("FUT:NFO:{symbol}:{expiry}"),
            Contract::StockFuture { symbol, expiry, .. } => format!("SFUT:NFO:{symbol}:{expiry}"),
            Contract::EquityIntraday { symbol } | Contract::EquityDelivery { symbol } => {
                format!("EQ:NSE:{symbol}")
            }
            other => panic!("{other:?} is not one of this test's contracts"),
        };
        let intraday = matches!(contract, Contract::EquityIntraday { .. });
        let instrument = crate::sim::support::instrument(&key);
        pending.order.instrument = Instrument::new(instrument.key, intraday).unwrap();
        assert_eq!(pending.order.instrument.contract, contract);
        pending.order.lot.size = 2;
        let (fill, charged) = fill_row(
            &context,
            &pending,
            Filled {
                second: OPEN + 1,
                price: 10_000,
                displayed: Some(0),
                at_decision_touch: false,
                unfilled_at_close: false,
                floored_from: None,
            },
            1,
        );
        assert_eq!(fill.charges.exchange_txn, Some([20, 40, 60, 80][i] * NANO));
        assert_eq!(charged.rows, [101 + i as i64]);
        assert_eq!(fill.displayed_qty, Some(0));
        assert!(fill.exceeded_displayed_qty);
        let position = Position {
            leg: 0,
            instrument: pending.order.instrument.clone(),
            side: Side::Sell,
            lots: 1,
            lot: pending.order.lot,
            quantity: 2,
            entry: fill,
            re_entry_count: 0,
            vix_entry: None,
            last_ltp: None,
            mae: 0,
            mfe: 0,
        };
        let trade = trade_row("M&M", &position, None, FillReason::TimeExit, 1);
        assert_eq!(trade.underlying, if i == 0 { "NIFTY" } else { "M&M" });
        assert_eq!((trade.option_type, trade.strike), (None, None));
        assert_eq!(trade.expiry, (i < 2).then_some(date!(2026 - 11 - 24)));
        assert_eq!(trade.dte, (i < 2).then_some(26));
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("trades.parquet");
        crate::results::table::write_table(&path, std::slice::from_ref(&trade)).unwrap();
        assert_eq!(
            crate::results::table::read_table::<Trade>(&path).unwrap(),
            [trade]
        );
        let mut script = crate::sim::support::Script::default();
        let instrument = position.instrument.clone();
        for second in OPEN..=OPEN + 3 {
            script.quote(instrument.clone(), second, 10_000, 10_000, 10_000);
        }
        let mut sim = crate::sim::book::Sim::new(context, "M&M", 1, 1);
        script.at_now(OPEN);
        sim.decide(&script, OPEN, pending.order.clone()).unwrap();
        script.at_now(OPEN + 1);
        sim.fill_pending(&script, OPEN + 1);
        sim.exit(&script, OPEN + 1, 0, FillReason::TimeExit)
            .unwrap();
        script.at_now(OPEN + 2);
        sim.fill_pending(&script, OPEN + 2);
        let day = sim.close_day();
        assert_eq!(day.totals.charges, Some([40, 80, 120, 120][i]));
        assert_eq!(day.trades[0].charges, Some([40, 80, 120, 120][i] * NANO));
    }
}
