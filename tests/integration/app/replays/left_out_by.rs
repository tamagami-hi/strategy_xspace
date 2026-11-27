use super::as_a_run::ended_as_its_run;
use super::day_end::{VIX_ABOVE, day_row, made, plain};
use crate::limits::support::{Ready, ready};
use serde_json::{Value, json};

const MONDAY: &str = "2026-10-26";
const UNKNOWN_VIX_AT_ENTRY: &str = "2026-10-22";

struct Named {
    left_out_by: Value,
    row: Value,
    traded: Value,
}

async fn named(ready: &Ready, date: &str, edit: impl FnOnce(&mut Value)) -> Named {
    let strategy = made(ready, edit).await;
    let ended = ended_as_its_run(ready, strategy, date, &plain()).await;
    let row = day_row(ready, ended.run, date).await;
    let left_out_by = ended.end["left_out_by"].clone();
    assert_eq!(left_out_by[0]["filter"], row["removed_by"], "{row}");
    Named {
        left_out_by,
        row,
        traded: ended.end["traded"].clone(),
    }
}

fn vix(at: &str) -> Value {
    json!({"op": "above", "value_x100": VIX_ABOVE, "at": at})
}

fn stored(at: &str) -> Value {
    json!({"op": "above", "value_x100": VIX_ABOVE, "at": at, "origin": null})
}

#[tokio::test]
async fn an_excluded_date_names_the_day_s_date() {
    let ready = ready().await;
    let named = named(&ready, MONDAY, |spec| {
        spec["filters"]["excluded_dates"] = json!([MONDAY]);
    })
    .await;
    let wanted = json!([{"filter": "excluded_dates", "day": MONDAY, "setting": [MONDAY]}]);
    assert_eq!(named.left_out_by, wanted);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_weekday_filter_names_the_day_s_weekday() {
    let ready = ready().await;
    let named = named(&ready, MONDAY, |spec| {
        spec["filters"]["weekdays"] = json!(["tue"]);
    })
    .await;
    let wanted = json!([{"filter": "weekdays", "day": "mon", "setting": ["tue"]}]);
    assert_eq!(named.left_out_by, wanted);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_vix_filter_at_the_open_names_the_vix_at_the_open() {
    let ready = ready().await;
    let named = named(&ready, MONDAY, |spec| {
        spec["filters"]["vix"] = vix("day_open");
    })
    .await;
    let open = &named.row["vix_open_x100"];
    assert!(open.is_i64(), "{}", named.row);
    let wanted = json!([{"filter": "vix", "day": open, "setting": stored("day_open")}]);
    assert_eq!(named.left_out_by, wanted);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_vix_the_day_did_not_capture_at_its_entry_is_named_unknown() {
    let ready = ready().await;
    let named = named(&ready, UNKNOWN_VIX_AT_ENTRY, |spec| {
        spec["filters"]["vix"] = vix("entry");
    })
    .await;
    let row = &named.row;
    assert!(row["first_entry_ts"].is_i64(), "{row}");
    assert!(row["vix_entry_x100"].is_null(), "{row}");
    let wanted = json!([{"filter": "vix", "day": null, "setting": stored("entry")}]);
    assert_eq!(named.left_out_by, wanted);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_held_strategy_s_filter_acts_in_its_run_and_its_end_names_none() {
    let ready = ready().await;
    let named = named(&ready, MONDAY, |spec| {
        spec["strategy_type"] = json!({"type": "btst", "exit_next_day_at": "09:16:00"});
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["filters"]["weekdays"] = json!(["tue"]);
    })
    .await;
    assert_eq!(named.row["status"], "filtered", "{}", named.row);
    assert_eq!(named.left_out_by, json!([]));
    assert_eq!(named.traded["trades"], json!(0), "{}", named.traded);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_with_no_entry_is_named_by_its_day_filters_and_not_by_one_read_at_an_entry() {
    let ready = ready().await;
    let named = named(&ready, MONDAY, |spec| {
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "14:20:00"]});
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["entry"] = json!({"type": "condition", "expr": "spot < 0", "max_entries": 1});
        spec["filters"]["dte"] = json!([0]);
        spec["filters"]["vix"] = vix("entry");
    })
    .await;
    assert!(named.row["first_entry_ts"].is_null(), "{}", named.row);
    assert_eq!(named.traded["trades"], json!(0), "{}", named.traded);
    let wanted = json!([{"filter": "dte", "day": 1, "setting": [0]}]);
    assert_eq!(named.left_out_by, wanted);
    ready.work.app.stop().await;
}
