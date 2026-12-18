use super::bars_day::{ATM, CHANGED, DAY, JUMPED, RATE, day, ltp, ms, second};
use super::determinism::files_under;
use super::leg_risk::{DAY_1, bare, pct};
use crate::archive::chain::columns::{Side as ChainSide, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::named;
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, edited, fields, sessions};
use crate::greeks::{PriceBasis, frame_pricing_by};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::view::View;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::macros::time;

type Opened = (u16, u32, i64, i64, FillReason);

fn run(document: &Document, delay: Option<u32>) -> (Vec<Fill>, Vec<Event>) {
    let bench = Bench::written(day());
    let rates = [RATE];
    let extras = Extras {
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let mut asked = fields(DAY, DAY);
    asked.fill_delay_seconds = delay;
    let (folder, summary) = bench.run_with(document, asked, &extras);
    summary.unwrap();
    let fills = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills, events)
}

fn deciding(bars: Option<&str>, edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        if let Some(bars) = bars {
            doc["timing"]["decide_on_bars"] = json!(bars);
        }
        edit(doc);
    })
}

fn opened(fills: &[Fill]) -> Vec<Opened> {
    fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| {
            let strike = fill.key.strike_paise();
            (fill.leg, strike, fill.decision_ts, fill.ts, fill.reason)
        })
        .collect()
}

