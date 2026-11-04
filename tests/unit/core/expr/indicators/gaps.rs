use crate::expr::support::{DAY_ONE, Tape, bar, evaluator};
use crate::expr::{Bar, Value};

const U: Value = Value::Unknown;

fn n(number: f64) -> Value {
    Value::Number(number)
}

fn each(text: &str, spots: &[Option<i64>]) -> Vec<Value> {
    let mut run = evaluator(text);
    spots
        .iter()
        .enumerate()
        .map(|(index, spot)| {
            let second = index as u64;
            let tape = spot.map_or(Tape::at(second), |paise| Tape::at(second).with_spot(paise));
            run.step(&tape, second)
        })
        .collect()
}

#[test]
fn a_window_is_unknown_until_a_gap_has_left_it() {
    let spots = [Some(10), Some(20), None, Some(30), Some(40)];
    assert_eq!(each("sma(spot, 2)", &spots), [U, n(15.0), U, U, n(35.0)]);
}

#[test]
fn a_weighted_average_weighs_the_newest_most() {
    let spots = [Some(10), Some(40)];
    assert_eq!(each("wma(spot, 2)", &spots), [U, n(30.0)]);
}

#[test]
fn an_ema_seeds_again_after_a_gap_instead_of_bridging_it() {
    let spots = [Some(10), Some(20), None, Some(30), Some(50), Some(80)];
    assert_eq!(
        each("ema(spot, 2)", &spots),
        [U, n(15.0), U, U, n(40.0), n(2.0 / 3.0 * 80.0 + 40.0 / 3.0)]
    );
}

#[test]
fn rsi_needs_its_changes_again_after_a_gap() {
    let spots = [Some(10), Some(20), None, Some(30), Some(50)];
    assert_eq!(each("rsi(spot, 1)", &spots), [U, n(100.0), U, U, n(100.0)]);
}

#[test]
fn rsi_is_fifty_on_a_flat_series_and_a_hundred_on_a_rising_one() {
    assert_eq!(each("rsi(spot, 2)", &[Some(5); 3]), [U, U, n(50.0)]);
    let rising = [Some(1), Some(2), Some(3)];
    assert_eq!(each("rsi(spot, 2)", &rising), [U, U, n(100.0)]);
}

#[test]
fn rsi_divides_gains_by_losses_after_seeding() {
    let spots = [Some(10), Some(14), Some(12)];
    let expected = 100.0 - 100.0 / (1.0 + 2.0 / 1.0);
    assert_eq!(each("rsi(spot, 2)", &spots), [U, U, n(expected)]);
}

#[test]
fn macd_line_is_known_before_its_signal() {
    let spots = [Some(10), Some(20), Some(30), Some(60)];
    let line = each("macd(spot, 1, 2, 2).line", &spots);
    assert_eq!(line[..3], [U, n(5.0), n(5.0)]);
    let last = line[3].number().unwrap();
    assert!((last - 35.0 / 3.0).abs() < 1e-9, "{last}");
    let signal = each("macd(spot, 1, 2, 2).signal", &spots);
    assert_eq!(signal[1], U);
    assert_eq!(signal[2], n(5.0));
}

#[test]
fn a_new_day_restarts_an_indicator_on_seconds() {
    let mut run = evaluator("sma(spot, 2)");
    run.step(&Tape::at(1).with_spot(10), 1);
    assert_eq!(run.step(&Tape::at(2).with_spot(20), 2), n(15.0));
    run.start_day();
    assert_eq!(run.step(&Tape::at(DAY_ONE).with_spot(30), DAY_ONE), U);
}

