use super::*;
use crate::sim::order::Context;
use time::Date;
use time::macros::date;

const DAY_SECONDS: u64 = 86_400;
const DATE: Date = date!(2026 - 10 - 28);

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
    assert_eq!(
        (exit.decision.ltp, exit.spread_slippage),
        (Some(10_400), Some(0))
    );
    let gross = (10_150 - i64::from(X) - 10_400) * 65;
    assert_eq!(day.totals.gross_pnl, Some(gross));
    assert!(day.totals.net_pnl.is_some() && day.totals.spread_slippage.is_some());
    let traded_ts = ms(frame(2, 4));
    let said = serde_json::json!({ "price_paise": 10_400, "traded_ts": traded_ts });
    assert_eq!(detail_of(&day, "priced_at_last_trade"), [said]);
    assert!(detail_of(&day, "seen_price_unknown").is_empty());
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
