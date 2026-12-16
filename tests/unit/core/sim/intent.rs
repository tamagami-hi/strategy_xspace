use super::*;
use crate::results::fills::FillReason::{Entry, StopLoss};
use crate::sim::book::Sim;
use crate::sim::day::Day;
use crate::sim::support::{CLOSE, OPEN, Script, ce, context, order, pe};

fn make(model: Model) -> Sim<'static> {
    let mut context = context();
    context.model = model;
    Sim::new(context, "NIFTY", 1, 1)
}

fn ms(second: u64) -> i64 {
    (second * 1000) as i64
}

fn step(sim: &mut Sim<'static>, script: &Script, seconds: std::ops::RangeInclusive<u64>) {
    for now in seconds {
        script.at_now(now);
        sim.fill_pending(script, now);
        sim.mark(script, now);
    }
}

fn filled(day: &Day) -> Vec<(u16, i64, i64, i32)> {
    day.fills
        .iter()
        .map(|fill| (fill.leg, fill.ts, fill.fill_price, fill.fill_delay_seconds))
        .collect()
}

#[test]
fn a_limit_rests_until_a_touch_at_or_better_than_it_and_fills_at_that_touch() {
    let mut script = Script::default();
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_180, 10_160, 10_200);
    script.quote(ce(), OPEN + 2, 10_210, 10_200, 10_220);
    script.quote(pe(), OPEN, 9_800, 9_780, 9_820);
    script.quote(pe(), OPEN + 1, 9_700, 9_690, 9_710);
    script.quote(pe(), OPEN + 2, 9_660, 9_650, 9_670);
    let mut sim = make(Model::NEXT_TOUCH);
    script.at_now(OPEN);
    let sell = Intent::Limit {
        price_paise: 10_200,
    };
    sim.place(&script, OPEN, order(ce(), 0, Side::Sell, Entry), sell)
        .unwrap();
    let buy = Intent::Limit { price_paise: 9_700 };
    sim.place(&script, OPEN, order(pe(), 1, Side::Buy, Entry), buy)
        .unwrap();
    step(&mut sim, &script, OPEN + 1..=OPEN + 1);
    assert!(sim.has_pending(0) && sim.has_pending(1));
    step(&mut sim, &script, OPEN + 2..=OPEN + 2);
    let day = sim.close_day();
    assert_eq!(
        filled(&day),
        [(0, ms(OPEN + 2), 10_200, 1), (1, ms(OPEN + 2), 9_670, 1)]
    );
}

#[test]
fn a_limit_is_judged_from_the_second_each_model_first_prices_at() {
    for (model, limit, at, price) in [
        (Model::NEXT_TOUCH, 10_100, OPEN + 1, 10_140),
        (Model::SAME_TOUCH, 10_100, OPEN, 10_150),
        (Model::Ltp, 10_100, OPEN, 10_170),
        (Model::SAME_TOUCH, 10_160, OPEN + 2, 10_170),
    ] {
        let mut script = Script::default();
        script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
        script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
        script.quote(ce(), OPEN + 2, 10_180, 10_170, 10_190);
        let mut sim = make(model);
        script.at_now(OPEN);
        let intent = Intent::Limit { price_paise: limit };
        sim.place(&script, OPEN, order(ce(), 0, Side::Sell, Entry), intent)
            .unwrap();
        step(&mut sim, &script, OPEN + 1..=OPEN + 2);
        let day = sim.close_day();
        assert_eq!(
            (day.fills[0].ts, day.fills[0].fill_price),
            (ms(at), price),
            "{model:?} {limit}"
        );
    }
}

fn short_with_stop(script: &mut Script, model: Model, on: TriggerOn) -> Day {
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    for second in OPEN + 2..=OPEN + 4 {
        script.quote(ce(), second, 11_000, 10_990, 11_010);
    }
    script.quote(ce(), OPEN + 5, 11_990, 11_980, 12_000);
    script.quote(ce(), OPEN + 6, 12_000, 11_990, 12_010);
    script.quote(ce(), OPEN + 7, 12_050, 12_040, 12_060);
    let mut sim = make(model);
    script.at_now(OPEN);
    sim.decide(&*script, OPEN, order(ce(), 0, Side::Sell, Entry))
        .unwrap();
    step(&mut sim, script, OPEN + 1..=OPEN + 2);
    let stop = Intent::StopMarket {
        trigger_paise: 12_000,
        on,
    };
    sim.place(
        &*script,
        OPEN + 2,
        order(ce(), 0, Side::Buy, StopLoss),
        stop,
    )
    .unwrap();
    step(&mut sim, script, OPEN + 3..=OPEN + 7);
    sim.close_day()
}

