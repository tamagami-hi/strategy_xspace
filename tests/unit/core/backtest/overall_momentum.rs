use super::leg_risk::{Row, bare, ms, run};
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;

fn waiting(direction: &str, paise: i64, until: &str) -> Document {
    moved(direction, paise, until, |_| {})
}

fn moved(direction: &str, paise: i64, until: &str, edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", until] });
        doc["entry"] = json!({
            "type": "overall_momentum", "on": "combined_premium",
            "move": direction, "value_paise": paise
        });
        edit(doc);
    })
}

fn sold(filled: time::Time, decided: time::Time, call: i64, put: i64) -> [Row; 2] {
    [
        (
            ms(filled),
            ms(decided),
            0,
            Side::Sell,
            call,
            FillReason::Entry,
        ),
        (
            ms(filled),
            ms(decided),
            1,
            Side::Sell,
            put,
            FillReason::Entry,
        ),
    ]
}

#[test]
fn every_leg_enters_when_the_combined_premium_has_fallen_that_far_from_the_noted_one() {
    assert_eq!(
        run(&waiting("points_down", 100, "12:00:00"))[..2],
        sold(time!(09:24:13), time!(09:24:12), 9_140, 10_590)
    );
}

#[test]
fn a_rise_is_measured_the_same_way_up() {
    assert_eq!(
        run(&waiting("points_up", 300, "12:00:00"))[..2],
        sold(time!(11:42:17), time!(11:42:16), 12_660, 7_580)
    );
}

#[test]
fn the_move_must_come_inside_the_entry_s_range() {
    assert_eq!(run(&waiting("points_down", 100, "09:24:00")), []);
}

#[test]
fn a_bought_leg_counts_against_a_sold_one_in_the_combined_premium() {
    let document = moved("points_up", 300, "12:00:00", |doc| {
        doc["legs"][1]["action"] = json!("buy");
    });
    let (filled, decided) = (ms(time!(09:24:13)), ms(time!(09:24:12)));
    assert_eq!(
        run(&document)[..2],
        [
            (filled, decided, 0, Side::Sell, 9_140, FillReason::Entry),
            (filled, decided, 1, Side::Buy, 10_610, FillReason::Entry),
        ]
    );
}
