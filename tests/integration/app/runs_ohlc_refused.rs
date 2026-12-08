use crate::app::{Auth, Reply, TestApp};
use crate::runs::{builder_jobs, post_run, run_body};
use crate::runs_ohlc::{
    THURSDAY, WEDNESDAY, candle_app, candle_week, code, colour, ohlc_body, put_credit, strategy_of,
};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const LATER: &str = "waits on C1's later tasks";

fn paths(reply: &Reply) -> Vec<&str> {
    let details = reply.body["error"]["details"].as_array().unwrap();
    details
        .iter()
        .map(|detail| detail["path"].as_str().unwrap())
        .collect()
}

fn reads_atm_iv() -> Value {
    let mut spec = put_credit();
    spec["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
    spec["entry"] = json!({ "type": "condition", "expr": "atm_iv > 0", "max_entries": 1 });
    spec
}

fn with(edit: impl FnOnce(&mut Value)) -> Value {
    let mut spec = put_credit();
    edit(&mut spec);
    spec
}

async fn refused_at(app: &TestApp, auth: &Auth, body: Value) -> Vec<String> {
    let reply = post_run(app, auth, body).await;
    assert_eq!(
        code(&reply),
        (400, Some("validation_failed")),
        "{}",
        reply.text
    );
    paths(&reply).into_iter().map(String::from).collect()
}

#[tokio::test]
async fn candles_name_every_member_but_iv_and_only_an_ohlc_run_takes_them() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let ohlc = |candles: Value| ohlc_body(strategy, candles);
    assert_eq!(
        refused_at(&app, &admin, ohlc(Value::Null)).await,
        ["candles"]
    );
    assert_eq!(
        refused_at(&app, &admin, ohlc(json!({}))).await,
        ["candles.path", "candles.slippage_paise"]
    );
    let zigzag = json!({ "path": "zigzag", "slippage_paise": 50 });
    assert_eq!(
        refused_at(&app, &admin, ohlc(zigzag)).await,
        ["candles.path"]
    );
    let negative = json!({ "path": "colour", "slippage_paise": -1 });
    let at = refused_at(&app, &admin, ohlc(negative)).await;
    assert_eq!(at, ["candles.slippage_paise"]);
    let mut touch = ohlc(colour());
    touch["fill_model"] = json!("next_touch");
    assert_eq!(refused_at(&app, &admin, touch).await, ["fill_model"]);
    let mut per_second = run_body(strategy, "2026-10-26", "2026-10-28");
    per_second["candles"] = colour();
    assert_eq!(refused_at(&app, &admin, per_second).await, ["candles"]);
    let iv_read = strategy_of(&app, &admin, reads_atm_iv()).await;
    let unnamed = ohlc_body(iv_read, colour());
    assert_eq!(refused_at(&app, &admin, unnamed).await, ["candles.iv"]);
    assert_eq!(builder_jobs(&app).await, 0);
    let misnamed = json!({ "path": "colour", "slippage_paise": 50, "iv": "black76_frame" });
    let at = refused_at(&app, &admin, ohlc_body(iv_read, misnamed)).await;
    assert_eq!(at, ["candles.iv"]);
    assert_eq!(builder_jobs(&app).await, 0);
    for form in ["fyers", "black76_frames"] {
        let named = json!({ "path": "colour", "slippage_paise": 50, "iv": form });
        let accepted = post_run(&app, &admin, ohlc_body(iv_read, named)).await;
        assert_eq!(accepted.status, 202, "{form}: {}", accepted.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn what_candles_cannot_back_answers_unconfigured_or_not_backtestable() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let mut five = ohlc_body(strategy, colour());
    five["bar_timeframe"] = json!("5m");
    let btst = with(|spec| {
        spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["no_reentry_after"] = Value::Null;
    });
    let stock = with(|spec| {
        spec["underlying"] = json!({ "type": "stock", "symbol": "RELIANCE" });
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({ "type": "future", "slot": "current" });
        spec["legs"][0]["strike"] = Value::Null;
    });
    let mut asked = vec![five];
    for spec in [btst, stock] {
        let held = strategy_of(&app, &admin, spec).await;
        asked.push(ohlc_body(held, colour()));
    }
    for body in asked {
        let refused = post_run(&app, &admin, body).await;
        assert_eq!(
            code(&refused),
            (422, Some("unconfigured")),
            "{}",
            refused.text
        );
        let message = refused.body["error"]["message"].as_str().unwrap();
        assert!(message.contains(LATER), "{message}");
    }
    let mut quoted = put_credit();
    quoted["selection_price"] = json!("mid");
    let quoted = strategy_of(&app, &admin, quoted).await;
    let refused = post_run(&app, &admin, ohlc_body(quoted, colour())).await;
    assert_eq!(
        code(&refused),
        (422, Some("validation_failed")),
        "{}",
        refused.text
    );
    assert_eq!(
        refused.body["error"]["details"][0]["problem"],
        "E_SERIES_FOR_MODE"
    );
    let mut august = ohlc_body(strategy, colour());
    august["date_from"] = json!("2026-08-03");
    august["date_to"] = json!("2026-08-04");
    let refused = post_run(&app, &admin, august).await;
    assert_eq!(
        code(&refused),
        (422, Some("not_backtestable")),
        "{}",
        refused.text
    );
    assert_eq!(refused.body["error"]["details"][0]["code"], "no_days");
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

async fn locked(app: &TestApp, auth: &Auth, strategy: Uuid) -> String {
    let path = format!("/api/v1/strategies/{strategy}/holdout");
    let body = json!({ "from_date": WEDNESDAY, "to_date": THURSDAY });
    let reply = app.call(Method::POST, &path, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["holdout_id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_sweep_a_walk_forward_and_a_holdout_spend_in_ohlc_wait_for_c1() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let in_ohlc = |mut body: Value| {
        body["data_mode"] = json!("ohlc");
        body["bar_timeframe"] = json!("1m");
        body["fill_model"] = json!("next_bar_open");
        body
    };
    let holdout = locked(&app, &admin, strategy).await;
    let spend = json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "ohlc",
        "bar_timeframe": "1m", "fill_model": "next_bar_open", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false,
    });
    let asked = [
        (
            SWEEPS.to_string(),
            in_ohlc(grid_body(strategy)),
            "an ohlc sweep",
        ),
        (
            format!("{SWEEPS}/walk-forward"),
            in_ohlc(walk_forward::body(strategy)),
            "an ohlc walk-forward",
        ),
        (
            format!("/api/v1/holdouts/{holdout}/spend"),
            spend,
            "an ohlc hold-out spend",
        ),
    ];
    for (path, body, named) in asked {
        let refused = app.call(Method::POST, &path, &admin, Some(body)).await;
        assert_eq!(
            code(&refused),
            (422, Some("unconfigured")),
            "{path}: {}",
            refused.text
        );
        let message = refused.body["error"]["message"].as_str().unwrap();
        assert!(
            message.starts_with(&format!("{named} {LATER}")),
            "{message}"
        );
    }
    let jobs: i64 = sqlx::query_scalar(
        "select count(*) from jobs where kind in ('builder_run', 'sweep', 'walk_forward')",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(jobs, 0);
    app.stop().await;
}
