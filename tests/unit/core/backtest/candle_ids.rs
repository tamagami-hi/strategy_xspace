use super::missing_ids;
use crate::exchange::Exchange;
use crate::registry::candle_keys::BSE_STOCK_FUTURE;
use crate::registry::key::Key;
use crate::registry::table::Registry;
use time::macros::date;

fn future(symbol: &str, exchange: Exchange) -> Key {
    Key::StockFuture {
        symbol: symbol.into(),
        expiry: date!(2026 - 11 - 26),
        exchange,
    }
}

#[test]
fn a_missing_id_registry_check_registers_says_so() {
    let found = missing_ids(&Registry::default(), &[future("INFY", Exchange::Bse)]).unwrap();
    assert!(
        found.ends_with("FUT:BFO:INFY:2026-11-26 first, and a run names its fills by the registry's ids (SID-7); registry_check registers the candle files"),
        "{found}"
    );
}

#[test]
fn a_missing_id_registry_check_leaves_out_names_why_rather_than_promising_it() {
    let keys = [future("INFY", Exchange::Nse), future("M&M", Exchange::Bse)];
    let found = missing_ids(&Registry::default(), &keys).unwrap();
    assert!(!found.contains("registry_check registers"), "{found}");
    let why = format!("registry_check leaves FUT:BFO:M&M:2026-11-26 out: {BSE_STOCK_FUTURE}");
    assert!(found.ends_with(&why), "{found}");
    assert!(
        found.contains("no id for 2 of the day's 2 contracts, FUT:NFO:INFY"),
        "{found}"
    );
}
