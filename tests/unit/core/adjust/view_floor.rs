use super::*;
use crate::adjust::support::{SECOND_0, daily, run, simulated};
use crate::costs::units::NANO;
use crate::results::settings::SlippageScope;
use time::macros::date;

const NEARLY_ALL: i64 = 999_999_000;

fn viewed(on_candles: bool) -> Adjusted {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(date!(2026 - 10 - 29), &day, Some(5), None, None)];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    let settings = Settings {
        slippage_pct_ppb: Some(NEARLY_ALL),
        slippage_scope: SlippageScope::EntryOnly,
        ..Settings::default()
    };
    adjust(
        &stored,
        &settings,
        &Run {
            on_candles,
            ..run(true)
        },
    )
}

#[test]
fn a_candle_run_s_view_never_takes_an_option_sale_below_5_paise() {
    let candles = viewed(true);
    let sale = candles.trades[0].trade.entry_price;
    assert_eq!(sale, 10_140);
    assert_eq!(
        candles.trades[0].pct_slippage,
        Some((sale - 5) as i128 * 65 * NANO)
    );
    let per_second = viewed(false);
    assert_eq!(
        per_second.trades[0].pct_slippage,
        Some(sale as i128 * i128::from(NEARLY_ALL) * 65)
    );
}
