use super::*;

#[test]
fn the_limits_have_one_checksum_that_any_change_changes() {
    let plan = Limits::PLAN.sha256();
    assert_eq!(plan.len(), 64);
    let easier = Limits {
        worse_by: 0.06,
        ..Limits::PLAN
    };
    assert_ne!(easier.sha256(), plan);
}
