use crate::app::{Auth, Reply, TestApp};
use crate::builder::ended;
use crate::runs::{builder_jobs, run_body};
use crate::runs_ohlc::{
    adverse, candle_app, candle_week, code, ohlc_body, put_credit, strategy_of,
};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const PAIR: &str = "/api/v1/runs/pair";
const FROM: &str = "2026-07-27";
const TO: &str = "2026-10-28";

fn seconds(strategy: Uuid) -> Value {
    let mut body = run_body(strategy, FROM, TO);
    body["name"] = json!("put credit, per second");
    body
}

fn minutes(strategy: Uuid) -> Value {
    let mut body = ohlc_body(strategy, adverse());
    body["name"] = json!("put credit, 1m candles");
    body["date_from"] = json!(FROM);
    body["date_to"] = json!(TO);
    body
}

async fn post_pair(app: &TestApp, auth: &Auth, runs: [Value; 2]) -> Reply {
    app.call(Method::POST, PAIR, auth, Some(json!({ "runs": runs })))
        .await
}

pub async fn queued_pair(app: &TestApp, auth: &Auth) -> [Uuid; 2] {
    let strategy = strategy_of(app, auth, put_credit()).await;
    let posted = post_pair(app, auth, [seconds(strategy), minutes(strategy)]).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let id = |at: usize| {
        posted.body["runs"][at]["run_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    };
    [id(0), id(1)]
}

async fn runs_held(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from runs")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_seconds_run_and_a_minutes_run_are_queued_together_and_each_ends() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let [first, second] = queued_pair(&app, &ann).await;
    assert_eq!(builder_jobs(&app).await, 2);
    for run in [first, second] {
        assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    }
    let modes: Vec<(String, String)> =
        sqlx::query_as("select name, data_mode from runs where id = any($1) order by name")
            .bind(vec![first, second])
            .fetch_all(&app.pool)
            .await
            .unwrap();
    let named = |name: &str, mode: &str| (name.to_string(), mode.to_string());
    let expected = [
        named("put credit, 1m candles", "ohlc"),
        named("put credit, per second", "per_second"),
    ];
    assert_eq!(modes, expected);
    app.stop().await;
}

#[tokio::test]
async fn a_pair_is_refused_whole_when_either_run_is() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let mut unchosen = minutes(strategy);
    unchosen["candles"] = json!({ "slippage_paise": 50 });
    let refused = post_pair(&app, &ann, [seconds(strategy), unchosen]).await;
    assert_eq!(
        code(&refused),
        (400, Some("validation_failed")),
        "{}",
        refused.text
    );
    assert_eq!(refused.body["error"]["details"][0]["path"], "candles.path");
    let twice = post_pair(&app, &ann, [seconds(strategy), seconds(strategy)]).await;
    assert_eq!(
        code(&twice),
        (400, Some("validation_failed")),
        "{}",
        twice.text
    );
    let paired = "a per_second run and an ohlc run";
    assert_eq!(twice.body["error"]["details"][0]["problem"], paired);
    let mut later = minutes(strategy);
    later["date_from"] = json!("2026-07-28");
    let apart = post_pair(&app, &ann, [seconds(strategy), later]).await;
    let same = "one strategy version over one range";
    assert_eq!(
        apart.body["error"]["details"][0]["problem"], same,
        "{}",
        apart.text
    );
    assert_eq!((builder_jobs(&app).await, runs_held(&app).await), (0, 0));
    app.stop().await;
}

#[tokio::test]
async fn compare_names_the_days_only_one_run_of_the_pair_holds() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let [seconds, minutes] = queued_pair(&app, &ann).await;
    for run in [seconds, minutes] {
        assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    }
    let asked = json!({ "run_ids": [seconds, minutes] });
    let compared = app
        .call(Method::POST, "/api/v1/runs/compare", &ann, Some(asked))
        .await;
    assert_eq!(compared.status, 200, "{}", compared.text);
    let only = &compared.body["only_in"];
    let july = [
        "2026-07-27",
        "2026-07-28",
        "2026-07-29",
        "2026-07-30",
        "2026-07-31",
    ];
    assert_eq!(only[minutes.to_string()], json!(july), "{only}");
    let october = only[seconds.to_string()].as_array().unwrap();
    assert!(!october.is_empty(), "{only}");
    assert!(
        october
            .iter()
            .all(|day| day.as_str().unwrap().starts_with("2026-10")),
        "{only}"
    );
    app.stop().await;
}
