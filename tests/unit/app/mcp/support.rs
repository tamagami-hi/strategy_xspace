use crate::mcp::tools::{Answer, find, listed};
use axum::http::StatusCode;
use serde_json::{Value, json};

const KEPT: &str = include_str!("../../../fixtures/examples/metrics/kept-metrics.json");
pub const ID: &str = "0190a0a0-0000-7000-8000-000000000001";
pub const TRIALS: usize = 216;
const LARGEST_METRICS: usize = 14_000;
const LARGEST_PROGRESS: usize = 25_000;
pub const NAME: &str = "SENSEX DTE1 straddle, SL 35%, re-entry at cost twice, from 2023-08-07";

pub fn metrics() -> Value {
    let mut metrics: Value = serde_json::from_str(KEPT).unwrap();
    metrics["trades_counted"] = json!("positions");
    metrics["labels"] = json!([
        "excl. brokerage",
        "charges from unverified rates",
        "risk limits acted on P&L before the slippage percentage",
        "Sharpe of P&L",
    ]);
    let mut week = 0;
    while metrics.to_string().len() < LARGEST_METRICS {
        week += 1;
        let name = format!("{}-W{:02}", 2000 + week / 52, week % 52);
        metrics["pnl_by_week"]["value"][name] = json!(-1_234_567);
    }
    metrics
}

pub fn strategy() -> Value {
    json!({"id": ID, "name": NAME, "version": 12})
}

pub fn run_row() -> Value {
    json!({
        "id": ID, "name": NAME, "strategy": strategy(), "date_from": "2019-02-15",
        "date_to": "2026-12-23", "status": "done", "days_done": 2019, "days_total": 2019,
        "metrics": metrics(), "data_mode": "ohlc", "bar_timeframe": "1m",
        "created_ts": 1_798_000_000_000_i64, "started_ts": 1_798_000_000_000_i64,
        "finished_ts": 1_798_000_000_000_i64,
    })
}

pub fn shared_row() -> Value {
    json!({
        "run_id": ID, "name": NAME, "owner": {"username": "a-long-user-name"},
        "strategy_name": NAME, "shared_ts": 1_798_000_000_000_i64, "metrics": metrics(),
    })
}

pub fn trial_row() -> Value {
    json!({
        "trial_index": 215, "trades_counted": "positions",
        "parameters": {"stop_loss_pct": 35.5, "target_pct": 60, "reentries": 2, "entry": "09:20:00"},
        "metrics": metrics(), "run_id": ID, "is_oos": false, "window": 11, "status": "done",
    })
}

pub fn sweep_row() -> Value {
    json!({
        "id": ID, "owner": {"username": "a-long-user-name"}, "kind": "walk_forward",
        "search": "grid", "status": "done", "objective": "profit_factor", "strategy": strategy(),
        "parameters": {
            "stop_loss_pct": [15, 20, 25, 30, 35, 40], "target_pct": [30, 40, 50, 60, 70, 80],
            "reentries": [0, 1, 2], "entry": ["09:20:00", "09:30:00"],
        },
        "samples": null, "seed": null,
        "split": {
            "in_sample_days": 250, "out_of_sample_days": 60, "anchored": false, "step_days": 60,
            "cpcv_groups": 8, "embargo_sessions": 1,
        },
        "run_fields": {
            "name": NAME, "date_from": "2019-02-15", "date_to": "2026-12-23", "data_mode": "ohlc",
            "bar_timeframe": "1m", "fill_model": "next_touch", "fill_delay_seconds": 1,
            "capital_paise": 50_000_000, "brokerage_plan_id": 1, "include_untrusted_days": false,
            "candles": {"spread_paise": 5, "path": "ohlc", "delta": 0.5, "prefer": "minutes"},
        },
        "special_sessions": "leave_out", "trials_total": TRIALS, "trials_done": TRIALS,
        "lifetime_trials": 4321, "best_trial": trial_row(), "analysis_id": ID,
        "created_ts": 1_798_000_000_000_i64, "finished_ts": 1_798_000_000_000_i64,
    })
}

pub fn job_row() -> Value {
    let mut left_out = Vec::new();
    let mut progress = json!({"days_total": 2019, "days_traded": 384, "metrics": metrics()});
    while progress.to_string().len() < LARGEST_PROGRESS {
        left_out.push(json!({"date": "2024-05-18", "status": "no_data", "detail": "no chain"}));
        progress["left_out"] = json!(left_out);
    }
    json!({
        "job_id": ID, "kind": "analysis", "target": {"analysis_id": ID, "run_id": ID},
        "status": "done", "progress": progress, "reason": null, "starts_after_ts": null,
        "error": null, "created_ts": 1_798_000_000_000_i64, "started_ts": 1_798_000_000_000_i64,
        "finished_ts": 1_798_000_000_000_i64,
        "analysis": {
            "subject_kind": "run", "subjects": [{"id": ID, "name": NAME}],
            "title": "Charts of the Greek attribution",
        },
    })
}

pub fn adjustment_row() -> Value {
    json!({
        "adjustment_id": ID,
        "settings": {
            "dte": [0, 1, 2], "weekdays": ["mon", "tue"], "vix_min_x100": 1200,
            "vix_max_x100": 2500, "slippage_pct_ppb": 5_000_000, "excluded_dates": ["2024-06-04"],
        },
        "special_sessions": "include", "created_ts": 1_798_000_000_000_i64,
        "created_by": "a-long-user-name", "metrics": metrics(), "analysis_status": "done",
    })
}

pub fn strategy_row() -> Value {
    json!({
        "id": ID, "name": NAME, "latest_version": 12, "archived": false,
        "updated_ts": 1_798_000_000_000_i64, "created_ts": 1_798_000_000_000_i64, "runs": 24,
        "underlyings": ["NIFTY", "SENSEX"], "copied_from": null,
    })
}

pub fn analysis_row() -> Value {
    json!({
        "id": ID, "kind": "attribution", "status": "done", "subject_kind": "run",
        "subjects": [{"id": ID, "name": NAME}], "adjustment_id": ID,
        "owner": {"username": "a-long-user-name"}, "created_ts": 1_798_000_000_000_i64,
        "finished_ts": 1_798_000_000_000_i64,
    })
}

pub fn page(row: &Value, count: usize) -> Answer {
    Answer {
        status: StatusCode::OK,
        body: json!({
            "items": vec![row; count], "next_cursor": "newest.MTc5ODAwMDAwMDAwMDAwMDAwMC4wMTkw",
            "total": 955, "trades_counted": ["positions"],
        }),
    }
}

pub fn cut(name: &str, answer: Answer, asked: &Value) -> Value {
    (find(name).unwrap().cut)(answer, asked).unwrap()
}

pub fn most_of(name: &str) -> usize {
    let schema = listed(find(name).unwrap()).input_schema;
    let most = schema["properties"]["limit"]["maximum"].as_u64();
    most.unwrap_or_else(|| panic!("{name}'s limit says no maximum")) as usize
}

pub fn size(value: &Value) -> usize {
    value.to_string().len()
}
