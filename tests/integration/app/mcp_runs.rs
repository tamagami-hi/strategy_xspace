use crate::app::Auth;
use crate::mcp::{Client, answer, connect_as, headed, refusal, without_left_out};
use crate::results::{Done, done_run};
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::mcp::cut::{columns, counted};

const NO_SUCH_RUN: &str = "0190a0a0-0000-7000-8000-000000000009";

async fn route(done: &Done, auth: &Auth, tail: &str) -> Value {
    let reply = done
        .app
        .call(Method::GET, &format!("{RUNS}{tail}"), auth, None)
        .await;
    assert_eq!(reply.status, 200, "{tail}: {}", reply.text);
    reply.body
}

fn as_columns(mut body: Value, field: &str) -> Value {
    let rows: Vec<Value> = body[field].as_array().unwrap().clone();
    body[field] = columns(&rows);
    body
}

async fn admin_opened(done: &Done) -> i64 {
    sqlx::query_scalar("select count(*) from audit_events where action = 'admin_opened'")
        .fetch_one(&done.app.pool)
        .await
        .unwrap()
}

fn run_tools(run: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("get_run", json!({"run_id": run})),
        ("get_run_metrics", json!({"run_id": run})),
        (
            "get_run_daily",
            json!({"run_id": run, "date_from": "2026-09-01", "date_to": "2026-10-31"}),
        ),
        ("get_run_trades", json!({"run_id": run})),
        ("get_run_breakdown", json!({"run_id": run, "by": "weekday"})),
        ("get_run_slippage", json!({"run_id": run})),
        ("list_run_adjustments", json!({"run_id": run})),
        ("compare_runs", json!({"run_ids": [run]})),
    ]
}

async fn not_found_everywhere(client: &Client, run: &str) {
    for ((name, theirs), (_, none)) in run_tools(run).into_iter().zip(run_tools(NO_SUCH_RUN)) {
        let refused = refusal(client, name, theirs).await;
        assert_eq!(refused["error"]["code"], "not_found", "{name}: {refused}");
        assert_eq!(refused, refusal(client, name, none).await, "{name}");
    }
}

#[tokio::test]
async fn every_run_tool_answers_as_its_route_with_its_cut() {
    let done = done_run().await;
    let (owner, run) = (&done.owner, done.run.to_string());
    let client = connect_as(&done.app, "ann", "ann.access").await;
    let listed = route(&done, owner, "?order=newest&limit=20").await;
    assert_eq!(
        without_left_out(answer(&client, "list_runs", json!({})).await),
        headed(listed)
    );
    let mut read = route(&done, owner, &format!("/{run}")).await;
    if let Some(progress) = read
        .get_mut("job")
        .and_then(|job| job.get_mut("progress"))
        .and_then(Value::as_object_mut)
    {
        progress.remove("metrics");
        for name in [
            "charge_rows",
            "brokerage_rows",
            "lot_size_rows",
            "freeze_rows",
            "left_out",
            "refused_candles",
        ] {
            if let Some(rows) = progress.get_mut(name) {
                *rows = counted(rows);
            }
        }
    }
    assert_eq!(
        without_left_out(answer(&client, "get_run", json!({"run_id": run})).await),
        read
    );
    let mut adjustments = route(&done, owner, &format!("/{run}/adjustments")).await;
    adjustments["total"] = json!(0);
    adjustments["next_offset"] = Value::Null;
    assert_eq!(
        without_left_out(answer(&client, "list_run_adjustments", json!({"run_id": run})).await),
        headed(adjustments)
    );
    let plain = [
        (
            "get_run_metrics",
            "metrics?adjustment=base",
            json!({"view": "base"}),
        ),
        (
            "get_run_breakdown",
            "breakdown?by=weekday&side=sell",
            json!({"by": "weekday", "side": "sell"}),
        ),
    ];
    for (name, tail, mut given) in plain {
        given["run_id"] = json!(run);
        let expected = route(&done, owner, &format!("/{run}/{tail}")).await;
        assert_eq!(answer(&client, name, given).await, expected, "{name}");
    }
    let daily = route(
        &done,
        owner,
        &format!("/{run}/daily?date_from=2026-09-01&date_to=2026-10-31"),
    )
    .await;
    let given = json!({"run_id": run, "date_from": "2026-09-01", "date_to": "2026-10-31"});
    assert_eq!(
        answer(&client, "get_run_daily", given).await,
        as_columns(daily, "days")
    );
    let mut trades = route(&done, owner, &format!("/{run}/trades?limit=20")).await;
    let gone = trades.as_object_mut().unwrap().remove("left_out");
    assert_eq!(gone, Some(json!([])));
    assert_eq!(
        answer(&client, "get_run_trades", json!({"run_id": run})).await,
        as_columns(trades, "items")
    );
    let compared = done
        .app
        .call(
            Method::POST,
            &format!("{RUNS}/compare"),
            owner,
            Some(json!({"run_ids": [run], "adjustments": {}})),
        )
        .await;
    assert_eq!(compared.status, 200, "{}", compared.text);
    let mut expected = compared.body;
    for name in ["dates", "daily", "filtered", "only_in"] {
        if let Some(found) = expected.get_mut(name) {
            *found = counted(found);
        }
    }
    for name in ["pnl_by_week", "pnl_by_month", "drawdowns_top5"] {
        let value = &mut expected["runs"][0]["metrics"][name]["value"];
        *value = counted(value);
    }
    assert_eq!(
        without_left_out(answer(&client, "compare_runs", json!({"run_ids": [run]})).await),
        expected
    );
    done.app.stop().await;
}

