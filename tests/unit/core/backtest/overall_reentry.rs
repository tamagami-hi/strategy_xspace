use super::leg_risk::{DAY_1, Row, bare, fills_of, ms, run};
use super::overall::events_of;
use crate::backtest::support::{Bench, fields};
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::Time;
use time::macros::time;

fn stopped_at(limit: i64, on: &str, kind: &str, edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "mtm", "value_paise": limit },
            "check_on": { "type": "ltp" }
        });
        doc["overall_reentry"] = json!({ "on": on, "type": kind, "max_count": 1 });
        edit(doc);
    })
}

fn row(filled: Time, decided: Time, leg: u16, side: Side, price: i64, reason: FillReason) -> Row {
    (ms(filled), ms(decided), leg, side, price, reason)
}

fn overall_exits() -> [Row; 2] {
    let (filled, decided) = (time!(14:00), time!(13:59:59));
    [
        row(filled, decided, 0, Side::Buy, 10_510, FillReason::OverallSl),
        row(filled, decided, 1, Side::Buy, 12_115, FillReason::OverallSl),
    ]
}

#[test]
fn the_strategy_re_enters_whole_once_flat_and_its_stop_counts_from_the_re_entry() {
    let document = stopped_at(-150_000, "stop_loss", "re_asap", |_| {});
    let rows = run(&document);
    let (filled, decided) = (time!(14:00:01), time!(14:00));
    let (out, by) = (time!(15:15:01), time!(15:15));
    assert_eq!(rows[2..4], overall_exits());
    assert_eq!(
        rows[4..],
        [
            row(filled, decided, 0, Side::Sell, 13_470, FillReason::ReEntry),
            row(filled, decided, 1, Side::Sell, 9_100, FillReason::ReEntry),
            row(out, by, 0, Side::Buy, 12_020, FillReason::TimeExit),
            row(out, by, 1, Side::Buy, 6_500, FillReason::TimeExit),
        ]
    );
}

#[test]
fn an_exit_the_rule_does_not_name_is_not_re_entered() {
    let document = stopped_at(-150_000, "target", "re_asap", |_| {});
    assert_eq!(run(&document)[2..], overall_exits());
}

#[test]
fn the_reverse_type_turns_every_leg_and_max_count_ends_the_second_exit() {
    let document = stopped_at(-150_000, "both", "re_asap_reverse", |_| {});
    let rows = run(&document);
    let (filled, decided) = (time!(14:00:01), time!(14:00));
    let (out, by) = (time!(14:31), time!(14:30));
    assert_eq!(
        rows[4..],
        [
            row(filled, decided, 0, Side::Buy, 13_490, FillReason::ReEntry),
            row(filled, decided, 1, Side::Buy, 9_120, FillReason::ReEntry),
            row(out, by, 0, Side::Sell, 12_870, FillReason::OverallSl),
            row(out, by, 1, Side::Sell, 6_670, FillReason::OverallSl),
        ]
    );
}

#[test]
fn re_cost_brings_each_leg_back_when_its_own_contract_returns_to_its_first_fill() {
    let document = stopped_at(-150_000, "stop_loss", "re_cost", |doc| {
        doc["timing"]["no_reentry_after"] = json!("15:00:00");
    });
    let rows = run(&document);
    let (out, by) = (time!(15:15:01), time!(15:15));
    assert_eq!(
        rows[4..],
        [
            row(
                time!(14:31),
                time!(14:30),
                0,
                Side::Sell,
                9_870,
                FillReason::ReEntry
            ),
            row(
                time!(15:15),
                time!(14:31),
                1,
                Side::Sell,
                9_490,
                FillReason::ReEntry
            ),
            row(out, by, 0, Side::Buy, 9_020, FillReason::TimeExit),
            row(out, by, 1, Side::Buy, 9_500, FillReason::TimeExit),
        ]
    );
}

#[test]
fn a_daily_limit_ends_the_day_so_nothing_re_enters_after_it() {
    let document = bare(|doc| {
        doc["overall_risk"] = json!({
            "stop_loss": null,
            "daily_limits": { "max_loss_paise": 150_000, "max_profit_paise": null },
            "check_on": { "type": "ltp" }
        });
        doc["overall_reentry"] = json!({ "on": "both", "type": "re_asap", "max_count": 1 });
    });
    assert_eq!(run(&document)[2..], overall_exits());
}

