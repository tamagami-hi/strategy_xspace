use super::as_a_run::{Setup, ended_as_its_run};
use crate::limits::support::{Ready, ready};
use crate::strategy::{create, edited};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const DAY: &str = "2026-10-26";
const DAY_DTE: i64 = 1;
const VIX_ABOVE: i64 = 9_000;
const FIGURES: [(&str, &str); 4] = [
    ("net_pnl_paise", "net_pnl"),
    ("gross_pnl_paise", "gross_pnl"),
    ("charges_paise", "charges"),
    ("trades", "trades"),
];

fn plain() -> Setup {
    Setup {
        model: "next_touch",
        delay: Value::Null,
        plan: Value::Null,
    }
}

async fn left_out(ready: &Ready) -> Uuid {
    let work = &ready.work;
    let spec = edited(|spec| {
        spec["filters"]["dte"] = json!([0]);
        spec["filters"]["vix"] = json!({"op": "above", "value_x100": VIX_ABOVE, "at": "entry"});
    });
    let made = create(&work.app, &work.owner, "left out", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

async fn unfiltered_day(ready: &Ready) -> Value {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/daily?adjustment=base", ready.run);
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    let days = reply.body["days"].as_array();
    let days = days.unwrap_or_else(|| panic!("{}", reply.text));
    let day = days.iter().find(|day| day["date"] == DAY);
    day.unwrap_or_else(|| panic!("{}", reply.text)).clone()
}

fn closed_gross(state: &Value) -> (i64, usize) {
    let closed = state["closed"].as_array();
    let closed = closed.unwrap_or_else(|| panic!("{state}"));
    let gross = closed
        .iter()
        .map(|trade| trade["pnl_paise"].as_i64().unwrap());
    (gross.sum(), closed.len())
}

#[tokio::test]
async fn a_day_its_filters_leave_out_counts_nothing_and_its_end_says_what_was_traded_and_why() {
    let ready = ready().await;
    let strategy = left_out(&ready).await;
    let (fills, end, state) = ended_as_its_run(&ready, strategy, DAY, &plain()).await;
    assert!(!fills.is_empty());
    assert_eq!(end["summary"]["trades"]["value"], json!(0), "{end}");
    let day = unfiltered_day(&ready).await;
    assert_eq!(day["dte_nearest"], json!(DAY_DTE), "{day}");
    assert!(day["vix_entry_x100"].is_i64(), "{day}");
    let traded = &end["traded"];
    for (field, _) in FIGURES {
        assert_eq!(traded[field], day[field], "{field}: {end}");
    }
    let (gross, trades) = closed_gross(&state);
    assert_eq!(traded["gross_pnl_paise"], json!(gross), "{end}");
    assert_eq!(traded["trades"], json!(trades), "{end}");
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
async fn a_day_its_filters_keep_ends_as_traded_and_names_no_filter() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let (_, end, state) = ended_as_its_run(&ready, strategy, DAY, &plain()).await;
    let summary = &end["summary"];
    assert!(summary["trades"]["value"].as_i64().unwrap() > 0, "{end}");
    for (field, metric) in FIGURES {
        assert_eq!(end["traded"][field], summary[metric]["value"], "{end}");
    }
    assert_eq!(end["left_out_by"], json!([]), "{end}");
    let pnl = &state["pnl"];
    assert_eq!(pnl["realised_paise"], summary["gross_pnl"]["value"]);
    assert_eq!(pnl["charges_paise"], summary["charges"]["value"]);
    ready.work.app.stop().await;
}