#[tokio::test]
async fn a_run_not_done_answers_conflict_with_the_routes_words() {
    let done = done_run().await;
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(done.run)
        .execute(&done.app.pool)
        .await
        .unwrap();
    let client = connect_as(&done.app, "ann", "ann.access").await;
    let route = done
        .app
        .call(
            Method::GET,
            &format!("{RUNS}/{}/metrics", done.run),
            &done.owner,
            None,
        )
        .await;
    assert_eq!(route.status, 409, "{}", route.text);
    let refused = refusal(&client, "get_run_metrics", json!({"run_id": done.run})).await;
    assert_eq!(refused["error"]["code"], "conflict");
    assert_eq!(refused["error"]["message"], route.body["error"]["message"]);
    done.app.stop().await;
}

#[tokio::test]
async fn another_users_run_is_not_found_until_it_is_shared_and_then_only_it_reads() {
    let done = done_run().await;
    let run = done.run.to_string();
    done.app.user(&done.admin, "bob").await;
    let bob = connect_as(&done.app, "bob", "bob.access").await;
    not_found_everywhere(&bob, &run).await;
    for name in [
        "list_runs",
        "list_shared_runs",
        "list_jobs",
        "list_analyses",
    ] {
        let listed = answer(&bob, name, json!({})).await;
        assert!(!listed.to_string().contains(&run), "{name}: {listed}");
    }
    let shares = format!("{RUNS}/{run}/shares");
    let share = json!({"grantee_username": "bob"});
    let shared = done
        .app
        .call(Method::POST, &shares, &done.owner, Some(share))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let listed = answer(&bob, "list_shared_runs", json!({})).await;
    assert!(listed.to_string().contains(&run), "{listed}");
    assert_eq!(
        answer(&bob, "get_run", json!({"run_id": run})).await["id"],
        json!(run)
    );
    answer(&bob, "list_run_adjustments", json!({"run_id": run})).await;
    let strategy: uuid::Uuid = sqlx::query_scalar("select strategy_id from runs where id = $1")
        .bind(done.run)
        .fetch_one(&done.app.pool)
        .await
        .unwrap();
    let refused = refusal(&bob, "get_strategy", json!({"strategy_id": strategy})).await;
    assert_eq!(refused["error"]["code"], "not_found");
    assert!(
        !answer(&bob, "list_runs", json!({}))
            .await
            .to_string()
            .contains(&run)
    );
    done.app.stop().await;
}

#[tokio::test]
async fn the_admins_connection_reads_no_other_users_run_and_opens_nothing() {
    let done = done_run().await;
    let run = done.run.to_string();
    let admin = connect_as(&done.app, "admin", "admin.access").await;
    not_found_everywhere(&admin, &run).await;
    let listed = answer(&admin, "list_runs", json!({})).await;
    assert!(!listed.to_string().contains(&run), "{listed}");
    assert_eq!(admin_opened(&done).await, 0);
    let session = done
        .app
        .call(Method::GET, &format!("{RUNS}/{run}"), &done.admin, None)
        .await;
    assert_eq!(session.status, 200, "{}", session.text);
    assert_eq!(admin_opened(&done).await, 1);
    done.app.stop().await;
}
