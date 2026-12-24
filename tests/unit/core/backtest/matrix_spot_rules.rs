use super::support::*;
use crate::backtest::support::read_only;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use serde_json::{Value, json};
use time::Date;

const KINDS: [(&str, bool, &str); 3] = [
    ("an index future", false, "future"),
    ("a stock future", true, "future"),
    ("a stock's equity", true, "equity"),
];

fn trading((_, stock, instrument): (&str, bool, &str)) -> Value {
    let mut json = serde_json::to_value(document(stock, "current")).unwrap();
    if instrument == "equity" {
        json["legs"][0]["instrument"] = json!({ "type": "equity" });
    }
    json["legs"][0]["action"] = json!("buy");
    json["timing"]["exit_time"] = json!("09:15:20");
    json["timing"]["no_reentry_after"] = json!("09:15:20");
    json
}

type Seen = (Date, i64, FillReason);

fn ran(kind: (&str, bool, &str), json: &Value) -> (Vec<Seen>, Vec<Event>) {
    let bench = match kind.2 {
        "equity" => Bench::with_equity("regular"),
        _ => Bench::new("regular"),
    };
    let (folder, result) = bench.run(&read_only(json), NEXT);
    result.unwrap();
    let fills = rows(&folder).0;
    let seen = fills
        .iter()
        .map(|fill| (fill.date, fill.ts / 1_000 % 60, fill.reason));
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (seen.collect(), events)
}

#[test]
fn every_kind_of_leg_enters_on_an_expression_over_its_underlying_s_spot() {
    for kind in KINDS {
        for (expr, day) in [
            ("spot > 1", FIRST),
            ("ema(spot, 2) > 0", FIRST),
            ("highest(spot, 4s) > 0", FIRST),
            ("opening_range(spot, 09:15:00, 09:15:03).high > 0", FIRST),
            ("bar(spot, \"1d\").close > 0", NEXT),
            ("pivot(spot, \"classic\").p > 0", NEXT),
        ] {
            let mut json = trading(kind);
            json["timing"]["entry"] = json!({ "between": ["09:15:00", "09:15:08"] });
            json["entry"] = json!({ "type": "condition", "expr": expr, "max_entries": 1 });
            let (seen, _) = ran(kind, &json);
            let first = seen.first().map(|fill| (fill.0, fill.2));
            assert_eq!(first, Some((day, FillReason::Entry)), "{} {expr}", kind.0);
        }
    }
}

#[test]
fn every_kind_of_leg_leaves_on_an_expression_over_its_underlying_s_spot() {
    for kind in KINDS {
        let mut json = trading(kind);
        json["exit_conditions"] = json!([{ "exit": "all", "expr": "spot > 1" }]);
        let (seen, _) = ran(kind, &json);
        assert_eq!(seen[1], (FIRST, 4, FillReason::Signal), "{}", kind.0);
    }
}

fn breaking(kind: (&str, bool, &str), drawn: &str) -> Value {
    let mut json = trading(kind);
    let opens = json!({ "open": [json["legs"][0]["id"]] });
    json["timing"]["entry"] = json!({ "between": ["09:15:04", "09:15:08"] });
    json["entry"] = json!({
        "type": "range_breakout", "kind": drawn, "source": "spot",
        "range_start": "09:15:00", "range_end": "09:15:04",
        "breakout": "high", "buffer": { "type": "points", "value_paise": 1 },
        "on_high": opens, "on_low": { "open": [] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    });
    if drawn == "btst" {
        json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:06" });
        json["timing"]["exit_time"] = Value::Null;
        json["timing"]["no_reentry_after"] = Value::Null;
    }
    json
}

#[test]
fn a_stock_s_future_and_equity_break_out_of_their_stock_s_range_of_today_and_of_the_day_before() {
    for kind in [KINDS[1], KINDS[2]] {
        for (drawn, day) in [("intraday", FIRST), ("btst", NEXT)] {
            let (seen, events) = ran(kind, &breaking(kind, drawn));
            assert_eq!(seen[0], (day, 6, FillReason::Entry), "{} {drawn}", kind.0);
            let unknown = events.iter().filter(|event| event.kind == "range_unknown");
            let unknown: Vec<Date> = unknown.map(|event| event.date).collect();
            let first_has_no_day_before = [FIRST].repeat(usize::from(drawn == "btst"));
            assert_eq!(unknown, first_has_no_day_before);
        }
    }
}
