use crate::mcp::cut::only;
use serde_json::{Value, json};

pub const HEADLINES: [&str; 5] = ["net_pnl", "trades", "win_rate", "max_drawdown", "sharpe"];
const SAID_BESIDE: [&str; 2] = ["trades_counted", "labels"];

pub fn headline(metrics: &Value, also: Option<&str>) -> Value {
    let names: Vec<&str> = HEADLINES
        .into_iter()
        .chain(SAID_BESIDE)
        .chain(also)
        .collect();
    only(metrics, &names)
}

pub fn one_metric(metrics: &Value, name: &str) -> Value {
    let names: Vec<&str> = SAID_BESIDE.into_iter().chain([name]).collect();
    only(metrics, &names)
}

pub fn each_item(mut body: Value, left_out: &str, change: impl Fn(&mut Value)) -> Value {
    if let Some(items) = body.get_mut("items").and_then(Value::as_array_mut) {
        items.iter_mut().for_each(change);
    }
    body["left_out"] = json!(left_out);
    body
}

pub fn headed(body: Value, left_out: &str, also: Option<&str>) -> Value {
    each_item(body, left_out, |item| {
        item["metrics"] = headline(&item["metrics"], also);
    })
}
