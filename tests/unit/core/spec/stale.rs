use super::stale_sources;
use crate::archive::support::{ltp_day, ltp_frame};
use crate::backtest::support::read_only;
use crate::registry::table::Registry;
use crate::spec::support::example_a;
use crate::view::View;
use serde_json::json;

const AT: u64 = 1_793_245_500;

#[test]
fn a_decision_reading_india_vix_waits_on_a_vix_frame_over_5_s_old() {
    let (_root, day) = ltp_day(&[ltp_frame(AT * 1_000, 2_420_000, &[(2_420_000, 100, 100)])]);
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(AT);
    let mut reads = example_a();
    reads["filters"]["vix"] = json!({ "op": "below", "value_x100": 1500, "at": "day_open" });
    let reads = read_only(&reads);
    let stale = stale_sources(&view, &reads, AT, Some(AT - 6));
    assert_eq!(stale, [json!({ "source": "india_vix", "age_seconds": 6 })]);
    assert!(stale_sources(&view, &reads, AT, Some(AT - 5)).is_empty());
    assert!(stale_sources(&view, &reads, AT, None).is_empty());
    let mut plain = example_a();
    plain["filters"]["vix"] = serde_json::Value::Null;
    let plain = read_only(&plain);
    assert!(stale_sources(&view, &plain, AT, Some(AT - 60)).is_empty());
}
