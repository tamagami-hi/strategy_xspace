use super::tests::{stepped, stepped_outcome};
use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::candle_stock::stock_walker_on;
use crate::backtest::input::FillModel;
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, equity, future, run_document, sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, candles, ohlc_fields, on_a_stock};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const NINE_FIFTEEN_MS: u64 = 1_793_245_500_000;
const MINUTE_MS: u64 = 60_000;
const BAR: BarTimeframe = BarTimeframe::M1;

type Said = (i64, Option<u16>, String);

fn stopped(leg: Value) -> Value {
    let mut leg = leg;
    leg["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 100 });
    let mut document = on_a_stock("M&M", json!([leg]));
    document["timing"]["exit_time"] = json!("09:17:45");
    document
}

fn day_of(document: &Document) -> MinuteDay {
    let bench = stock_bench();
    let root = sids();
    let ask = MinuteAsk {
        document,
        candles: candles(&root, PathOrder::Adverse),
        bar: Some(BAR),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: DAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    };
    minute_day(&ask, None, &AtomicBool::new(false)).unwrap()
}

fn without_cash_at(document: &Document, minute: u64) -> MinuteDay {
    let bench = stock_bench();
    let root = sids();
    let walked = (Some(BAR), bench.sessions.as_slice());
    let on = candles(&root, PathOrder::Adverse);
    let source = stock_walker_on((document, "M&M"), &on, walked).unwrap();
    let mut minutes = source.minutes(DAY).unwrap();
    let cash = minutes.equity.as_mut().unwrap();
    cash.remove(&(NINE_FIFTEEN_MS + minute * MINUTE_MS))
        .unwrap();
    MinuteDay {
        day: Arc::new(source.walk(DAY, &minutes)),
        ..day_of(document)
    }
}

fn told(document: &Document, minute: u64) -> (FillReason, Vec<Said>) {
    let day = without_cash_at(document, minute);
    let outcome = stepped_outcome(&stock_bench(), document, &day, BAR);
    let unknown = outcome
        .events
        .iter()
        .filter(|event| event.kind == "spot_unknown");
    let said = unknown
        .map(|event| (event.ts, event.leg, event.detail.clone()))
        .collect();
    (outcome.fills[1].reason, said)
}

#[test]
fn a_leg_filled_where_the_stock_has_no_cash_price_is_never_judged_and_the_day_says_so_once() {
    let document = read_only(&stopped(future()));
    let (reason, said) = told(&document, 1);
    assert_eq!(reason, FillReason::TimeExit);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!((said[0].0, said[0].1), (ENTRY_MS, Some(0)));
    assert!(
        said[0].2.contains("at the leg's entry fill"),
        "{}",
        said[0].2
    );
}

#[test]
fn a_leg_waits_for_the_cash_price_where_a_minute_lacks_it_and_the_day_says_so_once() {
    let mut json = stopped(future());
    json["legs"][0]["risk"]["stop_loss"]["value_paise"] = json!(150);
    let document = read_only(&json);
    let (reason, said) = told(&document, 2);
    assert_eq!(reason, FillReason::TimeExit);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!((said[0].0, said[0].1), (ENTRY_MS + 60_000, Some(0)));
    assert!(said[0].2.contains("wait for one"), "{}", said[0].2);
}

#[test]
fn a_replay_judges_a_stock_s_level_on_the_underlying_as_its_run_does() {
    for leg in [future(), equity()] {
        let json = stopped(leg);
        let document = read_only(&json);
        let fields = ohlc_fields(DAY, DAY);
        let (folder, result) = run_document(&stock_bench(), ("M&M", json), fields, SLIPPAGE);
        result.unwrap();
        let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
        let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
        assert_eq!(fills[1].reason, FillReason::StopLoss);
        let ran = stepped(&stock_bench(), &document, &day_of(&document), BAR);
        assert_eq!((ran.0, ran.1), (fills, events));
    }
}
