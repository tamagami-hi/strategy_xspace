use super::*;
use crate::costs::support::freezes;
use time::macros::date;

const OPTION: InstrumentKind = InstrumentKind::IndexOption;

fn nifty() -> Freezes<'static> {
    Freezes {
        underlying: "NIFTY",
        rows: freezes(),
    }
}

#[test]
fn an_order_above_the_freeze_quantity_counts_as_one_order_per_slice() {
    let before = date!(2026 - 10 - 01);
    let sliced = nifty().slicing(OPTION, before, 1_950);
    assert_eq!(sliced.orders, 2);
    assert_eq!(
        sliced.freeze.map(|freeze| (freeze.qty, freeze.row)),
        Some((1_800, 31))
    );
    assert_eq!(sliced.slices(1_950), [(1, 1_800), (1, 150)]);
    assert_eq!(nifty().slicing(OPTION, before, 3_600).orders, 2);
    assert_eq!(
        nifty().slicing(OPTION, before, 3_600).slices(3_600),
        [(2, 1_800), (0, 0)]
    );
    assert_eq!(nifty().slicing(OPTION, before, 3_601).orders, 3);
    assert_eq!(nifty().slicing(OPTION, before, 1_800).orders, 1);
    let raised = nifty().slicing(OPTION, date!(2026 - 10 - 05), 1_950);
    assert_eq!(raised.orders, 1);
    assert_eq!(raised.slices(1_950), [(1, 1_950), (0, 0)]);
}

#[test]
fn no_freeze_quantity_in_force_is_one_order_and_a_floor() {
    let early = nifty().slicing(OPTION, date!(2026 - 06 - 30), 1_950);
    assert_eq!(early, Slicing::UNKNOWN);
    assert!(early.is_floor());
    let other = Freezes {
        underlying: "SENSEX",
        rows: freezes(),
    };
    assert!(
        other
            .slicing(OPTION, date!(2026 - 10 - 29), 1_950)
            .is_floor()
    );
    let future = nifty().slicing(InstrumentKind::IndexFuture, date!(2026 - 10 - 29), 1_950);
    assert!(future.is_floor());
    assert!(
        !nifty()
            .slicing(OPTION, date!(2026 - 10 - 29), 65)
            .is_floor()
    );
}

#[test]
fn a_freeze_quantity_of_zero_is_unknown_not_a_division() {
    let row = FreezeRow {
        freeze_qty: 0,
        ..freezes()[0].clone()
    };
    assert_eq!(Slicing::by(&row, 1_950), Slicing::UNKNOWN);
}
