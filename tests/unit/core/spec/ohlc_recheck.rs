use crate::backtest::support::edited;
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, BELOW, Bench, HIGHER, Judged, OPEN, PREMIUM, Priced, moment};
use serde_json::{Value, json};

const CALL: u16 = 0;
const PUT: u16 = 1;

type Seen = (u64, u16, Side, i64, FillReason);

fn entering(condition: &str, reentry: Value) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = reentry.clone();
            doc["legs"][leg]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
        doc["exit_conditions"] = json!([]);
    })
}

struct Walked {
    fills: Vec<Seen>,
    withdrawn: Vec<u64>,
}

fn walked(document: Document, minutes: &[Priced]) -> Walked {
    let bench = Bench::new(document, minutes);
    let mut strategy = bench.strategy(Judged::EveryFrame);
    let (mut sim, mut view) = (bench.candle_sim(), bench.view());
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        let before = moment(second, sim.realised());
        strategy.recheck(&view, &mut sim, before);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    let fills = sim
        .fills()
        .iter()
        .map(|fill| {
            let second = (fill.ts / 1_000) as u64;
            (second, fill.leg, fill.side, fill.fill_price, fill.reason)
        })
        .collect();
    let withdrawn = sim
        .events()
        .iter()
        .filter(|event| event.kind == "order_withdrawn")
        .map(|event| (event.ts / 1_000) as u64)
        .collect();
    Walked { fills, withdrawn }
}

fn sold(second: u64, paise: i64, reason: FillReason) -> Vec<Seen> {
    vec![
        (second, CALL, Side::Sell, paise, reason),
        (second, PUT, Side::Sell, paise, reason),
    ]
}

fn at(spot: i64, premium: i64) -> (i64, i64) {
    (spot, premium)
}

#[test]
fn an_unplaced_entry_false_at_the_next_frame_does_not_fill_and_waits_for_its_next_rise() {
    let minutes = [
        [
            at(BELOW, PREMIUM),
            at(BELOW, PREMIUM),
            at(ABOVE, PREMIUM),
            at(BELOW, 11_000),
        ],
        [
            at(BELOW, PREMIUM),
            at(ABOVE, PREMIUM),
            at(ABOVE, 12_000),
            at(ABOVE, 12_000),
        ],
        [at(ABOVE, 12_000); 4],
    ];
    let seen = walked(entering("spot > 25000 and true", Value::Null), &minutes);
    assert_eq!(seen.fills, sold(OPEN + 105, 12_000, FillReason::Entry));
    assert_eq!(seen.withdrawn, vec![OPEN + 60, OPEN + 60]);
}

#[test]
fn an_entry_rising_at_a_minutes_open_fills_at_the_next_frame_only_if_it_still_holds() {
    let minutes = [
        [at(BELOW, PREMIUM); 4],
        [
            at(ABOVE, PREMIUM),
            at(BELOW, 11_000),
            at(BELOW, PREMIUM),
            at(BELOW, PREMIUM),
        ],
        [
            at(ABOVE, PREMIUM),
            at(ABOVE, 12_500),
            at(ABOVE, 12_500),
            at(ABOVE, 12_500),
        ],
        [at(ABOVE, 12_500); 4],
    ];
    let seen = walked(entering("spot > 25000", Value::Null), &minutes);
    assert_eq!(seen.fills, sold(OPEN + 150, 12_500, FillReason::Entry));
    assert_eq!(seen.withdrawn, vec![OPEN + 90, OPEN + 90]);
}

#[test]
fn a_crossing_is_rechecked_as_the_side_it_crossed_to() {
    let minutes = [
        [
            at(BELOW, PREMIUM),
            at(ABOVE, PREMIUM),
            at(ABOVE, 11_500),
            at(ABOVE, 11_500),
        ],
        [at(ABOVE, 11_500); 4],
    ];
    let condition = "spot crosses_above 25000 and true";
    let seen = walked(entering(condition, Value::Null), &minutes);
    assert_eq!(seen.fills, sold(OPEN + 45, 11_500, FillReason::Entry));
    assert!(seen.withdrawn.is_empty());
}

