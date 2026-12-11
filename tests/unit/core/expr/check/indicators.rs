use crate::expr::support::{DAY_ONE, Tape, compiled, env, refused};
use crate::expr::{
    DataMode, E_EXPR_TYPE, E_INDICATOR_INPUT, E_SERIES_FOR_MODE, Env, ExprError, ExtraColumn,
    SeriesUse, Source, StraddleRef, Strike, Timeframe, Underlying, Value, ValueType, compile,
};

const BARS: &str = r#"bar(spot,"5m")"#;
const CLOSE: &str = r#"bar(spot,"5m").close"#;

fn refused_as(code: &str, text: &str, offset: usize) {
    let errors = refused(text);
    assert_eq!(errors.len(), 1, "{text}: {errors:?}");
    assert_eq!(errors[0].code, code, "{text}: {errors:?}");
    assert_eq!(errors[0].offset, offset, "{text}: {errors:?}");
}

fn samples(text: &str) -> usize {
    compiled(text).bar_feeds()[0].samples
}

#[test]
fn a_length_must_be_a_positive_whole_constant() {
    refused_as(E_INDICATOR_INPUT, "sma(spot, 0)", 10);
    refused_as(E_INDICATOR_INPUT, "sma(spot, -5)", 10);
    refused_as(E_INDICATOR_INPUT, "sma(spot, 2.5)", 10);
    refused_as(E_INDICATOR_INPUT, "sma(spot, dte)", 10);
    refused_as(E_INDICATOR_INPUT, "sma(spot, 1 + 2)", 10);
    refused_as(E_INDICATOR_INPUT, r#"sma(spot, param("pct"))"#, 10);
    refused_as(E_INDICATOR_INPUT, "sma(spot, 1000001)", 10);
    assert!(refused(r#"sma(spot, param("fast")) > 1"#).is_empty());
}

#[test]
fn an_average_reads_a_series_of_prices_or_numbers() {
    refused_as(E_INDICATOR_INPUT, "sma(5, 3)", 4);
    refused_as(E_INDICATOR_INPUT, "ema(time, 3)", 4);
    refused_as(E_INDICATOR_INPUT, "wma(spot > 1, 3)", 4);
    refused_as(E_INDICATOR_INPUT, r#"rsi(bar(spot,"5m"), 3)"#, 4);
    assert!(refused(r#"sma(option("atm","CE"), 3) > 1"#).is_empty());
    assert!(refused("sma(spot + vix, 3) > 1").is_empty());
}

#[test]
fn a_bar_indicator_refuses_anything_but_a_whole_bar_series() {
    refused_as(E_INDICATOR_INPUT, "atr(spot, 14)", 4);
    refused_as(E_INDICATOR_INPUT, &format!("atr({CLOSE}, 14)"), 4);
    refused_as(E_INDICATOR_INPUT, &format!("atr({BARS}[1], 14)"), 4);
    refused_as(E_INDICATOR_INPUT, "stoch(spot, 5, 3, 3).k", 6);
    refused_as(E_INDICATOR_INPUT, "adx(spot, 5).adx", 4);
    refused_as(E_INDICATOR_INPUT, "supertrend(spot, 5, 3).line", 11);
    refused_as(E_INDICATOR_INPUT, "donchian(spot, 5).upper", 9);
    refused_as(E_INDICATOR_INPUT, "vwap(spot)", 5);
}

#[test]
fn vwap_refuses_an_index_spot_and_no_other_series() {
    let mut index = env();
    index.underlying = Underlying::Index;
    let errors = compile(&format!("vwap({BARS})"), &index).unwrap_err();
    assert_eq!(errors[0].code, E_INDICATOR_INPUT);
    assert_eq!(errors[0].offset, 5);
    assert!(compile(r#"vwap(bar(future("current"),"5m"))"#, &index).is_ok());
    assert!(compile(&format!("vwap({BARS})"), &env()).is_ok());
}

#[test]
fn multiples_and_widths_are_positive_constants() {
    refused_as(E_INDICATOR_INPUT, "bollinger(spot, 20, 0).mid", 20);
    refused_as(E_INDICATOR_INPUT, "bollinger(spot, 20, dte).mid", 20);
    refused_as(
        E_INDICATOR_INPUT,
        &format!("supertrend({BARS}, 10, -3).line"),
        31,
    );
}

#[test]
fn macd_needs_its_fast_length_below_its_slow() {
    refused_as(E_INDICATOR_INPUT, "macd(spot, 26, 12, 9).line", 11);
    refused_as(E_INDICATOR_INPUT, "macd(spot, 12, 12, 9).line", 11);
}

#[test]
fn realised_vol_needs_two_returns_and_a_spacing() {
    refused_as(E_INDICATOR_INPUT, "realised_vol(spot, 1, 5m)", 19);
    refused_as(E_INDICATOR_INPUT, "realised_vol(spot, 20, 0s)", 23);
    refused_as(E_INDICATOR_INPUT, "realised_vol(spot, 20, 5)", 23);
}

#[test]
fn opening_range_reads_seconds_over_a_forward_window() {
    refused_as(
        E_INDICATOR_INPUT,
        "opening_range(spot, 09:30:00, 09:15:00).high",
        20,
    );
    refused_as(
        E_INDICATOR_INPUT,
        &format!("opening_range({CLOSE}, 09:15:00, 09:30:00).high"),
        14,
    );
    refused_as(E_EXPR_TYPE, "opening_range(spot, 5, 09:30:00).high", 20);
}

#[test]
fn the_contract_readers_name_their_contracts() {
    refused_as(E_INDICATOR_INPUT, "iv(spot)", 3);
    refused_as(E_INDICATOR_INPUT, r#"delta(future("current"))"#, 6);
    refused_as(E_INDICATOR_INPUT, r#"oi_change(spot, "day_open")"#, 10);
    refused_as(E_EXPR_TYPE, r#"oi_change(future("far"), "later")"#, 25);
    refused_as(E_EXPR_TYPE, r#"oi_change(future("far"), 5)"#, 25);
    refused_as(E_EXPR_TYPE, r#"oi_change(future("far"), 0s)"#, 25);
    refused_as(E_INDICATOR_INPUT, "iv_rank(0)", 8);
}

#[test]
fn pcr_checks_its_lists() {
    refused_as(E_EXPR_TYPE, r#"pcr("ltp","all",0)"#, 4);
    refused_as(E_EXPR_TYPE, r#"pcr("oi","some",1)"#, 9);
    refused_as(E_INDICATOR_INPUT, r#"pcr("oi","atm_n",0)"#, 17);
    refused_as(E_INDICATOR_INPUT, r#"pcr("oi","all",dte)"#, 15);
    assert!(refused(r#"pcr("oi","all",0) > 1"#).is_empty());
}

#[test]
fn pivot_checks_its_series_and_its_kind() {
    refused_as(E_EXPR_TYPE, r#"pivot(spot + 1,"classic").p"#, 6);
    refused_as(E_EXPR_TYPE, r#"pivot(spot,"weird").p"#, 11);
    refused_as(E_EXPR_TYPE, r#"pivot(spot,"classic").r4"#, 0);
}

#[test]
fn arguments_are_counted() {
    refused_as(E_EXPR_TYPE, "sma(spot)", 0);
    refused_as(E_EXPR_TYPE, "vwap()", 0);
    refused_as(E_EXPR_TYPE, "macd(spot, 12, 26)", 0);
    refused_as(E_EXPR_TYPE, "pcr(1)", 0);
    refused_as(E_EXPR_TYPE, "iv_rank()", 0);
}

#[test]
fn a_composite_needs_a_listed_field() {
    refused_as(E_EXPR_TYPE, "macd(spot, 12, 26, 9) > 1", 0);
    refused_as(E_EXPR_TYPE, "macd(spot, 12, 26, 9).nothing", 0);
    refused_as(E_EXPR_TYPE, "bollinger(spot, 20, 2).line", 0);
    refused_as(E_EXPR_TYPE, &format!("supertrend({BARS}, 10, 3).upper"), 0);
    refused_as(E_EXPR_TYPE, &format!("adx({BARS}, 14).di"), 0);
    refused_as(E_EXPR_TYPE, &format!("stoch({BARS}, 14, 3, 3).j"), 0);
    refused_as(E_EXPR_TYPE, &format!("donchian({BARS}, 20).high"), 0);
    refused_as(
        E_EXPR_TYPE,
        "opening_range(spot, 09:15:00, 09:30:00).close",
        0,
    );
}

#[test]
fn every_indicator_is_a_number() {
    assert_eq!(compiled("ema(spot, 5)").result_type(), ValueType::Number);
    assert_eq!(
        compiled(&format!("donchian({BARS}, 5).upper")).result_type(),
        ValueType::Number
    );
    assert_eq!(
        compiled("opening_range(spot, 09:15:00, 09:30:00).high").result_type(),
        ValueType::Number
    );
}

#[test]
fn the_specs_examples_compile() {
    let stop = r#"param("fast") * atr(bar(future("current"), "5m"), 14)"#;
    assert_eq!(compiled(stop).result_type(), ValueType::Number);
    let entry = r#"ema(bar(future("current"), "5m").close, param("fast"))
        crosses_above ema(bar(future("current"), "5m").close, 8)"#;
    assert_eq!(compiled(entry).result_type(), ValueType::Bool);
}

#[test]
fn a_feed_asks_for_what_each_indicator_needs_to_be_known() {
    let cases = [
        (format!("sma({CLOSE}, 20)"), 20),
        (format!("ema({CLOSE}, 20)"), 20),
        (format!("wma({CLOSE}, 20)"), 20),
        (format!("rsi({CLOSE}, 14)"), 15),
        (format!("macd({CLOSE}, 12, 26, 9).line"), 26),
        (format!("macd({CLOSE}, 12, 26, 9).signal"), 34),
        (format!("macd({CLOSE}, 12, 26, 9).hist"), 34),
        (format!("bollinger({CLOSE}, 20, 2).mid"), 20),
        (format!("atr({BARS}, 14)"), 14),
        (format!("supertrend({BARS}, 10, 3).line"), 11),
        (format!("adx({BARS}, 14).plus_di"), 15),
        (format!("adx({BARS}, 14).adx"), 28),
        (format!("stoch({BARS}, 14, 3, 3).k"), 18),
        (format!("donchian({BARS}, 20).upper"), 20),
        (format!("vwap({BARS})"), 1),
    ];
    for (text, expected) in cases {
        assert_eq!(samples(&text), expected, "{text}");
    }
}

#[test]
fn a_nested_lookback_adds_up_on_its_own_clock() {
    assert_eq!(samples(&format!("sma(ema({CLOSE}, 5), 3)")), 7);
    assert_eq!(samples(&format!("sma({CLOSE}, 5)[2]")), 7);
    assert_eq!(samples(&format!("macd({CLOSE}, 3, 6, 2)[1].hist")), 8);
    assert_eq!(samples(&format!("realised_vol({CLOSE}, 20, 10m)")), 41);
    assert_eq!(samples(&format!("realised_vol({CLOSE}, 20, 5m)")), 21);
    let daily = r#"realised_vol(bar(spot,"1d").close, 20, 1h)"#;
    assert_eq!(samples(daily), 21);
}

#[test]
fn the_longest_lookback_on_a_feed_wins() {
    let text = format!("sma({CLOSE}, 5) > sma({CLOSE}, 20)");
    assert_eq!(samples(&text), 20);
}

#[test]
fn an_indicator_over_bars_uses_no_seconds() {
    assert_eq!(
        compiled(&format!("atr({BARS}, 14) > 1")).series_uses(),
        [SeriesUse::DerivedBars(Timeframe::Minutes(5))]
    );
}

#[test]
fn the_extra_columns_follow_what_each_reader_needs() {
    assert_eq!(
        compiled(&format!("vwap({BARS})")).extra_columns(),
        [ExtraColumn::Volume]
    );
    assert_eq!(
        compiled(r#"oi_change(future("far"), 5m)"#).extra_columns(),
        [ExtraColumn::Oi]
    );
    assert_eq!(
        compiled(r#"pcr("volume","atm_n",2)"#).extra_columns(),
        [ExtraColumn::Volume]
    );
    assert_eq!(
        compiled(r#"pcr("oi","all",0)"#).extra_columns(),
        [ExtraColumn::Oi]
    );
}

#[test]
fn a_pivot_names_the_series_whose_previous_day_it_reads() {
    let program = compiled(r#"pivot(spot,"classic").p > pivot(spot,"fibonacci").r1"#);
    assert_eq!(program.previous_days(), [Source::Spot]);
    assert!(compiled("spot > 1").previous_days().is_empty());
}

const ATM: StraddleRef = StraddleRef::At(Strike::Atm(0));
const EMA_89M: &str = r#"ema(straddle("atm"), 89m)"#;

fn run_in(data_mode: DataMode) -> Env {
    Env {
        data_mode: Some(data_mode),
        underlying: Underlying::Index,
        ..env()
    }
}

fn first_known(text: &str, data_mode: DataMode) -> Result<Option<u64>, Vec<ExprError>> {
    let every = if data_mode == DataMode::Ohlc { 15 } else { 1 };
    let mut run = compile(text, &run_in(data_mode))?.evaluator();
    Ok((1..=6_000).find(|sample| {
        let second = DAY_ONE + every * sample;
        let mut tape = Tape::at(second);
        tape.straddles = vec![(ATM, 20_000 + 5 * (sample % 7) as i64)];
        run.step(&tape, second) != Value::Unknown
    }))
}

#[test]
fn a_length_written_as_a_duration_counts_the_runs_own_samples() {
    assert_eq!(first_known(EMA_89M, DataMode::PerSecond), Ok(Some(5_340)));
    assert_eq!(first_known(EMA_89M, DataMode::Ohlc), Ok(Some(356)));
    let plain = r#"ema(straddle("atm"), 89)"#;
    assert_eq!(first_known(plain, DataMode::PerSecond), Ok(Some(89)));
    assert_eq!(first_known(plain, DataMode::Ohlc), Ok(Some(89)));
    let in_frames = [
        (r#"sma(straddle("atm"), 1m)"#, 4),
        (r#"wma(straddle("atm"), 1m)"#, 4),
        (r#"rsi(straddle("atm"), 1m)"#, 5),
        (r#"bollinger(straddle("atm"), 1m, 2).mid"#, 4),
        (r#"macd(straddle("atm"), 1m, 2m, 30s).signal"#, 9),
        (r#"ema(straddle("atm"), param("wait"))"#, 20),
    ];
    for (text, frames) in in_frames {
        assert_eq!(
            first_known(text, DataMode::Ohlc),
            Ok(Some(frames)),
            "{text}"
        );
    }
}

#[test]
fn a_duration_that_is_not_whole_samples_is_refused_naming_the_length_and_the_sample() {
    let text = r#"ema(straddle("atm"), 20s) > 1"#;
    let errors = compile(text, &run_in(DataMode::Ohlc)).unwrap_err();
    let found: Vec<(&str, &str, usize)> = errors
        .iter()
        .map(|error| (error.code, error.message.as_str(), error.offset))
        .collect();
    let message = "a length of 20 s is not a whole number of an ohlc run's 15 s frames";
    assert_eq!(found, [(E_SERIES_FOR_MODE, message, 21)]);
    assert!(compile(text, &run_in(DataMode::PerSecond)).is_ok());
}

#[test]
fn a_duration_length_on_bars_or_out_of_range_is_refused() {
    refused_as(E_INDICATOR_INPUT, &format!("sma({CLOSE}, 15m)"), 26);
    refused_as(E_INDICATOR_INPUT, "ema(spot, 0s)", 10);
    refused_as(E_INDICATOR_INPUT, "ema(spot, 300h)", 10);
}