#[test]
fn a_stop_triggers_when_its_price_reaches_the_level_and_fills_as_market_one_second_later() {
    for (on, at, price) in [
        (TriggerOn::Ltp, OPEN + 7, 12_060),
        (TriggerOn::Touch, OPEN + 6, 12_010),
    ] {
        let day = short_with_stop(&mut Script::default(), Model::NEXT_TOUCH, on);
        assert_eq!(filled(&day)[1], (0, ms(at), price, 0), "{on:?}");
        assert_eq!(day.fills[1].decision_ts, ms(OPEN + 2));
    }
}

#[test]
fn under_same_touch_and_ltp_a_stop_fills_at_the_second_it_triggers() {
    for (model, price) in [(Model::SAME_TOUCH, 12_010), (Model::Ltp, 12_000)] {
        let day = short_with_stop(&mut Script::default(), model, TriggerOn::Ltp);
        assert_eq!(filled(&day)[1], (0, ms(OPEN + 6), price, 0), "{model:?}");
    }
}

#[test]
fn a_sell_stop_triggers_at_or_below_its_level() {
    let mut script = Script::default();
    script.quote(pe(), OPEN, 9_800, 9_780, 9_820);
    script.quote(pe(), OPEN + 1, 9_700, 9_690, 9_710);
    script.quote(pe(), OPEN + 3, 9_010, 9_000, 9_020);
    script.quote(pe(), OPEN + 4, 9_000, 8_990, 9_010);
    script.quote(pe(), OPEN + 5, 8_950, 8_940, 8_960);
    let mut sim = make(Model::NEXT_TOUCH);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(pe(), 1, Side::Buy, Entry))
        .unwrap();
    step(&mut sim, &script, OPEN + 1..=OPEN + 2);
    let stop = Intent::StopMarket {
        trigger_paise: 9_000,
        on: TriggerOn::Ltp,
    };
    sim.place(
        &script,
        OPEN + 2,
        order(pe(), 1, Side::Sell, StopLoss),
        stop,
    )
    .unwrap();
    step(&mut sim, &script, OPEN + 3..=OPEN + 5);
    assert_eq!(filled(&sim.close_day())[1], (1, ms(OPEN + 5), 8_940, 0));
}

#[test]
fn at_the_close_a_resting_order_lapses_and_a_triggered_stop_takes_its_trigger_seconds_touch() {
    let mut script = Script::default();
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.quote(pe(), OPEN, 9_800, 9_780, 9_820);
    script.quote(ce(), CLOSE - 1, 12_000, 11_990, 12_010);
    script.quote(pe(), CLOSE - 1, 9_900, 9_890, 9_910);
    let mut sim = make(Model::NEXT_TOUCH);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, Entry))
        .unwrap();
    let never = Intent::Limit { price_paise: 9_000 };
    sim.place(&script, OPEN, order(pe(), 1, Side::Buy, Entry), never)
        .unwrap();
    step(&mut sim, &script, OPEN + 1..=OPEN + 1);
    let stop = Intent::StopMarket {
        trigger_paise: 12_000,
        on: TriggerOn::Ltp,
    };
    sim.place(&script, OPEN + 1, order(ce(), 0, Side::Buy, StopLoss), stop)
        .unwrap();
    step(&mut sim, &script, CLOSE - 1..=CLOSE - 1);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    let exit = &day.fills[1];
    assert_eq!((exit.ts, exit.fill_price), (ms(CLOSE - 1), 12_010));
    assert!(exit.filled_at_decision_touch && !exit.unfilled_at_close);
    let kinds: Vec<&str> = day.events.iter().map(|event| event.kind.as_str()).collect();
    assert!(kinds.contains(&"entry_unfilled"), "{kinds:?}");
    let mut lapsing = Script::default();
    lapsing.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    lapsing.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    lapsing.quote(ce(), CLOSE - 1, 9_000, 8_990, 9_010);
    let mut later = make(Model::NEXT_TOUCH);
    lapsing.at_now(OPEN);
    later
        .decide(&lapsing, OPEN, order(ce(), 0, Side::Sell, Entry))
        .unwrap();
    step(&mut later, &lapsing, OPEN + 1..=OPEN + 1);
    let low = Intent::Limit { price_paise: 5_000 };
    later
        .place(&lapsing, OPEN + 1, order(ce(), 0, Side::Buy, StopLoss), low)
        .unwrap();
    step(&mut later, &lapsing, CLOSE - 1..=CLOSE - 1);
    let day = later.close_day();
    let kinds: Vec<&str> = day.events.iter().map(|event| event.kind.as_str()).collect();
    assert!(kinds.contains(&"order_lapsed"), "{kinds:?}");
    assert!(day.fills[1].unfilled_at_close);
    assert_eq!(day.fills[1].fill_price, 9_000);
}
