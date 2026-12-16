use super::equity::equity;
use super::example_b::{STOPPED, bench, example_b};
use super::hold::held;
use super::support::{Bench, FIRST, NEXT};
use crate::backtest::support::golden::{check, of_folder};
use crate::spec::document::Document;
use serde_json::json;
use time::Date;

fn recorded(name: &str, bench: &Bench, document: &Document, to: Date) {
    let (folder, result) = bench.run(document, to);
    result.unwrap();
    check(name, &of_folder(folder.path(), &bench.registry));
}

#[test]
fn example_b_equals_its_golden() {
    recorded("example_b", &bench(), &example_b(), STOPPED);
}

#[test]
fn future_held_equals_its_golden() {
    let document = held(false, "09:15:04");
    recorded("future_held", &Bench::new("regular"), &document, NEXT);
}

#[test]
fn stock_seconds_equals_its_golden() {
    let both = equity(|doc| {
        let mut future = doc["legs"][0].clone();
        future["id"] = json!("fut_long");
        future["instrument"] = json!({ "type": "future", "slot": "current" });
        future["action"] = json!("buy");
        future["lots"] = json!(1);
        doc["legs"].as_array_mut().unwrap().push(future);
    });
    recorded(
        "stock_seconds",
        &Bench::with_equity("regular"),
        &both,
        FIRST,
    );
}
