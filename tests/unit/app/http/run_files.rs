use super::*;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::{ChargeComponents, DecisionPrices, FILLS_FILE, FillReason, Side};
use ssp_core::results::table::write_table;
use time::macros::date;

fn sold(fill_id: u32) -> Fill {
    Fill {
        fill_id,
        ts: 1_793_160_010_000,
        date: date!(2026 - 10 - 29),
        decision_ts: 1_793_160_009_000,
        key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap(),
        leg: 0,
        side: Side::Sell,
        opens: true,
        quantity: 65,
        lots: 1,
        lot_size: 65,
        lot_size_verified: true,
        fill_price: 9_000,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: None,
        },
        spread_slippage: None,
        charges: ChargeComponents::default(),
        fill_delay_seconds: 1,
        filled_at_decision_touch: false,
        unfilled_at_close: false,
        displayed_qty: None,
        exceeded_displayed_qty: false,
        settlement_approximate: false,
        reason: FillReason::Signal,
    }
}

#[test]
fn a_file_is_read_once_per_request() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILLS_FILE);
    write_table(&path, &[sold(1), sold(2)]).unwrap();
    let opened = Opened {
        folder: folder.path().to_path_buf(),
        view: None,
        trial: false,
    };
    let files = RunFiles::new(&opened);
    let first = files.fills().unwrap().to_vec();
    assert_eq!(first, [sold(1), sold(2)]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(files.fills().unwrap(), first);
    assert!(RunFiles::new(&opened).fills().is_err());
}
