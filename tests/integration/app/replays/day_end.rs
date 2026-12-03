use super::as_a_run::{Setup, ended_as_its_run};
use super::plan::{LATER, plan_from};
use crate::limits::support::{Ready, ready};
use crate::strategy::{create, edited};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const DAY: &str = "2026-10-26";
const DAY_DTE: i64 = 1;
pub(super) const VIX_ABOVE: i64 = 9_000;
const OPTIMISTIC: &str = "optimistic fill model";
const DAY_FIGURES: [&str; 3] = ["net_pnl_paise", "gross_pnl_paise", "charges_paise"];
const FIGURES: [(&str, &str); 4] = [
    ("net_pnl_paise", "net_pnl"),
    ("gross_pnl_paise", "gross_pnl"),
    ("charges_paise", "charges"),
    ("trades", "trades"),
];

pub(super) fn plain() -> Setup {
    Setup {
        model: "next_touch",
        delay: Value::Null,
        plan: Value::Null,
    }
}

pub(super) async fn made(ready: &Ready, edit: impl FnOnce(&mut Value)) -> Uuid {
    let work = &ready.work;
    let made = create(&work.app, &work.owner, "day end", edited(edit)).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

pub(super) async fn day_row(ready: &Ready, run: Uuid, date: &str) -> Value {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{run}/daily?adjustment=base");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    let days = reply.body["days"].as_array();
    let days = days.unwrap_or_else(|| panic!("{}", reply.text));
    let day = days.iter().find(|day| day["date"] == date);
    day.unwrap_or_else(|| panic!("{}", reply.text)).clone()
}

async fn positions_on(ready: &Ready, run: Uuid, date: &str) -> Value {
    let work = &ready.work;
    let path = format!(
        "/api/v1/runs/{run}/trades?adjustment=base&date_from={date}&date_to={date}&limit=500"
    );
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(
        reply.body["metrics"]["trades_counted"], "positions",
        "{}",
        reply.text
    );
    reply.body["metrics"]["trades"]["value"].clone()
}

async fn left_out(ready: &Ready) -> Uuid {
    made(ready, |spec| {
        spec["filters"]["dte"] = json!([0]);
        spec["filters"]["vix"] = json!({"op": "above", "value_x100": VIX_ABOVE, "at": "entry"});
    })
    .await
}

fn closed_gross(state: &Value) -> (i64, usize) {
    let closed = state["closed"].as_array();
    let closed = closed.unwrap_or_else(|| panic!("{state}"));
    let gross = closed
        .iter()
        .map(|trade| trade["pnl_paise"].as_i64().unwrap());
    (gross.sum(), closed.len())
}

fn parts(unknown: &Value) -> Vec<Value> {
    let causes = unknown["causes"].as_array();
    let causes = causes.unwrap_or_else(|| panic!("no causes in {unknown}"));
    causes.iter().map(|cause| cause["part"].clone()).collect()
}

#[tokio::test]
async fn a_day_its_filters_leave_out_counts_nothing_and_its_end_says_what_was_traded_and_why() {
    let ready = ready().await;
    let strategy = left_out(&ready).await;
    let ended = ended_as_its_run(&ready, strategy, DAY, &plain()).await;
    let (end, state) = (&ended.end, &ended.state);
    assert!(!ended.fills.is_empty());
    assert_eq!(end["summary"]["trades"]["value"], json!(0), "{end}");
    let day = day_row(&ready, ready.run, DAY).await;
    assert_eq!(day["dte_nearest"], json!(DAY_DTE), "{day}");
    assert!(day["vix_entry_x100"].is_i64(), "{day}");
    let traded = &end["traded"];
    for field in DAY_FIGURES {
        assert_eq!(traded[field], day[field], "{field}: {end}");
    }
    let positions = positions_on(&ready, ready.run, DAY).await;
    assert_eq!(traded["trades"], positions, "{end}");
    let (gross, legs) = closed_gross(state);
    assert_eq!(traded["gross_pnl_paise"], json!(gross), "{end}");
    assert_eq!(day["trades"], json!(legs), "{day}");
    let vix = json!({"op": "above", "value_x100": VIX_ABOVE, "at": "entry", "origin": null});
    let left_out_by = json!([
        {"filter": "dte", "day": DAY_DTE, "setting": [0]},
        {"filter": "vix", "day": day["vix_entry_x100"], "setting": vix},
    ]);
    assert_eq!(end["left_out_by"], left_out_by, "{end}");
    let pnl = &state["pnl"];
    assert_eq!(pnl["realised_paise"], json!(gross), "{state}");
    assert_eq!(pnl["charges_paise"], traded["charges_paise"], "{state}");
    assert_eq!(pnl["unrealised_paise"], json!(0), "{state}");
    let charges = pnl["charges_paise"].as_i64().unwrap();
    let percentage = pnl["slippage_pct_paise"].as_i64().unwrap_or(0);
    assert_eq!(json!(gross - charges - percentage), traded["net_pnl_paise"]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_its_filters_keep_ends_as_its_run_s_day_and_names_no_filter() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let ended = ended_as_its_run(&ready, strategy, DAY, &plain()).await;
    let end = &ended.end;
    let day = day_row(&ready, ready.run, DAY).await;
    assert!(day["trades"].as_i64().unwrap() > 0, "{day}");
    for field in DAY_FIGURES {
        assert_eq!(end["traded"][field], day[field], "{field}: {end}");
    }
    let positions = positions_on(&ready, ready.run, DAY).await;
    assert_eq!(end["traded"]["trades"], positions, "{end}");
    let (gross, legs) = closed_gross(&ended.state);
    assert_eq!(end["traded"]["gross_pnl_paise"], json!(gross), "{end}");
    assert_eq!(day["trades"], json!(legs), "{day}");
    assert_eq!(day["removed_by"], Value::Null, "{day}");
    assert_eq!(end["left_out_by"], json!([]), "{end}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_left_out_names_why_its_traded_figures_are_unknown_and_keeps_their_labels() {
    let ready = ready().await;
    let late = Setup {
        model: "ltp",
        delay: Value::Null,
        plan: plan_from(&ready, "Late", LATER).await,
    };
    let strategy = left_out(&ready).await;
    let left = ended_as_its_run(&ready, strategy, DAY, &late).await.end;
    let kept = ended_as_its_run(&ready, ready.work.strategy, DAY, &late)
        .await
        .end;
    let traded = &left["traded"];
    for (field, metric) in FIGURES {
        assert_eq!(
            traded[field], kept["summary"][metric]["value"],
            "{field}: {left}"
        );
    }
    assert!(traded["net_pnl_paise"].is_null(), "{left}");
    assert_eq!(traded["labels"], kept["summary"]["labels"], "{left}");
    let labels = traded["labels"].as_array();
    assert!(
        labels.is_some_and(|labels| labels.contains(&json!(OPTIMISTIC))),
        "{left}"
    );
    assert_eq!(left["traded_unknown"], kept["unknown"], "{left}");
    assert!(parts(&left["traded_unknown"]).contains(&json!("brokerage")));
    assert!(!parts(&left["unknown"]).contains(&json!("brokerage")));
    ready.work.app.stop().await;
}
