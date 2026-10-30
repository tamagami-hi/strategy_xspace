use super::*;
use crate::metrics::support::{Booked, net_day, traded, view_day};
use crate::metrics::value::Value;
use time::macros::date;

fn fixture() -> Vec<ViewDay> {
    vec![
        traded(date!(2026 - 08 - 11), 30_000, 500, 100, 2_900),
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        traded(date!(2026 - 08 - 04), -80_000, 2_000, 300, 3_200),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        view_day(
            date!(2026 - 08 - 06),
            DayStatus::Filtered,
            Some(Booked {
                gross: 99_999,
                spread: 9,
                pct: 9,
                charges: 9,
            }),
        ),
        view_day(date!(2026 - 08 - 07), DayStatus::NoData, None),
        traded(date!(2026 - 08 - 10), 20_000, 500, 100, 2_900),
        view_day(date!(2026 - 08 - 12), DayStatus::AxisUntrusted, None),
    ]
}

#[test]
fn the_series_holds_flat_and_filtered_days_as_zero_and_leaves_gaps_out_in_date_order() {
    let series = series(&fixture());
    let dates: Vec<Date> = series.iter().map(|day| day.date).collect();
    assert_eq!(
        dates,
        [
            date!(2026 - 08 - 03),
            date!(2026 - 08 - 04),
            date!(2026 - 08 - 05),
            date!(2026 - 08 - 06),
            date!(2026 - 08 - 10),
            date!(2026 - 08 - 11),
        ]
    );
    let nets: Vec<Option<i64>> = series.iter().map(|day| day.net_pnl).collect();
    assert_eq!(
        nets,
        [
            Some(46_750),
            Some(-83_500),
            Some(0),
            Some(0),
            Some(17_000),
            Some(27_000)
        ]
    );
    assert_eq!(days_traded(&series), 4);
}

#[test]
fn totals_are_exact_sums_in_paise_with_their_sample() {
    let series = series(&fixture());
    let n = series.len();
    assert_eq!(
        total(&series, |d| d.gross_pnl, n),
        Metric::paise(Some(20_000), 6)
    );
    assert_eq!(
        total(&series, |d| d.net_pnl, n),
        Metric::paise(Some(7_250), 6)
    );
    assert_eq!(
        total(&series, |d| d.charges, 9),
        Metric::paise(Some(12_000), 9)
    );
    assert_eq!(
        total(&series, |d| d.spread_slippage, 9).value,
        Some(Value::Whole(4_000))
    );
    assert_eq!(
        total(&series, |d| d.pct_slippage, 9).value,
        Some(Value::Whole(750))
    );
}

#[test]
fn an_unknown_day_makes_the_total_and_the_extremes_unknown() {
    let mut days = fixture();
    days[0].day.net_pnl = None;
    let series = series(&days);
    assert_eq!(total(&series, |d| d.net_pnl, 6).value, None);
    assert_eq!(
        total(&series, |d| d.gross_pnl, 6).value,
        Some(Value::Whole(20_000))
    );
    assert_eq!(extreme_day(&series, true).value, None);
    assert_eq!(extreme_day(&series, false).date, None);
}

#[test]
fn the_best_and_worst_days_carry_their_dates_and_the_first_wins_a_tie() {
    let series = series(&fixture());
    let best = extreme_day(&series, true);
    assert_eq!(best.value, Some(Value::Whole(46_750)));
    assert_eq!(best.date, Some(date!(2026 - 08 - 03)));
    assert_eq!(best.n, 6);
    let worst = extreme_day(&series, false);
    assert_eq!(worst.value, Some(Value::Whole(-83_500)));
    assert_eq!(worst.date, Some(date!(2026 - 08 - 04)));
    let tied = series_of(&[
        net_day(date!(2026 - 09 - 01), 500),
        net_day(date!(2026 - 09 - 02), 500),
    ]);
    assert_eq!(extreme_day(&tied, true).date, Some(date!(2026 - 09 - 01)));
    assert_eq!(extreme_day(&[], true).value, None);
}

fn series_of(days: &[ViewDay]) -> Vec<SeriesDay> {
    series(days)
}
