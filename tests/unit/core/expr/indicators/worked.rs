use crate::expr::support::{DAY_ONE, Tape, evaluator, once};
use crate::expr::{Bar, DayRange, PriceField, Source, Value};
use crate::view::vwap::Stamp;

const U: Value = Value::Unknown;

fn n(number: f64) -> Value {
    Value::Number(number)
}

fn hlc(end: u64, high: i64, low: i64, close: i64, volume: Option<u64>) -> Bar {
    Bar {
        end,
        open: close,
        high,
        low,
        close,
        volume,
    }
}

fn each_bar(text: &str, bars: &[Bar]) -> Vec<Value> {
    let mut run = evaluator(text);
    let mut tape = Tape::at(0).with_feed(bars.to_vec());
    bars.iter()
        .map(|bar| {
            tape.second = bar.end;
            run.step(&tape, bar.end)
        })
        .collect()
}

fn turning_bars() -> Vec<Bar> {
    [
        (110, 90, 100),
        (120, 100, 115),
        (125, 105, 120),
        (118, 96, 100),
        (104, 80, 84),
        (110, 82, 108),
        (130, 100, 125),
        (128, 112, 120),
        (110, 80, 90),
    ]
    .iter()
    .enumerate()
    .map(|(index, (high, low, close))| hlc(300 * (index as u64 + 1), *high, *low, *close, None))
    .collect()
}

fn stamped(end: u64, vwap: Option<f64>) -> Stamp {
    Stamp { end, vwap }
}

fn stamps() -> Vec<Stamp> {
    vec![
        stamped(60, None),
        stamped(120, Some(10_400.0)),
        stamped(300, Some(10_500.0)),
        stamped(360, Some(10_600.0)),
        stamped(600, Some(10_700.0)),
    ]
}

fn each_stamped_bar(text: &str, bars: &[Bar]) -> Vec<Value> {
    let mut run = evaluator(text);
    let mut tape = Tape::at(0).with_feed(bars.to_vec()).with_stamps(stamps());
    bars.iter()
        .map(|bar| {
            tape.second = bar.end;
            run.step(&tape, bar.end)
        })
        .collect()
}