fn nearest_put(basis: PriceBasis, target: f64) -> i64 {
    let root = day();
    let columns = DayColumns::open(root.path(), named("NIFTY"), DAY, &WIRE_ORDER).unwrap();
    let mut view = View::new(Arc::new(columns));
    let at = second(time!(09:20));
    view.advance(at);
    let snapshot = view.at(at).unwrap();
    let pricing = frame_pricing_by(&snapshot, &[RATE], &sessions(), basis).unwrap();
    let nearest = (0..snapshot.strikes().len())
        .filter_map(|position| {
            let greeks = pricing.greeks(&snapshot, ChainSide::Put, position).ok()?;
            Some((position, (greeks.delta.abs() - target).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    snapshot.strikes()[nearest.0]
}

#[test]
fn a_bar_close_delta_sells_its_own_strike_where_the_entry_second_s_mid_delta_sells_another() {
    let mid = nearest_put(PriceBasis::Mid, 0.25);
    let close = nearest_put(PriceBasis::Close, 0.25);
    assert_eq!((mid, close), (2_470_000, 2_480_000));
    let by_delta = |bars| {
        let document = deciding(bars, |doc| {
            for leg in 0..2 {
                doc["legs"][leg]["strike"] = json!({ "type": "closest_delta", "target": 0.25 });
            }
        });
        let (fills, _) = run(&document, None);
        opened(&fills)
    };
    let (decided, filled) = (ms(time!(09:20)), ms(time!(09:20:01)));
    let sold = |put: i64| {
        vec![
            (0, 2_540_000, decided, filled, FillReason::Entry),
            (1, put as u32, decided, filled, FillReason::Entry),
        ]
    };
    assert_eq!(by_delta(None), sold(mid));
    assert_eq!(by_delta(Some("1m")), sold(close));
}

fn entered(entry: &str, bars: Option<&str>, delay: Option<u32>) -> Vec<(i64, i64)> {
    let document = deciding(bars, |doc| doc["timing"]["entry"]["at"] = json!(entry));
    let (fills, _) = run(&document, delay);
    let opens = opened(&fills);
    opens.iter().map(|row| (row.2, row.3)).collect()
}

#[test]
fn an_entry_decides_at_the_first_bar_close_at_or_after_its_time_and_fills_per_second_after_it() {
    let both = |decided, filled| vec![(ms(decided), ms(filled)); 2];
    let at_09_20 = time!(09:20);
    assert_eq!(
        entered("09:20:00", Some("1m"), None),
        both(at_09_20, time!(09:20:01))
    );
    assert_eq!(
        entered("09:20:30", None, None),
        both(time!(09:20:30), time!(09:20:31))
    );
    assert_eq!(
        entered("09:20:30", Some("1m"), None),
        both(time!(09:21), time!(09:21:01))
    );
    assert_eq!(
        entered("09:20:30", Some("1m"), Some(4)),
        both(time!(09:21), time!(09:21:04))
    );
    assert_eq!(
        entered("09:20:30", Some("5m"), None),
        both(time!(09:25), time!(09:25:01))
    );
    let document = deciding(Some("1m"), |doc| {
        doc["timing"]["entry"]["at"] = json!("09:20:30")
    });
    let (_, events) = run(&document, None);
    let delayed: Vec<(i64, &str)> = events
        .iter()
        .filter(|event| event.kind == "entry_delayed")
        .map(|event| (event.ts, event.detail.as_str()))
        .collect();
    assert_eq!(delayed, [(ms(time!(09:21)), r#"{"seconds":30}"#)]);
}

fn picks(events: &[Event]) -> Vec<(i64, Value)> {
    events
        .iter()
        .filter(|event| event.kind == "one_at_a_time_pick")
        .map(|event| (event.ts, serde_json::from_str(&event.detail).unwrap()))
        .collect()
}

fn one_at_09_22(bars: Option<&str>) -> (Vec<Opened>, Vec<(i64, Value)>) {
    let document = deciding(bars, |doc| {
        doc["timing"]["entry"]["at"] = json!("09:22:00");
        doc["one_at_a_time"] = json!({ "pick": "highest_premium", "max_entries": 1 });
        for leg in 0..2 {
            doc["legs"][leg]["strike"] = json!({ "type": "exact_strike", "strike_paise": ATM });
        }
    });
    let (fills, events) = run(&document, None);
    (opened(&fills), picks(&events))
}

fn candidates(at: u64) -> Value {
    json!([
        { "leg": "ce_short", "strike_paise": ATM, "price_paise": ltp(ChainSide::Call, ATM, at) },
        { "leg": "pe_short", "strike_paise": ATM, "price_paise": ltp(ChainSide::Put, ATM, at) },
    ])
}

#[test]
fn a_close_the_capture_missed_is_decided_at_its_next_second_and_the_pick_compares_its_bar_closes() {
    let decided = ms(CHANGED);
    let filled = ms(time!(09:22:02));
    let before = second(time!(09:21:59));
    let (per_second, said) = one_at_09_22(None);
    assert_eq!(
        per_second,
        [(1, ATM as u32, decided, filled, FillReason::Entry)]
    );
    let detail = json!({ "leg": "pe_short", "candidates": candidates(second(CHANGED)) });
    assert_eq!(said, [(decided, detail)]);
    let (on_bars, said) = one_at_09_22(Some("1m"));
    assert_eq!(
        on_bars,
        [(0, ATM as u32, decided, filled, FillReason::Entry)]
    );
    let detail = json!({ "leg": "ce_short", "candidates": candidates(before) });
    assert_eq!(said, [(decided, detail)]);
}

fn stopped_call(bars: Option<&str>) -> Vec<(u16, i64, FillReason)> {
    let document = deciding(bars, |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(20);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let (fills, _) = run(&document, None);
    fills
        .iter()
        .filter(|fill| fill.leg == 0 && fill.reason != FillReason::TimeExit)
        .map(|fill| (fill.leg, fill.decision_ts, fill.reason))
        .collect()
}

#[test]
fn a_stop_stays_judged_per_second_and_its_re_entry_waits_for_the_next_bar_close() {
    let stop = (0, ms(JUMPED), FillReason::StopLoss);
    let entry = (0, ms(time!(09:20)), FillReason::Entry);
    assert_eq!(
        stopped_call(None),
        [entry, stop, (0, ms(time!(09:24:14)), FillReason::ReEntry)]
    );
    assert_eq!(
        stopped_call(Some("1m")),
        [entry, stop, (0, ms(time!(09:25)), FillReason::ReEntry)]
    );
    let at_09_21 = (0, ms(time!(09:21)), FillReason::Entry);
    assert_eq!(
        stopped_call(Some("3m")),
        [at_09_21, stop, (0, ms(time!(09:27)), FillReason::ReEntry)]
    );
}

fn floored_put(bars: Option<&str>) -> Vec<Opened> {
    let document = deciding(bars, |doc| {
        doc["legs"][1]["strike"] = json!({
            "type": "exact_strike", "strike_paise": ATM, "min_premium_paise": 19_000
        });
    });
    let (fills, _) = run(&document, None);
    opened(&fills)
        .into_iter()
        .filter(|row| row.0 == 1)
        .collect()
}

#[test]
fn a_leg_waiting_for_its_premium_floor_is_tried_again_only_at_bar_closes() {
    let put = (
        ltp(ChainSide::Put, ATM, second(time!(09:21:59))),
        ltp(ChainSide::Put, ATM, second(CHANGED)),
    );
    assert_eq!(put, (14_772, 19_204));
    let opened_at =
        |decided, filled| vec![(1, ATM as u32, ms(decided), ms(filled), FillReason::Entry)];
    assert_eq!(floored_put(None), opened_at(CHANGED, time!(09:22:02)));
    assert_eq!(
        floored_put(Some("1m")),
        opened_at(time!(09:23), time!(09:23:01))
    );
}

#[test]
fn a_null_decide_on_bars_runs_byte_for_byte_as_a_strategy_written_before_it() {
    let bench = Bench::examples();
    let written = |document: &Document| {
        let (folder, summary) = bench.run(document, fields(DAY_1, DAY_1));
        summary.unwrap();
        let mut found = BTreeMap::new();
        files_under(folder.path(), folder.path(), &mut found);
        found
    };
    let before = written(&edited(|_| {}));
    let with_null = written(&edited(|doc| doc["timing"]["decide_on_bars"] = Value::Null));
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        with_null.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &before {
        assert!(with_null[name] == *bytes, "{name:?} differs");
    }
}
