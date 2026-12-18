use super::leg_risk::bare;
use super::premium_floor_waits::{Frame, day, ms, opened, plain, run, said, second};
use crate::results::fills::{Fill, FillReason};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;

const ATM: i64 = 2_500_000;
const FLOOR: i64 = 5_000;

fn floored() -> Value {
    json!({ "type": "exact_strike", "strike_paise": ATM, "min_premium_paise": FLOOR })
}

fn rich_from_9_30(at: u64) -> Frame {
    if at < second(time!(09:30)) {
        plain(4_000, 4_000)
    } else {
        plain(6_000, 6_000)
    }
}

fn most_held(fills: &[Fill]) -> i64 {
    let held = fills.iter().scan(0i64, |held, fill| {
        *held += if fill.opens { 1 } else { -1 };
        Some(*held)
    });
    held.max().unwrap_or(0)
}

#[test]
fn a_condition_whose_legs_all_wait_counts_its_entry_only_once_a_leg_opens() {
    let edges = "time >= 09:20:00 and time < 09:20:05 or time >= 09:21:00 and time < 09:21:05 or time >= 09:40:00";
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:19:00", "14:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": edges, "max_entries": 2 });
        doc["exit_conditions"] = json!([{ "expr": "time >= 09:35:00", "exit": "all" }]);
        for leg in 0..2 {
            doc["legs"][leg]["strike"] = floored();
        }
    });
    let (fills, events) = run(day(rich_from_9_30), &document);
    let at = |filled, decided, leg| (ms(filled), ms(decided), leg, FillReason::Entry);
    assert_eq!(
        opened(&fills),
        [
            at(time!(09:30:01), time!(09:30), 0),
            at(time!(09:30:01), time!(09:30), 1),
            at(time!(09:40:01), time!(09:40), 0),
            at(time!(09:40:01), time!(09:40), 1),
        ]
    );
    assert_eq!(said(&events, "under_min_premium").len(), 4);
}

fn sides(edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:19:00", "14:00:00"] });
        doc["legs"][0]["strike"] = floored();
        doc["legs"][1]["strike"] = json!({ "type": "exact_strike", "strike_paise": ATM });
        doc["entry"] = json!({
            "type": "condition_sides", "max_entries": 2,
            "sides": [
                { "expr": "time >= 09:20:00", "open": ["ce_short"] },
                { "expr": "time >= 09:22:00", "open": ["pe_short"] }
            ]
        });
        edit(doc);
    })
}

fn call_rich_from_9_30(at: u64) -> Frame {
    let call = if at < second(time!(09:30)) {
        4_000
    } else {
        6_000
    };
    plain(call, 9_000)
}

#[test]
fn under_sides_no_side_enters_while_another_side_s_leg_waits_so_none_opens_beside_it() {
    for books in [json!("shared"), json!("per_side")] {
        let document = sides(|doc| doc["entry"]["books"] = books.clone());
        let (fills, _) = run(day(call_rich_from_9_30), &document);
        assert_eq!(
            opened(&fills),
            [(ms(time!(09:30:01)), ms(time!(09:30)), 0, FillReason::Entry)],
            "{books}"
        );
        assert_eq!(most_held(&fills), 1, "{books}");
    }
}
