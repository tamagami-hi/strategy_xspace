use crate::exchange::UnderlyingKind;
use crate::metrics::slippage::{SlippageInput, slippage_analysis};
use crate::metrics::value::{Unit, Value};
use crate::results::fills::Fill;
use crate::results::floors::SaleFloors;
use crate::results::support::fill;
use std::collections::BTreeSet;
use time::macros::date;

fn wing(id: u32, quantity: i64, displayed: Option<i64>) -> Fill {
    Fill {
        quantity,
        displayed_qty: displayed,
        exceeded_displayed_qty: displayed.is_some_and(|shown| quantity > shown),
        ..fill(id)
    }
}

fn analysed(fills: &[Fill]) -> crate::metrics::slippage::SlippageAnalysis {
    let kept = BTreeSet::from([date!(2026 - 10 - 29)]);
    let floors = SaleFloors::default();
    slippage_analysis(&SlippageInput {
        kind: UnderlyingKind::Index,
        fills,
        trades: &[],
        kept: &kept,
        percentage: None,
        floors: &floors,
    })
}

#[test]
fn the_share_of_fills_past_the_displayed_size_counts_only_fills_with_a_size_shown() {
    let fills = [
        wing(1, 1_300, Some(150)),
        wing(2, 65, Some(1_800)),
        wing(3, 1_300, Some(150)),
        wing(4, 65, Some(1_800)),
        wing(5, 1_300, None),
    ];
    let shown = analysed(&fills).past_displayed;
    assert_eq!(shown.value, Some(Value::Real(0.5)));
    assert_eq!(shown.n, 4);
    assert_eq!(shown.unit, Unit::Ratio);
}

#[test]
fn with_no_size_shown_the_share_is_unknown() {
    let shown = analysed(&[wing(1, 1_300, None)]).past_displayed;
    assert_eq!(shown.value, None);
    assert_eq!(shown.n, 0);
}
