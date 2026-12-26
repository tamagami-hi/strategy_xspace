use super::*;
use crate::whatif::average::Settling;
use crate::whatif::cut::tests::{chain, exact, moment, smile, value};
use crate::whatif::cut::{Prices, cut};

const START: f64 = 25_447.0;
const FELL: f64 = 25_127.0;
const PUT: f64 = 25_000.0;
const RATE: f64 = 0.065;
const NOON_LEFT: f64 = 27.5;
const MORNING_LEFT: f64 = 29.75;

fn hours(left: f64, index: f64) -> Moment {
    Moment {
        tau: left / 24.0,
        years: left / 24.0 / 365.0,
        rate: RATE,
        index,
        settling: Settling::Whole,
    }
}

fn monday(left: f64) -> Cut {
    let start = hours(left, START);
    let forward = START * (RATE * start.years).exp();
    let reported = |x: f64| {
        let over_the_index = x * start.tau.sqrt() + RATE * start.years;
        let k = over_the_index.clamp(-0.032, 0.032);
        (0.12 - 1.2 * k + 100.0 * k * k) / 365.0_f64.sqrt()
    };
    cut(&exact(forward, start, reported), start).unwrap()
}

fn put_from(left: f64, rule: Rule) -> f64 {
    predict(&monday(left), rule, hours(NOON_LEFT, FELL), Side::Put, PUT).unwrap()
}

fn put(rule: Rule) -> f64 {
    put_from(NOON_LEFT, rule)
}

#[test]
fn the_reports_worked_example_is_24_5_by_m_44_5_by_k_and_33_6_by_a_height_of_1_4() {
    for (rule, expected) in [
        (Rule::Moves, 24.5),
        (Rule::Keeps, 44.5),
        (Rule::Height(1.4), 33.6),
    ] {
        let found = put(rule);
        assert!((found - expected).abs() < 0.2, "{rule:?}: {found}");
    }
}

#[test]
fn as_time_passes_a_strike_lies_further_out_on_the_smile_that_moves_and_keeps_its_own_by_k() {
    let (moves, keeps) = (
        put_from(MORNING_LEFT, Rule::Moves),
        put_from(MORNING_LEFT, Rule::Keeps),
    );
    assert!((moves - 24.6).abs() < 0.05, "{moves}");
    assert!((keeps - 44.5).abs() < 0.1, "{keeps}");
}

#[test]
fn a_blend_of_nothing_is_m_and_a_whole_one_is_k() {
    assert_eq!(put(Rule::Blend(0.0)), put(Rule::Moves));
    assert!((put(Rule::Blend(1.0)) - put(Rule::Keeps)).abs() < 1e-9);
    assert_eq!(put(Rule::Height(0.0)), put(Rule::Moves));
    assert!(put(Rule::Blend(1.5)) > put(Rule::Keeps));
}

#[test]
fn without_a_move_and_without_time_every_rule_gives_the_start_s_own_price() {
    let start = Moment {
        index: 25_000.0,
        ..moment()
    };
    let frame = chain(25_012.0, start, smile);
    let prices = Prices::traded(&frame);
    let cut = cut(&prices, start).unwrap();
    for rule in [
        Rule::Moves,
        Rule::Keeps,
        Rule::Blend(1.4),
        Rule::Height(1.4),
    ] {
        let found = predict(&cut, rule, start, Side::Put, 24_900.0).unwrap();
        let real = prices.puts[10].unwrap();
        assert!((found - real).abs() < 1e-6, "{rule:?}: {found} for {real}");
    }
}

#[test]
fn without_a_move_the_rules_agree_at_the_forward_and_only_time_is_lost() {
    let start = Moment {
        index: 25_000.0,
        ..moment()
    };
    let cut = cut(&Prices::traded(&chain(25_000.0, start, smile)), start).unwrap();
    let later = Moment {
        tau: 1.2,
        years: start.years * 0.75,
        ..start
    };
    let strike = cut.forward;
    let by = |rule| predict(&cut, rule, later, Side::Call, strike).unwrap();
    assert!((by(Rule::Moves) - by(Rule::Keeps)).abs() < 1e-9);
    let less_time = value(Side::Call, strike, strike, later, cut.height);
    assert!((by(Rule::Moves) - less_time).abs() < 1e-9);
}

#[test]
fn the_forward_moves_with_the_index_and_its_move_is_counted_in_usual_days() {
    let cut = monday(MORNING_LEFT);
    let ahead = Ahead::new(&cut, hours(NOON_LEFT, FELL));
    assert!((ahead.movement() - (FELL / START).ln()).abs() < 1e-12);
    let usual = (START / FELL).ln() / cut.height;
    assert!((ahead.usual_days() - usual).abs() < 1e-12);
}

#[test]
fn a_strike_the_start_s_smile_does_not_reach_has_no_price_and_neither_has_a_volatility_of_nothing()
{
    let cut = monday(MORNING_LEFT);
    let to = hours(NOON_LEFT, FELL);
    assert_eq!(predict(&cut, Rule::Moves, to, Side::Put, 24_000.0), None);
    assert_eq!(predict(&cut, Rule::Height(-20.0), to, Side::Put, PUT), None);
    let worthless = Ahead::new(&cut, to).price(Side::Put, PUT, -1.0);
    assert_eq!(worthless, Some(0.0));
}
