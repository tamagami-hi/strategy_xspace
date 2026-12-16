use crate::app::{Auth, Reply, TestApp};
use crate::isolation::caller_of;
use crate::run_folder::{DAY_1, DAY_2, Finished, finished_run, write_view};
use crate::runs::{RUNS, started, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_app::jobs::builder::run_folder;
use ssp_core::metrics::trades::trade_metrics;
use ssp_core::results::fills::COMPONENTS;
use ssp_core::results::settings::{DayOfWeek, Settings};
use uuid::Uuid;

pub struct Done {
    pub app: TestApp,
    pub admin: Auth,
    pub owner: Auth,
    pub run: Uuid,
    pub folder: std::path::PathBuf,
    pub finished: Finished,
}

pub async fn done_run() -> Done {
    let app = started().await;
    let admin = app.admin().await;
    let owner = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &owner, "straddle", "NIFTY").await;
    let ann = caller_of(&app, "ann").await.id;
    let run = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, date_to, \
         data_mode, fill_model, capital_paise, status, days_total, days_done, metrics) values \
         ($1, $2, $3, 1, 'straddle', '2026-09-01', '2026-10-29', 'per_second', 'next_touch', \
         50000000, 'done', 2, 2, '{}')",
    )
    .bind(run)
    .bind(ann)
    .bind(strategy)
    .execute(&app.pool)
    .await
    .unwrap();
    let charges = tables::charges(&app.pool).await.unwrap();
    let folder = run_folder(app.data_path(), ann, run);
    let finished = finished_run(&folder, &charges);
    Done {
        app,
        admin,
        owner,
        run,
        folder,
        finished,
    }
}

pub async fn get(done: &Done, auth: &Auth, route: &str) -> Reply {
    let path = format!("{RUNS}/{}/{route}", done.run);
    done.app.call(Method::GET, &path, auth, None).await
}

pub async fn record_adjustment(
    done: &Done,
    adjustment: Uuid,
    settings: &Settings,
    metrics: &Value,
) {
    let ann = caller_of(&done.app, "ann").await.id;
    let trial = Uuid::now_v7();
    sqlx::query(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, \
         source, run_id, adjustment_id, daily_path) select $1, owner_id, strategy_id, date_from, \
         date_to, data_mode, 'adjustment', id, $2, 'daily.parquet' from runs where id = $3",
    )
    .bind(trial)
    .bind(adjustment)
    .bind(done.run)
    .execute(&done.app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into run_adjustments (id, run_id, owner_id, created_by, settings, settings_hash, \
         trial_id, metrics) values ($1, $2, $3, $3, $4, '\\x00', $5, $6)",
    )
    .bind(adjustment)
    .bind(done.run)
    .bind(ann)
    .bind(serde_json::to_value(settings).unwrap())
    .bind(trial)
    .bind(metrics)
    .execute(&done.app.pool)
    .await
    .unwrap();
}

#[path = "results_arrow.rs"]
mod arrow_stream;

fn nano(value: Option<i128>) -> Value {
    value.map_or(Value::Null, |value| json!(value.to_string()))
}

