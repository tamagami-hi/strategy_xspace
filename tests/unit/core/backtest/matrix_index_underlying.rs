use super::support::*;
use crate::archive::source::opens::take;
use crate::backtest::input::{Extras, RunFields, RunInput};
use crate::backtest::run::run_with;
use crate::backtest::support::{fields, read_only, strategy};
use crate::candles::support::copied;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::support::example_a;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::time;

type Seen = (Date, i64, Side, i64, FillReason);

fn trading(action: &str, edit: impl FnOnce(&mut Value)) -> Document {
    let mut json = serde_json::to_value(document(false, "current")).unwrap();
    json["legs"][0]["action"] = json!(action);
    json["timing"]["exit_time"] = json!("09:15:07");
    edit(&mut json);
    read_only(&json)
}

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn seen(folder: &TempDir) -> Vec<Seen> {
    let (fills, _, _) = rows(folder);
    let at = |ts: i64| ts / 1_000 % 60;
    fills
        .iter()
        .map(|fill| {
            (
                fill.date,
                at(fill.ts),
                fill.side,
                fill.fill_price,
                fill.reason,
            )
        })
        .collect()
}

fn unknowns(folder: &TempDir) -> Vec<Event> {
    let mut events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    events.retain(|event| event.kind == "spot_unknown");
    events
}

fn at_once(case: &str, document: &Document) -> TempDir {
    until(FIRST, Some(0), case, document)
}

fn until(to: Date, fill_delay_seconds: Option<u32>, case: &str, document: &Document) -> TempDir {
    let mut bench = Bench::new(case);
    for session in &mut bench.sessions {
        session.close = time!(09:15:30);
    }
    let fields = RunFields {
        fill_delay_seconds,
        ..fields(FIRST, to)
    };
    let catalogue = bench.catalogue(document, fields);
    let folder = tempfile::tempdir().unwrap();
    let input = RunInput {
        document,
        strategy: strategy(),
        fields,
        brokerage: None,
        archive: &bench.archive,
        tables: bench.tables(),
        catalogue: &catalogue,
        folder: folder.path(),
        store: None,
    };
    let quiet = AtomicBool::new(false);
    run_with(&input, &Extras::default(), &mut |_| {}, &quiet).unwrap();
    folder
}

#[test]
fn an_index_future_stops_and_takes_its_target_on_the_index_s_own_spot() {
    for (action, level, side, price, reason) in [
        ("sell", "stop_loss", Side::Buy, 10_032, FillReason::StopLoss),
        ("buy", "target", Side::Sell, 10_030, FillReason::Target),
    ] {
        let document = trading(action, |doc| {
            doc["legs"][0]["risk"][level] = underlying(10);
        });
        let (folder, result) = Bench::new("regular").run(&document, FIRST);
        result.unwrap();
        assert_eq!(seen(&folder)[1], (FIRST, 6, side, price, reason));
        assert!(unknowns(&folder).is_empty());
    }
}

#[test]
fn a_future_held_overnight_is_judged_from_its_entry_day_s_spot_even_when_filled_at_the_last_frame()
{
    for (stock, first) in [(false, 10_020), (true, 30_020)] {
        for (entry, delay, filled) in [("09:15:04", None, 6), ("09:15:08", Some(0), 8)] {
            let mut json = serde_json::to_value(document(stock, "current")).unwrap();
            json["legs"][0]["action"] = json!("buy");
            json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:06" });
            json["timing"]["entry"]["at"] = json!(entry);
            json["timing"]["exit_time"] = Value::Null;
            json["legs"][0]["risk"]["stop_loss"] = underlying(15);
            let folder = until(NEXT, delay, "regular", &read_only(&json));
            let told: Vec<(Date, i64, FillReason)> = seen(&folder)
                .iter()
                .map(|fill| (fill.0, fill.1, fill.4))
                .take(2)
                .collect();
            assert_eq!(told[0], (FIRST, filled, FillReason::Entry), "{stock}");
            assert_eq!(
                (told[1].0, told[1].2),
                (NEXT, FillReason::StopLoss),
                "{stock} {entry}"
            );
            assert!(unknowns(&folder).is_empty());
            if delay.is_none() {
                assert_eq!((seen(&folder)[1].1, seen(&folder)[1].3), (4, first));
            }
        }
    }
}

#[test]
fn a_re_entered_index_future_measures_its_stop_from_the_spot_at_its_own_entry() {
    let document = trading("sell", |doc| {
        doc["timing"]["exit_time"] = json!("09:15:20");
        doc["timing"]["no_reentry_after"] = json!("09:15:20");
        doc["legs"][0]["risk"]["stop_loss"] = underlying(10);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let folder = at_once("regular", &document);
    let told: Vec<(i64, FillReason)> = seen(&folder).iter().map(|fill| (fill.1, fill.4)).collect();
    assert_eq!(
        told,
        [
            (0, FillReason::Entry),
            (2, FillReason::StopLoss),
            (4, FillReason::ReEntry),
            (6, FillReason::StopLoss),
        ]
    );
}

#[test]
fn an_index_future_filled_where_the_spot_is_unknown_is_not_judged_and_the_day_says_so_once() {
    let document = trading("sell", |doc| {
        doc["selection_price"] = json!("mid");
        doc["legs"][0]["risk"]["stop_loss"] = underlying(10);
    });
    let folder = at_once("zero", &document);
    let reasons: Vec<FillReason> = seen(&folder).iter().map(|fill| fill.4).collect();
    assert_eq!(reasons, [FillReason::Entry, FillReason::TimeExit]);
    let said = unknowns(&folder);
    assert_eq!(said.len(), 1, "{said:?}");
    let detail: Value = serde_json::from_str(&said[0].detail).unwrap();
    assert_eq!(
        detail["why"],
        "the index has no spot at the leg's entry fill, so the leg's levels on the underlying cannot be judged"
    );
}

#[test]
fn an_underlying_level_opens_no_file_an_index_future_does_not_already_read() {
    let files = |level: Value| {
        let mut bench = Bench::new("regular");
        let own = copied(&bench.archive);
        bench.archive = own.path().to_path_buf();
        let document = trading("sell", |doc| doc["legs"][0]["risk"]["stop_loss"] = level);
        take(&bench.archive);
        let (_folder, result) = bench.run(&document, FIRST);
        result.unwrap();
        let read = take(&bench.archive).into_iter();
        read.map(|(file, count)| (file, count.decodes()))
            .collect::<BTreeMap<_, _>>()
    };
    let plain = files(json!({ "type": "points", "value_paise": 9_000 }));
    assert!(!plain.is_empty());
    assert_eq!(files(underlying(9_000)), plain);
}

#[test]
fn an_index_strategy_with_an_option_leg_says_nothing_new() {
    let mut json = example_a();
    json["legs"][0]["risk"]["stop_loss"] = underlying(1);
    let bench = crate::backtest::support::Bench::archive();
    let day = fields(FIRST, FIRST);
    let (folder, result) = bench.run(&read_only(&json), day);
    result.unwrap();
    assert!(unknowns(&folder).is_empty());
}
