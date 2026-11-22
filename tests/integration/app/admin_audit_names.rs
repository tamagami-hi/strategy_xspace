use crate::app::TestApp;
use crate::isolation::{caller_of, insert_run, insert_strategy};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::audit::{self, AuditEvent};
use ssp_app::jobs::queue::{self, Kind};
use uuid::Uuid;

async fn recorded(app: &TestApp, kind: &'static str, id: String) {
    let event = AuditEvent {
        action: "fixture_named",
        target_kind: Some(kind),
        target_id: Some(id),
        ..AuditEvent::default()
    };
    let mut connection = app.pool.acquire().await.unwrap();
    audit::record(&mut connection, &event, app.clock.now())
        .await
        .unwrap();
}

#[tokio::test]
async fn audit_names_each_target_a_person_reads_and_leaves_null_what_it_cannot_name() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.user(&admin, "ann").await;
    let ann = caller_of(&app, "ann").await.id;
    let strategy = insert_strategy(&app, ann, "the named straddle").await;
    let run = insert_run(&app, ann, strategy, "the named run").await;
    let mut connection = app.pool.acquire().await.unwrap();
    let job = queue::enqueue(
        &mut connection,
        Some(ann),
        Kind::BuilderRun,
        &json!({"run_id": run}),
        app.clock.now(),
    )
    .await
    .unwrap()
    .id;
    drop(connection);
    recorded(&app, "user", ann.to_string()).await;
    recorded(&app, "strategy", strategy.to_string()).await;
    recorded(&app, "run", run.to_string()).await;
    recorded(&app, "job", job.to_string()).await;
    recorded(&app, "run", Uuid::now_v7().to_string()).await;
    recorded(&app, "setting", "max_builder_jobs".into()).await;
    let reply = app
        .call(
            Method::GET,
            "/api/v1/admin/audit?action=fixture_named",
            &admin,
            None,
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let named: Vec<(Value, Value)> = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|item| (item["target_kind"].clone(), item["target_name"].clone()))
        .collect();
    assert_eq!(
        named,
        [
            (json!("user"), json!("ann")),
            (json!("strategy"), json!("the named straddle")),
            (json!("run"), json!("the named run")),
            (json!("job"), json!("builder_run")),
            (json!("run"), Value::Null),
            (json!("setting"), Value::Null),
        ]
    );
    app.stop().await;
}
