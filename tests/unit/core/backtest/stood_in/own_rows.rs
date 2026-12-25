use super::support::*;
use crate::backtest::ohlc_stock_support::{equity, future, option, stock_bench};
use crate::backtest::ohlc_support::on_a_stock;
use crate::backtest::stood_in::own_rows_from;
use crate::backtest::support::{Bench, example, read_only};
use crate::exchange::Exchange;
use crate::tables::InstrumentKind;
use serde_json::{Value, json};
use time::Date;
use time::macros::date;

#[test]
fn an_index_strategy_has_its_own_rows_from_the_latest_of_its_first_lot_and_charges() {
    let mut bench = Bench::examples();
    let from = |bench: &Bench| {
        let rows = (&bench.lot_sizes[..], &bench.charges[..]);
        own_rows_from(&example(), Exchange::Nse, rows)
    };
    assert_eq!(from(&bench), Some(date!(2025 - 01 - 02)));
    bench.charges = charges_from(&bench.charges, date!(2025 - 03 - 03));
    assert_eq!(from(&bench), Some(date!(2025 - 03 - 03)));
    bench.lot_sizes = lots_from(&bench.lot_sizes, "NIFTY", date!(2025 - 06 - 26));
    assert_eq!(from(&bench), Some(date!(2025 - 06 - 26)));
    bench.lot_sizes.clear();
    assert_eq!(from(&bench), None);
}

#[test]
fn a_stock_strategy_reads_the_rows_of_the_kinds_it_trades_alone() {
    let mut bench = stock_bench();
    let moved = |kind| {
        bench
            .charges
            .iter()
            .position(|row| row.instrument_kind == kind)
    };
    let delivery = moved(InstrumentKind::EquityDelivery).unwrap();
    bench.charges[delivery].effective_from = date!(2026 - 11 - 02);
    let from = |document: &Value| -> Option<Date> {
        let rows = (&bench.lot_sizes[..], &bench.charges[..]);
        own_rows_from(&read_only(document), Exchange::Nse, rows)
    };
    let october = Some(date!(2026 - 10 - 01));
    assert_eq!(from(&on_a_stock("INFY", json!([future()]))), october);
    assert_eq!(
        from(&on_a_stock("INFY", json!([option("ce", "CE", "sell")]))),
        october
    );
    let shares = on_a_stock("M&M", json!([equity()]));
    assert_eq!(from(&shares), Some(date!(2024 - 10 - 01)));
    let mut held = shares;
    held["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    held["timing"] = json!({
        "entry": { "at": "15:00:00" }, "exit_time": null, "no_reentry_after": null
    });
    assert_eq!(from(&held), Some(date!(2026 - 11 - 02)));
    assert_eq!(
        from(&on_a_stock("M&M", json!([option("ce", "CE", "sell")]))),
        None
    );
}
