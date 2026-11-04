use super::*;
use serde_json::json;

#[test]
fn a_kept_embargo_of_nothing_is_not_a_sweep_with_no_embargo_at_all() {
    assert_eq!(embargo_in(Some(&json!({EMBARGO_SESSIONS: 0}))), Some(0));
    assert_eq!(embargo_in(Some(&json!({EMBARGO_SESSIONS: 3}))), Some(3));
    assert_eq!(embargo_in(Some(&json!({"in_sample_days": 2}))), None);
    assert_eq!(embargo_in(None), None);
}
