use super::leg_risk::bare;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::json;
use time::Time;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 28);
const ATM: i64 = 2_500_000;

fn second(at: Time) -> u64 {
    unix_second(DAY, at)
}

fn quoted(ltp: i64, volume: i64) -> Cell {
    Cell {
        ltp,
        oi: 1_000,
        volume,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

fn atm_call(at: u64) -> Cell {
    if at < second(time!(09:25)) {
        Cell {
            bid: 9_990,
            ask: 10_010,
            ..quoted(5_000, 0)
        }
    } else if at < second(time!(09:29)) {
        quoted(10_000, 10)
    } else if at < second(time!(09:40)) {
        quoted(11_000, 20)
    } else {
        quoted(9_500, 30)
    }
}

fn day() -> tempfile::TempDir {
    let morning = second(time!(09:15))..=second(time!(09:45));
    let close = second(time!(15:15))..=second(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .map(|at| {
            let other = quoted(9_000, 30);
            let rows = [
                (ATM - 10_000, other, other),
                (ATM, atm_call(at), other),
                (ATM + 10_000, other, other),
            ];
            cell_frame(at * 1_000, ATM + 100, &rows)
        })
        .collect();
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    root
}

fn run(document: &Document) -> (Vec<Fill>, Vec<Event>) {
    let bench = Bench::written(day());
    let (folder, summary) = bench.run(document, fields(DAY, DAY));
    summary.unwrap();
    let fills = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills, events)
}

#[test]
fn a_breakout_s_contract_range_leaves_out_the_ltp_it_had_before_its_first_trade() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({
            "type": "range_breakout", "kind": "intraday", "source": { "leg": "ce_short" },
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 0 },
            "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
    });
    let (_, events) = run(&document);
    let breakouts: Vec<(i64, String)> = events
        .into_iter()
        .filter(|event| event.kind == "breakout")
        .map(|event| (event.ts, event.detail))
        .collect();
    assert_eq!(
        breakouts,
        [(
            second(time!(09:40)) as i64 * 1_000,
            r#"{"high_paise":11000,"low_paise":10000}"#.to_string()
        )]
    );
}

#[test]
fn a_condition_on_an_option_s_ltp_waits_for_the_contract_s_first_trade() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:16:00", "15:00:00"] });
        doc["entry"] = json!({
            "type": "condition", "expr": "option(\"atm\", \"CE\").ltp > 0", "max_entries": 1
        });
    });
    let (fills, _) = run(&document);
    let decided: Vec<i64> = fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| fill.decision_ts)
        .collect();
    let entry = second(time!(09:25)) as i64 * 1_000;
    assert_eq!(decided, [entry, entry]);
}