#[test]
fn vwap_reads_the_stamp_of_the_last_minute_completed_by_each_bars_close() {
    let bars = [
        hlc(300, 30, 12, 21, Some(10)),
        hlc(600, 33, 15, 24, None),
        hlc(900, 36, 18, 30, Some(0)),
    ];
    assert_eq!(
        each_stamped_bar(r#"vwap(bar(spot,"5m"))"#, &bars),
        [n(10_500.0), n(10_700.0), n(10_700.0)]
    );
}

#[test]
fn vwap_is_unknown_until_a_minute_weighs() {
    let bars = [
        hlc(60, 30, 12, 21, Some(10)),
        hlc(120, 33, 15, 24, Some(20)),
    ];
    assert_eq!(
        each_stamped_bar(r#"vwap(bar(spot,"1m"))"#, &bars),
        [U, n(10_400.0)]
    );
}

#[test]
fn vwap_restarts_with_the_session_and_ignores_warm_up() {
    let mut run = evaluator(r#"vwap(bar(spot,"5m"))"#);
    run.warm_up(0, &[hlc(10, 300, 300, 300, Some(99))]);
    run.start_day();
    let first = Tape::at(300).with_feed(vec![hlc(300, 30, 12, 21, None)]);
    assert_eq!(run.step(&first, 300), U);
    run.start_day();
    let today = vec![hlc(DAY_ONE, 33, 15, 24, Some(20))];
    let stamp = vec![stamped(DAY_ONE, Some(24.0))];
    let second = Tape::at(DAY_ONE).with_feed(today).with_stamps(stamp);
    assert_eq!(run.step(&second, DAY_ONE), n(24.0));
}

#[test]
fn vwap_ignores_warm_up_bars_fed_after_the_day_has_started() {
    let mut run = evaluator(r#"vwap(bar(spot,"5m"))"#);
    run.start_day();
    run.warm_up(0, &[hlc(10, 300, 300, 300, Some(99))]);
    let tape = Tape::at(300)
        .with_feed(vec![hlc(300, 30, 12, 21, Some(10))])
        .with_stamps(stamps());
    assert_eq!(run.step(&tape, 300), n(10_500.0));
}

#[test]
fn donchian_is_the_extremes_of_the_last_bars() {
    let bars = [
        hlc(300, 10, 5, 7, None),
        hlc(600, 30, 8, 9, None),
        hlc(900, 20, 7, 8, None),
    ];
    let of = |field: &str| each_bar(&format!(r#"donchian(bar(spot,"5m"), 2).{field}"#), &bars);
    assert_eq!(of("upper"), [U, n(30.0), n(30.0)]);
    assert_eq!(of("lower"), [U, n(5.0), n(7.0)]);
    assert_eq!(of("mid"), [U, n(17.5), n(18.5)]);
}

#[test]
fn supertrend_line_follows_the_worked_bands() {
    let line = each_bar(r#"supertrend(bar(spot,"5m"), 2, 1).line"#, &turning_bars());
    assert_eq!(
        line,
        [
            U,
            U,
            n(95.0),
            n(95.0),
            n(115.0),
            n(115.0),
            n(87.25),
            n(98.125),
            n(125.9375)
        ]
    );
}

#[test]
fn supertrend_direction_turns_on_the_previous_final_bands() {
    let direction = each_bar(
        r#"supertrend(bar(spot,"5m"), 2, 1).direction"#,
        &turning_bars(),
    );
    assert_eq!(
        direction,
        [
            U,
            U,
            n(1.0),
            n(1.0),
            n(-1.0),
            n(-1.0),
            n(1.0),
            n(1.0),
            n(-1.0)
        ]
    );
}

#[test]
fn supertrends_first_known_bar_starts_down_at_or_below_its_middle() {
    let bars = [
        hlc(300, 110, 90, 100, None),
        hlc(600, 110, 90, 100, None),
        hlc(900, 110, 90, 100, None),
    ];
    let direction = each_bar(r#"supertrend(bar(spot,"5m"), 2, 1).direction"#, &bars);
    assert_eq!(direction, [U, U, n(-1.0)]);
}

fn pivot_of(kind: &str, level: &str) -> Value {
    let mut tape = Tape::at(1);
    tape.previous_days.push((
        Source::Spot,
        DayRange {
            high: 300,
            low: 150,
            close: 210,
        },
    ));
    once(&format!(r#"pivot(spot,"{kind}").{level}"#), &tape)
}

fn near(value: Value, expected: f64) {
    let number = value.number().unwrap();
    assert!((number - expected).abs() < 1e-9, "{number} vs {expected}");
}

#[test]
fn classic_pivots_work_from_the_previous_day() {
    let expected = [
        ("p", 220.0),
        ("r1", 290.0),
        ("s1", 140.0),
        ("r2", 370.0),
        ("s2", 70.0),
        ("r3", 440.0),
        ("s3", -10.0),
    ];
    for (level, value) in expected {
        near(pivot_of("classic", level), value);
    }
}

#[test]
fn camarilla_pivots_step_from_the_close() {
    let expected = [
        ("p", 220.0),
        ("r1", 223.75),
        ("s1", 196.25),
        ("r2", 237.5),
        ("s2", 182.5),
        ("r3", 251.25),
        ("s3", 168.75),
    ];
    for (level, value) in expected {
        near(pivot_of("camarilla", level), value);
    }
}

#[test]
fn fibonacci_pivots_step_from_the_pivot() {
    let expected = [
        ("p", 220.0),
        ("r1", 277.3),
        ("s1", 162.7),
        ("r2", 312.7),
        ("s2", 127.3),
        ("r3", 370.0),
        ("s3", 70.0),
    ];
    for (level, value) in expected {
        near(pivot_of("fibonacci", level), value);
    }
}

#[test]
fn a_pivot_is_unknown_without_a_previous_day() {
    assert_eq!(once(r#"pivot(spot,"classic").p"#, &Tape::at(1)), U);
}

fn timed(time: u32, paise: Option<i64>) -> Tape {
    let mut tape = Tape::at(u64::from(time));
    tape.time = time;
    if let Some(paise) = paise {
        tape.prices.push((Source::Spot, PriceField::Ltp, paise));
    }
    tape
}

#[test]
fn opening_range_is_unknown_until_its_end_and_excludes_it() {
    let text = "opening_range(spot, 09:15:01, 09:15:04).high";
    let mut run = evaluator(text);
    let at = |run: &mut crate::expr::Evaluator, time, paise| {
        let tape = timed(time, paise);
        run.step(&tape, tape.second)
    };
    assert_eq!(at(&mut run, 33_300, Some(900)), U);
    assert_eq!(at(&mut run, 33_301, Some(100)), U);
    assert_eq!(at(&mut run, 33_302, Some(120)), U);
    assert_eq!(at(&mut run, 33_303, None), U);
    assert_eq!(at(&mut run, 33_304, Some(500)), n(120.0));
    assert_eq!(at(&mut run, 33_305, Some(600)), n(120.0));
}

#[test]
fn opening_range_low_starts_again_each_day() {
    let text = "opening_range(spot, 09:15:00, 09:15:02).low";
    let mut run = evaluator(text);
    for (time, paise) in [(33_300, 150), (33_301, 100)] {
        let tape = timed(time, Some(paise));
        run.step(&tape, tape.second);
    }
    let close = timed(33_302, Some(90));
    assert_eq!(run.step(&close, close.second), n(100.0));
    run.start_day();
    let late = timed(33_302, Some(70));
    assert_eq!(run.step(&late, late.second), U);
}

#[test]
fn realised_vol_annualises_a_sample_deviation_of_spaced_log_returns() {
    let mut run = evaluator("realised_vol(spot, 2, 1m)");
    let mut step = |second, paise| {
        let mut tape = Tape::at(second).with_spot(paise);
        tape.seconds_per_year = Some(5_670_000.0);
        run.step(&tape, second)
    };
    assert_eq!(step(0, 100), U);
    assert_eq!(step(30, 500), U);
    assert_eq!(step(60, 110), U);
    assert_eq!(step(90, 700), U);
    let deviation = (1.1_f64.ln() - (99.0_f64 / 110.0).ln()).abs() / 2.0_f64.sqrt();
    let expected = deviation * (5_670_000.0_f64 / 60.0).sqrt();
    near(step(120, 99), expected);
    near(step(121, 800), expected);
}

#[test]
fn realised_vol_is_unknown_without_the_year_of_session_seconds() {
    let mut run = evaluator("realised_vol(spot, 2, 1s)");
    for (second, paise) in [(0, 100), (1, 110), (2, 99)] {
        let tape = Tape::at(second).with_spot(paise);
        assert_eq!(run.step(&tape, second), U);
    }
}
