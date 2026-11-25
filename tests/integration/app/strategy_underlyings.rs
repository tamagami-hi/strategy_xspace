use crate::app::TestApp;
use crate::strategy::{STRATEGIES, create, edited, example_a};
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn a_strategy_names_the_underlyings_its_versions_trade() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let created = create(&app, &alice, "straddle", example_a()).await;
    let id = created.body["id"].as_str().unwrap().to_string();
    let path = format!("{STRATEGIES}/{id}");
    let sensex = edited(|spec| spec["underlying"]["name"] = json!("SENSEX"));
    for _ in 0..2 {
        let added = json!({"spec": sensex});
        let versions = format!("{path}/versions");
        let added = app.call(Method::POST, &versions, &alice, Some(added)).await;
        assert_eq!(added.status, 201, "{}", added.text);
    }
    let listed = app.call(Method::GET, STRATEGIES, &alice, None).await;
    let row = &listed.body["items"][0];
    assert_eq!(row["underlyings"], json!(["NIFTY", "SENSEX"]), "{row}");
    let read = app.call(Method::GET, &path, &alice, None).await;
    let versions = read.body["versions"].as_array().unwrap();
    let named: Vec<&Value> = versions.iter().map(|one| &one["underlying"]).collect();
    assert_eq!(named, ["NIFTY", "SENSEX", "SENSEX"]);
    app.stop().await;
}

#[tokio::test]
async fn a_strategy_of_a_stock_names_its_symbol() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let stock = edited(|spec| {
        spec["underlying"] = json!({"type": "stock", "symbol": "RELIANCE"});
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({"type": "equity"});
        spec["legs"][0]["strike"] = Value::Null;
    });
    let created = create(&app, &alice, "reliance", stock).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let listed = app.call(Method::GET, STRATEGIES, &alice, None).await;
    let row = &listed.body["items"][0];
    assert_eq!(row["underlyings"], json!(["RELIANCE"]), "{row}");
    app.stop().await;
}
