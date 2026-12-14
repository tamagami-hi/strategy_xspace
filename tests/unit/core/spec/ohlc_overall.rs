use crate::backtest::support::edited;
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, BELOW, Bench, Judged, OPEN, PREMIUM, Priced, moment};
use serde_json::{Value, json};

const CALL: u16 = 0;
const PUT: u16 = 1;
const LEVEL: i64 = 15_000;

type Seen = (u64, u16, Side, i64, FillReason);

struct Run {
    seen: Vec<Seen>,
    loss: i64,
    premium: i64,
    between: Vec<Value>,
}

fn stopped(check_on: Value) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["risk"]["target"] = Value::Null;
        }
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "premium_pct", "value": 50 },
            "target": null,
            "check_on": check_on
        });
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["exit_conditions"] = json!([]);
    })
}

fn run(document: Document, minute: Priced, judged: Judged) -> Run {
    let flat = (BELOW, PREMIUM);
    let minutes = [[flat, flat, flat, (ABOVE, PREMIUM)], minute, [minute[3]; 4]];
    let bench = Bench::new(document, &minutes);
    let mut strategy = bench.strategy(judged);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    let signed = |fill: &crate::results::fills::Fill| match fill.side {
        Side::Buy => fill.fill_price * fill.quantity,
        Side::Sell => -fill.fill_price * fill.quantity,
    };
    let entries = sim.fills().iter().filter(|fill| fill.opens);
    Run {
        seen: sim
            .fills()
            .iter()
            .map(|fill| {
                let second = (fill.ts / 1_000) as u64;
                (second, fill.leg, fill.side, fill.fill_price, fill.reason)
            })
            .collect(),
        loss: sim.fills().iter().map(signed).sum(),
        premium: entries.map(|fill| fill.fill_price * fill.quantity).sum(),
        between: sim
            .events()
            .iter()
            .filter(|event| event.kind == "order")
            .filter_map(|event| {
                let detail: Value = serde_json::from_str(&event.detail).ok()?;
                let exits = detail.get("reason")? != "entry";
                detail.get("between").filter(|_| exits).cloned()
            })
            .collect(),
    }
}

fn bought_back(second: u64, paise: i64) -> Vec<Seen> {
    let at = OPEN + 60;
    vec![
        (at, CALL, Side::Sell, PREMIUM, FillReason::Entry),
        (at, PUT, Side::Sell, PREMIUM, FillReason::Entry),
        (second, CALL, Side::Buy, paise, FillReason::OverallSl),
        (second, PUT, Side::Buy, paise, FillReason::OverallSl),
    ]
}

fn passing() -> Priced {
    [
        (ABOVE, PREMIUM),
        (ABOVE, 12_000),
        (ABOVE, 16_000),
        (ABOVE, 16_000),
    ]
}

fn ltp() -> Value {
    json!({ "type": "ltp" })
}

#[test]
fn an_overall_stop_passed_between_two_frames_fills_the_book_at_its_level() {
    let done = run(stopped(ltp()), passing(), Judged::EveryFrame);
    assert_eq!(done.seen, bought_back(OPEN + 105, LEVEL));
    assert_eq!(done.loss, done.premium / 2);
    let from = (OPEN + 90) * 1_000;
    let crossed = json!({ "from_ms": from, "fraction": 0.75 });
    assert_eq!(done.between, vec![crossed.clone(), crossed]);
}

#[test]
fn an_overall_stop_the_minutes_open_gapped_through_fills_at_the_open() {
    let done = run(stopped(ltp()), [(ABOVE, 16_000); 4], Judged::EveryFrame);
    assert_eq!(done.seen, bought_back(OPEN + 75, 16_000));
    assert!(done.between.is_empty());
}

#[test]
fn an_overall_stop_on_seconds_fills_at_the_second_that_passed_it() {
    let done = run(stopped(ltp()), passing(), Judged::Seconds);
    assert_eq!(done.seen, bought_back(OPEN + 105, 16_000));
    assert!(done.between.is_empty());
}

#[test]
fn an_overall_stop_on_a_candle_close_fills_at_the_close() {
    let close = json!({ "type": "candle_close", "timeframe": "1m" });
    let minute = [
        (ABOVE, PREMIUM),
        (ABOVE, 12_000),
        (ABOVE, 14_000),
        (ABOVE, 16_000),
    ];
    let done = run(stopped(close), minute, Judged::EveryFrame);
    assert_eq!(done.seen, bought_back(OPEN + 120, 16_000));
    assert!(done.between.is_empty());
}

fn leg_stopped() -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["risk"]["target"] = Value::Null;
        }
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 30 });
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "mtm", "value_paise": -600_000 },
            "target": null,
            "check_on": ltp()
        });
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["exit_conditions"] = json!([]);
    })
}

#[test]
fn an_overall_stop_in_a_point_whose_book_changed_has_no_crossing_and_fills_at_the_frame() {
    let flat = (BELOW, PREMIUM);
    let rising = [
        (ABOVE, PREMIUM),
        (ABOVE, 12_000),
        (ABOVE, 12_500),
        (ABOVE, 20_000),
    ];
    let minutes = [[flat, flat, flat, (ABOVE, PREMIUM)], rising, [rising[3]; 4]];
    let bench = Bench::new(leg_stopped(), &minutes);
    let mut strategy = bench.strategy(Judged::EveryFrame);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    let seen: Vec<Seen> = sim
        .fills()
        .iter()
        .map(|fill| {
            let second = (fill.ts / 1_000) as u64;
            (second, fill.leg, fill.side, fill.fill_price, fill.reason)
        })
        .collect();
    let stopped_out = seen
        .iter()
        .find(|fill| fill.4 == FillReason::OverallSl)
        .copied();
    assert_eq!(
        stopped_out,
        Some((OPEN + 120, PUT, Side::Buy, 20_000, FillReason::OverallSl)),
        "{seen:?}"
    );
}
