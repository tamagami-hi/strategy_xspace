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

fn with(time: f64, answer: f64) -> Dials {
    let alone = Alone {
        time,
        drift: 0.0,
        bend: None,
    };
    Dials { alone, answer }
}

fn put(rule: Rule) -> f64 {
    put_from(NOON_LEFT, rule)
}

#[test]
fn the_reports_worked_example_is_24_5_by_m_44_5_by_k_and_33_6_by_a_height_of_1_4() {
    for (rule, expected) in [
        (Rule::Moves, 24.5),
        (Rule::Keeps, 44.5),
        (Rule::Height(with(0.0, 1.4)), 33.6),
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
fn m_is_a_blend_with_both_dials_at_nothing_and_k_one_with_both_at_1() {
    let from = |rule| put_from(MORNING_LEFT, rule);
    assert_eq!(from(Rule::Blend(with(0.0, 0.0))), from(Rule::Moves));
    assert!((from(Rule::Blend(with(1.0, 1.0))) - from(Rule::Keeps)).abs() < 1e-9);
    assert_eq!(from(Rule::Height(with(0.0, 0.0))), from(Rule::Moves));
    assert_eq!(from(Rule::Slope(with(0.0, 0.0))), from(Rule::Moves));
    assert!(from(Rule::Blend(with(1.0, 1.5))) > from(Rule::Keeps));
}

fn answers(time: f64) -> [Rule; 5] {
    [
        Rule::Blend(with(time, 0.0)),
        Rule::Blend(with(time, 1.0)),
        Rule::Blend(with(time, 2.5)),
        Rule::Height(with(time, 1.4)),
        Rule::Slope(with(time, 1.4)),
    ]
}

#[test]
fn without_a_move_only_the_time_dial_counts_and_no_dial_of_an_answer() {
    let start = Moment {
        index: 25_000.0,
        ..moment()
    };
    let cut = cut(&Prices::traded(&chain(25_000.0, start, smile)), start).unwrap();
    let whole = Moment {
        tau: 0.9,
        years: start.years * 0.75,
        ..start
    };
    let averaged = Moment {
        settling: Settling::Part {
            left: 0.6,
            mean: cut.forward,
        },
        ..whole
    };
    for later in [whole, averaged] {
        let ahead = Ahead::new(&cut, later);
        for strike in [24_800.0, 25_050.0, 25_150.0] {
            let mut by_time = Vec::new();
            for time in [0.0, 0.4, 1.0] {
                let by = answers(time).map(|rule| ahead.sigma(strike, rule).unwrap());
                assert!(
                    by.iter().all(|sigma| (sigma - by[0]).abs() < 1e-12),
                    "{by:?}"
                );
                by_time.push(by[0]);
            }
            let rises = by_time.windows(2).all(|pair| pair[0] > pair[1]);
            assert!(rises || strike > 25_000.0, "{by_time:?}");
            assert!(by_time[0] != by_time[1] && by_time[1] != by_time[2]);
        }
    }
}

#[test]
fn inside_the_averaging_half_hour_a_whole_time_dial_still_keeps_each_strike_s_volatility() {
    let cut = monday(MORNING_LEFT);
    let averaged = Moment {
        settling: Settling::Part {
            left: 0.5,
            mean: START,
        },
        ..hours(NOON_LEFT * 0.4, START)
    };
    let ahead = Ahead::new(&cut, averaged);
    for strike in [25_250.0, 25_350.0, 25_500.0] {
        let kept = ahead.sigma(strike, Rule::Keeps).unwrap();
        let whole = ahead.sigma(strike, Rule::Blend(with(1.0, 1.0))).unwrap();
        assert!(
            (whole / kept - 1.0).abs() < 2e-3,
            "{strike}: {whole} for {kept}"
        );
        let moves = ahead.sigma(strike, Rule::Moves);
        assert!(moves.is_none_or(|moves| (moves / kept - 1.0).abs() > 5e-3));
    }
}

#[test]
fn the_time_dial_says_how_far_a_strike_goes_out_on_the_smile_as_time_passes() {
    let cut = monday(MORNING_LEFT);
    let to = hours(NOON_LEFT, FELL);
    let ahead = Ahead::new(&cut, to);
    let forward = cut.forward * FELL / START;
    let (then, now) = (cut.moment.tau.sqrt(), to.tau.sqrt());
    for time in [0.0, 0.3, 0.5, 1.0] {
        let root = now.powf(1.0 - time) * then.powf(time);
        let moved = cut.at((PUT / forward).ln() / root).unwrap();
        let stood = cut.at((PUT / cut.forward).ln() / root).unwrap();
        let by = |rule| ahead.sigma(PUT, rule).unwrap();
        let gone = (FELL / START).ln() / then;
        for (found, expected) in [
            (
                by(Rule::Blend(with(time, 0.7))),
                moved + 0.7 * (stood - moved),
            ),
            (
                by(Rule::Height(with(time, 1.4))),
                moved + 1.4 * cut.tilt * gone,
            ),
            (by(Rule::Slope(with(time, 1.4))), moved - 1.4 * 0.05 * gone),
        ] {
            assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
        }
    }
}

#[test]
fn what_is_read_once_for_all_rules_gives_each_rule_its_own_volatility() {
    let cut = monday(MORNING_LEFT);
    let ahead = Ahead::new(&cut, hours(NOON_LEFT, FELL));
    let reads = ahead.reads(PUT).unwrap();
    for rule in [Rule::Moves, Rule::Keeps]
        .into_iter()
        .chain(TIMES.into_iter().flat_map(answers))
    {
        let expected = ahead.sigma(PUT, rule).unwrap();
        assert!(
            (reads.sigma(rule).unwrap() - expected).abs() < 1e-12,
            "{rule:?}"
        );
    }
    for rule in answers(0.44) {
        let expected = ahead.sigma(PUT, rule).unwrap();
        assert!(
            (reads.sigma(rule).unwrap() - expected).abs() < 1e-6,
            "{rule:?}"
        );
    }
}

#[test]
fn a_strike_that_the_simple_rules_read_says_whether_every_rule_can() {
    let cut = monday(MORNING_LEFT);
    let ahead = Ahead::new(&cut, hours(NOON_LEFT * 0.7, FELL));
    let (low, high) = (cut.points[0], cut.points[cut.points.len() - 1]);
    let mut kept_out = 0;
    for at in 0..600 {
        let strike = 24_000.0 + 5.0 * f64::from(at);
        let place = cut.place(strike).unwrap();
        let by_k = (low.x..=high.x).contains(&place);
        assert_eq!(ahead.sigma(strike, Rule::Keeps).is_some(), by_k);
        let every = TIMES
            .into_iter()
            .flat_map(answers)
            .chain([Rule::Moves, Rule::Keeps])
            .all(|rule| ahead.sigma(strike, rule).is_some());
        let simple = [Rule::Moves, Rule::Keeps].map(|rule| ahead.sigma(strike, rule));
        let reads = ahead.reads(strike);
        assert_eq!(reads.is_some(), simple.iter().all(Option::is_some));
        let for_every = reads.is_some_and(|reads| reads.are_for_every_rule());
        assert_eq!(for_every, every, "{strike}");
        if let Some(reads) = reads.filter(|_| !every) {
            assert_eq!(
                [Rule::Moves, Rule::Keeps].map(|rule| reads.sigma(rule)),
                simple
            );
            assert!(reads.sigma(Rule::Height(with(0.0, 1.4))).is_some());
            assert_eq!(reads.sigma(Rule::Blend(with(0.0, 1.0))), None);
            kept_out += 1;
        }
    }
    assert!(kept_out > 5);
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
        Rule::Blend(with(0.3, 1.4)),
        Rule::Height(with(0.3, 1.4)),
        Rule::Slope(with(0.3, 1.4)),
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
    assert_eq!(
        predict(&cut, Rule::Height(with(0.0, -20.0)), to, Side::Put, PUT),
        None
    );
    let worthless = Ahead::new(&cut, to).price(Side::Put, PUT, -1.0);
    assert_eq!(worthless, Some(0.0));
}

#[test]
fn a_drift_multiplies_what_the_dials_read_by_the_clock_gone_and_leaves_the_simple_rules_alone() {
    let cut = monday(MORNING_LEFT);
    let to = hours(NOON_LEFT, FELL);
    let (ahead, passed) = (Ahead::new(&cut, to), cut.moment.tau - to.tau);
    let reads = ahead.reads(PUT).unwrap();
    let shapes = [Rule::Blend, Rule::Height, Rule::Slope];
    for (shape, drift) in shapes.into_iter().flat_map(|s| [(s, 0.4), (s, -0.7)]) {
        let still = with(0.3, 1.4);
        let drifting = Dials {
            alone: Alone {
                drift,
                ..still.alone
            },
            ..still
        };
        let expected = ahead.sigma(PUT, shape(still)).unwrap() * (drift * passed).exp();
        let found = ahead.sigma(PUT, shape(drifting)).unwrap();
        assert!((found - expected).abs() < 1e-12);
        assert!((reads.sigma(shape(drifting)).unwrap() - expected).abs() < 1e-12);
        assert!((found - ahead.sigma(PUT, shape(still)).unwrap()).abs() > 1e-5);
        let at_once = Ahead::new(&cut, cut.moment);
        let read = |dials| at_once.sigma(PUT, shape(dials)).unwrap();
        assert_eq!(read(drifting), read(still));
    }
}

#[test]
fn a_step_moves_the_drift_and_the_answer_of_every_shape_and_neither_simple_rule() {
    let stepped = Dials {
        alone: Alone {
            drift: 0.3,
            ..with(0.4, 1.1).alone
        },
        answer: 0.9,
    };
    for shape in [Rule::Blend, Rule::Height, Rule::Slope] {
        let moved = shape(with(0.4, 1.1)).stepped(0.3, -0.2);
        let (Rule::Blend(found) | Rule::Height(found) | Rule::Slope(found)) = moved else {
            panic!("{moved:?}");
        };
        assert_eq!(moved, shape(found), "the shape stays");
        assert!((found.answer - stepped.answer).abs() < 1e-12);
        assert_eq!(found.alone, stepped.alone);
    }
    for simple in [Rule::Moves, Rule::Keeps] {
        assert_eq!(simple.stepped(0.3, -0.2), simple);
    }
}
