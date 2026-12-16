use super::{FIRST_SECOND_DAY, HybridBench, hybrid_fields};
use crate::backtest::ohlc_support::{FRIDAY, put_credit};
use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::read_only;
use serde_json::{Value, json};

#[test]
fn hybrid_carry_equals_its_golden() {
    let bench = HybridBench::new();
    let mut document = put_credit();
    document["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    document["timing"]["exit_time"] = Value::Null;
    document["timing"]["no_reentry_after"] = Value::Null;
    document["overall_risk"] = Value::Null;
    document["filters"]["weekdays"] = json!(["fri"]);
    let range = hybrid_fields(FRIDAY, FIRST_SECOND_DAY);
    let (folder, result) = bench.run(&read_only(&document), range);
    result.unwrap();
    check("hybrid_carry", &of_folder(folder.path(), &bench.registry));
}
