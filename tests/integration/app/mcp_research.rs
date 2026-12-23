use crate::analysis_delete::done_base;
use crate::limits::support::{Ready, ready};
use crate::mcp::{answer, connect_as, headline_of, kept, refusal, without_left_out};
use crate::sweep_trials::swept_two;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::mcp::cut::columns;

async fn route(ready: &Ready, path: &str) -> Value {
    let work = &ready.work;
    let reply = work.app.call(Method::GET, path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

#[tokio::test]
async fn every_research_tool_answers_as_its_route_and_another_user_sees_none_of_it() {
    let ready = ready().await;
    let work = &ready.work;
    let (sweep, _) = swept_two(work).await;
    let analysis = done_base(&ready).await.to_string();
    let client = connect_as(&work.app, "ann", "ann.access").await;
    let run = ready.run.to_string();
    let slippage = route(&ready, &format!("/api/v1/runs/{run}/slippage")).await;
    assert_eq!(
        answer(&client, "get_run_slippage", json!({"run_id": run})).await,
        slippage
    );
    let mut listed = route(&ready, "/api/v1/sweeps?order=newest&limit=20").await;
    for item in listed["items"].as_array_mut().unwrap() {
        let objective = item["objective"].as_str().unwrap().to_string();
        let shown = [objective.as_str(), "trades_counted", "labels"];
        item["best_trial"]["metrics"] = kept(&item["best_trial"]["metrics"], &shown);
        let range = ["name", "date_from", "date_to", "data_mode", "bar_timeframe"];
        item["run_fields"] = kept(&item["run_fields"], &range);
    }
    assert!(listed["items"][0]["best_trial"]["run_id"].is_string());
    assert_eq!(
        without_left_out(answer(&client, "list_sweeps", json!({})).await),
        listed
    );
    let mut whole = route(&ready, &format!("/api/v1/sweeps/{sweep}")).await;
    let objective = whole["objective"].as_str().unwrap().to_string();
    let best = headline_of(&whole["best_trial"]["metrics"], &[&objective]);
    whole["best_trial"]["metrics"] = best;
    if let Some(scope) = whole["validation"]["scopes"].get_mut(0) {
        let tested = scope["adjusted_p_values"]["value"].clone();
        if let Some(rows) = tested.as_array().filter(|rows| !rows.is_empty()) {
            let of_best = |row: &&Value| row["trial_index"] == scope["best"]["trial_index"];
            let best = rows.iter().find(of_best).cloned();
            scope["adjusted_p_values"]["value"] = json!({"count": rows.len(), "best_trial": best});
        }
    }
    let given = json!({"sweep_id": sweep});
    assert_eq!(
        without_left_out(answer(&client, "get_sweep", given).await),
        whole
    );
    let path = format!("/api/v1/sweeps/{sweep}/trials?sort=calmar&order=desc&limit=5");
    let mut trials = route(&ready, &path).await;
    for item in trials["items"].as_array_mut().unwrap() {
        item["metrics"] = headline_of(&item["metrics"], &["calmar"]);
    }
    let given = json!({"sweep_id": sweep, "sort": "calmar", "order": "desc", "limit": 5});
    assert_eq!(
        without_left_out(answer(&client, "get_sweep_trials", given).await),
        trials
    );
    let mut jobs = route(&ready, "/api/v1/jobs?order=newest&limit=20").await;
    for item in jobs["items"].as_array_mut().unwrap() {
        let counted = [
            "days_done",
            "days_total",
            "days_traded",
            "trials_done",
            "trials_total",
            "trials_running",
        ];
        item["progress"] = kept(&item["progress"], &counted);
    }
    assert_eq!(
        without_left_out(answer(&client, "list_jobs", json!({"order": "newest"})).await),
        jobs
    );
    let plain = [
        (
            "get_sweep_surface",
            format!("/api/v1/sweeps/{sweep}/surface?x=sl_pct&y=reentries&metric=net_pnl"),
            json!({"sweep_id": sweep, "x": "sl_pct", "y": "reentries", "metric": "net_pnl"}),
        ),
        (
            "list_analyses",
            "/api/v1/analyses?limit=20".to_string(),
            json!({}),
        ),
        (
            "get_analysis",
            format!("/api/v1/analyses/{analysis}"),
            json!({"analysis_id": analysis}),
        ),
        (
            "get_analysis_report",
            format!("/api/v1/analyses/{analysis}/report"),
            json!({"analysis_id": analysis}),
        ),
    ];
    for (name, path, given) in plain {
        let expected = route(&ready, &path).await;
        assert_eq!(answer(&client, name, given).await, expected, "{name}");
    }
    let table = route(&ready, &format!("/api/v1/analyses/{analysis}/tables/days")).await;
    let rows = table["rows"].as_array().unwrap();
    assert!(rows.len() > 1, "{table}");
    let given = json!({"analysis_id": analysis, "name": "days", "offset": 1, "limit": 1});
    let cut = answer(&client, "get_analysis_table", given).await;
    assert_eq!(cut["rows"], columns(&rows[1..2]));
    assert_eq!(cut["total"], rows.len());
    let next = (rows.len() > 2).then_some(2);
    assert_eq!(cut["next_offset"], json!(next));

    work.app.user(&work.admin, "bob").await;
    let bob = connect_as(&work.app, "bob", "bob.access").await;
    let strategy = work.strategy.to_string();
    let theirs = [
        ("get_strategy", json!({"strategy_id": strategy})),
        ("get_sweep", json!({"sweep_id": sweep})),
        ("get_sweep_trials", json!({"sweep_id": sweep})),
        (
            "get_sweep_surface",
            json!({"sweep_id": sweep, "x": "sl_pct", "y": "reentries", "metric": "net_pnl"}),
        ),
        ("get_analysis", json!({"analysis_id": analysis})),
        ("get_analysis_report", json!({"analysis_id": analysis})),
        (
            "get_analysis_table",
            json!({"analysis_id": analysis, "name": "days"}),
        ),
        ("get_run_slippage", json!({"run_id": run})),
    ];
    for (name, given) in theirs {
        let refused = refusal(&bob, name, given).await;
        assert_eq!(refused["error"]["code"], "not_found", "{name}: {refused}");
    }
    for name in [
        "list_strategies",
        "list_runs",
        "list_sweeps",
        "list_analyses",
        "list_jobs",
    ] {
        let listed = answer(&bob, name, json!({})).await.to_string();
        for id in [&strategy, &sweep, &analysis, &run] {
            assert!(!listed.contains(id.as_str()), "{name}: {listed}");
        }
    }
    let shared = work
        .app
        .call(
            Method::POST,
            &format!("/api/v1/runs/{run}/shares"),
            &work.owner,
            Some(json!({"grantee_username": "bob"})),
        )
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    for name in ["get_analysis", "get_analysis_report"] {
        let given = json!({"analysis_id": analysis});
        assert_eq!(
            answer(&bob, name, given.clone()).await["id"],
            answer(&client, name, given).await["id"],
            "{name}"
        );
    }
    let table = answer(
        &bob,
        "get_analysis_table",
        json!({"analysis_id": analysis, "name": "days"}),
    )
    .await;
    assert_eq!(table["total"], rows.len());
    for (name, given) in [
        ("get_strategy", json!({"strategy_id": strategy})),
        ("get_sweep", json!({"sweep_id": sweep})),
        ("get_sweep_trials", json!({"sweep_id": sweep})),
    ] {
        let refused = refusal(&bob, name, given).await;
        assert_eq!(refused["error"]["code"], "not_found", "{name}: {refused}");
    }
    ready.work.app.stop().await;
}
