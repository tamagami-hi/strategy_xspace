use super::the_same;
use crate::backtest::ohlc_support::{WEDNESDAY, candle_ids, put_credit};
use crate::backtest::support::golden::{Rows, check, of_rows};
use crate::backtest::support::read_only;

#[test]
fn a_candle_day_replayed_equals_its_golden() {
    let (fills, events, days) = the_same(&read_only(&put_credit()), WEDNESDAY);
    let rows = Rows {
        fills: &fills,
        trades: &[],
        events: &events,
        days: &days,
    };
    check("replay_candle", &of_rows(rows, &candle_ids()));
}
