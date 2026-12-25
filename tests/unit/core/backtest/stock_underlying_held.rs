use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::candle_stock::stock_walker_on;
use crate::backtest::carry::Holding;
use crate::backtest::day::{DayOutcome, DayRun, DaySetup, Start};
use crate::backtest::input::{AdminRows, FillModel};
use crate::backtest::ohlc_stock_support::{DAY, equity, future, sids, stock_bench};
use crate::backtest::ohlc_support::{OhlcBench, candles, on_a_stock};
use crate::backtest::support::read_only;
use crate::backtest::vix::VixDay;
use crate::calendar::market::sessions_before;
use crate::candles::path::PathOrder;
use crate::candles::stock_matrix::{Minutes, StockMinutes};
use crate::clock::sources::SourceDays;
use crate::exchange::Exchange;
use crate::results::fills::FillReason;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::series::{BarTimeframe, DataMode};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use time::Date;
use time::macros::date;

const NEXT: Date = date!(2026 - 10 - 30);
const DAY_MS: u64 = 86_400_000;
const FALLEN: i64 = 3_000;
const BAR: BarTimeframe = BarTimeframe::M1;

fn fallen(minutes: &Minutes) -> Minutes {
    let next = minutes.iter().map(|(start, cell)| {
        let mut cell = *cell;
        for price in [
            &mut cell.open,
            &mut cell.high,
            &mut cell.low,
            &mut cell.close,
        ] {
            *price -= FALLEN;
        }
        (start + DAY_MS, cell)
    });
    next.collect()
}

fn next_day(minutes: &StockMinutes) -> StockMinutes {
    StockMinutes {
        equity: minutes.equity.as_ref().map(fallen),
        futures: minutes
            .futures
            .iter()
            .map(|(expiry, minutes)| (*expiry, fallen(minutes)))
            .collect(),
        futures_exchange: minutes.futures_exchange,
    }
}

fn held(leg: Value, entry: Value) -> Document {
    let mut leg = leg;
    leg["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 2_000 });
    let mut document = on_a_stock("M&M", json!([leg]));
    document["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:17:00" });
    document["timing"] = json!({
        "entry": { "between": ["09:16:00", "09:18:00"] },
        "exit_time": null, "no_reentry_after": null
    });
    document["entry"] = entry;
    read_only(&document)
}

struct Walk<'a> {
    bench: &'a OhlcBench,
    document: &'a Document,
    state: Mutex<Expressions>,
    model: MinuteDay,
}

impl<'a> Walk<'a> {
    fn day<'s>(
        &'s self,
        day: SourceDays,
        date: Date,
        held: Option<Holding<'s>>,
    ) -> (DayOutcome, Option<Holding<'s>>) {
        let bench = self.bench;
        let setup = DaySetup {
            document: self.document,
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &bench.holidays,
                ticks: &[],
            },
            brokerage: None,
            model: self.model.model,
            in_run: None,
            risk_free_rates: &bench.rates,
            prior_range: None,
            expressions: Some(ExpressionDay {
                state: &self.state,
                sessions_per_year: sessions_before(date, Exchange::Nse, &bench.holidays),
            }),
            market_rows: &[],
            minute_rows: &[],
            entries_end: None,
            pricing: None,
            ticks: None,
        };
        let day = Arc::new(day);
        let vix = VixDay::Sources(Arc::clone(&day));
        let dates = Arc::new(BTreeSet::from([DAY, NEXT]));
        let run = DayRun::open_carried(&setup, day, vix, Start::DAY, dates, held).unwrap();
        let quiet = AtomicBool::new(false);
        run.finish_session(&quiet, date == NEXT).unwrap()
    }
}

type Days = [DayOutcome; 2];

fn walked(document: &Document, next: impl FnOnce(&StockMinutes) -> StockMinutes) -> Days {
    let bench = stock_bench();
    let root = sids();
    let on = candles(&root, PathOrder::Adverse);
    let ask = MinuteAsk {
        document,
        candles: on,
        bar: Some(BAR),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: DAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    };
    let model = minute_day(&ask, None, &AtomicBool::new(false)).unwrap();
    let walked = (Some(BAR), bench.sessions.as_slice());
    let source = stock_walker_on((document, "M&M"), &on, walked).unwrap();
    let minutes = source.minutes(DAY).unwrap();
    let state = Expressions::of_run(document, (DataMode::Ohlc, Some(BAR)));
    let walk = Walk {
        bench: &bench,
        document,
        state: Mutex::new(state.unwrap().unwrap_or_default()),
        model,
    };
    let (first, kept) = walk.day(source.walk(DAY, &minutes), DAY, None);
    let (second, _) = walk.day(source.walk(NEXT, &next(&minutes)), NEXT, kept);
    [first, second]
}

fn unknowns(outcome: &DayOutcome) -> usize {
    let kinds = outcome.events.iter().map(|event| event.kind.as_str());
    kinds.filter(|kind| *kind == "spot_unknown").count()
}

fn ran(document: &Document) -> (Vec<FillReason>, usize) {
    let days = walked(document, next_day);
    let unknown = days.iter().map(unknowns).sum();
    let fills = days.iter().flat_map(|day| &day.fills);
    (fills.map(|fill| fill.reason).take(2).collect(), unknown)
}

#[test]
fn a_leg_held_overnight_on_candles_is_judged_from_its_entry_day_s_cash_price() {
    let early = json!({ "type": "condition", "expr": "spot > 3202", "max_entries": 1 });
    let at_the_last_frame =
        json!({ "type": "condition", "expr": "spot crosses_below 3203", "max_entries": 1 });
    for entry in [early, at_the_last_frame] {
        for leg in [future(), equity()] {
            let seen = ran(&held(leg, entry.clone()));
            let stopped = vec![FillReason::Entry, FillReason::StopLoss];
            assert_eq!(seen, (stopped, 0), "{entry}");
        }
    }
}

#[test]
fn a_day_that_closes_a_held_leg_and_enters_again_says_its_cash_price_is_unknown_once() {
    let mut json = serde_json::to_value(held(future(), json!({ "type": "at_time" }))).unwrap();
    json["strategy_type"]["exit_next_day_at"] = json!("09:16:00");
    json["timing"]["entry"] = json!({ "at": "09:17:15" });
    let document = read_only(&json);
    let days = walked(&document, |minutes| StockMinutes {
        equity: None,
        ..next_day(minutes)
    });
    let reasons: Vec<FillReason> = days[1].fills.iter().map(|fill| fill.reason).collect();
    assert_eq!(reasons, [FillReason::TimeExit, FillReason::Entry]);
    assert_eq!(days.each_ref().map(unknowns), [0, 1]);
}
