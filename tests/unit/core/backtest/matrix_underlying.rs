use super::support::*;
use crate::backtest::support::read_only;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use tempfile::TempDir;
use time::Date;

type Seen = (Date, i64, Side, i64, FillReason);

fn trading(instrument: &Value, action: &str, edit: impl FnOnce(&mut Value)) -> Document {
    let mut json = serde_json::to_value(document(true, "current")).unwrap();
    json["legs"][0]["instrument"] = instrument.clone();
    json["legs"][0]["action"] = json!(action);
    json["timing"]["exit_time"] = json!("09:15:07");
    edit(&mut json);
    read_only(&json)
}

fn legs() -> [(Value, i64); 2] {
    [
        (json!({ "type": "future", "slot": "current" }), 30_000),
        (json!({ "type": "equity" }), 20_000),
    ]
}

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn ran(document: &Document, to: Date) -> (TempDir, Vec<Seen>) {
    let mut bench = Bench::with_equity("regular");
    bench.archive = bench.archive.join("stock-only");
    let (folder, result) = bench.run(document, to);
    result.unwrap();
    let (fills, _, _) = rows(&folder);
    let at = |fill: &Fill| fill.ts / 1_000 % 60;
    let seen = fills
        .iter()
        .map(|fill| (fill.date, at(fill), fill.side, fill.fill_price, fill.reason))
        .collect();
    (folder, seen)
}

fn said(folder: &TempDir) -> usize {
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let unknown = events.iter().filter(|event| event.kind == "spot_unknown");
    unknown.count()
}

#[test]
fn a_sold_future_and_a_sold_stock_stop_when_the_cash_price_rises_by_the_move() {
    for (instrument, base) in legs() {
        let document = trading(&instrument, "sell", |doc| {
            doc["legs"][0]["risk"]["stop_loss"] = underlying(10);
        });
        let (folder, seen) = ran(&document, FIRST);
        assert_eq!(
            seen,
            [
                (FIRST, 2, Side::Sell, base + 10, FillReason::Entry),
                (FIRST, 6, Side::Buy, base + 32, FillReason::StopLoss),
            ]
        );
        assert_eq!(said(&folder), 0);
    }
}

#[test]
fn a_bought_future_and_a_bought_stock_take_their_target_on_the_same_rise() {
    for (instrument, base) in legs() {
        let document = trading(&instrument, "buy", |doc| {
            doc["legs"][0]["risk"]["target"] = underlying(10);
        });
        let (_, seen) = ran(&document, FIRST);
        assert_eq!(
            seen[1],
            (FIRST, 6, Side::Sell, base + 30, FillReason::Target)
        );
    }
}

#[test]
fn a_level_measured_from_the_entry_day_s_cash_price_is_judged_the_next_day() {
    let [future, equity] = legs();
    for ((instrument, base), second, risen) in [(future, 4, 20), (equity, 2, 10)] {
        let document = trading(&instrument, "buy", |doc| {
            doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:06" });
            doc["timing"]["entry"]["at"] = json!("09:15:04");
            doc["timing"]["exit_time"] = Value::Null;
            doc["legs"][0]["risk"]["stop_loss"] = underlying(15);
        });
        let (folder, seen) = ran(&document, NEXT);
        assert_eq!(
            seen[..2],
            [
                (FIRST, 6, Side::Buy, base + 32, FillReason::Entry),
                (NEXT, second, Side::Sell, base + risen, FillReason::StopLoss),
            ]
        );
        assert_eq!(said(&folder), 0);
    }
}
