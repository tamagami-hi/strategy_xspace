use crate::expr::support::{Tape, bar, compiled, evaluator, refused};
use crate::expr::{E_EXPR_TYPE, E_INDICATOR_INPUT, Evaluator, Value, ValueType};

const U: Value = Value::Unknown;

fn price(paise: i64) -> Value {
    Value::Price(paise)
}

fn walk(run: &mut Evaluator, samples: &[(u64, Option<i64>)]) -> Vec<Value> {
    samples
        .iter()
        .map(|(second, paise)| {
            let tape = paise.map_or(Tape::at(*second), |paise| {
                Tape::at(*second).with_spot(paise)
            });
            run.step(&tape, *second)
        })
        .collect()
}

#[test]
fn lowest_leaves_out_the_sample_at_t_and_keeps_one_exactly_w_old() {
    let mut run = evaluator("lowest(spot, 10s)");
    let samples = [
        (100, Some(50)),
        (104, Some(40)),
        (110, Some(60)),
        (114, Some(70)),
        (115, Some(30)),
        (125, Some(90)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(
        found,
        [U, price(50), price(40), price(40), price(60), price(30)]
    );
}

#[test]
fn highest_mirrors_lowest() {
    let mut run = evaluator("highest(spot, 10s)");
    let samples = [
        (100, Some(50)),
        (104, Some(70)),
        (110, Some(40)),
        (114, Some(30)),
        (115, Some(90)),
        (126, Some(10)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(found, [U, price(50), price(70), price(70), price(40), U]);
}

#[test]
fn a_window_extreme_is_unknown_without_a_known_sample_in_the_window() {
    let mut run = evaluator("lowest(spot, 5s)");
    let samples = [
        (10, None),
        (11, None),
        (12, Some(80)),
        (13, None),
        (20, Some(70)),
    ];
    assert_eq!(walk(&mut run, &samples), [U, U, U, price(80), U]);
}

#[test]
fn an_unknown_sample_is_no_sample_of_the_window() {
    let mut run = evaluator("lowest(spot, 10s)");
    let samples = [(1, Some(50)), (2, None), (3, Some(60))];
    assert_eq!(walk(&mut run, &samples), [U, price(50), price(50)]);
}

#[test]
fn ago_reads_the_latest_sample_at_or_before_t_minus_w() {
    let mut run = evaluator("ago(spot, 10s)");
    let samples = [
        (100, Some(50)),
        (105, Some(60)),
        (109, Some(65)),
        (110, Some(70)),
        (115, Some(80)),
        (119, Some(85)),
        (130, Some(90)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(found, [U, U, U, price(50), price(60), price(65), price(85)]);
}

#[test]
fn ago_is_unknown_when_its_sample_is_unknown_and_never_reaches_further_back() {
    let mut run = evaluator("ago(spot, 10s)");
    let samples = [
        (100, Some(50)),
        (105, None),
        (115, Some(80)),
        (116, Some(81)),
        (126, Some(90)),
    ];
    assert_eq!(walk(&mut run, &samples), [U, U, U, U, price(81)]);
}

#[test]
fn a_window_of_a_price_is_a_price_and_takes_rupees_in_arithmetic() {
    for name in ["lowest", "highest", "ago"] {
        let text = format!("{name}(spot, 1m)");
        assert_eq!(compiled(&text).result_type(), ValueType::Price, "{name}");
    }
    let mut run = evaluator("spot - lowest(spot, 1m) >= 1.5");
    assert_eq!(run.step(&Tape::at(1).with_spot(1_000), 1), U);
    assert_eq!(
        run.step(&Tape::at(2).with_spot(1_149), 2),
        Value::Bool(false)
    );
    assert_eq!(
        run.step(&Tape::at(3).with_spot(1_150), 3),
        Value::Bool(true)
    );
}

#[test]
fn a_window_in_percent_is_plain_arithmetic() {
    let mut run = evaluator("(spot / lowest(spot, 30m) - 1) * 100 >= 5");
    assert_eq!(run.step(&Tape::at(1).with_spot(10_000), 1), U);
    assert_eq!(
        run.step(&Tape::at(2).with_spot(10_499), 2),
        Value::Bool(false)
    );
    assert_eq!(
        run.step(&Tape::at(3).with_spot(10_500), 3),
        Value::Bool(true)
    );
}

#[test]
fn a_window_on_bars_counts_on_the_bar_clock_and_carries_through_warm_up() {
    let text = r#"lowest(bar(spot, "5m").close, 10m)"#;
    assert_eq!(compiled(text).bar_feeds()[0].samples, 3);
    let mut run = evaluator(text);
    run.warm_up(0, &[bar(300, 40), bar(600, 30)]);
    let bars = vec![bar(900, 50), bar(1_200, 60), bar(1_500, 70)];
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(899), 899), price(40));
    assert_eq!(run.step(&at(900), 900), price(30));
    assert_eq!(run.step(&at(1_199), 1_199), price(30));
    assert_eq!(run.step(&at(1_200), 1_200), price(30));
    assert_eq!(run.step(&at(1_500), 1_500), price(50));
}

#[test]
fn a_window_starts_afresh_each_day_on_the_second_clock() {
    let mut run = evaluator("lowest(spot, 1h)");
    run.step(&Tape::at(1).with_spot(10), 1);
    assert_eq!(run.step(&Tape::at(2).with_spot(20), 2), price(10));
    run.start_day();
    assert_eq!(run.step(&Tape::at(3).with_spot(30), 3), U);
}

#[test]
fn a_window_needs_a_series_and_a_positive_duration() {
    for text in [
        "lowest(5, 1m)",
        "highest(spot, 5)",
        "ago(spot, 0s)",
        r#"lowest(bar(spot, "5m"), 1m)"#,
    ] {
        let errors = refused(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, E_INDICATOR_INPUT, "{text}");
    }
    let errors = refused("lowest(spot)");
    assert_eq!(errors[0].code, E_EXPR_TYPE);
}
