use crate::limits::support::ready;
use crate::sweep_job::{swept, trial_metrics};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::http::arrow::ARROW_TYPE;
use ssp_app::jobs::builder::run_folder;

fn kept_net(days: &[Value]) -> i64 {
    days.iter()
        .filter(|day| day["kept"] == true)
        .map(|day| day["net_pnl_paise"].as_i64().unwrap())
        .sum()
}

#[tokio::test]
async fn every_route_of_a_run_reads_a_trial_adjustments_included() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let (trial, _) = trial_metrics(&ready, id).await.remove(2);
    let run = format!("/api/v1/runs/{trial}");
    for route in [
        "",
        "/metrics",
        "/daily",
        "/trades",
        "/fills",
        "/breakdown?by=dte",
        "/breakdown?by=dte&count=positions",
        "/positions",
    ] {
        let path = format!("{run}{route}");
        let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
        assert_eq!(reply.status, 200, "{route}: {}", reply.text);
    }
    let read = work.app.call(Method::GET, &run, &work.owner, None).await;
    assert_eq!(read.body["sweep_id"], json!(id), "{}", read.text);
    let path = format!("{run}/daily?adjustment=base");
    let daily = work.app.call(Method::GET, &path, &work.owner, None).await;
    let days = daily.body["days"].as_array().unwrap();
    let path = format!("{run}/equity?adjustment=base");
    let equity = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(equity.status, 200, "{}", equity.text);
    assert_eq!(equity.body["resolution"], "day", "{}", equity.text);
    let last = equity.body["points"].as_array().unwrap().last().unwrap();
    assert_eq!(
        last["equity_paise"],
        json!(kept_net(days)),
        "{}",
        equity.text
    );
    let (status, headers, _) = work
        .app
        .bytes(&format!("{path}&format=arrow"), &work.owner)
        .await;
    assert_eq!(status, 200);
    assert_eq!(headers["content-type"], ARROW_TYPE);
    let traded = days
        .iter()
        .find(|day| day["trades"].as_u64() > Some(0))
        .unwrap();
    let date = traded["date"].as_str().unwrap();
    for route in [
        format!("/equity?adjustment=base&date={date}"),
        "/events".to_string(),
    ] {
        let path = format!("{run}{route}");
        let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
        assert_eq!(reply.status, 404, "{route}: {}", reply.text);
    }
    let path = format!("{run}/adjustments");
    let body = json!({"settings": {"slippage_pct_ppb": 1_000_000_000i64}});
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert!(
        reply.body["metrics"]["net_pnl"].is_object(),
        "{}",
        reply.text
    );
    assert!(
        run_folder(work.app.data_path(), work.owner_id, trial)
            .join("run.json")
            .is_file()
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_trial_s_slippage_is_read_from_its_fills_and_its_crossed_touches_are_unknown() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let (trial, metrics) = trial_metrics(&ready, id).await.remove(2);
    let path = format!("/api/v1/runs/{trial}/slippage?adjustment=base");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let slippage = &reply.body["slippage"];
    assert!(slippage["total"]["n"].as_u64() > Some(0), "{}", reply.text);
    assert_eq!(
        slippage["total"]["value"],
        metrics["slippage_measured"]["value"]
    );
    assert_eq!(slippage.get("crossed_touches"), Some(&Value::Null));
    let unknown = "a sweep's trial keeps no event log, so how many orders met a crossed touch \
                   (ask under bid) is unknown";
    let labels = slippage["labels"].as_array().unwrap();
    assert!(labels.contains(&json!(unknown)), "{labels:?}");
    ready.work.app.stop().await;
}