#[tokio::test]
async fn the_base_view_serves_the_metrics_days_trades_fills_events_and_curve() {
    let done = done_run().await;
    let owner = &done.owner;
    let base = &done.finished.base;
    let metrics = get(&done, owner, "metrics").await;
    assert_eq!(metrics.status, 200, "{}", metrics.text);
    let mut fields: Vec<&String> = metrics.body.as_object().unwrap().keys().collect();
    fields.sort_unstable();
    assert_eq!(fields, ["metrics", "unknown", "view"]);
    assert_eq!(metrics.body["view"], "base");
    assert_eq!(
        metrics.body["metrics"],
        serde_json::to_value(&base.metrics).unwrap()
    );
    assert!(
        metrics.body["unknown"]["causes"].is_array(),
        "{}",
        metrics.text
    );
    let daily = get(&done, owner, "daily").await;
    assert_eq!(daily.body["view"], "base", "{}", daily.text);
    let first = &base.days[0];
    assert_eq!(
        daily.body["days"][0],
        json!({
            "date": "2026-09-01", "status": "traded", "trades": 1,
            "gross_pnl_paise": first.day.gross_pnl, "spread_slippage_paise": 0,
            "charges_paise": first.day.charges, "net_pnl_paise": first.day.net_pnl,
            "max_open_profit_paise": 65_000, "max_open_loss_paise": 0,
            "max_profit_ts": done.finished.trades[0].exit_ts,
            "max_loss_ts": done.finished.trades[0].exit_ts, "dte_nearest": 1, "weekday": "tue",
            "first_entry_ts": done.finished.trades[0].entry_ts, "vix_open_x100": 1_230,
            "vix_entry_x100": 1_235, "vix_close_x100": 1_240, "regime_labels": {},
            "spot_open_paise": 2_455_000, "spot_close_paise": 2_456_000, "gaps": 0,
            "data_source": "archive", "kept": true, "removed_by": null,
            "pct_slippage_paise": first.pct_slippage, "unknown": COMPONENTS,
            "left_out": null,
        })
    );
    let trades = get(&done, owner, "trades").await;
    assert_eq!(trades.body["total"], 2, "{}", trades.text);
    let viewed = &base.trades[0];
    let trade = &viewed.trade;
    assert_eq!(
        trades.body["items"][0],
        json!({
            "trade_id": 1, "leg": 0, "key": "OPT:NFO:NIFTY:2026-11-03:2455000:CE", "underlying": "NIFTY",
            "option_type": "CE", "strike_paise": 2_455_000, "expiry": "2026-09-02", "dte": 1,
            "entry_ts": trade.entry_ts, "exit_ts": trade.exit_ts, "entry_date": "2026-09-01",
            "weekday": "tue", "side": "sell", "quantity": 65, "entry_price_paise": 10_000,
            "exit_price_paise": 9_000, "gross_pnl_paise": 65_000, "spread_slippage_paise": 0,
            "charges_nano_paise": nano(trade.charges), "net_pnl_nano_paise": nano(trade.net_pnl),
            "mae_paise": 0, "mfe_paise": 65_000, "holding_seconds": 1_800,
            "exit_reason": "target", "re_entry_count": 0, "entry_fill_id": 1, "exit_fill_id": 2,
            "vix_entry_x100": 1_235, "pct_slippage_nano_paise": nano(viewed.pct_slippage),
            "unknown": COMPONENTS, "position": null,
        })
    );
    let want = trade_metrics(&base.trades);
    assert_eq!(
        trades.body["metrics"],
        json!({"trades": want.trades, "legs": 2, "trades_counted": "legs",
               "win_rate": want.win_rate, "avg_win": want.avg_win, "avg_loss": want.avg_loss})
    );
    let fills = get(&done, owner, "fills?trade_id=2").await;
    let ids: Vec<&Value> = fills.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fill| &fill["fill_id"])
        .collect();
    assert_eq!(ids, [&json!(3), &json!(4)], "{}", fills.text);
    let fill = &done.finished.fills[2];
    assert_eq!(
        fills.body["items"][0],
        json!({
            "fill_id": 3, "ts": fill.ts, "date": "2026-10-29", "decision_ts": fill.decision_ts,
            "key": "OPT:NFO:NIFTY:2026-11-03:2455000:CE", "leg": 0, "side": "sell", "opens": true, "quantity": 65,
            "lots": 1, "lot_size": 65, "lot_size_verified": false, "fill_price_paise": 10_000,
            "decision_ltp_paise": 10_000, "decision_bid_paise": 9_990,
            "decision_ask_paise": 10_010, "spread_slippage_paise": 0, "charges_nano_paise": null,
            "charge_components_nano_paise": {
                "stt": null, "stt_on_exercise": null, "exchange_txn": null, "sebi_fee": null,
                "stamp_duty": null, "ipft": null, "clearing": null, "brokerage": null, "gst": null,
            },
            "fill_delay_seconds": 0, "filled_at_decision_touch": false,
            "unfilled_at_close": false, "displayed_qty": 1_800, "exceeded_displayed_qty": false,
            "settlement_approximate": false, "reason": "entry",
        })
    );
    let events = get(&done, owner, "events?kind=order").await;
    assert_eq!(events.body["total"], 2, "{}", events.text);
    assert_eq!(
        events.body["items"][1],
        json!({"ts": done.finished.fills[2].decision_ts, "date": "2026-10-29", "kind": "order",
               "leg": 0, "key": "OPT:NFO:NIFTY:2026-11-03:2455000:CE", "detail": {"side": "sell"}})
    );
    let curve = get(&done, owner, "equity").await;
    assert_eq!(
        (&curve.body["view"], &curve.body["resolution"]),
        (&json!("base"), &json!("day"))
    );
    assert_eq!(curve.body["points"].as_array().unwrap().len(), 2);
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let unmoved = done.finished.view(&charges, &Settings::default());
    write_view(&done.folder, "base", &unmoved);
    let curve = get(&done, owner, "equity").await;
    assert_eq!(curve.body["resolution"], "downsampled", "{}", curve.text);
    assert_eq!(curve.body["points"].as_array().unwrap().len(), 4);
    let one_day = get(&done, owner, "equity?date=2026-10-29").await;
    let point = &done.finished.equity[3];
    assert_eq!(
        one_day.body["points"],
        json!([
            {"ts": done.finished.equity[2].ts, "date": "2026-10-29", "realised_paise": 0,
             "unrealised_paise": 0, "equity_paise": 0, "open_positions": 1},
            {"ts": point.ts, "date": "2026-10-29", "realised_paise": -130_000,
             "unrealised_paise": 0, "equity_paise": -130_000, "open_positions": 0},
        ])
    );
    done.app.stop().await;
}

