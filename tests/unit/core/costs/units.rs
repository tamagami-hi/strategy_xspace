use super::*;

#[test]
fn ceil_div_rounds_toward_positive_infinity() {
    assert_eq!(ceil_div(10, 3), 4);
    assert_eq!(ceil_div(9, 3), 3);
    assert_eq!(ceil_div(0, 5), 0);
    assert_eq!(ceil_div(-10, 3), -3);
    assert_eq!(ceil_div(6_202_507_780_000 * E18, E27), 6_203);
    assert_eq!(E27, 1_000_000_000_000_000_000_000_000_000);
}

#[test]
fn a_pnl_in_whole_paise_is_a_cost_rounded_up_from_the_other_side() {
    let gross_paise = 10_000;
    let charges_nano = 62_025_100_000;
    let day_net = gross_paise - ceil_div(charges_nano, NANO);
    assert_eq!(pnl_paise(gross_paise * NANO - charges_nano), day_net);
    assert_eq!(day_net, 9_937);
    assert_eq!(pnl_paise(-100_500_000_000), -101);
    assert_eq!(pnl_paise(100_500_000_000), 100);
    assert_eq!(pnl_paise(-NANO), -1);
    assert_eq!(pnl_paise(0), 0);
}
