use crate::expr::support::{Tape, bar, compiled, evaluator, refused};
use crate::expr::{Anchor, E_EXPR_TYPE, E_INDICATOR_INPUT, Evaluator, Value, ValueType};

const U: Value = Value::Unknown;

fn price(paise: i64) -> Value {
    Value::Price(paise)
}

fn tape(second: u64, spot: Option<i64>, vix: Option<f64>) -> Tape {
    let mut tape = spot.map_or(Tape::at(second), |paise| Tape::at(second).with_spot(paise));
    tape.vix = vix.map(|vix| vec![(None, vix)]).unwrap_or_default();
    tape
}

fn walk(run: &mut Evaluator, samples: &[(u64, Option<i64>, Option<f64>)]) -> Vec<Value> {
    samples
        .iter()
        .map(|(second, spot, vix)| run.step(&tape(*second, *spot, *vix), *second))
        .collect()
}

#[test]
fn last_when_keeps_x_at_the_latest_true_second_from_exactly_t_minus_w_to_before_t() {
    let mut run = evaluator("last_when(vix > 15, spot, 10s)");
    let samples = [
        (100, Some(50), Some(16.0)),
        (104, Some(60), Some(14.0)),
        (110, Some(70), Some(14.0)),
        (111, Some(80), Some(16.0)),
        (112, Some(90), Some(14.0)),
        (113, None, Some(17.0)),
        (114, Some(95), Some(14.0)),
        (115, Some(96), None),
        (116, Some(97), Some(18.0)),
        (117, Some(98), Some(14.0)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(
        found,
        [
            U,
            price(50),
            price(50),
            U,
            price(80),
            price(80),
            U,
            U,
            U,
            price(97)
        ]
    );
}

#[test]
fn at_lowest_keeps_x_where_s_was_lowest_the_latest_on_a_tie() {
    let mut run = evaluator("at_lowest(vix, spot, 10s)");
    let samples = [
        (100, Some(50), Some(20.0)),
        (104, Some(60), Some(18.0)),
        (108, Some(70), Some(18.0)),
        (109, Some(80), Some(19.0)),
        (118, Some(90), Some(25.0)),
        (119, Some(100), None),
        (120, None, Some(30.0)),
        (129, Some(1), Some(31.0)),
        (140, Some(2), Some(40.0)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(
        found,
        [
            U,
            price(50),
            price(60),
            price(70),
            price(70),
            price(80),
            price(90),
            U,
            U
        ]
    );
}

#[test]
fn at_highest_mirrors_at_lowest() {
    let mut run = evaluator("at_highest(vix, spot, 10s)");
    let samples = [
        (100, Some(50), Some(20.0)),
        (104, Some(60), Some(22.0)),
        (106, Some(65), Some(22.0)),
        (107, Some(66), Some(21.0)),
        (116, Some(67), Some(10.0)),
        (117, Some(68), Some(11.0)),
    ];
    let found = walk(&mut run, &samples);
    assert_eq!(
        found,
        [U, price(50), price(60), price(65), price(65), price(66)]
    );
}

#[test]
fn on_a_bar_clock_a_sample_is_a_bar_and_warm_up_counts() {
    let close = r#"bar(spot, "5m").close"#;
    let text = format!("last_when({close} > 1, {close}, 10m)");
    assert_eq!(compiled(&text).bar_feeds()[0].samples, 3);
    let mut run = evaluator(&text);
    run.warm_up(0, &[bar(300, 120)]);
    let bars = vec![bar(600, 90), bar(900, 80), bar(1_200, 130), bar(1_500, 70)];
    let at = |second| Tape::at(second).with_feed(bars.clone());
    assert_eq!(run.step(&at(599), 599), U);
    assert_eq!(run.step(&at(600), 600), price(120));
    assert_eq!(run.step(&at(899), 899), price(120));
    assert_eq!(run.step(&at(900), 900), price(120));
    assert_eq!(run.step(&at(1_200), 1_200), U);
    assert_eq!(run.step(&at(1_500), 1_500), price(130));
    for (name, wanted) in [
        ("at_lowest", [U, price(90), price(80), price(80)]),
        ("at_highest", [U, price(90), price(90), price(130)]),
    ] {
        let mut run = evaluator(&format!("{name}({close}, {close}, 10m)"));
        let at = |second| Tape::at(second).with_feed(bars.clone());
        let found = [600, 900, 1_200, 1_500].map(|second| run.step(&at(second), second));
        assert_eq!(found, wanted, "{name}");
    }
}

#[test]
fn a_bar_beside_a_second_runs_on_the_second_and_holds_the_bar_between_closes() {
    let text = r#"at_lowest(bar(spot, "5m").close, spot, 10m)"#;
    let mut run = evaluator(text);
    let bars = vec![bar(300, 50), bar(600, 40)];
    let at = |second, spot| Tape::at(second).with_spot(spot).with_feed(bars.clone());
    let seconds = [
        (299, 1_000),
        (300, 1_010),
        (301, 1_020),
        (600, 1_100),
        (601, 1_110),
    ];
    let found: Vec<Value> = seconds
        .iter()
        .map(|(second, spot)| run.step(&at(*second, *spot), *second))
        .collect();
    assert_eq!(found, [U, U, price(1_010), price(1_020), price(1_100)]);
    assert_eq!(run.step(&at(1_199, 1_200), 1_199), price(1_110));
    run.start_day();
    assert_eq!(run.step(&at(1_200, 1_300), 1_200), U);
    let text = r#"last_when(bar(spot, "5m").close < 0.45, spot, 10m)"#;
    let mut run = evaluator(text);
    let seconds = [
        (299, 1_000),
        (300, 1_010),
        (301, 1_020),
        (600, 1_100),
        (601, 1_110),
    ];
    let found: Vec<Value> = seconds
        .iter()
        .map(|(second, spot)| run.step(&at(*second, *spot), *second))
        .collect();
    assert_eq!(found, [U, U, U, U, price(1_100)]);
    assert_eq!(run.step(&at(1_199, 1_200), 1_199), price(1_110));
    assert_eq!(run.step(&at(1_201, 1_300), 1_201), price(1_200));
}

#[test]
fn a_parameter_sets_the_window() {
    let mut run = evaluator(r#"last_when(vix > 15, spot, param("wait"))"#);
    let samples = [
        (100, Some(50), Some(16.0)),
        (400, Some(60), Some(14.0)),
        (401, Some(70), Some(14.0)),
    ];
    assert_eq!(walk(&mut run, &samples), [U, price(50), U]);
    let mut run = evaluator(r#"at_lowest(vix, spot, param("wait"))"#);
    let samples = [
        (100, Some(50), Some(20.0)),
        (400, Some(60), Some(25.0)),
        (401, Some(70), Some(26.0)),
    ];
    assert_eq!(walk(&mut run, &samples), [U, price(50), price(60)]);
}

#[test]
fn each_keeps_the_type_of_x_and_its_rupees_rules() {
    for (text, ty) in [
        ("last_when(spot > 1, spot, 1m)", ValueType::Price),
        ("last_when(spot > 1, vix, 1m)", ValueType::Number),
        ("at_lowest(vix, spot, 1m)", ValueType::Price),
        ("at_highest(spot, vix, 1m)", ValueType::Number),
    ] {
        assert_eq!(compiled(text).result_type(), ty, "{text}");
    }
    let mut run = evaluator("spot - last_when(vix > 15, spot, 1m) >= 1.5");
    assert_eq!(run.step(&tape(1, Some(1_000), Some(16.0)), 1), U);
    let not_yet = tape(2, Some(1_149), Some(14.0));
    assert_eq!(run.step(&not_yet, 2), Value::Bool(false));
    let risen = tape(3, Some(1_150), Some(14.0));
    assert_eq!(run.step(&risen, 3), Value::Bool(true));
}

#[test]
fn wrong_arities_types_and_windows_are_refused_with_plain_messages() {
    let positive = "expected a positive duration";
    for (text, code, message) in [
        (
            "last_when(spot > 1, spot)",
            E_EXPR_TYPE,
            "last_when takes 3 argument(s)",
        ),
        (
            "at_lowest(spot)",
            E_EXPR_TYPE,
            "at_lowest takes 3 argument(s)",
        ),
        (
            "last_when(spot, spot, 1m)",
            E_EXPR_TYPE,
            "expected a condition",
        ),
        (
            "last_when(spot > 1, spot > 2, 1m)",
            E_EXPR_TYPE,
            "last_when keeps a price or a number",
        ),
        (
            "at_lowest(spot > 1, spot, 1m)",
            E_EXPR_TYPE,
            "at_lowest compares prices or numbers",
        ),
        (
            "at_highest(spot, weekday, 1m)",
            E_EXPR_TYPE,
            "at_highest keeps a price or a number",
        ),
        (
            r#"at_lowest(bar(spot, "5m"), spot, 1m)"#,
            E_EXPR_TYPE,
            "a bar series needs .open .high .low .close or .volume",
        ),
        (
            "last_when(spot > 1, spot, 5)",
            E_EXPR_TYPE,
            "expected a duration",
        ),
        (
            r#"at_lowest(spot, spot, param("fast"))"#,
            E_EXPR_TYPE,
            "expected a duration",
        ),
        ("last_when(spot > 1, spot, 0s)", E_INDICATOR_INPUT, positive),
        (
            "at_highest(5, 6, 1m)",
            E_INDICATOR_INPUT,
            "at_highest reads a series",
        ),
        (
            "last_when(time > 10:00:00, dte, 1m)",
            E_INDICATOR_INPUT,
            "last_when reads a series",
        ),
    ] {
        let errors = refused(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(errors[0].code, code, "{text}");
        assert_eq!(errors[0].message, message, "{text}");
    }
}

#[test]
fn each_line_goes_on_the_chart_of_the_value_it_keeps() {
    let anchor_of = |text: &str| compiled(text).comparisons()[0].right.anchor.clone();
    let kept = "spot > last_when(vix > 15, spot, 10m)";
    assert_eq!(anchor_of(kept), Some(Anchor::Spot));
    assert_eq!(
        compiled(kept).comparisons()[0].anchor(),
        Some(&Anchor::Spot)
    );
    let at_spot = r#"spot > at_lowest(straddle("atm"), spot, 30m)"#;
    assert_eq!(anchor_of(at_spot), Some(Anchor::Spot));
    let at_straddle = r#"straddle("atm") < at_highest(spot, straddle("atm"), 30m)"#;
    assert_eq!(anchor_of(at_straddle), Some(Anchor::AtmStraddle));
    assert_eq!(
        anchor_of("vix > at_lowest(spot, vix, 10m)"),
        Some(Anchor::Vix)
    );
    assert_eq!(anchor_of("spot > last_when(vix > 15, 5, 10m)"), None);
}

#[test]
fn the_straddle_jump_rule_type_checks_as_written() {
    use crate::expr::support::env;
    use crate::expr::{Param, ParamValue, compile};
    let mut env = env();
    env.parameters.push(Param {
        name: "jump".into(),
        value: ParamValue::Number("1.05".into()),
    });
    env.parameters.push(Param {
        name: "window".into(),
        value: ParamValue::Duration(1_800),
    });
    let c = r#"bar(straddle("atm"), "1m").close"#;
    let v = r#"straddle_vwap("atm")"#;
    let p = r#"bar(spot, "1m").close"#;
    let jump = format!(r#"{c} > {v} and {c} >= param("jump") * lowest({c}, param("window"))"#);
    let rise = format!(r#"{p} - at_lowest({c}, {p}, param("window"))"#);
    let moved = format!(r#"last_when({jump}, {rise}, param("window"))"#);
    for side in [">", "<"] {
        let text = format!("{c} < {v} and {moved} {side} 0");
        let program = compile(&text, &env).unwrap_or_else(|errors| panic!("{errors:?}"));
        assert_eq!(program.result_type(), ValueType::Bool);
    }
    let moved = compile(&moved, &env).unwrap();
    assert_eq!(moved.result_type(), ValueType::Price);
}

#[test]
fn a_condition_held_within_a_window_is_remembered_by_a_constant() {
    let mut run = evaluator("spot > 1 and last_when(vix > 15, 1, 10s) > 0");
    let samples = [
        (100, Some(200), Some(16.0)),
        (105, Some(200), Some(14.0)),
        (111, Some(200), Some(14.0)),
    ];
    assert_eq!(walk(&mut run, &samples), [U, Value::Bool(true), U]);
}
