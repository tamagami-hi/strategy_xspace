use super::*;
use crate::metrics::unknowns::support::{
    EARLY, HELD, PLAN_STARTS, day_of, filled, late_plan_run, unexited,
};
use crate::metrics::unknowns::{EXIT_PRICE, GROSS_PNL, MEASURED_SLIPPAGE};
use crate::results::support::charges;

#[test]
fn a_trade_and_a_day_before_the_plan_name_brokerage_and_gst_and_one_after_names_nothing() {
    let late = late_plan_run();
    let parts = RowParts::new(&late.fills);
    assert_eq!(parts.trade(&late.trades[0].trade), vec!["brokerage", "gst"]);
    assert_eq!(parts.day(&late.days[1].day), vec!["brokerage", "gst"]);
    assert!(parts.trade(&late.trades[2].trade).is_empty());
    assert!(parts.day(&late.days[2].day).is_empty());
    assert_eq!(late.days[2].day.date, PLAN_STARTS);
    assert_eq!(parts.trades(&late.trades), vec!["brokerage", "gst"]);
}

#[test]
fn a_trade_with_no_exit_names_its_exit_price_and_a_day_its_gross() {
    let fills = [filled(1, EARLY[0], true, charges())];
    let parts = RowParts::new(&fills);
    let open = unexited(1, EARLY[0], HELD);
    assert_eq!(parts.trade(&open.trade), vec![EXIT_PRICE]);
    assert_eq!(
        parts.day(&day_of(EARLY[0], None, Some(0)).day),
        vec![GROSS_PNL]
    );
}

#[test]
fn a_fill_with_no_seen_price_names_the_measured_slippage_of_its_trade() {
    let mut late = late_plan_run();
    late.fills[4].spread_slippage = None;
    let parts = RowParts::new(&late.fills);
    assert_eq!(parts.trade(&late.trades[2].trade), vec![MEASURED_SLIPPAGE]);
}