#[test]
fn a_daily_limit_reads_the_whole_day_while_the_stop_reads_since_the_re_entry() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&limited(-20_000, 180_000), fields(DAY_1, DAY_1));
    let stops = events_of(folder.path(), "overall_stop");
    assert_eq!(
        stops[1],
        (ms(time!(13:59:59)), json!({ "mtm_paise": -165_490 }))
    );
    assert_eq!(
        events_of(folder.path(), "daily_limit"),
        [(
            ms(time!(13:59:59)),
            json!({ "limit": "max_loss", "mtm_paise": -195_715 })
        )]
    );
}

#[test]
fn a_complete_square_off_is_a_leg_s_exit_and_no_overall_re_entry_follows_it() {
    let document = stopped_at(-150_000, "both", "re_asap_reverse", |doc| {
        doc["legs"][1]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 26 });
        doc["leg_settings"]["square_off"] = json!("complete");
        doc["overall_reentry"]["max_count"] = json!(2);
        doc["timing"]["no_reentry_after"] = Value::Null;
    });
    let rows = run(&document);
    let (filled, decided) = (time!(14:00:01), time!(14:00));
    let (out, by) = (time!(14:31), time!(14:30));
    assert_eq!(rows[2..4], overall_exits());
    assert_eq!(
        rows[4..],
        [
            row(filled, decided, 0, Side::Buy, 13_490, FillReason::ReEntry),
            row(filled, decided, 1, Side::Buy, 9_120, FillReason::ReEntry),
            row(out, by, 1, Side::Sell, 6_670, FillReason::StopLoss),
            row(out, by, 0, Side::Sell, 12_870, FillReason::StopLoss),
        ]
    );
}

#[test]
fn an_overall_exit_fires_once_though_what_it_realised_stays_past_its_level() {
    let overall = |rules: Value| bare(|doc| doc["overall_risk"] = rules);
    let bench = Bench::examples();
    let stop = overall(json!({
        "stop_loss": { "type": "mtm", "value_paise": -150_000 },
        "check_on": { "type": "ltp" }
    }));
    let (folder, _) = bench.run(&stop, fields(DAY_1, DAY_1));
    assert_eq!(
        events_of(folder.path(), "overall_stop"),
        [(ms(time!(13:59:59)), json!({ "mtm_paise": -193_765 }))]
    );
    let target = overall(json!({
        "stop_loss": null,
        "target": { "type": "mtm", "value_paise": 10_000 },
        "check_on": { "type": "ltp" }
    }));
    let (folder, _) = bench.run(&target, fields(DAY_1, DAY_1));
    assert_eq!(
        events_of(folder.path(), "overall_target"),
        [(ms(time!(12:30)), json!({ "mtm_paise": 21_125 }))]
    );
}

fn limited(level: i64, max_loss: i64) -> Document {
    stopped_at(level, "stop_loss", "re_asap", |doc| {
        doc["overall_risk"]["daily_limits"] =
            json!({ "max_loss_paise": max_loss, "max_profit_paise": null });
    })
}

#[test]
fn a_stop_filled_past_the_daily_limit_ends_the_day_before_its_re_entry() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&limited(-20_000, 30_000), fields(DAY_1, DAY_1));
    assert_eq!(
        events_of(folder.path(), "overall_stop"),
        [(ms(time!(11:42:16)), json!({ "mtm_paise": -29_185 }))]
    );
    let fills = fills_of(folder.path());
    assert_eq!(fills.len(), 4);
    assert_eq!(
        events_of(folder.path(), "daily_limit"),
        [(
            ms(time!(11:42:17)),
            json!({ "limit": "max_loss", "mtm_paise": -30_225 })
        )]
    );
}

#[test]
fn a_daily_limit_reached_with_the_overall_stop_still_ends_the_day() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&limited(-150_000, 190_000), fields(DAY_1, DAY_1));
    assert_eq!(fills_of(folder.path())[2..], overall_exits());
    assert_eq!(
        events_of(folder.path(), "daily_limit"),
        [(
            ms(time!(13:59:59)),
            json!({ "limit": "max_loss", "mtm_paise": -193_765 })
        )]
    );
}
