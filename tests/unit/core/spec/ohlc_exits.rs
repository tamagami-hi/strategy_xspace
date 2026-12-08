use crate::backtest::support::edited;
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, BELOW, Bench, Judged, OPEN, PREMIUM, Priced, moment};
use serde_json::{Value, json};

const CALL: u16 = 0;
const PUT: u16 = 1;
const STOP: i64 = 12_500;

type Seen = (u64, u16, Side, i64, FillReason);

fn exiting(stop: bool, exit: Option<&str>) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = match stop {
                true => json!({ "type": "pct", "value": 25 }),
                false => Value::Null,
            };
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["exit_conditions"] = json!(exit.map_or(Vec::new(), |expr| vec![
            json!({ "expr": expr, "exit": "all" })
        ]));
    })
}

fn entered_then(minute: Priced) -> Vec<Priced> {
    let flat = (BELOW, PREMIUM);
    let last = minute[3];
    vec![[flat, flat, flat, (ABOVE, PREMIUM)], minute, [last; 4]]
}

fn fills(document: Document, minutes: &[Priced], judged: Judged) -> Vec<Seen> {
    let bench = Bench::new(document, minutes);
    let mut strategy = bench.strategy(judged);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    sim.fills()
        .iter()
        .map(|fill| {
            let second = (fill.ts / 1_000) as u64;
            (second, fill.leg, fill.side, fill.fill_price, fill.reason)
        })
        .collect()
}

fn entered() -> Vec<Seen> {
    let at = OPEN + 60;
    vec![
        (at, CALL, Side::Sell, PREMIUM, FillReason::Entry),
        (at, PUT, Side::Sell, PREMIUM, FillReason::Entry),
    ]
}

fn bought_back(second: u64, paise: i64, reason: FillReason) -> Vec<Seen> {
    let mut expected = entered();
    expected.extend([
        (second, CALL, Side::Buy, paise, reason),
        (second, PUT, Side::Buy, paise, reason),
    ]);
    expected
}

#[test]
fn a_leg_stop_passed_between_two_frames_fills_at_its_level() {
    let minute = [
        (ABOVE, PREMIUM),
        (ABOVE, 11_000),
        (ABOVE, 14_000),
        (ABOVE, 14_000),
    ];
    let seen = fills(
        exiting(true, None),
        &entered_then(minute),
        Judged::EveryFrame,
    );
    assert_eq!(seen, bought_back(OPEN + 105, STOP, FillReason::StopLoss));
}

#[test]
fn a_leg_stop_the_minutes_open_gapped_through_fills_at_the_open() {
    let minute = [(ABOVE, 14_000); 4];
    let seen = fills(
        exiting(true, None),
        &entered_then(minute),
        Judged::EveryFrame,
    );
    assert_eq!(seen, bought_back(OPEN + 75, 14_000, FillReason::StopLoss));
}

#[test]
fn a_leg_stop_on_seconds_fills_at_the_second_that_passed_it() {
    let minute = [
        (ABOVE, PREMIUM),
        (ABOVE, 11_000),
        (ABOVE, 14_000),
        (ABOVE, 14_000),
    ];
    let seen = fills(exiting(true, None), &entered_then(minute), Judged::Seconds);
    assert_eq!(seen, bought_back(OPEN + 105, 14_000, FillReason::StopLoss));
}

fn crossing_minute() -> Priced {
    let (before, after) = (2_510_000, 2_513_000);
    [
        (before, PREMIUM),
        (before, PREMIUM),
        (after, 13_000),
        (after, 13_000),
    ]
}

fn signal(exit: &str, judged: Judged) -> Vec<Seen> {
    let document = exiting(false, Some(exit));
    fills(document, &entered_then(crossing_minute()), judged)
}

const SERIES: &str = "spot[1] + 10";

#[test]
fn a_crossing_of_two_series_fills_where_their_difference_reached_zero() {
    let at_the_crossing = bought_back(OPEN + 105, 11_000, FillReason::Signal);
    let crosses = format!("spot crosses_above {SERIES}");
    assert_eq!(signal(&crosses, Judged::EveryFrame), at_the_crossing);
    let compared = format!("spot > {SERIES}");
    assert_eq!(signal(&compared, Judged::EveryFrame), at_the_crossing);
}

#[test]
fn a_condition_against_a_constant_fills_where_it_crossed_and_on_seconds_at_its_frame() {
    let at_the_crossing = bought_back(OPEN + 105, 11_000, FillReason::Signal);
    assert_eq!(signal("spot > 25110", Judged::EveryFrame), at_the_crossing);
    let at_the_frame = bought_back(OPEN + 105, 13_000, FillReason::Signal);
    let crosses = format!("spot crosses_above {SERIES}");
    assert_eq!(signal(&crosses, Judged::Seconds), at_the_frame);
}

#[test]
fn an_and_fills_where_its_last_part_crossed_and_an_or_where_its_first_did() {
    let one_third_along = bought_back(OPEN + 105, 10_000 + 3_000 / 3, FillReason::Signal);
    let both = "spot > 25105 and spot > 25110";
    assert_eq!(signal(both, Judged::EveryFrame), one_third_along);
    let one_sixth_along = bought_back(OPEN + 105, 10_000 + 3_000 / 6, FillReason::Signal);
    let either = "spot > 25110 or spot > 25105";
    assert_eq!(signal(either, Judged::EveryFrame), one_sixth_along);
}
