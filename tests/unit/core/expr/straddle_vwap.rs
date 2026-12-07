use crate::expr::support::{Tape, compiled, env, once, refused};
use crate::expr::{
    DataMode, E_EXPR_TYPE, E_SERIES_FOR_MODE, ExtraColumn, OptionRef, Side, Source, StraddleRef,
    Strike, Value, ValueType, compile,
};

const STRIKE: i64 = 2_500_000;

fn tape() -> Tape {
    let mut tape = Tape::at(1);
    tape.straddle_vwaps = vec![
        (Strike::Atm(0), 20_411.0),
        (Strike::Exact(STRIKE), 20_455.0),
    ];
    tape.straddles = vec![(StraddleRef::At(Strike::Atm(0)), 21_000)];
    tape
}

#[test]
fn straddle_vwap_reads_the_atm_strike_now_or_one_strike() {
    assert_eq!(
        once(r#"straddle_vwap("atm")"#, &tape()),
        Value::Number(20_411.0)
    );
    assert_eq!(
        once(r#"straddle_vwap("strike:25000")"#, &tape()),
        Value::Number(20_455.0)
    );
    assert_eq!(
        once(r#"straddle_vwap("strike:25050")"#, &tape()),
        Value::Unknown
    );
    assert_eq!(
        once(r#"straddle_vwap("atm")"#, &Tape::at(1)),
        Value::Unknown
    );
}

#[test]
fn straddle_vwap_is_a_number_of_paise_a_straddle_compares_with() {
    let program = compiled(r#"straddle_vwap("atm")"#);
    assert_eq!(program.result_type(), ValueType::Number);
    let above = r#"straddle("atm") > straddle_vwap("atm")"#;
    assert_eq!(once(above, &tape()), Value::Bool(true));
    let well_above = r#"straddle("atm") > 1.03 * straddle_vwap("atm")"#;
    assert_eq!(once(well_above, &tape()), Value::Bool(false));
}

#[test]
fn straddle_vwap_reads_the_volume_of_both_options_at_its_strike() {
    let program = compiled(r#"straddle_vwap("strike:25000") > 0"#);
    assert_eq!(program.extra_columns(), [ExtraColumn::Volume]);
    let both = [Side::Call, Side::Put].map(|side| {
        Source::Option(OptionRef {
            strike: Strike::Exact(STRIKE),
            side,
        })
    });
    assert_eq!(program.named_sources(), both);
}

#[test]
fn straddle_vwap_takes_only_the_atm_or_an_exact_strike() {
    let reference = r#"expected "atm" or "strike:<rupees>""#;
    for (text, message) in [
        (r#"straddle_vwap("atm+1")"#, reference),
        (r#"straddle_vwap("min")"#, reference),
        (r#"straddle_vwap("strike:0")"#, reference),
        ("straddle_vwap(5)", "expected a string"),
        ("straddle_vwap()", "straddle_vwap takes 1 argument(s)"),
    ] {
        let errors = refused(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, E_EXPR_TYPE, "{text}");
        assert_eq!(errors[0].message, message, "{text}");
    }
    let mut ohlc = env();
    ohlc.data_mode = Some(DataMode::Ohlc);
    let errors = compile(r#"straddle_vwap("atm") > 0"#, &ohlc)
        .err()
        .unwrap_or_default();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, E_SERIES_FOR_MODE);
}
