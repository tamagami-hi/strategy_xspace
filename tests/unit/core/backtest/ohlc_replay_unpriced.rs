use super::the_same_on;
use crate::backtest::ohlc_support::{
    FRIDAY, LOWEST_STRIKE, leg, nifty_without_lowest_strike, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
use std::ops::Range;
use time::Time;
use time::macros::time;

const RED_MINUTE: usize = 75;
const REACHED: i64 = 2_515_000;
const LOWEST: i64 = 2_505_000;
const OPEN_AT_1032: i64 = 2_507_100 - LOWEST_STRIKE + 5_000;

type Exit = (i64, i64, i32, i64, FillReason);

fn at(clock: Time) -> i64 {
    (unix_second(FRIDAY, clock) * 1_000) as i64
}

fn sold_call(level: &str, action: &str) -> Document {
    let mut json = put_credit();
    let strike = json!({ "type": "exact_strike", "strike_paise": LOWEST_STRIKE });
    let call = json!({ "type": "option", "side": "CE" });
    json["legs"] = json!([leg("ce", call, action, strike)]);
    json["legs"][0]["risk"][level] = json!({ "type": "underlying", "value_paise": 13_000 });
    json["overall_risk"] = Value::Null;
    read_only(&json)
}

fn walked(document: &Document, unlisted: Range<usize>) -> (Exit, Vec<Event>) {
    let root = copied(&run_week());
    nifty_without_lowest_strike(root.path(), FRIDAY, unlisted);
    let (fills, mut events, _) = the_same_on(root.path(), document, (FRIDAY, BarTimeframe::M1));
    let exit = fills.iter().find(|fill| !fill.opens).unwrap();
    events.retain(|event| event.kind == "exit_awaits_price");
    let seen = (
        exit.decision_ts,
        exit.ts,
        exit.fill_delay_seconds,
        exit.fill_price,
        exit.reason,
    );
    (seen, events)
}

#[test]
fn a_level_the_spot_reaches_in_a_minute_the_leg_has_no_candle_closes_it_at_its_next_one() {
    for (level, action, paid, reason) in [
        ("stop_loss", "sell", 50, FillReason::StopLoss),
        ("target", "buy", -50, FillReason::Target),
    ] {
        let document = sold_call(level, action);
        let (exit, said) = walked(&document, RED_MINUTE..RED_MINUTE + 2);
        let next = (at(time!(10:30:45)), at(time!(10:32:15)));
        assert_eq!(exit, (next.0, next.1, 90, OPEN_AT_1032 + paid, reason));
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!((said[0].ts, said[0].leg), (next.0, Some(0)));
        let detail: Value = serde_json::from_str(&said[0].detail).unwrap();
        let expected = json!({ "reason": reason.name(), "spot_paise": REACHED });
        assert_eq!(detail, expected);
    }
}

#[test]
fn the_same_minute_with_the_leg_s_candle_exits_where_it_did_and_says_nothing_new() {
    let document = sold_call("stop_loss", "sell");
    let (exit, said) = walked(&document, 0..0);
    let reached = at(time!(10:30:45));
    let price = LOWEST - LOWEST_STRIKE + 5_000 + 50;
    assert_eq!(exit, (reached, reached, 0, price, FillReason::StopLoss));
    assert!(said.is_empty());
}