#[test]
fn a_reentry_at_cost_is_withdrawn_when_the_price_leaves_cost_by_the_next_frame_and_rearmed() {
    let minutes = [
        [
            at(BELOW, PREMIUM),
            at(BELOW, PREMIUM),
            at(BELOW, PREMIUM),
            at(ABOVE, PREMIUM),
        ],
        [
            at(ABOVE, PREMIUM),
            at(ABOVE, 13_000),
            at(ABOVE, 9_500),
            at(ABOVE, 11_000),
        ],
        [
            at(ABOVE, 9_800),
            at(ABOVE, 9_700),
            at(ABOVE, 9_700),
            at(ABOVE, 9_700),
        ],
        [at(ABOVE, 9_700); 4],
    ];
    let reentry = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
    let seen = walked(entering("spot > 25000", reentry), &minutes);
    let mut expected = sold(OPEN + 60, PREMIUM, FillReason::Entry);
    expected.extend([
        (OPEN + 90, CALL, Side::Buy, 12_500, FillReason::StopLoss),
        (OPEN + 90, PUT, Side::Buy, 12_500, FillReason::StopLoss),
    ]);
    expected.extend(sold(OPEN + 150, 9_700, FillReason::ReEntry));
    assert_eq!(seen.fills, expected);
    assert_eq!(seen.withdrawn, vec![OPEN + 120, OPEN + 120]);
}

fn waiting_for(entry: Value, momentum: Value) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["momentum"] = momentum.clone();
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = entry;
        doc["exit_conditions"] = json!([{ "expr": "spot > 99999", "exit": "all" }]);
    })
}

fn rising_then_falling_back() -> [Priced; 3] {
    [
        [
            at(ABOVE, 11_000),
            at(ABOVE, 10_500),
            at(ABOVE, 11_200),
            at(ABOVE, 11_500),
        ],
        [at(ABOVE, 11_500); 4],
        [at(ABOVE, 11_500); 4],
    ]
}

#[test]
fn a_momentum_entry_is_withdrawn_when_its_move_is_undone_by_the_next_frame() {
    let entry = json!({ "type": "at_time" });
    let momentum = json!({ "type": "points_up", "value": 1_000 });
    let seen = walked(waiting_for(entry, momentum), &rising_then_falling_back());
    assert_eq!(seen.fills, sold(OPEN + 60, 11_500, FillReason::Entry));
    assert_eq!(seen.withdrawn, vec![OPEN + 30, OPEN + 30]);
}

#[test]
fn an_overall_momentum_entry_is_withdrawn_when_the_combined_premium_falls_back() {
    let entry = json!({
        "type": "overall_momentum", "on": "combined_premium",
        "move": "points_up", "value_paise": 2_000
    });
    let seen = walked(waiting_for(entry, Value::Null), &rising_then_falling_back());
    assert_eq!(seen.fills, sold(OPEN + 60, 11_500, FillReason::Entry));
    assert_eq!(seen.withdrawn, vec![OPEN + 30, OPEN + 30]);
}

#[test]
fn a_breakout_is_withdrawn_when_the_spot_is_back_inside_its_trigger_and_fires_again_later() {
    let entry = json!({
        "type": "range_breakout", "kind": "intraday", "source": "spot",
        "range_start": "09:15:00", "range_end": "09:16:00",
        "breakout": "high", "buffer": { "type": "points", "value_paise": 500 },
        "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    });
    let minutes = [
        [
            at(BELOW, PREMIUM),
            at(ABOVE, PREMIUM),
            at(ABOVE, PREMIUM),
            at(ABOVE, PREMIUM),
        ],
        [
            at(HIGHER, 11_000),
            at(ABOVE, 12_000),
            at(HIGHER, 11_000),
            at(HIGHER, 13_000),
        ],
        [at(HIGHER, 13_000); 4],
    ];
    let seen = walked(waiting_for(entry, Value::Null), &minutes);
    assert_eq!(
        seen.fills,
        vec![(OPEN + 120, CALL, Side::Sell, 13_000, FillReason::Entry)]
    );
    assert_eq!(seen.withdrawn, vec![OPEN + 90]);
}
