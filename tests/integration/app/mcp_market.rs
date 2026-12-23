use crate::market_data::{get, signed_in};
use crate::mcp::{answer, connect_as, refusal};
use serde_json::{Value, json};

const DAY: &str = "2026-10-29";

fn rows(table: &Value) -> Vec<Value> {
    let columns: Vec<String> = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_string())
        .collect();
    table["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let mut object = serde_json::Map::new();
            for (name, value) in columns.iter().zip(row.as_array().unwrap()) {
                if !value.is_null() {
                    object.insert(name.clone(), value.clone());
                }
            }
            Value::Object(object)
        })
        .collect()
}

fn without_nulls(list: &[Value]) -> Vec<Value> {
    list.iter()
        .map(|entry| {
            Value::Object(
                entry
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(_, value)| !value.is_null())
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            )
        })
        .collect()
}

#[tokio::test]
async fn the_underlyings_are_one_row_each_or_named_entries_whole() {
    let (app, ann) = signed_in().await;
    let client = connect_as(&app, "ann", "ann.access").await;
    let route = get(&app, &ann, "/underlyings").await;
    assert_eq!(route.status, 200, "{}", route.text);
    let listed = answer(&client, "list_underlyings", json!({})).await;
    let names: Vec<Value> = rows(&listed["underlyings"])
        .iter()
        .map(|row| row["name"].clone())
        .collect();
    let expected: Vec<Value> = route.body["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].clone())
        .collect();
    assert_eq!(names, expected);
    assert!(
        listed["underlyings"]["columns"]
            .as_array()
            .unwrap()
            .contains(&json!("backtestable"))
    );
    let named = answer(
        &client,
        "list_underlyings",
        json!({"names": ["NIFTY", "NOPE"]}),
    )
    .await;
    let nifty = route.body["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "NIFTY")
        .unwrap()
        .clone();
    assert_eq!(named["underlyings"], json!([nifty]));
    assert_eq!(named["not_found"], json!(["NOPE"]));
    let refused = refusal(&client, "list_underlyings", json!({"names": []})).await;
    assert_eq!(refused["error"]["code"], "bad_arguments");
    app.stop().await;
}

#[tokio::test]
async fn the_days_are_cut_to_the_range_and_an_empty_range_says_so() {
    let (app, ann) = signed_in().await;
    let client = connect_as(&app, "ann", "ann.access").await;
    let route = get(&app, &ann, "/days?source=index:NIFTY").await;
    assert_eq!(route.status, 200, "{}", route.text);
    let all = route.body["days"].as_array().unwrap();
    let kept: Vec<Value> = all
        .iter()
        .filter(|day| day["date"].as_str().unwrap() <= DAY)
        .cloned()
        .collect();
    let days = answer(
        &client,
        "list_market_days",
        json!({"source": "index:NIFTY", "from": "2026-01-01", "to": DAY}),
    )
    .await;
    assert_eq!(rows(&days["days"]), without_nulls(&kept));
    assert_eq!(
        days["days_kept"],
        json!({"kept": kept.len(), "of": all.len()})
    );
    let none = answer(
        &client,
        "list_market_days",
        json!({"source": "index:NIFTY", "from": "2019-01-01", "to": "2019-01-31"}),
    )
    .await;
    assert_eq!(none["days"], json!({"columns": [], "rows": []}));
    assert_eq!(none["days_kept"]["kept"], 0);
    let long = refusal(
        &client,
        "list_market_days",
        json!({"source": "index:NIFTY", "from": "2025-01-01", "to": DAY}),
    )
    .await;
    assert_eq!(long["error"]["code"], "bad_arguments");
    app.stop().await;
}

#[tokio::test]
async fn candle_days_without_candle_files_give_the_routes_refusal() {
    let (app, ann) = signed_in().await;
    let client = connect_as(&app, "ann", "ann.access").await;
    let route = get(&app, &ann, "/candle-days?source=index:NIFTY").await;
    let refused = refusal(
        &client,
        "list_candle_days",
        json!({"source": "index:NIFTY", "from": "2026-10-01", "to": DAY}),
    )
    .await;
    assert_eq!(refused, route.body);
    app.stop().await;
}

#[tokio::test]
async fn instruments_bars_and_the_chain_read_as_their_routes_do() {
    let (app, ann) = signed_in().await;
    let client = connect_as(&app, "ann", "ann.access").await;
    let path = format!("/instruments?underlying=NIFTY&date={DAY}&kind=IDX&limit=20");
    let route = get(&app, &ann, &path).await;
    assert_eq!(route.status, 200, "{}", route.text);
    let found = answer(
        &client,
        "find_instruments",
        json!({"underlying": "NIFTY", "date": DAY, "kind": "IDX"}),
    )
    .await;
    assert_eq!(
        rows(&found["items"]),
        without_nulls(route.body["items"].as_array().unwrap())
    );
    let key = route.body["items"][0]["key"].as_str().unwrap().to_string();
    let one = answer(&client, "find_instruments", json!({"key": key})).await;
    let by_key = get(&app, &ann, &format!("/instruments?key={key}")).await;
    assert_eq!(one, by_key.body);
    let bars_route = get(
        &app,
        &ann,
        &format!("/bars?key={key}&date={DAY}&timeframe=5m"),
    )
    .await;
    assert_eq!(bars_route.status, 200, "{}", bars_route.text);
    let bars = answer(
        &client,
        "get_bars",
        json!({"key": key, "date": DAY, "timeframe": "5m"}),
    )
    .await;
    assert_eq!(
        rows(&bars["bars"]),
        without_nulls(bars_route.body["bars"].as_array().unwrap())
    );
    let chain_route = get(
        &app,
        &ann,
        &format!("/chain?underlying=NIFTY&date={DAY}&time=15:29:00"),
    )
    .await;
    let strikes = chain_route.body["strikes"].as_array().unwrap();
    let spot = chain_route.body["spot_paise"].as_i64().unwrap();
    let chain = answer(
        &client,
        "get_chain",
        json!({"underlying": "NIFTY", "date": DAY, "time": "15:29:00", "strikes_each_side": 2}),
    )
    .await;
    let kept = chain["strikes"].as_array().unwrap();
    let above = strikes
        .iter()
        .position(|strike| strike["strike_paise"].as_i64().unwrap() >= spot)
        .unwrap_or(strikes.len());
    let expected = &strikes[above.saturating_sub(2)..(above + 2).min(strikes.len())];
    assert_eq!(kept.as_slice(), expected);
    assert_eq!(chain["strikes_left_out"], strikes.len() - kept.len());
    assert_eq!(chain["spot_paise"], spot);
    let wide = answer(
        &client,
        "get_chain",
        json!({"underlying": "NIFTY", "date": DAY, "time": "15:29:00", "strikes_each_side": 15}),
    )
    .await;
    let wide_kept = wide["strikes"].as_array().unwrap().len();
    assert_eq!(
        wide["strikes_left_out"].as_u64().unwrap() as usize,
        strikes.len() - wide_kept
    );
    let refused = refusal(
        &client,
        "get_chain",
        json!({"underlying": "NIFTY", "date": DAY, "time": "15:29:00", "strikes_each_side": 16}),
    )
    .await;
    assert_eq!(refused["error"]["code"], "bad_arguments");
    app.stop().await;
}
