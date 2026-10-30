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
