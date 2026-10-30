use super::*;
use crate::costs::support::lots;
use time::macros::date;

#[test]
fn a_lot_size_is_the_contract_s_by_its_expiry_not_the_trade_date() {
    let rows = lots();
    let size = |underlying, expiry| {
        lot_size(&rows, underlying, InstrumentKind::IndexOption, expiry).map(|lot| lot.size)
    };
    assert_eq!(size("NIFTY", date!(2025 - 12 - 30)), Some(75));
    assert_eq!(size("NIFTY", date!(2026 - 01 - 06)), Some(65));
    assert_eq!(size("NIFTY", date!(2026 - 11 - 03)), Some(65));
    assert_eq!(size("SENSEX", date!(2026 - 12 - 29)), Some(20));
    assert_eq!(size("SENSEX", date!(2027 - 01 - 05)), Some(25));
    assert_eq!(size("BANKNIFTY", date!(2026 - 09 - 29)), None);
    assert_eq!(size("NIFTY", date!(2024 - 12 - 26)), None);
}

#[test]
fn a_lot_carries_its_row_and_whether_it_is_verified() {
    let rows = lots();
    let nifty = lot_size(
        &rows,
        "NIFTY",
        InstrumentKind::IndexOption,
        date!(2026 - 11 - 03),
    );
    assert_eq!(
        nifty,
        Some(Lot {
            size: 65,
            verified: true,
            row: 2,
        })
    );
    let sensex = lot_size(
        &rows,
        "SENSEX",
        InstrumentKind::IndexOption,
        date!(2026 - 10 - 29),
    );
    assert_eq!(sensex.map(|lot| lot.verified), Some(false));
    assert_eq!(
        lot_size(
            &rows,
            "NIFTY",
            InstrumentKind::IndexFuture,
            date!(2026 - 11 - 03)
        ),
        None
    );
}
