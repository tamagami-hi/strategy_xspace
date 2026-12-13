use crate::app::{Auth, Reply, TestApp};
use crate::limits::support::{Ready, Work, finished, work};
use crate::market_read::{analysis, ask_for, asked, job, job_ended, run_files};
use crate::runs::run_body;
use crate::span_days::{SpanDays, elm_of, nifty_of};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::margin::rows::STORED_DAYS;
use ssp_core::margin::rows::{MARGIN_FILE, MarginRecord, MarginRow, RECORD_FILE};
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use ssp_core::results::trades::Trade;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use time::Date;
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";
const DAYS: [&str; 2] = ["2026-10-26", "2026-10-28"];
const ONE_LEG_LOSS: i64 = 65 * 10_000;
const BOTH_PRICES: i64 = 2 * 65 * 1_000;
const ONE_LEG_ELM: i64 = 65 * 2_500_000 / 50;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
}

pub async fn finished_with(span: Option<&SpanDays>) -> Ready {
    let archive = examples();
    let mut changes = vec![("SSP_ARCHIVE_DIR", archive.to_str())];
    if let Some(span) = span {
        changes.push(("SSP_SPAN_DIR", span.path().to_str()));
    }
    let work = work(TestApp::start_with(&changes).await).await;
    let body = run_body(work.strategy, DAYS[0], DAYS[1]);
    finished(work, body).await
}

async fn worked_out_by_itself(ready: &Ready) {
    let pool = &ready.work.app.pool;
    let (id, read): (Uuid, Uuid) = sqlx::query_as(
        "select a.id, j.id from analyses a join jobs j on j.kind = 'market_read' \
         and j.target->>'analysis_id' = a.id::text where a.kind = 'margin' and a.automatic \
         and a.subject_ids = array[$1]",
    )
    .bind(ready.run)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(job_ended(pool, read).await.0, "done");
    for query in [
        "update jobs set status = 'done' where target->>'analysis_id' = $1::text",
        "update analyses set status = 'done' where id::text = $1::text",
    ] {
        sqlx::query(query)
            .bind(id.to_string())
            .execute(pool)
            .await
            .unwrap();
    }
}

pub async fn ready_with(span: Option<&SpanDays>) -> Ready {
    let ready = finished_with(span).await;
    if span.is_some() {
        worked_out_by_itself(&ready).await;
    }
    crate::attribution_follow::settled(&ready.work.app.pool, ready.run).await;
    ready
}

fn traded(ready: &Ready) -> Vec<Trade> {
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, ready.run);
    read_table(&folder.join("trades.parquet")).unwrap()
}

pub fn indian(date: Date) -> String {
    let month = &date.month().to_string()[..3];
    format!("{:02}-{}-{}", date.day(), month.to_uppercase(), date.year())
}

fn store_days(span: &SpanDays, ready: &Ready) {
    let trades = traded(ready);
    for (day, evening) in DAYS.into_iter().zip(["2026-10-25", "2026-10-27"]) {
        let of_day: Vec<&Trade> = trades
            .iter()
            .filter(|trade| trade.entry_date.to_string() == day)
            .collect();
        let expiry = of_day[0].expiry.unwrap();
        let held: BTreeSet<(i64, &'static str)> = of_day
            .iter()
            .map(|trade| (trade.strike.unwrap(), trade.option_type.unwrap().name()))
            .collect();
        let held: Vec<(i64, &str)> = held.into_iter().collect();
        let created = format!("{}2225", evening.replace('-', ""));
        let text = nifty_of(&expiry.to_string(), &held);
        span.span(day, "i1", &created, &format!("{evening}T22:26"), &text);
        span.contract_elm(day, &elm_of(&indian(expiry), &held));
    }
}

pub async fn margined() -> (Ready, SpanDays, Uuid, PathBuf) {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    store_days(&span, &ready);
    let (id, read) = asked(&ask_for(&ready.work, ready.run, "margin").await);
    let ended = job_ended(&ready.work.app.pool, read).await;
    assert_eq!(ended, ("done".to_string(), None));
    let (_, output, _) = analysis(&ready.work.app.pool, id).await;
    let view = ready.work.app.data_path().join(output).join("view");
    (ready, span, id, view)
}

pub fn files_under(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => pending.push(path),
                false => found.push(
                    path.strip_prefix(folder)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                ),
            }
        }
    }
    found.sort();
    found
}

