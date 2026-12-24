use crate::mcp::call::MOST_BYTES;
use crate::mcp::cut::columns;
use crate::mcp::support::{ID, cut, metrics, size};
use crate::mcp::tools::{Answer, listed_by_columns};
use axum::http::StatusCode;
use serde_json::{Value, json};
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};

fn dates_from(first: Date, count: usize) -> Vec<String> {
    let dates = std::iter::successors(Some(first), |date| date.next_day());
    dates.take(count).map(|date| date.to_string()).collect()
}

fn day_of(date: &str) -> Value {
    json!({
        "date": date, "status": "traded", "trades": 4, "gross_pnl_paise": -1_234_567,
        "spread_slippage_paise": 12_345, "charges_paise": 12_345, "net_pnl_paise": -1_246_912,
        "max_open_profit_paise": 1_234_567, "max_open_loss_paise": -1_234_567,
        "max_profit_ts": 1_715_917_500_000_i64, "max_loss_ts": 1_715_917_500_000_i64,
        "dte_nearest": 1, "weekday": "mon", "first_entry_ts": 1_715_917_500_000_i64,
        "vix_open_x100": 1235, "vix_entry_x100": 1235, "vix_close_x100": 1240,
        "regime_labels": {}, "spot_open_paise": 7_455_000, "spot_close_paise": 7_456_000,
        "gaps": 0, "data_source": "candles", "kept": true, "removed_by": null,
        "pct_slippage_paise": null, "unknown": [], "left_out": null,
    })
}

fn cycle_of(entered: &str, until: OffsetDateTime) -> Value {
    json!({
        "entered": entered, "from_ts": 1_715_917_500_000_i64,
        "until_ts": until.unix_timestamp() * 1000,
        "legs": ["ce_short", "pe_short", "ce_wing", "pe_wing"], "trades": [101, 102, 103, 104],
        "last_mark_paise": -1_234_567, "last_mark_ts": 1_715_917_500_000_i64,
    })
}

fn answered(body: Value) -> Answer {
    Answer {
        status: StatusCode::OK,
        body,
    }
}

fn a_long_run(traded: usize) -> Value {
    let detail =
        "only the minute candles hold these days; this run reads the archive's seconds alone";
    let days = dates_from(date!(2025 - 01 - 01), traded);
    let nights = days.iter().step_by(6);
    json!({
        "view": "base", "dte_basis": "session",
        "crosses_after_gaps": dates_from(date!(2019 - 02 - 15), 1700)
            .iter().map(|date| json!({"date": date, "longest_gap_seconds": 75})).collect::<Vec<_>>(),
        "held_decisions": null,
        "left_out_cycles": nights
            .map(|date| cycle_of(date, datetime!(2025-12-31 15:30 +05:30))).collect::<Vec<_>>(),
        "days": days.iter().map(|date| day_of(date)).collect::<Vec<_>>(),
        "not_run": [
            {"reason": "only_candles", "detail": detail, "dates": dates_from(date!(2021 - 01 - 01), 1700)},
            {"reason": "other_instruments", "detail": detail, "dates": ["2019-05-06"]},
        ],
    })
}

fn daily(body: Value, from: &str, to: &str) -> Value {
    let asked = json!({"run_id": ID, "date_from": from, "date_to": to});
    cut("get_run_daily", answered(body), &asked)
}

#[test]
fn days_beside_1_700_not_run_and_many_positions_left_out_fit_the_cap_with_the_first_five() {
    let whole = a_long_run(230);
    let raw = listed_by_columns(answered(whole.clone()), "days").unwrap();
    assert!(size(&raw) > MOST_BYTES);
    let shown = daily(whole.clone(), "2025-01-01", "2025-12-31");
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    assert_eq!(shown["days"], raw["days"]);
    let not_run = &shown["not_run"][0];
    assert_eq!(not_run["reason"], "only_candles");
    assert_eq!(not_run["detail"], whole["not_run"][0]["detail"]);
    let first = dates_from(date!(2025 - 01 - 01), 5);
    assert_eq!(not_run["dates"], json!(first));
    let count = json!({"kept": 5, "in_range": 239, "of": 1700});
    assert_eq!(not_run["dates_kept"], count);
    let elsewhere = &shown["not_run"][1];
    assert_eq!(elsewhere["dates"], json!([]));
    let none = json!({"kept": 0, "in_range": 0, "of": 1});
    assert_eq!(elsewhere["dates_kept"], none);
    let cycles = shown["left_out_cycles"].as_array().unwrap();
    assert_eq!(
        cycles[..],
        whole["left_out_cycles"].as_array().unwrap()[..5]
    );
    let count = json!({"kept": 5, "in_range": 39, "of": 39});
    assert_eq!(shown["left_out_cycles_kept"], count);
    let said = shown["left_out"].as_str().unwrap();
    assert!(said.contains("not_run") && said.contains("left_out_cycles"));
    assert!(said.contains("narrower"), "{said}");
}

#[test]
fn a_year_traded_every_day_keeps_its_days_and_only_counts_what_was_left_out() {
    let whole = a_long_run(248);
    let shown = daily(whole.clone(), "2025-01-01", "2025-12-31");
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    let raw = listed_by_columns(answered(whole), "days").unwrap();
    assert_eq!(shown["days"], raw["days"]);
    assert_eq!(shown["left_out_cycles"], json!([]));
    let count = json!({"kept": 0, "in_range": 42, "of": 42});
    assert_eq!(shown["left_out_cycles_kept"], count);
    let count = json!({"kept": 0, "in_range": 239, "of": 1700});
    assert_eq!(shown["not_run"][0]["dates_kept"], count);
    assert!(shown["left_out"].is_string());
}

