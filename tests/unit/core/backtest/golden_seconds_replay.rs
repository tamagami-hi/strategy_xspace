use super::{Replayed, stopped_put_then_call};
use crate::backtest::support::Bench;
use crate::backtest::support::golden::{Rows, check, of_rows};

#[test]
fn a_per_side_day_replayed_equals_its_golden() {
    let replayed = Replayed::of(&stopped_put_then_call());
    let outcome = &replayed.outcome;
    let rows = Rows {
        fills: &outcome.fills,
        trades: &outcome.trades,
        events: &outcome.events,
        days: std::slice::from_ref(&outcome.row),
    };
    check("replay_seconds", &of_rows(rows, &Bench::sides().registry));
}