#[tokio::test]
async fn a_margin_is_worked_out_from_the_span_files_and_handed_to_the_worker() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    store_days(&span, &ready);
    let work = &ready.work;
    let before = run_files(&ready);
    let published = files_under(span.path());
    let (id, read) = asked(&ask_for(work, ready.run, "margin").await);
    assert_eq!(job(&work.app.pool, read).await.0, "market_read");
    let ended = job_ended(&work.app.pool, read).await;
    assert_eq!(ended, ("done".to_string(), None));
    let (status, output, _) = analysis(&work.app.pool, id).await;
    assert_eq!(status, "queued");
    assert!(output.ends_with("analysis/base-margin"), "{output}");
    let follow: Vec<String> = sqlx::query_scalar(
        "select status from jobs where kind = 'analysis' and target->>'analysis_id' = $1",
    )
    .bind(id.to_string())
    .fetch_all(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(follow, ["queued"]);
    let view = work.app.data_path().join(&output).join("view");
    for name in ["view.json", "daily.parquet", "trades.parquet"] {
        assert!(view.join(name).is_file(), "{name}");
    }
    let stored: Value = read_json(&view.join(STORED_DAYS)).unwrap();
    assert_eq!(
        stored,
        json!({"stored_from": DAYS[0], "stored_to": DAYS[1]})
    );
    let rows: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    let dates: Vec<String> = rows.iter().map(|row| row.date.to_string()).collect();
    assert_eq!(dates, DAYS);
    for row in &rows {
        assert_eq!(row.unknown_reason, None, "{row:?}");
        assert_eq!(row.span, Some(ONE_LEG_LOSS + BOTH_PRICES), "{row:?}");
        assert_eq!(row.elm, Some(2 * ONE_LEG_ELM));
        assert_eq!(row.premium, Some(0));
    }
    let record: MarginRecord = read_json(&view.join(RECORD_FILE)).unwrap();
    assert_eq!((record.days_held, record.days_unknown), (2, 0));
    assert_eq!(
        (record.underlying.as_str(), record.exchange.as_str()),
        ("NIFTY", "NSE")
    );
    assert_eq!(record.files.len(), 4);
    assert_eq!(run_files(&ready), before);
    assert_eq!(files_under(span.path()), published);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_compact_tables_are_kept_beside_the_app_s_data_and_made_again_when_missing() {
    let (ready, _span, first, view) = margined().await;
    let work = &ready.work;
    let rows: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    let tables = work.app.data_path().join("market/span");
    let kept = files_under(&tables);
    let expected = [
        "nse/2026-10-26/nsccl.20261026.i1.v1.span",
        "nse/2026-10-28/nsccl.20261028.i1.v1.span",
    ];
    assert_eq!(kept, expected);
    std::fs::remove_dir_all(&tables).unwrap();
    sqlx::query("update analyses set status = 'done' where id = $1")
        .bind(first)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let (_, read) = asked(&ask_for(work, ready.run, "margin").await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    assert_eq!(files_under(&tables), expected);
    let again: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    assert_eq!(again, rows);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_margin_whose_tables_cannot_be_kept_is_still_worked_out() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    store_days(&span, &ready);
    let tables = ready.work.app.data_path().join("market/span");
    std::fs::write(&tables, "where the tables would go").unwrap();
    let (id, read) = asked(&ask_for(&ready.work, ready.run, "margin").await);
    let ended = job_ended(&ready.work.app.pool, read).await;
    assert_eq!(ended, ("done".to_string(), None));
    let (_, output, _) = analysis(&ready.work.app.pool, id).await;
    let view = ready.work.app.data_path().join(output).join("view");
    let rows: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    assert!(rows.iter().all(|row| row.m_t.is_some()), "{rows:?}");
    assert!(tables.is_file());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_no_span_folder_a_margin_is_unconfigured_and_every_other_kind_works() {
    let ready = ready_with(None).await;
    let work = &ready.work;
    let reply = ask_for(work, ready.run, "margin").await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "unconfigured",
        "{}",
        reply.text
    );
    assert!(
        reply.text.contains("the SPAN files are not configured"),
        "{}",
        reply.text
    );
    let left: i64 = sqlx::query_scalar("select count(*) from analyses where kind = 'margin'")
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let (_, read) = asked(&ask_for(work, ready.run, "smile").await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_with_no_file_is_unknown_and_the_job_still_ends() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    store_days(&span, &ready);
    std::fs::remove_dir_all(span.day(DAYS[1])).unwrap();
    let (id, read) = asked(&ask_for(&ready.work, ready.run, "margin").await);
    assert_eq!(job_ended(&ready.work.app.pool, read).await.0, "done");
    let (_, output, _) = analysis(&ready.work.app.pool, id).await;
    let view = ready.work.app.data_path().join(output).join("view");
    let rows: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    assert!(rows[0].m_t.is_some());
    assert_eq!(
        (rows[1].m_t, rows[1].unknown_reason.as_deref()),
        (None, Some("no_file"))
    );
    let record: MarginRecord = read_json(&view.join(RECORD_FILE)).unwrap();
    assert_eq!((record.days_held, record.days_unknown), (2, 1));
    ready.work.app.stop().await;
}

async fn call(work: &Work, auth: &Auth, body: Value) -> Reply {
    work.app
        .call(Method::POST, ANALYSES, auth, Some(body))
        .await
}

#[tokio::test]
async fn only_the_run_s_owner_asks_with_its_token_and_only_of_a_run() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    let work = &ready.work;
    let of = |subject: &str, ids: Value| json!({"subject_kind": subject, "subject_ids": ids, "kind": "margin"});
    let body = of("run", json!([ready.run]));
    let stranger = work.app.user(&work.admin, "stranger").await;
    assert_eq!(call(work, &stranger, body.clone()).await.status, 404);
    let bare = work.owner.without_csrf();
    assert_eq!(call(work, &bare, body.clone()).await.status, 403);
    for (subject, ids) in [
        ("sweep", json!([ready.run])),
        ("compare", json!([ready.run, Uuid::now_v7()])),
    ] {
        let reply = call(work, &work.owner, of(subject, ids)).await;
        assert_eq!(reply.status, 400, "{subject}: {}", reply.text);
    }
    let asked_for: i64 =
        sqlx::query_scalar("select count(*) from analyses where kind = 'margin' and not automatic")
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    assert_eq!(asked_for, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_stranger_reads_nothing_of_a_margin_and_a_grantee_reads_it() {
    let (ready, _span, id, _) = margined().await;
    let work = &ready.work;
    let stranger = work.app.user(&work.admin, "stranger").await;
    let grace = work.app.user(&work.admin, "grace").await;
    let share = format!("/api/v1/runs/{}/shares", ready.run);
    let body = json!({"grantee_username": "grace"});
    let shared = work
        .app
        .call(Method::POST, &share, &work.owner, Some(body))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let path = format!("{ANALYSES}/{id}");
    for path in [
        path.clone(),
        format!("{path}/report"),
        format!("{path}/figures/margin_stack"),
        format!("{path}/tables/margin_days"),
    ] {
        let reply = work.app.call(Method::GET, &path, &stranger, None).await;
        assert_eq!(reply.status, 404, "{path}: {}", reply.text);
    }
    let found = work.app.call(Method::GET, &path, &grace, None).await;
    assert_eq!(found.status, 200, "{}", found.text);
    assert_eq!(found.body["kind"], "margin");
    for auth in [&stranger, &grace] {
        let reply = work.app.call(Method::DELETE, &path, auth, None).await;
        assert_eq!(reply.status, 404, "{}", reply.text);
    }
    ready.work.app.stop().await;
}
