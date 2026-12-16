use super::*;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::{FillReason, Side};
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::trades::Trade;
use time::macros::date;

const NANO: i128 = 1_000_000_000;

fn leg(trade_id: u32, net: Option<i128>) -> ViewTrade {
    ViewTrade {
        trade: Trade {
            trade_id,
            leg: 0,
            key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap(),
            underlying: "NIFTY".to_string(),
            option_type: None,
            strike: None,
            expiry: None,
            dte: None,
            entry_ts: 1_793_158_201_000,
            exit_ts: Some(1_793_180_101_000),
            entry_date: date!(2026 - 10 - 29),
            weekday: DayOfWeek::Thu,
            side: Side::Sell,
            quantity: 65,
            entry_price: 10_000,
            exit_price: Some(9_000),
            gross_pnl: Some(65_000),
            spread_slippage: Some(0),
            charges: Some(0),
            net_pnl: net.map(|paise| paise * NANO),
            mae: 0,
            mfe: 0,
            holding_seconds: Some(21_900),
            exit_reason: FillReason::TimeExit,
            re_entry_count: 0,
            entry_fill_id: trade_id * 2,
            exit_fill_id: Some(trade_id * 2 + 1),
            vix_entry: None,
        },
        pct_slippage: None,
    }
}

#[test]
fn a_trade_row_carries_its_position_or_null() {
    let row = with_position(json!({ "trade_id": 3 }), Some(2));
    assert_eq!(row, json!({ "trade_id": 3, "position": 2 }));
    let unknown = with_position(json!({ "trade_id": 3 }), None);
    assert_eq!(unknown["position"], Value::Null);
}

#[test]
fn the_legs_shown_are_summed_into_their_positions_before_they_are_counted() {
    let shown = [leg(1, Some(-300)), leg(2, Some(500)), leg(3, Some(-100))];
    let positions = BTreeMap::from([(1, 1), (2, 1), (3, 2)]);
    let figures = shown_figures(&shown, Some(&positions));
    assert_eq!(figures["trades"]["value"], 2);
    assert_eq!(figures["legs"], 3);
    assert_eq!(figures["trades_counted"], "positions");
    assert_eq!(figures["win_rate"]["value"], 0.5);
    assert_eq!(figures["avg_win"]["value"], 200.0);
    assert_eq!(figures["avg_loss"]["value"], -100.0);
}

#[test]
fn without_the_run_s_books_the_legs_shown_are_counted_by_leg_and_say_so() {
    let shown = [leg(1, Some(-300)), leg(2, Some(500)), leg(3, None)];
    let figures = shown_figures(&shown, None);
    assert_eq!(figures["trades"]["value"], 3);
    assert_eq!(figures["trades_counted"], "legs");
    assert_eq!(figures["win_rate"]["value"], Value::Null);
}
