use super::leg_risk::bare;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const NO_ENTRY_PRICE: Date = date!(2026 - 10 - 20);

fn ms(at: Time) -> i64 {
    unix_second(NO_ENTRY_PRICE, at) as i64 * 1000
}

type Fills = Vec<(i64, i64, u16, Side, i64, &'static str)>;

fn run(cancel: Option<i64>) -> (Fills, Vec<(i64, String)>) {
    let document = edited(|json| {
        json["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_499_900 });
        json["on_unresolved_leg"] = Value::from("skip_leg");
        if let Some(seconds) = cancel {
            json["unfilled_entry_cancel_seconds"] = json!(seconds);
        }
    });
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&document, fields(NO_ENTRY_PRICE, NO_ENTRY_PRICE));
    summary.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let fills = fills
        .iter()
        .map(|f| {
            (
                f.ts,
                f.decision_ts,
                f.leg,
                f.side,
                f.fill_price,
                f.reason.name(),
            )
        })
        .collect();
    let cancelled = events
        .into_iter()
        .filter(|e| e.kind == "entry_cancelled")
        .map(|e| (e.ts, e.detail))
        .collect();
    (fills, cancelled)
}

#[test]
fn an_entry_with_a_leg_unfilled_after_its_seconds_is_cancelled_and_what_filled_is_closed() {
    let entered = (
        ms(time!(09:20:01)),
        ms(time!(09:20:00)),
        1,
        Side::Sell,
        9_790,
        "entry",
    );
    let closed = (
        ms(time!(15:15:01)),
        ms(time!(15:15:00)),
        1,
        Side::Buy,
        9_030,
    );
    let (plain, none) = run(None);
    assert_eq!(
        plain,
        [
            entered,
            (
                closed.0,
                closed.1,
                closed.2,
                closed.3,
                closed.4,
                "time_exit"
            )
        ]
    );
    assert_eq!(none, []);
    let (late, none) = run(Some(30_000));
    assert_eq!(late, plain);
    assert_eq!(none, []);
    let (cancelled, events) = run(Some(30));
    assert_eq!(
        cancelled,
        [
            entered,
            (
                closed.0,
                closed.1,
                closed.2,
                closed.3,
                closed.4,
                "entry_cancelled"
            )
        ]
    );
    assert_eq!(
        events,
        [(
            ms(time!(15:15:00)),
            r#"{"after_seconds":30,"legs":["ce_short","pe_short"],"unfilled":["ce_short"]}"#
                .to_string()
        )]
    );
}

const DAY: Date = date!(2026 - 10 - 28);
const ATM: i64 = 2_500_000;

fn on_day(at: Time) -> u64 {
    unix_second(DAY, at)
}

fn quoted(ltp: i64, oi: i64) -> Cell {
    Cell {
        ltp,
        oi,
        volume: 30,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

fn spot_at(at: u64) -> i64 {
    let above =
        (on_day(time!(09:16))..on_day(time!(09:17))).contains(&at) || at >= on_day(time!(09:18));
    if above { ATM + 200 } else { ATM + 50 }
}

fn put_open_interest(at: u64) -> i64 {
    if at < on_day(time!(09:17:30)) {
        0
    } else {
        1_000
    }
}

fn two_edges() -> tempfile::TempDir {
    let morning = on_day(time!(09:15))..=on_day(time!(09:45));
    let close = on_day(time!(15:15))..=on_day(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .map(|at| {
            let other = quoted(9_000, 1_000);
            let rows = [
                (ATM - 10_000, other, other),
                (
                    ATM,
                    quoted(10_000, 1_000),
                    quoted(9_500, put_open_interest(at)),
                ),
                (ATM + 10_000, other, other),
            ];
            cell_frame(at * 1_000, spot_at(at), &rows)
        })
        .collect();
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    root
}

type Traded = Vec<(i64, u16, bool, &'static str)>;

fn entries(most: u32) -> (Traded, Vec<(u16, &'static str)>) {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:16:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25001", "max_entries": most });
        doc["unfilled_entry_cancel_seconds"] = json!(10);
    });
    let bench = Bench::written(two_edges());
    let (folder, summary) = bench.run(&document, fields(DAY, DAY));
    summary.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let fills = fills
        .iter()
        .map(|f| (f.decision_ts, f.leg, f.opens, f.reason.name()))
        .collect();
    let trades = trades
        .iter()
        .map(|t| (t.leg, t.exit_reason.name()))
        .collect();
    (fills, trades)
}

#[test]
fn a_cancelled_entry_counts_toward_max_entries_and_a_later_one_may_still_open() {
    let at = |clock: Time| on_day(clock) as i64 * 1_000;
    let cancelled = vec![
        (at(time!(09:16)), 0, true, "entry"),
        (at(time!(09:16:10)), 0, false, "entry_cancelled"),
    ];
    let (one, one_trades) = entries(1);
    assert_eq!(one, cancelled);
    assert_eq!(one_trades, [(0, "entry_cancelled")]);
    let (two, two_trades) = entries(2);
    let later = [
        (at(time!(09:18)), 0, true, "entry"),
        (at(time!(09:18)), 1, true, "entry"),
        (at(time!(15:15)), 0, false, "time_exit"),
        (at(time!(15:15)), 1, false, "time_exit"),
    ];
    assert_eq!(two, [cancelled, later.to_vec()].concat());
    assert_eq!(
        two_trades,
        [(0, "entry_cancelled"), (0, "time_exit"), (1, "time_exit")]
    );
}
