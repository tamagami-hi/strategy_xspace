use super::*;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::{FillReason, Side};
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::trades::Trade;
use time::macros::date;

const NANO: i128 = 1_000_000_000;
const ENTRY: i64 = 1_793_158_201_000;

pub(crate) struct Leg {
    id: u32,
    leg: u16,
    net: Option<i128>,
    held: Option<i64>,
    reason: FillReason,
}

pub(crate) fn stopped(id: u32, leg: u16, net: i128, held: i64) -> Leg {
    Leg {
        id,
        leg,
        net: Some(net),
        held: Some(held),
        reason: FillReason::StopLoss,
    }
}

pub(crate) fn timed(id: u32, leg: u16, net: i128) -> Leg {
    Leg {
        id,
        leg,
        net: Some(net),
        held: Some(21_900),
        reason: FillReason::TimeExit,
    }
}

pub(crate) fn unclosed(id: u32, leg: u16) -> Leg {
    Leg {
        id,
        leg,
        net: None,
        held: None,
        reason: FillReason::TimeExit,
    }
}

pub(crate) fn together(legs: Vec<Leg>) -> WholeTrade {
    let positions = legs.iter().map(|leg| (leg.id, 1)).collect();
    let viewed = legs.into_iter().map(viewed).collect();
    whole_trades(viewed, Some(&positions)).remove(0)
}

pub(crate) fn viewed(made: Leg) -> ViewTrade {
    ViewTrade {
        trade: Trade {
            trade_id: made.id,
            leg: made.leg,
            key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap(),
            underlying: "NIFTY".to_string(),
            option_type: None,
            strike: None,
            expiry: None,
            dte: Some(5),
            entry_ts: ENTRY + i64::from(made.id),
            exit_ts: made.held.map(|held| ENTRY + held * 1_000),
            entry_date: date!(2026 - 10 - 29),
            weekday: DayOfWeek::Thu,
            side: if made.leg < 2 { Side::Sell } else { Side::Buy },
            quantity: 65,
            entry_price: 10_000,
            exit_price: Some(9_000),
            gross_pnl: Some(65_000),
            spread_slippage: Some(-10),
            charges: Some(3 * NANO),
            net_pnl: made.net.map(|paise| paise * NANO),
            mae: 0,
            mfe: 0,
            holding_seconds: made.held.map(|held| held as i32),
            exit_reason: made.reason,
            re_entry_count: 0,
            entry_fill_id: made.id * 2,
            exit_fill_id: Some(made.id * 2 + 1),
            vix_entry: Some(1_234),
        },
        pct_slippage: Some(0),
    }
}

fn straddles() -> Vec<WholeTrade> {
    let legs = [
        timed(1, 0, 500),
        stopped(2, 1, -900, 600),
        timed(3, 0, 300),
        timed(4, 1, 200),
    ];
    let positions = BTreeMap::from([(1, 1), (2, 1), (3, 2), (4, 2)]);
    whole_trades(legs.map(viewed).to_vec(), Some(&positions))
}

fn asked(query: TradesQuery) -> TradeFilter {
    let mut problems = Vec::new();
    let filter = filters::trade_filter(&query.asked(), &mut problems);
    assert!(problems.is_empty());
    filter
}

fn kept(query: TradesQuery) -> Vec<Option<u32>> {
    let filter = asked(query);
    let trades = straddles()
        .into_iter()
        .filter(|trade| trade.kept_by(&filter));
    trades.map(|trade| trade.position).collect()
}

fn text(value: &str) -> Option<String> {
    Some(value.to_string())
}

#[test]
fn the_legs_of_a_position_make_one_trade_with_the_sum_of_their_nets() {
    let trades = straddles();
    let shown: Vec<_> = trades
        .iter()
        .map(|trade| (trade.position, trade.legs.len(), trade.net()))
        .collect();
    assert_eq!(
        shown,
        [
            (Some(1), 2, Some(-400 * NANO)),
            (Some(2), 2, Some(500 * NANO))
        ]
    );
}

#[test]
fn a_trade_names_each_way_its_legs_closed_once_in_the_order_they_closed() {
    let trades = straddles();
    assert_eq!(trades[0].exit_reasons(), ["stop_loss", "time_exit"]);
    assert_eq!(trades[1].exit_reasons(), ["time_exit"]);
}

