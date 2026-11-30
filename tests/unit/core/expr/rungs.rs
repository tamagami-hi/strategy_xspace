use crate::expr::support::{Tape, compiled};
use crate::expr::{Compared, StraddleRef, Strike, Value};

const LADDER_EXIT: &str = r#"straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5340), ema(straddle("atm"), 3300), ema(straddle("atm"), 2040), ema(straddle("atm"), 1260), ema(straddle("atm"), 780), ema(straddle("atm"), 480))"#;

fn only(text: &str) -> Compared {
    let found = compiled(text).comparisons().to_vec();
    assert_eq!(found.len(), 1, "{text}");
    found[0].clone()
}

#[test]
fn a_ladder_names_each_rung_by_its_length_in_minutes_and_keeps_its_scale() {
    let part = only(LADDER_EXIT);
    let labels: Vec<&str> = part
        .right
        .rungs
        .iter()
        .map(|rung| rung.label.as_str())
        .collect();
    assert_eq!(
        labels,
        ["89 min", "55 min", "34 min", "21 min", "13 min", "8 min"]
    );
    assert_eq!(part.right.rungs[1].text, r#"ema(straddle("atm"), 3300)"#);
    assert_eq!(part.right.rung_scale, 1.02);
    assert!(part.left.rungs.is_empty());
    assert_eq!(part.left.rung_scale, 1.0);
}

#[test]
fn a_ladder_without_a_factor_is_scaled_by_one_and_a_divisor_by_its_inverse() {
    let plain = only("spot > first_known(sma(spot, 120), sma(spot, 90))");
    let labels: Vec<&str> = plain
        .right
        .rungs
        .iter()
        .map(|rung| rung.label.as_str())
        .collect();
    assert_eq!(labels, ["2 min", "90 s"]);
    assert_eq!(plain.right.rung_scale, 1.0);
    let halved = only("spot > first_known(highest(spot, 5m), spot) / 2");
    assert_eq!(halved.right.rung_scale, 0.5);
    assert_eq!(halved.right.rungs[0].label, "highest(spot, 5m)");
    assert!(only("spot > 2 * sma(spot, 3)").right.rungs.is_empty());
    assert!(
        only("spot > first_known(sma(spot, 3), sma(spot, 2)) + 1")
            .right
            .rungs
            .is_empty()
    );
}

#[test]
fn each_rung_is_read_from_its_own_slot_after_a_step() {
    let program = compiled(
        r#"straddle("atm") > 1.02 * first_known(ema(straddle("atm"), 3), ema(straddle("atm"), 1))"#,
    );
    let part = &program.comparisons()[0];
    let mut evaluator = program.evaluator();
    let mut tape = Tape::at(1);
    tape.straddles = vec![(StraddleRef::At(Strike::Atm(0)), 20_000)];
    evaluator.step(&tape, 1);
    assert_eq!(evaluator.value(part.right.rungs[0].slot), &Value::Unknown);
    assert_eq!(
        evaluator.value(part.right.rungs[1].slot),
        &Value::Number(20_000.0)
    );
    assert_eq!(evaluator.value(part.right.slot), &Value::Number(20_400.0));
}
