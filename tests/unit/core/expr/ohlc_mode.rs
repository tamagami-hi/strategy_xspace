use crate::expr::support::Tape;
use crate::expr::{DataMode, Env, ExprError, Param, ParamValue, Underlying, Value, compile};

const NO_QUOTE: &str = "an ohlc run's candles carry no quote";
const GREEK: &str = "an ohlc run works out no option IV or Greek but atm_iv";
const DAILY: &str = "iv_rank reads the archive's daily table, which an ohlc run does not open";
const NO_OI: &str = "an ohlc run opens no OI or volume";
const FIRST_PART: &str = "C1's first part reads an index's chain and spot alone";
const FRAME: &str = "an ohlc run steps every 15 s, so a duration is a whole number of 15 s frames";

const REFUSED: [(&str, &str); 18] = [
    (r#"option("atm", "CE").bid > 1"#, NO_QUOTE),
    (r#"option("atm", "CE").ask > 1"#, NO_QUOTE),
    (r#"option("atm", "CE").mid > 1"#, NO_QUOTE),
    (r#"option("atm", "CE").iv > 0.1"#, GREEK),
    (r#"option("atm", "PE").delta < 0"#, GREEK),
    (r#"iv(option("atm", "CE")) > 0.1"#, GREEK),
    (r#"delta(option("atm", "PE")) < 0"#, GREEK),
    ("iv_rank(20) > 50", DAILY),
    (r#"option("atm", "CE").oi > 1"#, NO_OI),
    (r#"option("atm", "CE").volume > 1"#, NO_OI),
    (r#"pcr("oi", "all", 0) > 1"#, NO_OI),
    (r#"oi_change(option("atm", "CE"), "day_open") > 0"#, NO_OI),
    (r#"future("current").ltp > 1"#, FIRST_PART),
    (r#"candles(spot, "1m").close > 1"#, FIRST_PART),
    ("ago(spot, 20s) < spot", FRAME),
    ("lowest(spot, 50s) < spot", FRAME),
    (r#"spike("atm_iv", 1m, 10, 50s).up > 2"#, FRAME),
    (r#"lowest(spot, param("w")) < spot"#, FRAME),
];

const PASSED: [&str; 11] = [
    r#"straddle_vwap("atm") > 1"#,
    r#"vwap(bar(option("strike:25000", "CE"), "1m")) > 1"#,
    r#"straddle("atm") > 1"#,
    r#"straddle("min") > 1"#,
    "atm_iv > 0.1",
    r#"highest(spike("atm_iv", 1m, 10, 5m).up, 15m) >= 2"#,
    "last_when(spot > 1, 1, 15s) > 0",
    "ago(spot, 15m) < spot",
    r#"ema(straddle("atm"), 356) > 1"#,
    r#"option("atm", "PE").ltp > 1 and option("atm", "CE") > 1"#,
    r#"lowest(spot, param("frame")) < spot"#,
];

fn env(data_mode: Option<DataMode>) -> Env {
    let duration = |name: &str, seconds| Param {
        name: name.to_string(),
        value: ParamValue::Duration(seconds),
    };
    Env {
        parameters: vec![
            duration("w", 20),
            duration("frame", 45),
            duration("brief", 10),
        ],
        data_mode,
        candle_seconds: 60,
        underlying: Underlying::Index,
        leg_ids: Vec::new(),
    }
}

fn errors(text: &str, data_mode: Option<DataMode>) -> Vec<ExprError> {
    compile(text, &env(data_mode)).err().unwrap_or_default()
}

#[test]
fn every_construct_candles_cannot_back_is_refused_in_an_ohlc_run_with_its_reason() {
    for (text, reason) in REFUSED {
        let found = errors(text, Some(DataMode::Ohlc));
        let reasons: Vec<(&str, &str)> = found
            .iter()
            .map(|error| (error.code, error.message.as_str()))
            .collect();
        assert_eq!(reasons, [("E_SERIES_FOR_MODE", reason)], "{text}");
    }
}

#[test]
fn the_same_constructs_compile_in_a_per_second_run_and_at_save() {
    for (text, _) in REFUSED {
        assert_eq!(errors(text, Some(DataMode::PerSecond)), [], "{text}");
        assert_eq!(errors(text, None), [], "{text}");
    }
}

#[test]
fn a_straddle_atm_iv_spike_and_whole_frame_durations_pass_in_an_ohlc_run() {
    for text in PASSED {
        assert_eq!(errors(text, Some(DataMode::Ohlc)), [], "{text}");
    }
}

#[test]
fn a_refused_construct_is_named_at_its_own_offset() {
    let found = errors(
        r#"spot > 1 and option("atm", "CE").bid > 1"#,
        Some(DataMode::Ohlc),
    );
    let offsets: Vec<usize> = found.iter().map(|error| error.offset).collect();
    assert_eq!(offsets, [13]);
}

fn at_closes(text: &str) -> Vec<bool> {
    let closes = [
        (60, 10.0),
        (120, 25.0),
        (180, 10.0),
        (240, 10.0),
        (300, 10.0),
    ];
    let mut run = compile(text, &env(Some(DataMode::Ohlc)))
        .unwrap()
        .evaluator();
    let mut read = Vec::new();
    for second in (60..=300).step_by(15) {
        let mut tape = Tape::at(second);
        let close = closes.iter().find(|(at, _)| *at == second);
        tape.vix = close.map(|(_, vix)| (None, *vix)).into_iter().collect();
        let value = run.step(&tape, second);
        if close.is_some() {
            read.push(value == Value::Bool(true));
        }
    }
    read
}

#[test]
fn a_15_s_window_at_a_close_reads_the_frame_before_it_so_a_close_only_value_reads_its_own_closes() {
    let now = at_closes("highest(vix, 2m) >= 20");
    assert_eq!(now, [false, false, true, true, false]);
    let held = at_closes("last_when(highest(vix, 2m) >= 20, 1, 15s) > 0");
    assert_eq!(held, now);
    let minute = at_closes("last_when(highest(vix, 2m) >= 20, 1, 1m) > 0");
    assert_eq!(minute, [false, false, true, true, true]);
}

const SPOTS: [i64; 4] = [2_499_000, 2_501_000, 2_502_000, 2_498_000];

const UNDER_A_FRAME: [(&str, &str); 6] = [
    ("ago(spot, 1s)", "ago(spot, 15s)"),
    (
        "last_when(spot > 25000, spot, 1s)",
        "last_when(spot > 25000, spot, 15s)",
    ),
    ("lowest(spot, 10s)", "lowest(spot, 15s)"),
    ("highest(spot, 14s)", "highest(spot, 15s)"),
    ("at_lowest(spot, spot, 5s)", "at_lowest(spot, spot, 15s)"),
    (
        r#"at_highest(spot, spot, param("brief"))"#,
        "at_highest(spot, spot, 15s)",
    ),
];

fn by_frame(text: &str) -> Result<Vec<Value>, Vec<ExprError>> {
    let mut run = compile(text, &env(Some(DataMode::Ohlc)))?.evaluator();
    let frames = SPOTS.iter().zip((60..).step_by(15));
    let read = frames.map(|(paise, second)| run.step(&Tape::at(second).with_spot(*paise), second));
    Ok(read.collect())
}

#[test]
fn a_window_under_15_s_in_an_ohlc_run_reads_the_previous_frame() {
    for (brief, frame) in UNDER_A_FRAME {
        assert_eq!(by_frame(brief), by_frame(frame), "{brief}");
    }
    let [first, second, third, _] = SPOTS.map(Value::Price);
    let previous = vec![Value::Unknown, first, second.clone(), third.clone()];
    assert_eq!(by_frame("ago(spot, 1s)"), Ok(previous));
    let held = vec![Value::Unknown, Value::Unknown, second, third];
    assert_eq!(by_frame("last_when(spot > 25000, spot, 1s)"), Ok(held));
}

#[test]
fn a_window_of_15_s_or_more_off_the_frames_and_a_brief_duration_elsewhere_are_still_refused() {
    let refused = [
        "ago(spot, 20s) < spot",
        "last_when(spot > 1, 1, 50s) > 0",
        "at_lowest(spot, spot, 16s) > 0",
        "highest(spot, 100s) > spot",
        "realised_vol(spot, 20, 5s) > 0",
        r#"spike("atm_iv", 1m, 10, 5s).up > 2"#,
        r#"spike("atm_iv", 10s, 10, 5m).up > 2"#,
    ];
    for text in refused {
        let found = errors(text, Some(DataMode::Ohlc));
        let reasons: Vec<(&str, &str)> = found
            .iter()
            .map(|error| (error.code, error.message.as_str()))
            .collect();
        assert_eq!(reasons, [("E_SERIES_FOR_MODE", FRAME)], "{text}");
    }
}

fn refused_at(text: &str, candle_seconds: u32) -> Vec<(&'static str, String)> {
    let env = Env {
        candle_seconds,
        ..env(Some(DataMode::Ohlc))
    };
    let found = compile(text, &env).err().unwrap_or_default();
    found
        .iter()
        .map(|error| (error.code, error.message.clone()))
        .collect()
}

#[test]
fn a_bar_compiles_on_candles_at_a_whole_number_of_the_runs_bars_and_is_refused_otherwise() {
    let whole = [
        (r#"bar(spot, "1m").close > 1"#, 60),
        (r#"bar(spot, "5m").close > 1"#, 60),
        (r#"bar(spot, "60m").close > 1"#, 60),
        (r#"bar(spot, "15m").close > 1"#, 300),
        (r#"vwap(bar(option("strike:25000", "CE"), "10m")) > 1"#, 300),
        (r#"bar(spot, "60m").close > 1"#, 3_600),
    ];
    for (text, seconds) in whole {
        assert_eq!(refused_at(text, seconds), [], "{text} at {seconds} s");
    }
    assert_eq!(
        refused_at(r#"bar(spot, "3m").close > 1"#, 300),
        [(
            "E_SERIES_FOR_MODE",
            "bar(…, \"3m\") is not a whole number of an ohlc run's 5m bars, from which it is built"
                .to_string()
        )]
    );
    assert_eq!(refused_at(r#"bar(spot, "1d").close > 1"#, 60), []);
    assert_eq!(refused_at(r#"bar(spot, "1d").close > 1"#, 300), []);
    assert_eq!(
        refused_at(r#"bar(straddle("atm"), "1d").close > 1"#, 60),
        [(
            "E_SERIES_FOR_MODE",
            "bar(…, \"1d\"): on candles a daily bar is an index's spot alone (SPEC-43)".to_string()
        )]
    );
    assert_eq!(refused_at(r#"bar(spot, "3m").close > 1"#, 0).len(), 0);
    assert_eq!(
        refused_at(r#"bar(option("strike:25000", "CE"), "5m").volume > 1"#, 60).len(),
        0
    );
}