#[test]
fn a_leg_that_never_closed_gives_no_reason_and_the_closed_one_s_stands_alone() {
    let half = together(vec![stopped(1, 0, -900, 600), unclosed(2, 1)]);
    assert_eq!(half.exit_reasons(), ["stop_loss"]);
    let open = together(vec![unclosed(1, 0), unclosed(2, 1)]);
    assert_eq!(open.exit_reasons(), Vec::<&str>::new());
}

#[test]
fn a_filter_by_reason_keeps_no_trade_for_a_leg_that_never_closed() {
    let filter = asked(TradesQuery {
        exit_reason: text("time_exit"),
        ..Default::default()
    });
    let half = together(vec![stopped(1, 0, -900, 600), unclosed(2, 1)]);
    assert!(!half.kept_by(&filter));
    let closed = together(vec![stopped(1, 0, -900, 600), timed(2, 1, 500)]);
    assert!(closed.kept_by(&filter));
}

#[test]
fn legs_closed_in_the_same_second_name_their_reasons_in_one_order() {
    let stop_first = together(vec![stopped(1, 0, -900, 21_900), timed(2, 1, 500)]);
    let time_first = together(vec![timed(1, 0, 500), stopped(2, 1, -900, 21_900)]);
    assert_eq!(stop_first.exit_reasons(), ["stop_loss", "time_exit"]);
    assert_eq!(time_first.exit_reasons(), ["stop_loss", "time_exit"]);
}

#[test]
fn a_leg_with_no_known_net_leaves_the_whole_trade_unknown_and_so_does_a_missing_exit() {
    let mut open = timed(2, 1, 0);
    open.net = None;
    open.held = None;
    let positions = BTreeMap::from([(1, 1), (2, 1)]);
    let legs = vec![viewed(timed(1, 0, 500)), viewed(open)];
    let trades = whole_trades(legs, Some(&positions));
    assert_eq!(trades[0].net(), None);
    assert_eq!(trades[0].exit_ts(), None);
    let row = row_of(&trades[0]);
    assert_eq!(row["net_pnl_nano_paise"], Value::Null);
    assert_eq!(row["holding_seconds"], Value::Null);
    assert_eq!(row["gross_pnl_paise"], 130_000);
    assert_eq!(
        figures(&trades, TradeUnit::Positions)["win_rate"]["value"],
        Value::Null
    );
}

#[test]
fn a_filter_keeps_or_drops_a_whole_trade_and_a_win_is_the_trade_s_own() {
    let win = TradesQuery {
        result: text("win"),
        ..Default::default()
    };
    assert_eq!(kept(win), [Some(2)]);
    let loss = TradesQuery {
        result: text("loss"),
        ..Default::default()
    };
    assert_eq!(kept(loss), [Some(1)]);
    let stop = TradesQuery {
        exit_reason: text("stop_loss"),
        ..Default::default()
    };
    assert_eq!(kept(stop), [Some(1)]);
    let far = TradesQuery {
        dte: text("0,1"),
        ..Default::default()
    };
    assert_eq!(kept(far), []);
    let filter = asked(TradesQuery {
        leg: text("1"),
        ..Default::default()
    });
    let whole = straddles();
    assert!(whole.iter().all(|trade| trade.kept_by(&filter)));
    assert!(whole.iter().all(|trade| trade.legs.len() == 2));
}

#[test]
fn trades_sort_by_net_either_way_with_an_unknown_net_last() {
    let mut open = timed(5, 0, 0);
    open.net = None;
    let mut trades = straddles();
    trades.extend(whole_trades(
        vec![viewed(open)],
        Some(&BTreeMap::from([(5, 3)])),
    ));
    let numbers = |trades: &[WholeTrade]| -> Vec<Option<u32>> {
        trades.iter().map(|trade| trade.position).collect()
    };
    ordered(&mut trades, SortBy::NetPnl, true);
    assert_eq!(numbers(&trades), [Some(2), Some(1), Some(3)]);
    ordered(&mut trades, SortBy::NetPnl, false);
    assert_eq!(numbers(&trades), [Some(1), Some(2), Some(3)]);
}

#[test]
fn without_the_run_s_books_each_leg_stands_alone() {
    let legs = vec![viewed(timed(1, 0, 500)), viewed(timed(2, 1, 200))];
    let trades = whole_trades(legs, None);
    let shown: Vec<_> = trades
        .iter()
        .map(|trade| (trade.position, trade.legs.len()))
        .collect();
    assert_eq!(shown, [(None, 1), (None, 1)]);
}
