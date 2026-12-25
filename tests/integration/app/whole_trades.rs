use crate::limits::support::{Ready, ready};
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NANO_PER_PAISE: i128 = 1_000_000_000;

async fn read(ready: &Ready, path: &str) -> crate::app::Reply {
    let path = format!("/api/v1/runs/{}/{path}", ready.run);
    let work = &ready.work;
    work.app.call(Method::GET, &path, &work.owner, None).await
}

fn items(reply: &crate::app::Reply) -> &Vec<Value> {
    reply.body["items"].as_array().unwrap()
}

fn net(row: &Value) -> i128 {
    row["net_pnl_nano_paise"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn the_whole_trades_hold_every_leg_once_and_agree_with_the_run_s_metrics() {
    let ready = ready().await;
    let legs = read(&ready, "trades?adjustment=base&limit=500").await;
    let whole = read(&ready, "positions?adjustment=base&limit=500").await;
    assert_eq!(whole.status, 200, "{}", whole.text);
    let metrics = read(&ready, "metrics?adjustment=base").await.body["metrics"].clone();
    let listed = items(&whole);
    assert_eq!(whole.body["total"], metrics["trades"]["value"]);
    assert_eq!(whole.body["metrics"]["trades_counted"], "positions");
    assert_eq!(whole.body["metrics"]["win_rate"], metrics["win_rate"]);
    let mut by_id: BTreeMap<u64, &Value> = BTreeMap::new();
    for leg in items(&legs) {
        by_id.insert(leg["trade_id"].as_u64().unwrap(), leg);
    }
    let mut seen = 0;
    for trade in listed {
        let own = trade["legs"].as_array().unwrap();
        assert_eq!(own.iter().map(net).sum::<i128>(), net(trade), "{trade}");
        for leg in own {
            assert_eq!(&leg, &by_id[&leg["trade_id"].as_u64().unwrap()]);
            assert_eq!(leg["position"], trade["position"]);
            seen += 1;
        }
    }
    assert_eq!(seen, by_id.len());
    assert!(seen > listed.len(), "a straddle's legs share a trade");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_whole_trades_sort_by_net_and_refuse_a_sort_only_a_leg_has() {
    let ready = ready().await;
    let best = read(&ready, "positions?sort=net_pnl&order=desc&limit=500").await;
    let nets: Vec<i128> = items(&best).iter().map(net).collect();
    assert!(
        nets.is_sorted_by(|before, after| before >= after),
        "{nets:?}"
    );
    let refused = read(&ready, "positions?sort=mae").await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let page = read(&ready, "positions?limit=1").await;
    assert_eq!(items(&page).len(), 1);
    assert_eq!(page.body["total"], nets.len());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_breakdown_by_whole_trade_counts_each_once_and_adds_up_to_the_run() {
    let ready = ready().await;
    let whole = read(&ready, "positions?adjustment=base&limit=500").await;
    let total: i128 = items(&whole).iter().map(net).sum();
    for by in ["dte", "weekday", "month", "hour", "exit_reason", "vix_band"] {
        let path = format!("breakdown?adjustment=base&count=positions&by={by}");
        let reply = read(&ready, &path).await;
        assert_eq!(reply.status, 200, "{by}: {}", reply.text);
        assert_eq!(reply.body["trades_counted"], "positions");
        let rows = reply.body["rows"].as_array().unwrap();
        let sum =
            |field: &str| -> i64 { rows.iter().map(|row| row[field].as_i64().unwrap()).sum() };
        assert_eq!(json!(sum("trades")), whole.body["total"], "{by}");
        assert_eq!(json!(sum("legs")), whole.body["metrics"]["legs"], "{by}");
        let paise = (total / NANO_PER_PAISE) as i64;
        assert!(
            (sum("net_pnl_paise") - paise).abs() <= rows.len() as i64,
            "{by}"
        );
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_breakdown_by_leg_counts_legs_and_says_which_it_counted() {
    let ready = ready().await;
    let refused = read(&ready, "breakdown?by=leg&count=positions").await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let unknown = read(&ready, "breakdown?by=dte&count=lots").await;
    assert_eq!(unknown.status, 400, "{}", unknown.text);
    let legs = read(&ready, "breakdown?by=leg").await;
    assert_eq!(legs.body["trades_counted"], "legs");
    let rows = legs.body["rows"].as_array().unwrap();
    assert!(rows.iter().all(|row| row["legs"] == row["trades"]));
    ready.work.app.stop().await;
}
