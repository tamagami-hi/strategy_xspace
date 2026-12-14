use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const NO_ENTRY_PRICE: Date = date!(2026 - 10 - 20);

fn ms(at: Time) -> i64 {
    unix_second(NO_ENTRY_PRICE, at) as i64 * 1000
}

type Fills = Vec<(i64, i64, u16, Side, i64, FillReason)>;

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
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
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
        FillReason::Entry,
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
                FillReason::TimeExit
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
                FillReason::Signal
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
