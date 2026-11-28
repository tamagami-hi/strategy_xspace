use crate::expr::support::{Tape, compiled, env, once, refused};
use crate::expr::{
    DataMode, E_EXPR_TYPE, Greek, OptionRef, Side, Source, StraddleRef, Strike, Value, ValueType,
    compile,
};

const U: Value = Value::Unknown;

fn straddles(rows: &[(StraddleRef, i64)]) -> Tape {
    let mut tape = Tape::at(1);
    tape.straddles = rows.to_vec();
    tape
}

fn at(strike: Strike) -> StraddleRef {
    StraddleRef::At(strike)
}

#[test]
fn straddle_reads_each_reference_as_option_counts_it() {
    let tape = straddles(&[
        (at(Strike::Atm(0)), 20_000),
        (at(Strike::Atm(2)), 19_000),
        (at(Strike::Atm(-1)), 21_000),
        (at(Strike::Exact(2_500_000)), 22_000),
        (StraddleRef::Cheapest, 18_000),
    ]);
    let read = |reference: &str| once(&format!(r#"straddle("{reference}")"#), &tape);
    assert_eq!(read("atm"), Value::Price(20_000));
    assert_eq!(read("atm+2"), Value::Price(19_000));
    assert_eq!(read("atm-1"), Value::Price(21_000));
    assert_eq!(read("strike:25000"), Value::Price(22_000));
    assert_eq!(read("min"), Value::Price(18_000));
    assert_eq!(read("atm+1"), U);
}

#[test]
fn a_straddle_is_a_price_series_in_rupees() {
    let program = compiled(r#"straddle("min")"#);
    assert_eq!(program.result_type(), ValueType::Price);
    let tape = straddles(&[(StraddleRef::Cheapest, 18_050)]);
    assert_eq!(
        once(r#"straddle("min") > 180.49"#, &tape),
        Value::Bool(true)
    );
    assert_eq!(
        once(r#"straddle("min") > 180.5"#, &tape),
        Value::Bool(false)
    );
    assert_eq!(once(r#"straddle("min") > 180.5"#, &Tape::at(1)), U);
}

#[test]
fn a_straddle_names_its_options_as_option_does() {
    let calls_and_puts =
        |strike| [Side::Call, Side::Put].map(|side| Source::Option(OptionRef { strike, side }));
    let atm = compiled(r#"straddle("atm+1") > 0"#);
    assert_eq!(atm.named_sources(), calls_and_puts(Strike::Atm(1)));
    assert_eq!(atm.sources(), []);
    let cheapest = compiled(r#"straddle("min") > 0"#);
    assert_eq!(cheapest.named_sources(), calls_and_puts(Strike::Atm(0)));
}

#[test]
fn a_straddle_refuses_a_reference_it_cannot_read() {
    let reference = r#"expected "atm", "atm+N", "atm-N", "strike:<rupees>" or "min""#;
    for (text, message) in [
        (r#"straddle("max")"#, reference),
        (r#"straddle("atm+x")"#, reference),
        (r#"straddle("strike:0")"#, reference),
        ("straddle(5)", "expected a string"),
        ("straddle()", "straddle takes 1 argument(s)"),
    ] {
        let errors = refused(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, E_EXPR_TYPE, "{text}");
        assert_eq!(errors[0].message, message, "{text}");
    }
}

fn atm(side: Side) -> OptionRef {
    OptionRef {
        strike: Strike::Atm(0),
        side,
    }
}

#[test]
fn atm_iv_is_the_mean_of_the_atm_call_s_and_put_s_iv() {
    let mut tape = Tape::at(1);
    tape.greeks.push((atm(Side::Call), Greek::Iv, 0.25));
    assert_eq!(once("atm_iv", &tape), U);
    tape.greeks.push((atm(Side::Put), Greek::Iv, 0.2));
    let found = once("atm_iv", &tape);
    let near = |number: f64| (number - 0.225).abs() < 1e-12;
    assert!(
        matches!(found, Value::Number(number) if near(number)),
        "{found:?}"
    );
    assert_eq!(compiled("atm_iv").result_type(), ValueType::Number);
}

#[test]
fn atm_iv_reads_quotes_as_iv_does() {
    let both = [Side::Call, Side::Put].map(|side| Source::Option(atm(side)));
    assert_eq!(compiled("atm_iv > 0").sources(), both);
    let mut ohlc = env();
    ohlc.data_mode = Some(DataMode::Ohlc);
    let errors = compile("atm_iv > 0", &ohlc).err().unwrap_or_default();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, E_EXPR_TYPE);
}

#[test]
fn a_straddle_is_refused_in_an_ohlc_run_as_atm_iv_is() {
    let mut ohlc = env();
    ohlc.data_mode = Some(DataMode::Ohlc);
    for reference in ["atm", "atm+1", "strike:25000", "min"] {
        let text = format!(r#"straddle("{reference}") > 0"#);
        let errors = compile(&text, &ohlc).err().unwrap_or_default();
        assert_eq!(errors.len(), 1, "{reference}: {errors:?}");
        assert_eq!(errors[0].code, E_EXPR_TYPE, "{reference}");
    }
    let mut saved = env();
    saved.data_mode = None;
    assert!(compile(r#"straddle("min") > 0"#, &saved).is_ok());
}
