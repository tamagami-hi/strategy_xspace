use super::*;
use crate::adjust::support::run;
use crate::metrics::support::{per_side, side};
use crate::metrics::value::Metric;
use crate::results::daily::DayStatus;
use crate::results::fills::{FillReason, Side};
use crate::results::support::{day, fill, trade};

const OPEN_MS: i64 = 1_793_158_200_000;
const MINUTE_MS: i64 = 60_000;

fn at(minutes: i64) -> i64 {
    OPEN_MS + minutes * MINUTE_MS
}

fn opened(fill_id: u32, leg: u16, ts: i64, opens: bool) -> Fill {
    Fill {
        leg,
        ts,
        decision_ts: ts - 1_000,
        opens,
        side: if opens { Side::Sell } else { Side::Buy },
        reason: if opens {
            FillReason::Entry
        } else {
            FillReason::TimeExit
        },
        ..fill(fill_id)
    }
}

fn leg(trade_id: u32, leg: u16, (entry, exit): (u32, u32), (from, to): (i64, i64)) -> Trade {
    Trade {
        leg,
        entry_ts: from,
        exit_ts: Some(to),
        entry_fill_id: entry,
        exit_fill_id: Some(exit),
        holding_seconds: i32::try_from((to - from) / 1_000).ok(),
        ..trade(trade_id)
    }
}

fn put_and_call() -> Books {
    let legs = [("pe_short", "PE", "sell"), ("ce_short", "CE", "sell")];
    let sides = vec![
        side("spot < 1", &["pe_short"]),
        side("spot > 1", &["ce_short"]),
    ];
    per_side(&legs, sides, |_| {})
}

#[test]
fn a_view_counts_its_positions_in_the_books_its_run_names() {
    let fills = [
        opened(1, 0, at(45), true),
        opened(2, 1, at(75), true),
        opened(3, 0, at(105), false),
        opened(4, 1, at(135), false),
    ];
    let trades = [
        leg(1, 0, (1, 3), (at(45), at(105))),
        leg(2, 1, (2, 4), (at(75), at(135))),
    ];
    let days = [DailyRow {
        status: DayStatus::Traded,
        trades: 2,
        ..day()
    }];
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &[],
    };
    let settings = Settings::default();
    let per_side = Run {
        books: put_and_call(),
        ..run(true)
    };
    let found = adjust(&stored, &settings, &per_side).metrics;
    assert_eq!(found.trades, Metric::count(2, 2));
    assert_eq!(found.legs, Metric::count(2, 2));
    let shared = adjust(&stored, &settings, &run(true)).metrics;
    assert_eq!(shared.trades, Metric::count(1, 1));
    assert_eq!(shared.legs, Metric::count(2, 2));
}
