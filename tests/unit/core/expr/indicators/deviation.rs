use crate::expr::support::{Tape, evaluator};
use crate::expr::{Bar, DataMode, Env, Underlying, Value, compile};

const CLOSES: [i64; 6] = [10_000, 10_100, 9_999, 10_250, 10_250, 10_000];

fn bars(closes: &[i64]) -> Vec<Bar> {
    closes
        .iter()
        .enumerate()
        .map(|(index, close)| Bar {
            end: 300 * (index as u64 + 1),
            open: *close,
            high: *close,
            low: *close,
            close: *close,
            volume: None,
        })
        .collect()
}

fn each_bar(text: &str, closes: &[i64]) -> Vec<Option<f64>> {
    let bars = bars(closes);
    let mut run = evaluator(text);
    let mut tape = Tape::at(0).with_feed(bars.clone());
    bars.iter()
        .map(|bar| {
            tape.second = bar.end;
            match run.step(&tape, bar.end) {
                Value::Number(number) => Some(number),
                _ => None,
            }
        })
        .collect()
}

fn near(found: &[Option<f64>], expected: &[Option<f64>]) {
    assert_eq!(found.len(), expected.len());
    for (found, expected) in found.iter().zip(expected) {
        match (found, expected) {
            (Some(found), Some(expected)) => {
                assert!(
                    (found - expected).abs() < 1e-12,
                    "{found} is not {expected}"
                )
            }
            (None, None) => {}
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn stdev_is_the_sample_deviation_known_from_its_nth_sample() {
    let found = each_bar(r#"stdev(bar(spot, "5m").close, 3)"#, &CLOSES);
    let of = |three: [f64; 3]| {
        let mean = three.iter().sum::<f64>() / 3.0;
        let squares: f64 = three.iter().map(|close| (close - mean).powi(2)).sum();
        Some((squares / 2.0).sqrt())
    };
    let expected = [
        None,
        None,
        of([10_000.0, 10_100.0, 9_999.0]),
        of([10_100.0, 9_999.0, 10_250.0]),
        of([9_999.0, 10_250.0, 10_250.0]),
        of([10_250.0, 10_250.0, 10_000.0]),
    ];
    near(&found, &expected);
}

#[test]
fn ln_is_the_natural_logarithm_and_unknown_at_zero_or_below() {
    let found = each_bar(r#"ln(bar(spot, "5m").close / 10000)"#, &CLOSES);
    let expected: Vec<Option<f64>> = CLOSES
        .iter()
        .map(|close| Some((*close as f64 / 10_000.0).ln()))
        .collect();
    near(&found, &expected);
    near(
        &each_bar(
            r#"ln(bar(spot, "5m").close - 100)"#,
            &[10_000, 10_001, 9_999],
        ),
        &[None, Some(1f64.ln()), None],
    );
}

#[test]
fn the_deviation_of_log_returns_is_a_volatility_known_from_the_sample_after_the_last_return() {
    let text = r#"stdev(ln(bar(spot, "5m").close / bar(spot, "5m").close[1]), 5)"#;
    let found = each_bar(text, &CLOSES);
    let returns: Vec<f64> = CLOSES
        .windows(2)
        .map(|pair| (pair[1] as f64 / pair[0] as f64).ln())
        .collect();
    let mean = returns.iter().sum::<f64>() / 5.0;
    let squares: f64 = returns.iter().map(|step| (step - mean).powi(2)).sum();
    let expected = Some((squares / 4.0).sqrt());
    near(&found, &[None, None, None, None, None, expected]);
}

fn problems(text: &str) -> Vec<(&'static str, String)> {
    let env = Env {
        parameters: Vec::new(),
        data_mode: Some(DataMode::PerSecond),
        candle_seconds: 0,
        underlying: Underlying::Index,
        leg_ids: Vec::new(),
    };
    compile(text, &env)
        .err()
        .into_iter()
        .flatten()
        .map(|error| (error.code, error.message))
        .collect()
}

#[test]
fn what_they_cannot_read_is_refused() {
    assert_eq!(
        problems("stdev(spot, 1) > 0"),
        [(
            "E_INDICATOR_INPUT",
            "a sample deviation needs 2 values".to_string()
        )]
    );
    assert_eq!(
        problems("ln(time) > 0"),
        [(
            "E_INDICATOR_INPUT",
            "ln reads a price or a number".to_string()
        )]
    );
    assert_eq!(problems("ln(spot) > 1 and stdev(spot, 20) > 1"), []);
}