#[test]
fn an_indicator_on_bars_carries_across_a_new_day() {
    let mut run = evaluator(r#"sma(bar(spot,"5m").close, 2)"#);
    run.step(&Tape::at(300).with_feed(vec![bar(300, 10)]), 300);
    run.start_day();
    let today = Tape::at(DAY_ONE).with_feed(vec![bar(DAY_ONE, 30)]);
    assert_eq!(run.step(&today, DAY_ONE), n(20.0));
}

#[test]
fn an_indicator_holds_its_last_sample_between_bars() {
    let bars = vec![bar(300, 10), bar(600, 20)];
    let mut run = evaluator(r#"sma(bar(spot,"5m").close, 2)"#);
    let at = |second| Tape::at(second).with_feed(bars.clone());
    run.step(&at(300), 300);
    assert_eq!(run.step(&at(600), 600), n(15.0));
    assert_eq!(run.step(&at(899), 899), n(15.0));
}

#[test]
fn an_indicator_of_a_lagged_series_stacks_its_clocks() {
    let spots = [Some(10), Some(20), Some(30), Some(40)];
    assert_eq!(each("sma(spot[1], 2)", &spots), [U, U, n(15.0), n(25.0)]);
    assert_eq!(each("sma(spot, 2)[1]", &spots), [U, U, n(15.0), n(25.0)]);
}

#[test]
fn a_mixed_clock_input_samples_every_second() {
    let bars = vec![bar(1, 100)];
    let mut run = evaluator(r#"sma(spot - bar(spot,"5m").close, 2)"#);
    let at = |second, paise| Tape::at(second).with_spot(paise).with_feed(bars.clone());
    assert_eq!(run.step(&at(0, 110), 0), U);
    assert_eq!(run.step(&at(1, 110), 1), U);
    assert_eq!(run.step(&at(2, 120), 2), n(15.0));
}

fn full(end: u64, high: i64, low: i64, close: i64) -> Bar {
    Bar {
        end,
        open: close,
        high,
        low,
        close,
        volume: None,
    }
}

#[test]
fn stoch_is_unknown_when_its_range_is_zero() {
    let bars: Vec<Bar> = (1..=3).map(|index| full(index * 300, 50, 50, 50)).collect();
    let mut tape = Tape::at(0).with_feed(bars.clone());
    let mut run = evaluator(r#"stoch(bar(spot,"5m"), 2, 1, 1).k"#);
    for bar in &bars {
        tape.second = bar.end;
        assert_eq!(run.step(&tape, bar.end), U);
    }
}

#[test]
fn adx_directional_lines_are_unknown_on_a_series_with_no_range() {
    let bars: Vec<Bar> = (1..=4).map(|index| full(index * 300, 50, 50, 50)).collect();
    let mut tape = Tape::at(0).with_feed(bars.clone());
    let mut run = evaluator(r#"adx(bar(spot,"5m"), 2).plus_di"#);
    for bar in &bars {
        tape.second = bar.end;
        assert_eq!(run.step(&tape, bar.end), U);
    }
}

#[test]
fn realised_vol_skips_an_unknown_sample_and_takes_the_next_known_one() {
    let mut run = evaluator("realised_vol(spot, 2, 2s)");
    let mut step = |second: u64, paise: Option<i64>| {
        let mut tape = paise.map_or(Tape::at(second), |paise| Tape::at(second).with_spot(paise));
        tape.seconds_per_year = Some(4.0);
        run.step(&tape, second)
    };
    assert_eq!(step(0, Some(100)), U);
    assert_eq!(step(2, None), U);
    assert_eq!(step(3, Some(110)), U);
    assert_eq!(step(4, Some(500)), U);
    let spread = (1.1_f64.ln() - 1.1_f64.ln()).abs();
    assert_eq!(step(5, Some(121)), n(spread));
}

#[test]
fn realised_vol_leaves_a_return_of_a_non_positive_price_unknown() {
    let mut run = evaluator("realised_vol(spot - spot, 2, 1s)");
    for second in 0..4 {
        let mut tape = Tape::at(second).with_spot(100);
        tape.seconds_per_year = Some(4.0);
        assert_eq!(run.step(&tape, second), U);
    }
}