#[test]
fn narrower_dates_give_the_days_not_run_and_the_gaps_they_hold() {
    let shown = daily(a_long_run(20), "2022-03-07", "2022-03-10");
    let asked = dates_from(date!(2022 - 03 - 07), 4);
    assert_eq!(shown["not_run"][0]["dates"], json!(asked));
    let gaps = asked.iter();
    let gaps = gaps.map(|date| json!({"date": date, "longest_gap_seconds": 75}));
    assert_eq!(shown["crosses_after_gaps"], Value::Array(gaps.collect()));
    assert_eq!(
        shown["crosses_after_gaps_kept"],
        json!({"kept": 4, "of": 1700})
    );
    assert!(shown["held_decisions"].is_null());
}

#[test]
fn a_position_left_out_is_named_for_every_day_it_was_held_and_no_other() {
    let mut body = a_long_run(20);
    body["left_out_cycles"] = json!([
        cycle_of("2025-03-03", datetime!(2025-03-05 15:30 +05:30)),
        cycle_of("2025-03-10", datetime!(2025-03-11 00:10 +05:30)),
    ]);
    let named = |from: &str, to: &str| {
        let shown = daily(body.clone(), from, to);
        let cycles = shown["left_out_cycles"].as_array().unwrap().clone();
        let entered = cycles.into_iter().map(|cycle| cycle["entered"].clone());
        entered.collect::<Vec<Value>>()
    };
    assert_eq!(named("2025-03-04", "2025-03-04"), ["2025-03-03"]);
    assert_eq!(
        named("2025-03-05", "2025-03-10"),
        ["2025-03-03", "2025-03-10"]
    );
    assert_eq!(named("2025-03-11", "2025-03-20"), ["2025-03-10"]);
    assert!(named("2025-03-06", "2025-03-09").is_empty());
}

#[test]
fn a_run_that_left_nothing_out_answers_as_its_route_does() {
    let mut body = a_long_run(248);
    for name in ["crosses_after_gaps", "left_out_cycles"] {
        body[name] = Value::Null;
    }
    body.as_object_mut().unwrap().remove("not_run");
    let shown = daily(body.clone(), "2025-01-01", "2025-12-31");
    assert_eq!(shown, listed_by_columns(answered(body), "days").unwrap());
}

fn trade_of(entry_date: &str) -> Value {
    json!({
        "trade_id": 1234, "leg": 1, "key": "OPT:BFO:SENSEX:2026-10-29:8200000:PE",
        "underlying": "SENSEX", "option_type": "PE", "strike_paise": 8_200_000,
        "expiry": "2026-10-29", "dte": 1, "entry_ts": 1_715_917_500_000_i64, "exit_ts": null,
        "entry_date": entry_date, "weekday": "wed", "side": "sell", "quantity": 1200,
        "entry_price_paise": 12_345, "exit_price_paise": null, "gross_pnl_paise": null,
        "spread_slippage_paise": 12_345, "charges_nano_paise": "4738478851600",
        "net_pnl_nano_paise": null, "mae_paise": -1_234_567, "mfe_paise": 1_234_567,
        "holding_seconds": 19_800, "exit_reason": "time_exit", "re_entry_count": 2,
        "entry_fill_id": 2345, "exit_fill_id": 2346, "vix_entry_x100": 1235,
        "pct_slippage_nano_paise": null, "position": 617, "unknown": ["net_pnl"],
    })
}

fn trades(left_out: Vec<Value>, asked: Value) -> Value {
    let body = json!({
        "view": "base", "dte_basis": "session", "items": vec![trade_of("2025-01-01"); 80],
        "next_cursor": "entry_ts.MTc5ODAwMDAwMDAwMDAwMDAwMC4wMTkw", "total": 955,
        "metrics": {"trades": metrics()["trades"], "win_rate": metrics()["win_rate"]},
        "unknown": null, "left_out": left_out,
    });
    let mut given = json!({"run_id": ID, "limit": 80});
    for (name, value) in asked.as_object().unwrap() {
        given[name] = value.clone();
    }
    cut("get_run_trades", answered(body), &given)
}

#[test]
fn a_full_page_of_trades_beside_many_left_out_fits_the_cap_and_names_them_apart() {
    let dates = dates_from(date!(2025 - 01 - 01), 60);
    let gone: Vec<Value> = dates.iter().map(|date| trade_of(date)).collect();
    let shown = trades(gone.clone(), json!({}));
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    assert_eq!(shown["items"]["rows"].as_array().unwrap().len(), 80);
    assert_eq!(shown["left_out_trades"], columns(&gone[..5]));
    let count = json!({"kept": 5, "in_range": 60, "of": 60});
    assert_eq!(shown["left_out_trades_kept"], count);
    let said = shown["left_out"].as_str().unwrap();
    assert!(said.contains("left_out_trades") && said.contains("date_from"));
    let asked = json!({"date_from": "2025-02-01", "date_to": "2025-02-02"});
    let shown = trades(gone.clone(), asked);
    assert_eq!(shown["left_out_trades"], columns(&gone[31..33]));
    let count = json!({"kept": 2, "in_range": 2, "of": 60});
    assert_eq!(shown["left_out_trades_kept"], count);
}

#[test]
fn a_trades_page_uses_left_out_for_what_the_answer_leaves_out_alone() {
    let shown = trades(Vec::new(), json!({}));
    for name in ["left_out", "left_out_trades", "left_out_trades_kept"] {
        assert_eq!(shown.get(name), None, "{name}");
    }
    let every = trades(vec![trade_of("2025-01-01")], json!({}));
    assert_eq!(every.get("left_out"), None);
    assert_eq!(
        every["left_out_trades"]["rows"].as_array().unwrap().len(),
        1
    );
}
