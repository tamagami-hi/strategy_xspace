use super::*;
use crate::adjust::support::{SECOND_0, daily, numbered, run, simulated};
use crate::metrics::value::Metric;
use time::macros::date;

const DAY: u64 = 86_400;
const ONE: Date = date!(2026 - 10 - 29);
const TWO: Date = date!(2026 - 10 - 30);

fn point(date: Date, equity: i64) -> EquityPoint {
    EquityPoint {
        ts: 0,
        date,
        realised: equity,
        unrealised: 0,
        equity,
        open_positions: 0,
    }
}

#[test]
fn an_adjustment_walks_the_stored_path_over_the_days_it_keeps() {
    let first = simulated(ONE, SECOND_0, 12_710);
    let second = numbered(TWO, SECOND_0 + DAY, 12_710, 10, 10);
    let days = [
        daily(ONE, &first, Some(5), Some(1_500), Some(1_525)),
        daily(TWO, &second, Some(4), Some(1_500), Some(1_525)),
    ];
    let fills: Vec<Fill> = first.fills.iter().chain(&second.fills).cloned().collect();
    let trades: Vec<Trade> = first.trades.iter().chain(&second.trades).cloned().collect();
    let equity = [
        point(ONE, 500),
        point(ONE, 200),
        point(TWO, 900),
        point(TWO, 300),
    ];
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        equity: &equity,
    };
    let whole = adjust(&stored, &Settings::default(), &run(true));
    let first_only = Settings {
        excluded_dates: Some(vec![TWO]),
        ..Settings::default()
    };
    let view = adjust(&stored, &first_only, &run(true));
    assert_eq!(
        whole.metrics.intraday_max_drawdown,
        Metric::paise(Some(600), 4)
    );
    assert_eq!(
        view.metrics.intraday_max_drawdown,
        Metric::paise(Some(300), 2)
    );
}