#[tokio::test]
async fn the_base_views_equity_holds_its_kept_days_and_ends_at_its_net() {
    let done = done_run().await;
    let owner = &done.owner;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let settings = Settings {
        weekdays: Some(vec![DayOfWeek::of(DAY_1)]),
        ..Settings::default()
    };
    let mut view = done.finished.view(&charges, &settings);
    for day in view.days.iter_mut().filter(|view| view.kept) {
        day.day.net_pnl = Some(64_000);
    }
    write_view(&done.folder, "base", &view);
    let curve = get(&done, owner, "equity?adjustment=base").await;
    assert_eq!(curve.body["resolution"], "downsampled", "{}", curve.text);
    let points = curve.body["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    for point in points {
        assert_eq!(point["date"], DAY_1.to_string(), "{point}");
    }
    assert_eq!(points[0]["equity_paise"], 0);
    assert_eq!(points[1]["equity_paise"], 64_000);
    done.app.stop().await;
}

#[tokio::test]
async fn a_base_view_that_moves_prices_is_drawn_by_the_day() {
    let done = done_run().await;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let settings = Settings {
        slippage_pct_ppb: Some(5_000_000),
        ..Settings::default()
    };
    let view = done.finished.view(&charges, &settings);
    write_view(&done.folder, "base", &view);
    let curve = get(&done, &done.owner, "equity?adjustment=base").await;
    assert_eq!(curve.body["resolution"], "day", "{}", curve.text);
    done.app.stop().await;
}

