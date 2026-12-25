use super::*;
use crate::adjust::support::{SECOND_0, daily, numbered, run, simulated};
use crate::costs::units::{NANO, ceil_div};
use crate::metrics::value::{Metric, Value};
use crate::results::daily::DailyRow;
use time::macros::date;

const DAY: u64 = 86_400;
const ONE: Date = date!(2026 - 10 - 29);
const TWO: Date = date!(2026 - 10 - 30);
const DEEP: i64 = 5_000_000;

fn stretch(date: Date, second: u64, low: i64, seconds: i64) -> Stretch {
    Stretch {
        date,
        from_ts: (second * 1000) as i64,
        seconds,
        low,
        high: 0,
        fall: -low,
        last: 0,
    }
}

struct Two {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
}

fn two_days() -> Two {
    let first = simulated(ONE, SECOND_0, 12_710);
    let second = numbered(TWO, SECOND_0 + DAY, 12_710, 10, 10);
    Two {
        days: vec![
            daily(ONE, &first, Some(5), Some(1_500), Some(1_525)),
            daily(TWO, &second, Some(4), Some(1_500), Some(1_525)),
        ],
        fills: first.fills.iter().chain(&second.fills).cloned().collect(),
        trades: first.trades.iter().chain(&second.trades).cloned().collect(),
    }
}

impl Two {
    fn stored<'a>(&'a self, path: &'a [Stretch]) -> Stored<'a> {
        Stored {
            fills: &self.fills,
            trades: &self.trades,
            days: &self.days,
            path,
        }
    }
}

fn whole(metric: &Metric) -> i64 {
    match metric.value {
        Some(Value::Whole(value)) => value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_adjustment_walks_the_stored_path_over_the_days_it_keeps() {
    let two = two_days();
    let path = [
        stretch(ONE, SECOND_0, -DEEP, 3),
        stretch(TWO, SECOND_0 + DAY, -2 * DEEP, 2),
    ];
    let stored = two.stored(&path);
    let all = adjust(&stored, &Settings::default(), &run(true));
    let first_only = Settings {
        excluded_dates: Some(vec![TWO]),
        ..Settings::default()
    };
    let view = adjust(&stored, &first_only, &run(true));
    assert_eq!(all.metrics.intraday_max_drawdown.n, 5);
    assert_eq!(
        view.metrics.intraday_max_drawdown,
        Metric::paise(Some(DEEP), 3)
    );
    let first_net = all.days[0].day.net_pnl.unwrap();
    assert!(first_net < 0);
    assert_eq!(
        whole(&all.metrics.intraday_max_drawdown),
        2 * DEEP - first_net
    );
}

#[test]
fn a_fill_s_charge_and_percentage_lower_the_path_from_its_second_on() {
    let two = two_days();
    let entry = &two.fills[0];
    let entered = (entry.ts / 1000) as u64;
    let path = [
        stretch(ONE, SECOND_0, 0, 1),
        stretch(ONE, entered, -DEEP, 5),
    ];
    let stored = two.stored(&path);
    let first_only = Settings {
        excluded_dates: Some(vec![TWO]),
        ..Settings::default()
    };
    let plain = adjust(&stored, &first_only, &run(true));
    let charge = entry.charges.total().unwrap();
    let expected = ceil_div(i128::from(DEEP) * NANO + charge, NANO);
    assert_eq!(whole(&plain.metrics.intraday_max_drawdown), expected as i64);
    let slipped = Settings {
        slippage_pct_ppb: Some(10_000_000),
        ..first_only
    };
    let view = adjust(&stored, &slipped, &run(true));
    assert!(
        whole(&view.metrics.intraday_max_drawdown) > whole(&plain.metrics.intraday_max_drawdown)
    );
}
