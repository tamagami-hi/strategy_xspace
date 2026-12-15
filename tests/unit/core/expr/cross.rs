use crate::expr::support::{DAY_ONE, Tape, bar, evaluator};
use crate::expr::{CrossFired, Value};

const DAY_TWO: u64 = DAY_ONE + 86_400;

fn spot_at(second: u64, paise: i64) -> Tape {
    Tape::at(second).with_spot(paise)
}

fn fired(second: u64, gap_seconds: u64, across_unknown: bool) -> CrossFired {
    CrossFired {
        second,
        gap_seconds,
        across_unknown,
    }
}

#[test]
fn a_cross_fires_at_the_first_known_second_after_an_unknown_one_and_says_how_long_it_waited() {
    let mut run = evaluator("spot crosses_above 1");
    assert_eq!(run.step(&spot_at(1, 90), 1), Value::Unknown);
    assert_eq!(run.step(&Tape::at(2), 2), Value::Unknown);
    assert_eq!(run.step(&Tape::at(3), 3), Value::Unknown);
    assert_eq!(run.step(&spot_at(4, 110), 4), Value::Bool(true));
    assert_eq!(run.step(&spot_at(5, 120), 5), Value::Bool(false));
    assert_eq!(run.take_fired(), [fired(4, 3, true)]);
    assert_eq!(run.take_fired(), []);
}

#[test]
fn sides_that_did_not_swap_across_the_unknown_seconds_are_no_cross() {
    let mut run = evaluator("spot crosses_above 1");
    run.step(&spot_at(1, 90), 1);
    run.step(&spot_at(2, 95), 2);
    assert_eq!(run.step(&Tape::at(3), 3), Value::Unknown);
    assert_eq!(run.step(&spot_at(4, 99), 4), Value::Bool(false));
    assert_eq!(run.take_fired(), []);
}

#[test]
fn a_cross_with_no_unknown_second_between_carries_the_seconds_since_the_pair_before() {
    let mut run = evaluator("spot crosses_below 1");
    run.step(&spot_at(10, 110), 10);
    assert_eq!(run.step(&spot_at(25, 90), 25), Value::Bool(true));
    assert_eq!(run.take_fired(), [fired(25, 15, false)]);
}

#[test]
fn a_cross_never_reaches_back_across_a_session() {
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above dte"#);
    let at = |second: u64, bars: Vec<crate::expr::Bar>, dte: Option<i64>| {
        let mut tape = Tape::at(second).with_feed(bars);
        tape.dte = dte;
        tape
    };
    let first = vec![
        bar(DAY_ONE + 300, 90),
        bar(DAY_ONE + 600, 90),
        bar(DAY_ONE + 900, 90),
    ];
    run.step(&at(DAY_ONE + 300, first.clone(), Some(100)), DAY_ONE + 300);
    assert_eq!(
        run.step(&at(DAY_ONE + 600, first.clone(), Some(100)), DAY_ONE + 600),
        Value::Bool(false)
    );
    assert_eq!(
        run.step(&at(DAY_ONE + 900, first, None), DAY_ONE + 900),
        Value::Unknown
    );
    run.start_day();
    let next = vec![bar(DAY_TWO + 300, 90)];
    assert_eq!(
        run.step(&at(DAY_TWO + 300, next, Some(50)), DAY_TWO + 300),
        Value::Unknown
    );
    assert_eq!(run.take_fired(), []);
}

#[test]
fn within_one_session_a_bar_cross_reaches_back_over_its_unknown_bar() {
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above dte"#);
    let bars = vec![
        bar(DAY_ONE + 300, 90),
        bar(DAY_ONE + 600, 90),
        bar(DAY_ONE + 900, 90),
    ];
    let at = |second: u64, dte: Option<i64>| {
        let mut tape = Tape::at(second).with_feed(bars.clone());
        tape.dte = dte;
        tape
    };
    run.step(&at(DAY_ONE + 300, Some(100)), DAY_ONE + 300);
    assert_eq!(
        run.step(&at(DAY_ONE + 600, None), DAY_ONE + 600),
        Value::Unknown
    );
    assert_eq!(
        run.step(&at(DAY_ONE + 900, Some(50)), DAY_ONE + 900),
        Value::Bool(true)
    );
    assert_eq!(run.take_fired(), [fired(DAY_ONE + 900, 600, true)]);
}

#[test]
fn a_warm_up_s_crosses_are_not_counted_as_fired() {
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above 1"#);
    run.warm_up(0, &[bar(10, 90), bar(20, 110)]);
    assert_eq!(run.take_fired(), []);
}

#[test]
fn a_known_pair_from_yesterday_never_fires_a_cross_at_today_s_first_known_pair() {
    let mut run = evaluator("spot crosses_above 1");
    run.step(&spot_at(DAY_ONE + 300, 80), DAY_ONE + 300);
    assert_eq!(
        run.step(&spot_at(DAY_ONE + 600, 90), DAY_ONE + 600),
        Value::Bool(false)
    );
    run.start_day();
    assert_eq!(
        run.step(&spot_at(DAY_TWO + 300, 110), DAY_TWO + 300),
        Value::Unknown
    );
    assert_eq!(
        run.step(&spot_at(DAY_TWO + 301, 120), DAY_TWO + 301),
        Value::Bool(false)
    );
    assert_eq!(run.take_fired(), []);
}

#[test]
fn a_bar_cross_never_fires_from_yesterday_s_last_bar_to_today_s_first() {
    let mut run = evaluator(r#"bar(spot,"5m").close crosses_above 1"#);
    let first = vec![bar(DAY_ONE + 300, 80), bar(DAY_ONE + 600, 90)];
    run.step(
        &Tape::at(DAY_ONE + 300).with_feed(first.clone()),
        DAY_ONE + 300,
    );
    assert_eq!(
        run.step(&Tape::at(DAY_ONE + 600).with_feed(first), DAY_ONE + 600),
        Value::Bool(false)
    );
    run.start_day();
    let next = vec![bar(DAY_TWO + 300, 110), bar(DAY_TWO + 600, 120)];
    assert_eq!(
        run.step(
            &Tape::at(DAY_TWO + 300).with_feed(next.clone()),
            DAY_TWO + 300
        ),
        Value::Unknown
    );
    assert_eq!(
        run.step(&Tape::at(DAY_TWO + 600).with_feed(next), DAY_TWO + 600),
        Value::Bool(false)
    );
    assert_eq!(run.take_fired(), []);
}

#[test]
fn a_daily_bar_cross_compares_one_day_s_bar_with_the_next() {
    let mut run = evaluator(r#"bar(spot,"1d").close crosses_above 1"#);
    let first = vec![bar(DAY_ONE, 90)];
    assert_eq!(
        run.step(&Tape::at(DAY_ONE + 600).with_feed(first), DAY_ONE + 600),
        Value::Unknown
    );
    run.start_day();
    let next = vec![bar(DAY_ONE, 90), bar(DAY_TWO, 110)];
    assert_eq!(
        run.step(&Tape::at(DAY_TWO + 600).with_feed(next), DAY_TWO + 600),
        Value::Bool(true)
    );
    assert_eq!(run.take_fired(), [fired(DAY_TWO + 600, 86_400, false)]);
}
