use super::*;
use crate::sim::order::Context;

const DAY_SECONDS: u64 = 86_400;

fn exited_untraded(model: Model, frames_after: bool) -> Day {
    let mut script = day_of_ce();
    let mut context = context();
    context.date = DATE;
    context.model = model;
    context.close_second = frame(9, 4);
    let mut sim = Sim::new(context, "NIFTY", 1, 1);
    script.quote(ce(), frame(0, 4), 10_200, 10_190, 10_210);
    script.quote(ce(), frame(0, 4) + 15, 10_150, 10_140, 10_160);
    script.at_now(frame(0, 4));
    let sold = order(ce(), 0, Side::Sell, FillReason::Entry);
    sim.decide(&script, frame(0, 4), sold).unwrap();
    walk(&mut sim, &mut script, frame(0, 4), frame(4, 4));
    let exit = frame(5, 4);
    script.at_now(exit);
    sim.exit(&script, exit, 0, FillReason::TimeExit).unwrap();
    if frames_after {
        walk(&mut sim, &mut script, exit, frame(7, 4));
    }
    sim.close_day()
}

fn detail_of(day: &Day, kind: &str) -> Vec<serde_json::Value> {
    let own = day.events.iter().filter(|event| event.kind == kind);
    own.map(|event| serde_json::from_str(&event.detail).unwrap())
        .collect()
}

#[test]
fn an_exit_whose_contract_last_traded_before_it_is_priced_there_and_charged() {
    let day = exited_untraded(Model::Candle { slippage_paise: X }, true);
    let exit = &day.fills[1];
    assert_eq!(
        (exit.ts, exit.decision_ts),
        (ms(frame(5, 4)), ms(frame(5, 4)))
    );
    assert_eq!((exit.fill_price, exit.fill_delay_seconds), (10_400, 0));
    assert!(exit.unfilled_at_close && exit.charges.total().is_some());
    assert_eq!((exit.decision.ltp, exit.spread_slippage), (None, None));
    let gross = (10_150 - i64::from(X) - 10_400) * 65;
    assert_eq!(day.totals.gross_pnl, Some(gross));
    let charges = day.totals.charges.unwrap();
    assert_eq!(day.totals.net_pnl, Some(gross - charges));
    assert_eq!(day.totals.spread_slippage, None);
    let traded_ts = ms(frame(2, 4));
    let said = serde_json::json!({ "price_paise": 10_400, "traded_ts": traded_ts });
    assert_eq!(detail_of(&day, "priced_at_last_trade"), [said]);
}

struct Exit {
    model: Model,
    reason: FillReason,
    at: u64,
    data_to: u64,
    close: u64,
}

impl Exit {
    fn day(&self) -> Day {
        let mut script = day_of_ce();
        let context = Context {
            date: DATE,
            model: self.model,
            close_second: self.close,
            ..context()
        };
        let sim = Sim::new(context, "NIFTY", 1, 1);
        let mut sim = match self.model {
            Model::Candle { .. } => sim.with_step(POINT),
            Model::Touch { .. } | Model::Ltp => sim,
        };
        let (entry, touch) = (frame(0, 4), frame(1, 1));
        script.quote(ce(), entry, 10_200, 10_190, 10_210);
        script.quote(ce(), touch, 10_150, 10_140, 10_160);
        script.at_now(entry);
        let sold = order(ce(), 0, Side::Sell, FillReason::Entry);
        sim.decide(&script, entry, sold).unwrap();
        walk(&mut sim, &mut script, entry, self.at);
        sim.exit(&script, self.at, 0, self.reason).unwrap();
        walk(&mut sim, &mut script, self.at, self.data_to);
        sim.close_day()
    }

    fn price(&self) -> Option<i64> {
        self.day().trades[0].exit_price
    }
}

#[test]
fn an_exit_on_the_last_step_of_data_that_ends_early_is_lost_and_on_the_session_s_last_is_priced() {
    let model = Model::Candle { slippage_paise: X };
    let traded_at = |at: u64, close: u64, reason: FillReason| Exit {
        model,
        reason,
        at,
        data_to: at,
        close,
    };
    let (own_price, untraded) = (frame(2, 4), frame(4, 2));
    for (at, last) in [(own_price, 10_400), (untraded, 10_400)] {
        for reason in [FillReason::TimeExit, FillReason::StopLoss] {
            let early = traded_at(at, frame(9, 4), reason);
            let on_the_last_step = traded_at(at, at + POINT, reason);
            let filled_there = at == own_price && reason == FillReason::StopLoss;
            let own = filled_there.then_some(last + i64::from(X));
            assert_eq!(early.price(), own, "{at} {reason:?}");
            assert_eq!(
                on_the_last_step.price(),
                own.or(Some(last)),
                "{at} {reason:?}"
            );
        }
    }
}

#[test]
fn per_second_an_exit_due_after_the_archive_s_last_frame_is_priced_only_near_the_close() {
    let late = |delay_seconds: u64, close: u64| Exit {
        model: Model::Touch { delay_seconds },
        reason: FillReason::TimeExit,
        at: frame(2, 4),
        data_to: frame(2, 4),
        close,
    };
    for delay in [0, 1, 4] {
        assert_eq!(late(delay, frame(9, 4)).price(), None, "{delay}");
        assert_eq!(late(delay, frame(2, 4) + 6).price(), None, "{delay}");
        assert_eq!(
            late(delay, frame(2, 4) + 5).price(),
            Some(10_400),
            "{delay}"
        );
    }
    let went_on = Exit {
        data_to: frame(3, 1),
        ..late(1, frame(9, 4))
    };
    assert_eq!(went_on.price(), Some(10_400));
}

#[test]
fn an_exit_after_the_data_ends_or_on_a_day_of_seconds_takes_no_earlier_price() {
    let candle = Model::Candle { slippage_paise: X };
    for (model, frames_after) in [(candle, false), (Model::NEXT_TOUCH, true)] {
        let day = exited_untraded(model, frames_after);
        assert_eq!((day.fills.len(), day.trades[0].exit_price), (1, None));
        assert_eq!(day.totals.gross_pnl, None);
        assert!(detail_of(&day, "priced_at_last_trade").is_empty());
    }
}

#[test]
fn a_held_exit_never_takes_a_price_from_the_day_before() {
    let mut script = day_of_ce();
    let mut opening = context();
    opening.date = DATE;
    opening.model = Model::Candle { slippage_paise: X };
    opening.close_second = frame(9, 4);
    let mut first = Sim::new(opening, "NIFTY", 1, 1);
    script.at_now(frame(0, 4));
    let sold = order(ce(), 0, Side::Sell, FillReason::Entry);
    first.decide(&script, frame(0, 4), sold).unwrap();
    walk(&mut first, &mut script, frame(0, 4), frame(2, 4));
    let (_, carried, marked, _) = first.carry_day(frame(9, 4), false);
    let next = Context {
        date: DATE.next_day().unwrap(),
        close_second: frame(9, 4) + DAY_SECONDS,
        ..opening
    };
    let mut held = Sim::new(next, "NIFTY", 2, 1).resume(carried, marked);
    let exit = frame(1, 4) + DAY_SECONDS;
    script.at_now(exit);
    held.exit(&script, exit, 0, FillReason::TimeExit).unwrap();
    walk(&mut held, &mut script, exit, frame(3, 4) + DAY_SECONDS);
    let (day, ..) = held.carry_day(frame(9, 4) + DAY_SECONDS, true);
    assert_eq!((day.fills.len(), day.trades[0].exit_price), (0, None));
}