#[tokio::test]
async fn the_trade_filters_keep_their_trades_page_and_recompute_the_metrics() {
    let done = done_run().await;
    let owner = &done.owner;
    let thursday = get(&done, owner, "trades?weekday=thu").await;
    assert_eq!(thursday.body["total"], 1, "{}", thursday.text);
    assert_eq!(thursday.body["items"][0]["trade_id"], 2);
    let kept = trade_metrics(&done.finished.base.trades[1..]);
    assert_eq!(thursday.body["metrics"]["trades"], json!(kept.trades));
    for (query, want) in [
        ("dte=0,1", vec![1]),
        ("month=2026-10", vec![2]),
        ("date_from=2026-09-01&date_to=2026-09-30", vec![1]),
        ("result=loss", vec![2]),
        ("exit_reason=target", vec![1]),
        ("side=sell&leg=0", vec![1, 2]),
        ("sort=net_pnl&order=desc", vec![1, 2]),
        ("sort=net_pnl&order=asc", vec![2, 1]),
    ] {
        let reply = get(&done, owner, &format!("trades?{query}")).await;
        let ids: Vec<i64> = reply.body["items"]
            .as_array()
            .unwrap_or_else(|| panic!("{query}: {}", reply.text))
            .iter()
            .map(|trade| trade["trade_id"].as_i64().unwrap())
            .collect();
        assert_eq!(ids, want, "{query}");
    }
    let first = get(&done, owner, "trades?limit=1").await;
    let cursor = first.body["next_cursor"].as_str().unwrap().to_string();
    assert_eq!(first.body["items"][0]["trade_id"], 1);
    let next = get(&done, owner, &format!("trades?limit=1&cursor={cursor}")).await;
    assert_eq!(next.body["items"][0]["trade_id"], 2);
    assert_eq!(next.body["next_cursor"], Value::Null);
    let days = get(&done, owner, "daily?weekday=tue").await;
    assert_eq!(days.body["days"].as_array().unwrap().len(), 1);
    for (query, path) in [
        ("dte=one", "dte"),
        ("weekday=funday", "weekday"),
        ("month=2026-13", "month"),
        ("sort=luck", "sort"),
        ("result=draw", "result"),
        ("cursor=nope", "cursor"),
    ] {
        let reply = get(&done, owner, &format!("trades?{query}")).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], path, "{query}");
    }
    done.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_s_view_is_served_when_named_and_when_it_is_current() {
    let done = done_run().await;
    let owner = &done.owner;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let settings = Settings {
        weekdays: Some(vec![DayOfWeek::Tue]),
        ..Settings::default()
    };
    let view = done.finished.view(&charges, &settings);
    let adjustment = Uuid::now_v7();
    write_view(&done.folder, &adjustment.to_string(), &view);
    let metrics = serde_json::to_value(&view.metrics).unwrap();
    record_adjustment(&done, adjustment, &settings, &metrics).await;
    let named = format!("daily?adjustment={adjustment}");
    let days = get(&done, owner, &named).await;
    assert_eq!(days.body["view"], json!(adjustment), "{}", days.text);
    let thursday = &days.body["days"][1];
    assert_eq!(
        (&thursday["kept"], &thursday["removed_by"]),
        (&json!(false), &json!("weekdays"))
    );
    let named = format!("metrics?adjustment={adjustment}");
    assert_eq!(get(&done, owner, &named).await.body["metrics"], metrics);
    sqlx::query("update runs set current_adjustment_id = $2 where id = $1")
        .bind(done.run)
        .bind(adjustment)
        .execute(&done.app.pool)
        .await
        .unwrap();
    let current = get(&done, owner, "trades").await;
    assert_eq!(current.body["view"], json!(adjustment));
    assert_eq!(current.body["total"], 1);
    let base = get(&done, owner, "trades?adjustment=base").await;
    assert_eq!(
        (&base.body["view"], &base.body["total"]),
        (&json!("base"), &json!(2))
    );
    let curve = get(&done, owner, "equity").await;
    let kept_net = view.days[0].day.net_pnl;
    assert_eq!(
        curve.body,
        json!({"view": adjustment, "resolution": "day",
               "points": [{"date": DAY_1.to_string(), "equity_paise": kept_net}]})
    );
    for route in ["metrics", "daily", "trades"] {
        let unknown = format!("{route}?adjustment={}", Uuid::now_v7());
        assert_eq!(get(&done, owner, &unknown).await.status, 404, "{route}");
    }
    let garbage = get(&done, owner, "metrics?adjustment=latest").await;
    assert_eq!(garbage.status, 400, "{}", garbage.text);
    assert_eq!(DAY_2.weekday(), time::Weekday::Thursday);
    done.app.stop().await;
}

#[tokio::test]
async fn results_are_read_by_the_owner_a_grantee_and_the_admin_and_wait_for_the_run() {
    let done = done_run().await;
    let bob = done.app.user(&done.admin, "bob").await;
    let cat = done.app.user(&done.admin, "cat").await;
    let routes = ["metrics", "daily", "trades", "fills", "equity", "events"];
    for route in routes {
        assert_eq!(get(&done, &bob, route).await.status, 404, "bob {route}");
        assert_eq!(
            get(&done, &done.admin, route).await.status,
            200,
            "admin {route}"
        );
    }
    let shares = format!("{RUNS}/{}/shares", done.run);
    let share = json!({"grantee_username": "cat"});
    let owner = &done.owner;
    let shared = done
        .app
        .call(Method::POST, &shares, owner, Some(share))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    for route in routes {
        assert_eq!(get(&done, &cat, route).await.status, 200, "cat {route}");
    }
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(done.run)
        .execute(&done.app.pool)
        .await
        .unwrap();
    let waiting = get(&done, owner, "metrics").await;
    assert_eq!(
        (waiting.status, waiting.body["error"]["code"].as_str()),
        (409, Some("conflict"))
    );
    done.app.stop().await;
}
