use super::held_on_support::{DAY, armed, held, run_of, trade_of};
use super::support::ms;
use crate::backtest::support::{Bench, example, fields};
use crate::exposure::held_on::price::{Pricing, SecondsFill};
use crate::exposure::held_on::run::HeldOnRun;
use crate::exposure::held_on::stops::{
    HeldTo, NO_DOCUMENT, NO_OTHER_LEG, NO_STOPPED_TRADE, OTHER_LEG_NOT_ENDED, SETTLED, Stop,
    stops_of,
};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use crate::results::trades::Trade;
use std::fs;
use time::macros::{date, time};
use time::{Date, Time};

fn at(date: Date, second: Time) -> HeldTo {
    HeldTo {
        second: (ms(date, second) / 1000) as u64,
        date,
    }
}

fn straddle_stopped() -> Vec<Trade> {
    let stopped = held(
        1,
        0,
        time!(09:20),
        Some((time!(10:00:01), 10_400)),
        FillReason::StopLoss,
    );
    let other = held(
        2,
        1,
        time!(09:20),
        Some((time!(15:15:01), 9_000)),
        FillReason::TimeExit,
    );
    let added = held(
        3,
        2,
        time!(10:00:02),
        Some((time!(15:20:01), 9_500)),
        FillReason::TimeExit,
    );
    [stopped, other, added]
        .iter()
        .map(|leg| trade_of(leg, DAY))
        .collect()
}

fn found<'a>(events: &[Event], trades: &'a [Trade]) -> Vec<Stop<'a>> {
    let run = run_of(events.to_vec(), "next_touch");
    stops_of(&run.events, trades, run.legs.as_ref())
}

fn stop_loss() -> Event {
    armed(DAY, time!(10:00), 2, "ce", "stop_loss")
}

#[test]
fn a_stop_is_held_to_the_last_exit_of_the_other_legs_held_at_it_not_the_legs_it_added() {
    let wing = held(
        4,
        3,
        time!(09:20),
        Some((time!(14:00:01), 500)),
        FillReason::StopLoss,
    );
    let mut trades = straddle_stopped();
    trades.push(trade_of(&wing, DAY));
    let stops = found(&[stop_loss()], &trades);
    assert_eq!(stops.len(), 1);
    let stop = &stops[0];
    assert_eq!(stop.trade.map(|trade| trade.trade_id), Some(1));
    assert_eq!(stop.held_to, Ok(at(DAY, time!(15:15:01))));
    assert_eq!((stop.by.as_str(), stop.on.as_str()), ("ce", "stop_loss"));
    assert_eq!(stop.ts, ms(DAY, time!(10:00)));
}

#[test]
fn a_target_names_the_leg_its_target_closed() {
    let mut trades = straddle_stopped();
    trades[0].exit_reason = FillReason::Target;
    let target = armed(DAY, time!(10:00), 2, "ce", "target");
    assert_eq!(
        found(&[target], &trades)[0].trade.map(|t| t.trade_id),
        Some(1)
    );
    let wrong = found(&[stop_loss()], &trades);
    assert_eq!(wrong[0].held_to, Err(NO_STOPPED_TRADE));
    let stopped = straddle_stopped();
    let target = armed(DAY, time!(10:00), 2, "ce", "target");
    assert_eq!(found(&[target], &stopped)[0].held_to, Err(NO_STOPPED_TRADE));
}

#[test]
fn a_trailed_stop_is_a_stop_loss() {
    let mut trades = straddle_stopped();
    trades[0].exit_reason = FillReason::Trail;
    assert_eq!(
        found(&[stop_loss()], &trades)[0].trade.map(|t| t.trade_id),
        Some(1)
    );
}

#[test]
fn the_lazy_legs_one_stop_armed_are_one_stop() {
    let trades = straddle_stopped();
    let wing = armed(DAY, time!(10:00), 3, "ce", "stop_loss");
    assert_eq!(found(&[stop_loss(), wing], &trades).len(), 1);
}

#[test]
fn two_legs_stopped_at_one_second_each_find_their_own_trade() {
    let mut trades = straddle_stopped();
    trades[1].exit_reason = FillReason::StopLoss;
    trades[1].exit_ts = Some(ms(DAY, time!(10:00:01)));
    let put = armed(DAY, time!(10:00), 3, "pe", "stop_loss");
    let stops = found(&[stop_loss(), put], &trades);
    let named: Vec<Option<u32>> = stops.iter().map(|s| s.trade.map(|t| t.trade_id)).collect();
    assert_eq!(named, [Some(1), Some(2)]);
    assert_eq!(stops[0].held_to, Ok(at(DAY, time!(10:00:01))));
}

#[test]
fn a_leg_alone_at_its_stop_has_no_exit_of_its_own_to_hold_to() {
    let trades = &straddle_stopped()[..1];
    assert_eq!(found(&[stop_loss()], trades)[0].held_to, Err(NO_OTHER_LEG));
}

#[test]
fn a_leg_held_beside_it_that_never_ended_leaves_it_unknown() {
    let mut trades = straddle_stopped();
    trades[1].exit_ts = None;
    let stop = &found(&[stop_loss()], &trades)[0];
    assert_eq!(stop.held_to, Err(OTHER_LEG_NOT_ENDED));
}

#[test]
fn a_position_that_settled_at_expiry_is_not_held_to_a_settlement() {
    let mut trades = straddle_stopped();
    trades[1].exit_reason = FillReason::Expiry;
    assert_eq!(found(&[stop_loss()], &trades)[0].held_to, Err(SETTLED));
}

#[test]
fn without_the_strategy_document_no_stopped_leg_is_named() {
    let trades = straddle_stopped();
    let mut run = run_of(vec![stop_loss()], "next_touch");
    run.legs = None;
    let stops = stops_of(&run.events, &trades, run.legs.as_ref());
    assert_eq!((stops[0].trade, stops[0].held_to), (None, Err(NO_DOCUMENT)));
}

#[test]
fn a_lazy_leg_armed_before_its_rule_was_named_is_no_stop() {
    let trades = straddle_stopped();
    let mut older = stop_loss();
    older.detail = r#"{"by":"ce"}"#.to_string();
    assert!(found(&[older], &trades).is_empty());
}

#[test]
fn a_run_s_own_files_give_its_legs_its_fill_model_and_its_log() {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28)),
    );
    summary.unwrap();
    let run = HeldOnRun::read(folder.path()).unwrap();
    let ids: Vec<String> = example().every_leg().map(|leg| leg.id.clone()).collect();
    assert_eq!(run.legs.map(|legs| legs.ids), Some(ids));
    assert_eq!(run.pricing, Pricing::of("next_touch", None));
    assert_eq!(run.pricing.seconds, Some(SecondsFill::Touch));
    let logged: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    assert_eq!(run.events, logged);
    fs::remove_file(folder.path().join(EVENTS_FILE)).unwrap();
    assert!(HeldOnRun::read(folder.path()).unwrap().events.is_empty());
}
