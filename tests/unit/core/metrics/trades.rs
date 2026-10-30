use super::*;
use crate::results::support::trade;

const NANO: i128 = 1_000_000_000;

fn with_net(trade_id: u32, net: Option<i128>) -> ViewTrade {
    let mut traded = trade(trade_id);
    traded.net_pnl = net;
    ViewTrade {
        trade: traded,
        pct_slippage: None,
    }
}

#[test]
fn a_win_is_a_net_gain_a_zero_trade_is_neither_and_averages_are_in_paise() {
    let trades = [
        with_net(1, Some(2_000 * NANO)),
        with_net(2, Some(-500 * NANO)),
        with_net(3, Some(0)),
        with_net(4, Some(1_000 * NANO + NANO / 2)),
    ];
    let found = trade_metrics(&trades);
    assert_eq!(found.trades, Metric::count(4, 4));
    assert_eq!(found.win_rate.value, Some(Value::Real(0.5)));
    assert_eq!(found.win_rate.n, 4);
    assert_eq!(found.avg_win.value, Some(Value::Real(1_500.25)));
    assert_eq!(found.avg_win.n, 2);
    assert_eq!(found.avg_loss.value, Some(Value::Real(-500.0)));
    assert_eq!(found.avg_loss.n, 1);
}

#[test]
fn a_trade_with_an_unknown_net_leaves_the_rates_and_averages_unknown() {
    let found = trade_metrics(&[with_net(1, Some(NANO)), with_net(2, None)]);
    assert_eq!(found.trades.value, Some(Value::Whole(2)));
    assert_eq!(found.win_rate.value, None);
    assert_eq!(found.avg_win.value, None);
    assert_eq!(found.avg_loss.value, None);
}

#[test]
fn no_trades_give_no_rate_and_no_average() {
    let found = trade_metrics(&[]);
    assert_eq!(found.trades, Metric::count(0, 0));
    assert_eq!(found.win_rate.value, None);
    assert_eq!(found.avg_win, Metric::new(None, 0, Unit::Paise));
    assert_eq!(found.avg_loss.value, None);
}
