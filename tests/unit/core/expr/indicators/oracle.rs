use crate::expr::support::{Tape, evaluator};
use crate::expr::{Bar, Evaluator, PriceField, Source, Value};

const BARS: &str = include_str!("../../../../fixtures/indicators/bars.csv");
const TOLERANCE: f64 = 1e-9;

const SMA_5: &str = include_str!("../../../../fixtures/indicators/sma_5.csv");
const SMA_20: &str = include_str!("../../../../fixtures/indicators/sma_20.csv");
const EMA_5: &str = include_str!("../../../../fixtures/indicators/ema_5.csv");
const EMA_20: &str = include_str!("../../../../fixtures/indicators/ema_20.csv");
const WMA_5: &str = include_str!("../../../../fixtures/indicators/wma_5.csv");
const WMA_20: &str = include_str!("../../../../fixtures/indicators/wma_20.csv");
const RSI_5: &str = include_str!("../../../../fixtures/indicators/rsi_5.csv");
const RSI_14: &str = include_str!("../../../../fixtures/indicators/rsi_14.csv");
const ATR_5: &str = include_str!("../../../../fixtures/indicators/atr_5.csv");
const ATR_14: &str = include_str!("../../../../fixtures/indicators/atr_14.csv");
const ADX_5: &str = include_str!("../../../../fixtures/indicators/adx_5.csv");
const ADX_14: &str = include_str!("../../../../fixtures/indicators/adx_14.csv");
const MACD_FAST: &str = include_str!("../../../../fixtures/indicators/macd_3_6_2.csv");
const MACD: &str = include_str!("../../../../fixtures/indicators/macd_12_26_9.csv");
const BOLLINGER: &str = include_str!("../../../../fixtures/indicators/bollinger_20_2.0.csv");
const BOLLINGER_NARROW: &str = include_str!("../../../../fixtures/indicators/bollinger_5_1.5.csv");
const STOCH: &str = include_str!("../../../../fixtures/indicators/stoch_14_3_3.csv");
const STOCH_FAST: &str = include_str!("../../../../fixtures/indicators/stoch_5_3_2.csv");

fn rows(text: &str) -> Vec<Vec<f64>> {
    text.lines()
        .skip(1)
        .map(|line| {
            line.split(',')
                .map(|cell| cell.parse().unwrap())
                .collect::<Vec<f64>>()
        })
        .collect()
}

fn bars() -> Vec<Bar> {
    rows(BARS)
        .iter()
        .map(|row| Bar {
            end: row[0] as u64,
            open: row[1] as i64,
            high: row[2] as i64,
            low: row[3] as i64,
            close: row[4] as i64,
            volume: Some(row[5] as u64),
        })
        .collect()
}

fn assert_row(label: &str, index: usize, expected: f64, actual: &Value) {
    if expected.is_nan() {
        assert_eq!(*actual, Value::Unknown, "{label} at bar {index}");
        return;
    }
    let number = actual
        .number()
        .unwrap_or_else(|| panic!("{label} at bar {index}: {actual:?}, expected {expected}"));
    let allowed = TOLERANCE * expected.abs().max(1.0);
    assert!(
        (number - expected).abs() <= allowed,
        "{label} at bar {index}: {number}, expected {expected}"
    );
}

fn tracks_on_bars(text: &str, fixture: &str, column: usize) {
    let bars = bars();
    let expected = rows(fixture);
    assert_eq!(expected.len(), bars.len());
    let mut run = evaluator(text);
    let mut tape = Tape::at(0).with_feed(bars.clone());
    for (index, bar) in bars.iter().enumerate() {
        tape.second = bar.end;
        let actual = run.step(&tape, bar.end);
        assert_row(text, index, expected[index][column], &actual);
    }
}

fn tracks_on_seconds(text: &str, fixture: &str, column: usize) {
    let expected = rows(fixture);
    let mut run = evaluator(text);
    for (index, bar) in bars().iter().enumerate() {
        let mut tape = Tape::at(bar.end);
        tape.prices.push((Source::Spot, PriceField::Ltp, bar.close));
        let actual = run.step(&tape, bar.end);
        assert_row(text, index, expected[index][column], &actual);
    }
}

