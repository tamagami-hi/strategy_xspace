use crate::builder::ended;
use crate::limits::support::{Ready, adjustment, ready, send};
use crate::market_read::{ask_for, asked, job_ended, rate};
use crate::runs::post_run;
use crate::runs_ohlc::{candle_app, candle_week, colour, ohlc_body, put_credit, strategy_of};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::clock::Clock;
use ssp_app::jobs::analysis;
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::market_read::ATTRIBUTION;
use ssp_core::exposure::minutes::NO_IV_FORM;
use ssp_core::exposure::rows::{ATTRIBUTION_FILE, AttributionRow};
use ssp_core::results::table::read_table;
use std::path::Path;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct Attributed {
    id: Uuid,
    adjustment_id: Option<Uuid>,
    output_path: String,
    automatic: bool,
    seed: String,
    parameters: sqlx::types::Json<Value>,
}

async fn attributions(pool: &PgPool, run: Uuid) -> Vec<Attributed> {
    sqlx::query_as(
        "select id, adjustment_id, output_path, automatic, seed::text as seed, parameters \
         from analyses where kind = 'attribution' and subject_kind = 'run' \
         and subject_ids = array[$1] order by created_at, id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn jobs_of(pool: &PgPool, analysis: Uuid) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "select id, kind from jobs where target->>'analysis_id' = $1 order by created_at, id",
    )
    .bind(analysis.to_string())
    .fetch_all(pool)
    .await
    .unwrap()
}

fn base_view(ready: &Ready) -> String {
    let folder = run_folder(Path::new(""), ready.work.owner_id, ready.run);
    folder.join("analysis/base").to_string_lossy().into_owned()
}

async fn read_ended(pool: &PgPool, attributed: &Attributed) -> String {
    let jobs = jobs_of(pool, attributed.id).await;
    assert_eq!(jobs[0].1, "market_read", "{jobs:?}");
    job_ended(pool, jobs[0].0).await.0
}

pub async fn settled(pool: &PgPool, run: Uuid) {
    for attributed in attributions(pool, run).await {
        read_ended(pool, &attributed).await;
        for query in [
            "update jobs set status = 'done' where target->>'analysis_id' = $1::text",
            "update analyses set status = 'done', results_bytes = 0 where id::text = $1::text",
        ] {
            sqlx::query(query)
                .bind(attributed.id.to_string())
                .execute(pool)
                .await
                .unwrap();
        }
    }
}

#[tokio::test]
async fn a_finished_run_works_out_its_base_view_s_attribution_with_no_request() {
    let ready = ready().await;
    let pool = &ready.work.app.pool;
    let found = attributions(pool, ready.run).await;
    assert_eq!(found.len(), 1, "one attribution for the base view");
    let attributed = &found[0];
    assert_eq!(attributed.adjustment_id, None);
    assert_eq!(
        attributed.output_path,
        format!("{}-attribution", base_view(&ready))
    );
    assert!(attributed.automatic);
    let derived = analysis::seed(ready.run, None, ATTRIBUTION).to_string();
    assert_eq!(attributed.seed, derived);
    assert_eq!(attributed.parameters.0, json!({}));
    assert_eq!(read_ended(pool, attributed).await, "done");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_new_adjustment_works_out_its_own_view_s_attribution() {
    let ready = ready().await;
    let applied = send(adjustment(&ready, &ready.work.owner, 1)).await;
    assert_eq!(applied.status, 201, "{}", applied.text);
    let made: Uuid = applied.body["adjustment_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let pool = &ready.work.app.pool;
    let found = attributions(pool, ready.run).await;
    let views: Vec<Option<Uuid>> = found.iter().map(|each| each.adjustment_id).collect();
    assert_eq!(views, [None, Some(made)]);
    let folder = run_folder(Path::new(""), ready.work.owner_id, ready.run);
    let expected = folder.join(format!("analysis/{made}-attribution"));
    assert_eq!(found[1].output_path, expected.to_string_lossy());
    assert_eq!(read_ended(pool, &found[1]).await, "done");
    let again = send(adjustment(&ready, &ready.work.owner, 1)).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(attributions(pool, ready.run).await.len(), 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_view_that_has_an_attribution_is_not_given_another() {
    let ready = ready().await;
    let pool = &ready.work.app.pool;
    let now = ready.work.app.clock.now();
    let mut connection = pool.acquire().await.unwrap();
    let view = base_view(&ready);
    let again = analysis::queue_read(&mut connection, ATTRIBUTION, ready.run, None, &view, now);
    assert_eq!(again.await.unwrap(), None);
    drop(connection);
    let found = attributions(pool, ready.run).await;
    assert_eq!(found.len(), 1);
    let jobs = jobs_of(pool, found[0].id).await;
    let reads = jobs.iter().filter(|(_, kind)| kind == "market_read");
    assert_eq!(reads.count(), 1, "{jobs:?}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_attribution_is_asked_for_again_once_the_automatic_one_has_ended() {
    let ready = ready().await;
    let pool = &ready.work.app.pool;
    let found = attributions(pool, ready.run).await;
    read_ended(pool, &found[0]).await;
    let early = ask_for(&ready.work, ready.run, ATTRIBUTION).await;
    assert_eq!(early.status, 409, "{}", early.text);
    settled(pool, ready.run).await;
    let (id, read) = asked(&ask_for(&ready.work, ready.run, ATTRIBUTION).await);
    assert_eq!(job_ended(pool, read).await.0, "done");
    let found = attributions(pool, ready.run).await;
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].id, id);
    assert!(!found[1].automatic);
    assert_eq!(found[1].output_path, found[0].output_path);
    ready.work.app.stop().await;
}

async fn candle_rows(iv: Value) -> Vec<AttributionRow> {
    let app = candle_app(Some(&candle_week())).await;
    rate(&app, "2026-01-01").await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let mut candles = colour();
    candles["iv"] = iv;
    let posted = post_run(&app, &ann, ohlc_body(strategy, candles)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let found = attributions(&app.pool, run).await;
    assert_eq!(
        found.len(),
        1,
        "a run on candles alone works out its attribution"
    );
    assert_eq!(found[0].adjustment_id, None);
    assert_eq!(read_ended(&app.pool, &found[0]).await, "done");
    let view = app.data_path().join(&found[0].output_path).join("view");
    let rows = read_table(&view.join(ATTRIBUTION_FILE)).unwrap();
    app.stop().await;
    rows
}

#[tokio::test]
async fn a_run_on_candles_alone_reads_its_days_from_the_minute_files() {
    let rows = candle_rows(json!("black76")).await;
    let dates: Vec<String> = rows.iter().map(|row| row.date.to_string()).collect();
    assert_eq!(dates, ["2026-07-29", "2026-07-30"]);
    for row in &rows {
        assert_eq!(row.unknown, None, "{row:?}");
        assert!(row.reads > 0, "{row:?}");
    }
}

#[tokio::test]
async fn a_candle_run_with_no_iv_form_says_so_and_never_no_market_data() {
    let rows = candle_rows(Value::Null).await;
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row.unknown.as_deref(), Some(NO_IV_FORM), "{row:?}");
    }
}

pub async fn automatic_of(pool: &PgPool, run: Uuid) -> Uuid {
    let found = attributions(pool, run).await;
    let automatic = found.iter().find(|each| each.automatic).unwrap();
    automatic.id
}

pub async fn settled_ready() -> Ready {
    let ready = ready().await;
    settled(&ready.work.app.pool, ready.run).await;
    ready
}
