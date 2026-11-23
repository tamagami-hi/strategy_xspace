use crate::limits::support::{Ready, adjustment, ready, send};
use reqwest::Method;
use serde_json::{Value, json};

async fn read(ready: &Ready, path: &str) -> crate::app::Reply {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/{path}", ready.run);
    work.app.call(Method::GET, &path, &work.owner, None).await
}

fn count(rows: &Value) -> u64 {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["fills"].as_u64().unwrap())
        .sum()
}

#[tokio::test]
async fn the_slippage_analysis_reads_the_views_fills_and_agrees_with_its_metrics() {
    let ready = ready().await;
    let reply = read(&ready, "slippage?adjustment=base").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["view"], "base");
    let analysis = &reply.body["slippage"];
    let metrics = read(&ready, "metrics?adjustment=base").await.body["metrics"].clone();
    assert_eq!(
        analysis["total"]["value"], metrics["slippage_measured"]["value"],
        "{analysis}"
    );
    let fills = analysis["total"]["n"].as_u64().unwrap();
    assert!(fills > 0, "{analysis}");
    assert_eq!(
        analysis["entries"]["n"].as_u64().unwrap() + analysis["exits"]["n"].as_u64().unwrap(),
        fills
    );
    assert_eq!(count(&analysis["by_leg"]), fills);
    assert_eq!(count(&analysis["by_hour"]), fills);
    assert_eq!(count(&analysis["fill_delays"]), fills);
    assert_eq!(analysis["distribution"]["n"], fills);
    assert!(analysis["worst"].as_array().unwrap().len() <= 10);
    let split = &analysis["split"];
    for (measured, parts) in [
        ("total", "total"),
        ("entries", "entries"),
        ("exits", "exits"),
    ] {
        let paise = |part: &str| split[parts][part]["value"].as_i64().unwrap();
        let total = analysis[measured]["value"].as_i64().unwrap();
        assert_eq!(
            paise("spread") + paise("delay"),
            total,
            "{measured}: {split}"
        );
    }
    for row in analysis["by_leg"].as_array().unwrap() {
        let paise = |key: &str| row[key].as_i64().unwrap();
        assert_eq!(
            paise("spread_paise") + paise("delay_paise"),
            paise("slippage_paise")
        );
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn under_an_adjustment_the_percentage_beside_it_is_the_adjustments() {
    let ready = ready().await;
    let work = &ready.work;
    let adjusted = send(adjustment(&ready, &work.owner, 5_000)).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let view = adjusted.body["adjustment_id"].as_str().unwrap().to_string();
    let reply = read(&ready, &format!("slippage?adjustment={view}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["view"], view.as_str());
    let analysis = &reply.body["slippage"];
    let metrics = read(&ready, &format!("metrics?adjustment={view}"))
        .await
        .body["metrics"]
        .clone();
    let taken = analysis["percentage"]["value"].as_i64().unwrap();
    assert!(taken > 0, "{analysis}");
    let booked = metrics["slippage_pct"]["value"].as_i64().unwrap();
    assert!((taken - booked).abs() <= 1, "{taken} against {booked}");
    assert_eq!(analysis["labels"], json!([]));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_the_view_removes_takes_its_fills_out_and_a_stranger_reads_nothing() {
    let ready = ready().await;
    let work = &ready.work;
    let base = read(&ready, "slippage?adjustment=base").await.body["slippage"].clone();
    let days = read(&ready, "daily?adjustment=base").await.body["days"].clone();
    let traded = days
        .as_array()
        .unwrap()
        .iter()
        .find(|day| day["trades"].as_u64().unwrap_or(0) > 0)
        .unwrap()["date"]
        .clone();
    let path = format!("/api/v1/runs/{}/adjustments", ready.run);
    let body = json!({ "settings": { "excluded_dates": [traded] } });
    let adjusted = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    let view = adjusted.body["adjustment_id"].as_str().unwrap();
    let narrowed = read(&ready, &format!("slippage?adjustment={view}")).await;
    let fewer = narrowed.body["slippage"]["total"]["n"].as_u64().unwrap();
    assert!(
        fewer < base["total"]["n"].as_u64().unwrap(),
        "{}",
        narrowed.text
    );
    let stranger = work.app.user(&work.admin, "bob").await;
    let path = format!("/api/v1/runs/{}/slippage", ready.run);
    let refused = work.app.call(Method::GET, &path, &stranger, None).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    ready.work.app.stop().await;
}