fn close(indicator: &str, period: usize) -> String {
    format!(r#"{indicator}(bar(spot,"5m").close, {period})"#)
}

#[test]
fn sma_is_ta_lib_on_bars_and_on_seconds() {
    tracks_on_bars(&close("sma", 5), SMA_5, 0);
    tracks_on_bars(&close("sma", 20), SMA_20, 0);
    tracks_on_seconds("sma(spot, 5)", SMA_5, 0);
    tracks_on_seconds("sma(spot, 20)", SMA_20, 0);
}

#[test]
fn ema_is_ta_lib_on_bars_and_on_seconds() {
    tracks_on_bars(&close("ema", 5), EMA_5, 0);
    tracks_on_bars(&close("ema", 20), EMA_20, 0);
    tracks_on_seconds("ema(spot, 5)", EMA_5, 0);
    tracks_on_seconds("ema(spot, 20)", EMA_20, 0);
}

#[test]
fn wma_is_ta_lib_on_bars_and_on_seconds() {
    tracks_on_bars(&close("wma", 5), WMA_5, 0);
    tracks_on_bars(&close("wma", 20), WMA_20, 0);
    tracks_on_seconds("wma(spot, 5)", WMA_5, 0);
    tracks_on_seconds("wma(spot, 20)", WMA_20, 0);
}

#[test]
fn rsi_is_ta_lib_on_bars_and_on_seconds() {
    tracks_on_bars(&close("rsi", 5), RSI_5, 0);
    tracks_on_bars(&close("rsi", 14), RSI_14, 0);
    tracks_on_seconds("rsi(spot, 14)", RSI_14, 0);
}

#[test]
fn bollinger_is_ta_lib_in_every_band() {
    for (column, field) in ["mid", "upper", "lower"].iter().enumerate() {
        let wide = format!(r#"bollinger(bar(spot,"5m").close, 20, 2).{field}"#);
        tracks_on_bars(&wide, BOLLINGER, column);
        let narrow = format!("bollinger(spot, 5, 1.5).{field}");
        tracks_on_seconds(&narrow, BOLLINGER_NARROW, column);
    }
}

#[test]
fn atr_is_ta_lib_shifted_to_the_first_bars_range() {
    tracks_on_bars(r#"atr(bar(spot,"5m"), 5)"#, ATR_5, 0);
    tracks_on_bars(r#"atr(bar(spot,"5m"), 14)"#, ATR_14, 0);
}

#[test]
fn stoch_is_ta_lib_and_both_lines_wait_for_the_last() {
    for (column, field) in ["k", "d"].iter().enumerate() {
        let slow = format!(r#"stoch(bar(spot,"5m"), 14, 3, 3).{field}"#);
        tracks_on_bars(&slow, STOCH, column);
        let fast = format!(r#"stoch(bar(spot,"5m"), 5, 3, 2).{field}"#);
        tracks_on_bars(&fast, STOCH_FAST, column);
    }
}

#[test]
fn macd_is_ta_libs_emas_as_the_definition_composes_them() {
    for (column, field) in ["line", "signal", "hist"].iter().enumerate() {
        let slow = format!(r#"macd(bar(spot,"5m").close, 12, 26, 9).{field}"#);
        tracks_on_bars(&slow, MACD, column);
        let fast = format!("macd(spot, 3, 6, 2).{field}");
        tracks_on_seconds(&fast, MACD_FAST, column);
    }
}

#[test]
fn adx_follows_the_definitions_seed_on_ta_libs_recurrence() {
    for (column, field) in ["plus_di", "minus_di", "adx"].iter().enumerate() {
        let slow = format!(r#"adx(bar(spot,"5m"), 14).{field}"#);
        tracks_on_bars(&slow, ADX_14, column);
        let fast = format!(r#"adx(bar(spot,"5m"), 5).{field}"#);
        tracks_on_bars(&fast, ADX_5, column);
    }
}

fn after_warm_up(mut run: Evaluator, fixture: &str, split: usize) {
    let bars = bars();
    let expected = rows(fixture);
    run.warm_up(0, &bars[..split]);
    run.start_day();
    let mut tape = Tape::at(0).with_feed(bars[split..].to_vec());
    for (index, bar) in bars.iter().enumerate().skip(split) {
        tape.second = bar.end;
        let actual = run.step(&tape, bar.end);
        assert_row("after warm-up", index, expected[index][0], &actual);
    }
}

#[test]
fn an_indicator_warmed_on_earlier_bars_carries_on_exactly() {
    after_warm_up(evaluator(&close("ema", 20)), EMA_20, 100);
    after_warm_up(evaluator(&close("rsi", 14)), RSI_14, 100);
    after_warm_up(evaluator(r#"atr(bar(spot,"5m"), 14)"#), ATR_14, 100);
    let adx = r#"adx(bar(spot,"5m"), 14).plus_di"#;
    after_warm_up(evaluator(adx), ADX_14, 100);
}

#[test]
fn a_warm_up_exactly_as_long_as_a_feed_asks_for_knows_the_first_second() {
    let program = crate::expr::support::compiled(&close("sma", 20));
    let wanted = program.bar_feeds()[0].samples;
    let mut run = program.evaluator();
    let bars = bars();
    run.warm_up(0, &bars[..wanted]);
    run.start_day();
    let tape = Tape::at(0).with_feed(Vec::new());
    assert_row(
        "first second",
        wanted - 1,
        rows(SMA_20)[wanted - 1][0],
        &run.step(&tape, 0),
    );
}
