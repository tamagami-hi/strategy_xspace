use super::*;
use crate::http::whole_trades::tests::{stopped, timed, together, unclosed};

fn bucket(trade: &WholeTrade) -> String {
    whole_key_of(By::ExitReason, trade).1
}

#[test]
fn a_whole_trade_none_of_whose_legs_closed_is_counted_as_unknown_after_the_others() {
    let open = together(vec![unclosed(1, 0), unclosed(2, 1)]);
    assert_eq!(bucket(&open), UNKNOWN);
    let closed = together(vec![stopped(1, 0, -900, 600), timed(2, 1, 500)]);
    assert!(whole_key_of(By::ExitReason, &closed) < whole_key_of(By::ExitReason, &open));
}

#[test]
fn a_whole_trade_with_a_leg_still_open_is_counted_under_the_closed_leg_s_reason() {
    let half = together(vec![stopped(1, 0, -900, 600), unclosed(2, 1)]);
    assert_eq!(bucket(&half), "stop_loss");
    let both = together(vec![timed(1, 0, 500), stopped(2, 1, -900, 600)]);
    assert_eq!(bucket(&both), "stop_loss+time_exit");
}
