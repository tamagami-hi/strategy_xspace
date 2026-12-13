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
            on_candles: OnCandles::of(on_candles),
            floors: crate::results::floors::SaleFloors::default(),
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

#[test]
fn a_hybrid_run_floors_a_sale_on_its_candle_days_alone() {
    use crate::adjust::slippage::OnCandles;
    use crate::results::daily::{DailyRow, DataSource, DayStatus};
    let first = date!(2026 - 07 - 31);
    let then = date!(2026 - 10 - 19);
    let mut walked = DailyRow::left_out(first, DayStatus::Traded, None);
    walked.data_source = Some(DataSource::Candles);
    let mut archived = DailyRow::left_out(then, DayStatus::Traded, None);
    archived.data_source = Some(DataSource::Archive);
    let days = [walked, archived];
    let hybrid = OnCandles::of_run("hybrid", &days);
    assert_eq!(hybrid, OnCandles::Days([first].into()));
    assert!(hybrid.holds(first));
    assert!(!hybrid.holds(then));
    assert_eq!(OnCandles::of_run("ohlc", &[]), OnCandles::Every);
    assert_eq!(OnCandles::of_run("per_second", &days), OnCandles::Never);
}
