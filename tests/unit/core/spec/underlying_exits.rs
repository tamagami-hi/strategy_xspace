use crate::backtest::support::edited;
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, BELOW, Bench, HIGHER, Judged, OPEN, PREMIUM, Priced, moment};
use serde_json::{Value, json};

const CALL: u16 = 0;
const PUT: u16 = 1;
const RISEN: i64 = 10_400;

type Seen = (u64, u16, Side, i64, FillReason);

fn levels(call: Value, put: Value) -> Document {
    levels_with(call, put, |_| {})
}

fn levels_with(call: Value, put: Value, edit: impl FnOnce(&mut Value)) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
        }
        doc["legs"][0]["risk"]["stop_loss"] = call;
        doc["legs"][1]["risk"]["target"] = put;
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["exit_conditions"] = json!([]);
        edit(doc);
    })
}

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn moved(spot: i64) -> Vec<Priced> {
    let flat = (BELOW, PREMIUM);
    let minute = [
        (ABOVE, PREMIUM),
        (ABOVE + 10_000, PREMIUM),
        (spot, RISEN),
        (spot, RISEN),
    ];
    vec![[flat, flat, flat, (ABOVE, PREMIUM)], minute, [minute[3]; 4]]
}

fn fills(document: Document, minutes: &[Priced]) -> Vec<Seen> {
    let bench = Bench::new(document, minutes);
    let mut strategy = bench.strategy(Judged::Seconds);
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

#[test]
fn a_sold_call_stops_and_a_sold_put_takes_its_target_when_the_underlying_rises_by_their_move() {
    let document = levels(underlying(15_000), underlying(15_000));
    let mut expected = entered();
    expected.extend([
        (OPEN + 105, CALL, Side::Buy, RISEN, FillReason::StopLoss),
        (OPEN + 105, PUT, Side::Buy, RISEN, FillReason::Target),
    ]);
    assert_eq!(fills(document, &moved(HIGHER)), expected);
}

#[test]
fn a_rise_short_of_the_move_exits_nothing() {
    let document = levels(underlying(25_000), underlying(25_000));
    assert_eq!(fills(document, &moved(HIGHER)), entered());
}

#[test]
fn a_fall_stops_neither_the_sold_call_nor_reaches_the_sold_put_s_target() {
    let document = levels(underlying(15_000), underlying(15_000));
    assert_eq!(fills(document, &moved(BELOW - 20_000)), entered());
}

#[test]
fn an_underlying_stop_trails_in_underlying_points_and_never_loosens() {
    let document = levels_with(underlying(15_000), Value::Null, |doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["trailing"] = json!({
            "x": { "type": "underlying", "value_paise": 10_000 },
            "y": { "type": "underlying", "value_paise": 10_000 }
        });
    });
    let flat = (BELOW, PREMIUM);
    let minutes = vec![
        [flat, flat, flat, (ABOVE, PREMIUM)],
        [
            (ABOVE + 20_000, 11_000),
            (ABOVE + 20_000, 11_000),
            (ABOVE + 5_000, 10_200),
            (ABOVE + 4_000, 10_100),
        ],
    ];
    let mut expected = vec![
        (OPEN + 60, CALL, Side::Buy, PREMIUM, FillReason::Entry),
        (OPEN + 60, PUT, Side::Sell, PREMIUM, FillReason::Entry),
    ];
    expected.push((OPEN + 105, CALL, Side::Sell, 10_200, FillReason::Trail));
    assert_eq!(fills(document, &minutes), expected);
}
