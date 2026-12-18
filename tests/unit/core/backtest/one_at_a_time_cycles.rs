use super::leg_risk::bare;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use serde_json::json;
use time::Time;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 28);
const ATM: i64 = 2_500_000;

fn second(at: Time) -> u64 {
    unix_second(DAY, at)
}

fn quoted(ltp: i64) -> Cell {
    Cell {
        ltp,
        oi: 1_000,
        volume: 10,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

fn call_stopped_every_four_seconds(at: u64) -> Cell {
    let start = second(time!(09:20));
    match at.checked_sub(start).map(|since| since % 4) {
        Some(2) => quoted(7_100),
        _ => quoted(6_000),
    }
}

fn day() -> tempfile::TempDir {
    let morning = second(time!(09:15))..=second(time!(09:45));
    let close = second(time!(15:15))..=second(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .map(|at| {
            let other = quoted(9_000);
            let rows = [
                (ATM - 10_000, other, other),
                (ATM, call_stopped_every_four_seconds(at), quoted(5_000)),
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

fn run(most: u32) -> (Vec<Fill>, Vec<Event>) {
    let document = bare(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["strike"] = json!({ "type": "exact_strike", "strike_paise": ATM });
        }
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 1_000 });
        doc["one_at_a_time"] = json!({ "pick": "highest_premium", "max_entries": most });
    });
    let bench = Bench::written(day());
    let (folder, summary) = bench.run(&document, fields(DAY, DAY));
    summary.unwrap();
    let fills = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills, events)
}

#[test]
fn the_cap_stops_the_day_at_its_number_of_opens_across_the_legs() {
    for most in [1, 3] {
        let (fills, events) = run(most);
        let opens: Vec<(u16, FillReason)> = fills
            .iter()
            .filter(|fill| fill.opens)
            .map(|fill| (fill.leg, fill.reason))
            .collect();
        let mut expected = vec![(0, FillReason::Entry)];
        expected.extend(vec![(0, FillReason::ReEntry); most as usize - 1]);
        assert_eq!(opens, expected, "max_entries {most}");
        let picked = events
            .iter()
            .filter(|event| event.kind == "one_at_a_time_pick")
            .count();
        assert_eq!(picked, most as usize);
        let held = fills.iter().fold((0i64, 0i64), |(now, most), fill| {
            let now = now + if fill.opens { 1 } else { -1 };
            (now, most.max(now))
        });
        assert_eq!(held, (0, 1));
    }
}
