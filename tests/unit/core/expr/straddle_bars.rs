use crate::expr::support::{Tape, bar, compiled, env, once, refused};
use crate::expr::{
    Anchor, Bar, DataMode, E_EXPR_TYPE, E_INDICATOR_INPUT, Source, StraddleRef, Strike, Value,
    ValueType, compile,
};

const REFERENCES: [(&str, StraddleRef); 5] = [
    ("atm", StraddleRef::At(Strike::Atm(0))),
    ("atm+2", StraddleRef::At(Strike::Atm(2))),
    ("atm-1", StraddleRef::At(Strike::Atm(-1))),
    ("strike:25000", StraddleRef::At(Strike::Exact(2_500_000))),
    ("min", StraddleRef::Cheapest),
];

fn bars_of(reference: &str, field: &str) -> String {
    format!(r#"bar(straddle("{reference}"), "1m").{field}"#)
}

#[test]
fn bars_of_a_straddle_take_every_reference_straddle_takes() {
    for (text, reference) in REFERENCES {
        let program = compiled(&bars_of(text, "close"));
        assert_eq!(program.result_type(), ValueType::Price, "{text}");
        assert_eq!(program.bar_feeds().len(), 1, "{text}");
        assert_eq!(program.bar_feeds()[0].source, Source::Straddle(reference));
        assert_eq!(program.sources(), [Source::Straddle(reference)], "{text}");
    }
}

#[test]
fn a_straddle_bar_reads_its_feed_and_its_volume_is_unknown() {
    let tape = Tape::at(60).with_feed(vec![bar(60, 14_700)]);
    assert_eq!(once(&bars_of("atm", "close"), &tape), Value::Price(14_700));
    let traded = Bar {
        volume: Some(4_000),
        ..bar(60, 14_700)
    };
    let volume = compiled(&format!("{} > 0", bars_of("atm", "volume")));
    assert_eq!(volume.extra_columns(), []);
    let tape = Tape::at(60).with_feed(vec![bar(60, 14_700)]);
    assert_eq!(volume.evaluator().step(&tape, 60), Value::Unknown);
    let tape = Tape::at(60).with_feed(vec![traded]);
    assert_eq!(volume.evaluator().step(&tape, 60), Value::Bool(true));
}

#[test]
fn what_a_straddle_has_no_own_series_for_is_refused_with_its_reason() {
    let two = "a straddle is two contracts: expected spot, future(…) or option(…)";
    for (text, code, message) in [
        (
            r#"vwap(bar(straddle("atm"), "1m")) > 0"#,
            E_INDICATOR_INPUT,
            "a straddle has no volume of its own: use straddle_vwap(…)",
        ),
        (
            r#"candles(straddle("atm"), "5m").close > 0"#,
            E_EXPR_TYPE,
            "a broker has no candles of a straddle: use bar(straddle(…), …)",
        ),
        (
            r#"pivot(straddle("atm"), "classic").p > 0"#,
            E_EXPR_TYPE,
            two,
        ),
        (
            r#"oi_change(straddle("atm"), "day_open") > 0"#,
            E_EXPR_TYPE,
            two,
        ),
        (r#"iv(straddle("atm")) > 0"#, E_EXPR_TYPE, two),
        (
            r#"bar(straddle("atm+x"), "1m").close > 0"#,
            E_EXPR_TYPE,
            r#"expected "atm", "atm+N", "atm-N", "strike:<rupees>" or "min""#,
        ),
        (
            r#"bar(straddle(), "1m").close > 0"#,
            E_EXPR_TYPE,
            "straddle takes 1 argument(s)",
        ),
    ] {
        let errors = refused(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, code, "{text}");
        assert_eq!(errors[0].message, message, "{text}");
    }
    let mut ohlc = env();
    ohlc.data_mode = Some(DataMode::Ohlc);
    let errors = compile(&format!("{} > 0", bars_of("atm", "close")), &ohlc)
        .err()
        .unwrap_or_default();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, E_EXPR_TYPE);
}

#[test]
fn a_straddle_bar_s_prices_go_on_the_chart_its_straddle_goes_on() {
    let anchor_of = |text: &str| compiled(text).comparisons()[0].left.anchor.clone();
    for field in ["open", "high", "low", "close"] {
        let text = format!("{} > 150", bars_of("atm", field));
        assert_eq!(anchor_of(&text), Some(Anchor::AtmStraddle), "{text}");
        let text = format!("{} > 150", bars_of("strike:25000", field));
        assert_eq!(
            anchor_of(&text),
            Some(Anchor::Straddle(2_500_000)),
            "{text}"
        );
    }
    for reference in ["atm+1", "min"] {
        let text = format!("{} > 150", bars_of(reference, "close"));
        assert_eq!(anchor_of(&text), None, "{text}");
    }
    assert_eq!(
        anchor_of(&format!("{} > 150", bars_of("atm", "volume"))),
        None
    );
    let low = format!("lowest({}, 30m) > 150", bars_of("atm", "close"));
    assert_eq!(anchor_of(&low), Some(Anchor::AtmStraddle));
}
