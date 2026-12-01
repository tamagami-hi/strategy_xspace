use super::REPLAYS;
use super::attached::{attached_on, post, seek};
use crate::app::{Auth, Reply};
use crate::limits::support::{Work, ready};
use crate::market_read_margin::{margined, ready_with};
use crate::span_days::SpanDays;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::margin::rows::{MARGIN_FILE, MarginRow};
use ssp_core::results::table::read_table;

const DAY: &str = "2026-10-26";
const NO_FILE: &str = "no SPAN file was in force for NIFTY";
const NO_SPAN_FILES: &str = "the SPAN files are not configured, so no margin is worked out";

async fn margin_of(work: &Work, auth: &Auth, id: &str, ts: Option<u64>) -> Reply {
    let asked = ts.map_or(String::new(), |ts| format!("?ts={ts}"));
    let path = format!("{REPLAYS}/{id}/margin{asked}");
    work.app.call(Method::GET, &path, auth, None).await
}

async fn watched(work: &Work) -> (String, u64, u64) {
    let reply = post(&work.app, &work.owner, attached_on(work.strategy, DAY)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    (id, first, last)
}

fn amounts(answer: &Value) -> [Option<i64>; 4] {
    ["span_paise", "elm_paise", "premium_paise", "margin_paise"].map(|key| answer[key].as_i64())
}

#[tokio::test]
async fn at_the_run_s_peak_second_the_replay_s_margin_is_the_run_s_day_margin() {
    let (ready, _span, _analysis, view) = margined().await;
    let rows: Vec<MarginRow> = read_table(&view.join(MARGIN_FILE)).unwrap();
    let row = rows.iter().find(|row| row.date.to_string() == DAY).unwrap();
    let peak = u64::try_from(row.peak_ts.unwrap()).unwrap();
    let work = &ready.work;
    let (id, first, _) = watched(work).await;
    let opening = margin_of(work, &work.owner, &id, None).await;
    assert_eq!(opening.status, 200, "{}", opening.text);
    assert_eq!(opening.body["ts"], json!(first));
    assert_eq!(
        amounts(&opening.body),
        [0, 0, 0, 0].map(Some),
        "{}",
        opening.text
    );
    let ahead = margin_of(work, &work.owner, &id, Some(peak)).await;
    assert_eq!(ahead.status, 400, "{}", ahead.text);
    seek(work, &id, peak).await;
    let at_peak = margin_of(work, &work.owner, &id, Some(peak)).await;
    assert_eq!(at_peak.status, 200, "{}", at_peak.text);
    let expected = [row.span, row.elm, row.premium, row.m_t];
    assert_eq!(amounts(&at_peak.body), expected, "{}", at_peak.text);
    assert_eq!(at_peak.body["unknown"], json!([]));
    let marks = [
        &at_peak.body["prior_eod"],
        &at_peak.body["partial"],
        &at_peak.body["excludes"],
    ];
    assert_eq!(marks, [&json!(false), &json!(false), &Value::Null]);
    let files = at_peak.body["files"].as_array().unwrap();
    assert!(
        files.contains(&json!("nsccl.20261026.i1")),
        "{}",
        at_peak.text
    );
    let now = margin_of(work, &work.owner, &id, None).await;
    assert_eq!(now.body, at_peak.body);
    let stranger = work.app.user(&work.admin, "stranger").await;
    let theirs = margin_of(work, &stranger, &id, None).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_with_no_span_file_reads_unknown_with_its_cause() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    let work = &ready.work;
    let (id, _, last) = watched(work).await;
    let state = seek(work, &id, last - 1_000).await;
    let entered = state["closed"][0]["entry_ts"].as_u64();
    let entered = entered.unwrap_or_else(|| panic!("{state}"));
    let reply = margin_of(work, &work.owner, &id, Some(entered)).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["margin_paise"], Value::Null);
    let cause = json!([{"code": "no_file", "words": NO_FILE}]);
    assert_eq!(reply.body["unknown"], cause, "{}", reply.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_no_span_folder_or_no_strategy_the_margin_is_unknown_and_says_why() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, _, _) = watched(work).await;
    let reply = margin_of(work, &work.owner, &id, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(amounts(&reply.body), [None; 4]);
    let cause = json!([{"code": "no_span_files", "words": NO_SPAN_FILES}]);
    assert_eq!(reply.body["unknown"], cause, "{}", reply.text);
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    let bare = post(&work.app, &work.owner, body).await;
    assert_eq!(bare.status, 201, "{}", bare.text);
    let bare = bare.body["replay_id"].as_str().unwrap().to_string();
    let reply = margin_of(work, &work.owner, &bare, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["margin_paise"], Value::Null);
    let cause = json!([{"code": "no_strategy", "words": "the replay follows no strategy"}]);
    assert_eq!(reply.body["unknown"], cause, "{}", reply.text);
    ready.work.app.stop().await;
}
