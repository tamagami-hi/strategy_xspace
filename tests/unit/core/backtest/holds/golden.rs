use super::support::{FIRST, LAST, NEXT, btst, document, positional};
use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::{Bench, fields};
use crate::spec::document::Document;
use serde_json::json;
use time::Date;

fn recorded(name: &str, document: &Document, (from, to): (Date, Date)) {
    let bench = Bench::holds("steady");
    let (folder, result) = bench.run(document, fields(from, to));
    result.unwrap();
    check(name, &of_folder(folder.path()));
}

#[test]
fn btst_equals_its_golden() {
    recorded("btst", &btst(), (FIRST, NEXT));
}

#[test]
fn a_hold_with_levels_on_the_underlying_equals_its_golden() {
    let document = document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |doc| {
            doc["filters"]["weekdays"] = json!(["fri"]);
            let of = |paise: i64| json!({ "type": "underlying", "value_paise": paise });
            doc["legs"][0]["risk"]["stop_loss"] = of(400);
            doc["legs"][0]["risk"]["target"] = of(900_000);
            doc["legs"][0]["risk"]["trailing"] = json!({ "x": of(100), "y": of(100) });
        },
    );
    recorded("btst_underlying", &document, (FIRST, NEXT));
}

#[test]
fn positional_equals_its_golden() {
    recorded("positional", &positional(4, 1, "09:16:00"), (FIRST, LAST));
}
