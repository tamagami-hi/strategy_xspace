use super::support::{
    Leg, Quote, STRIKE, attribute, base_of, frame, hand_trade, hand_view, ms, parts_sum, rates,
    row_on, view_day, write_day,
};
use crate::backtest::support::{Bench, edited, fields};
use crate::clock::Opens;
use crate::clock::unix_second;
use crate::exposure::attribution::GROSS_UNKNOWN;
use crate::exposure::holding::Holding;
use crate::exposure::read::closing_value;
use crate::exposure::rows::DAY_END;
use crate::registry::table::Registry;
use crate::results::daily::DayStatus;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::Side;
use crate::results::table::read_table;
use crate::results::trades::OptionType;
use crate::spec::document::Document;
use crate::view::View;
use serde_json::{Value, json};
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

const FRIDAY: Date = date!(2026 - 10 - 23);
const MONDAY: Date = date!(2026 - 10 - 26);
const TUESDAY: Date = date!(2026 - 10 - 27);
const EXPIRY: Date = date!(2026 - 11 - 03);

fn btst() -> Document {
    edited(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
        doc["parameters"] = json!({});
        doc["timing"]["exit_time"] = Value::Null;
        doc["timing"]["no_reentry_after"] = Value::Null;
        doc["filters"] = json!({
            "dte": null, "weekdays": ["fri"], "vix": null, "regimes": null,
            "excluded_dates": null
        });
        let mut leg = doc["legs"][0].clone();
        leg["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000 });
        leg["risk"]["stop_loss"] = Value::Null;
        leg["reentry"] = Value::Null;
        doc["legs"] = json!([leg]);
        doc["overall_risk"] = Value::Null;
        doc["slippage"]["pct_of_premium"] = json!(0);
    })
}

fn quote(ltp: i64, bid: i64, ask: i64) -> Quote {
    Quote {
        strike: STRIKE,
        call: [ltp, bid, ask],
        put: [9_000, 8_990, 9_010],
    }
}

fn overnight() -> Leg {
    Leg {
        id: 1,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry: EXPIRY,
        entry: (ms(FRIDAY, time!(09:20:01)), 10_000),
        exit: Some((ms(MONDAY, time!(09:16:01)), 8_210)),
    }
}

fn two_days(root: &std::path::Path) {
    let friday = [
        frame(
            ms(FRIDAY, time!(09:20:01)),
            &[quote(10_010, 10_000, 10_020)],
        ),
        frame(ms(FRIDAY, time!(15:29:59)), &[quote(9_700, 9_680, 9_690)]),
    ];
    let monday = [
        frame(ms(MONDAY, time!(09:15:00)), &[quote(8_000, 7_990, 8_010)]),
        frame(ms(MONDAY, time!(09:16:01)), &[quote(8_200, 8_190, 8_210)]),
    ];
    write_day(root, FRIDAY, EXPIRY, &friday);
    write_day(root, MONDAY, EXPIRY, &monday);
}

const FRIDAY_GROSS: i64 = -65 * (9_700 - 10_000);
const MONDAY_GROSS: i64 = -65 * (8_210 - 9_700);

#[test]
fn a_held_leg_s_night_is_the_next_day_s_first_step_and_its_mark_cancels() {
    let root = tempfile::tempdir().unwrap();
    two_days(root.path());
    let stored = hand_view(
        vec![hand_trade(&overnight(), FRIDAY)],
        vec![
            view_day(FRIDAY, Some(FRIDAY_GROSS)),
            view_day(MONDAY, Some(MONDAY_GROSS)),
        ],
    );
    let read = attribute(root.path(), &stored, &rates());
    let (friday, monday) = (
        row_on(&read.attributed, FRIDAY),
        row_on(&read.attributed, MONDAY),
    );
    let friday_mark = -65 * 2 * (9_700 - 9_685);
    assert_eq!(friday.execution, Some(-65 * 10 + friday_mark / 2));
    let monday_end = -65 * (8_210 - 8_200);
    assert_eq!(monday.execution, Some(monday_end - friday_mark / 2));
    assert_eq!(
        friday.execution.unwrap() + monday.execution.unwrap(),
        -65 * 10 + monday_end
    );
    let night = unix_second(MONDAY, time!(09:15:00)) - unix_second(FRIDAY, time!(15:29:59));
    assert_eq!(i64::from(monday.longest_step_seconds), night as i64);
    assert!(monday.theta.unwrap() > 0, "{monday:?}");
    for row in [friday, monday] {
        assert_eq!(
            parts_sum(row) + row.residual.unwrap(),
            row.gross_pnl.unwrap()
        );
        assert_eq!(row.unread, Some(0));
    }
    let ends: Vec<_> = read
        .attributed
        .book
        .iter()
        .filter(|row| row.kind == DAY_END)
        .collect();
    assert_eq!(ends.len(), 1);
    assert_eq!((ends[0].date, ends[0].open_legs), (FRIDAY, 1));
    assert!(ends[0].delta.unwrap() < 0.0);
}

#[test]
fn the_closing_value_is_the_one_the_run_marked_the_leg_at() {
    let bench = Bench::holds("steady");
    let (folder, summary) = bench.run(&btst(), fields(FRIDAY, MONDAY));
    summary.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let mark = events
        .iter()
        .find(|event| event.kind == "holding_mark")
        .unwrap();
    let detail: Value = serde_json::from_str(&mark.detail).unwrap();
    let stored = base_of(folder.path());
    let holding = Holding::of(&stored.trades[0], stored.kind).unwrap();
    let source = stored.sources(&bench.archive);
    let registry = Registry::default();
    let mut view = View::new(Arc::new(source.open(FRIDAY).unwrap()), &registry);
    let close = unix_second(FRIDAY, time!(15:40:00));
    let from = holding.entry_second;
    let value = closing_value(&mut view, &holding.contract, close, from);
    assert_eq!(value, detail["ltp_paise"].as_i64());
    let read = attribute(&bench.archive, &stored, &rates());
    for row in &read.attributed.rows {
        assert_eq!(
            parts_sum(row) + row.residual.unwrap(),
            row.gross_pnl.unwrap()
        );
    }
}

fn gap_on(date: Date) -> crate::results::view::ViewDay {
    let mut day = view_day(date, None);
    day.day.status = DayStatus::NoData;
    day.kept = false;
    day
}

#[test]
fn the_day_after_a_gap_reads_gross_unknown_and_a_gap_has_no_row() {
    let root = tempfile::tempdir().unwrap();
    two_days(root.path());
    let tuesday = [frame(
        ms(TUESDAY, time!(09:20:01)),
        &[quote(8_000, 7_990, 8_010)],
    )];
    write_day(root.path(), TUESDAY, EXPIRY, &tuesday);
    let leg = Leg {
        exit: Some((ms(TUESDAY, time!(09:20:01)), 8_010)),
        ..overnight()
    };
    let stored = hand_view(
        vec![hand_trade(&leg, FRIDAY)],
        vec![
            view_day(FRIDAY, Some(FRIDAY_GROSS)),
            gap_on(MONDAY),
            view_day(TUESDAY, None),
        ],
    );
    let read = attribute(root.path(), &stored, &rates());
    let dates: Vec<Date> = read.attributed.rows.iter().map(|row| row.date).collect();
    assert_eq!(dates, [FRIDAY, TUESDAY]);
    let row = row_on(&read.attributed, TUESDAY);
    assert_eq!(row.unknown.as_deref(), Some(GROSS_UNKNOWN));
    assert_eq!(row.delta, None);
}
