use crate::expr::support::{Tape, evaluator, once};
use crate::expr::{
    FutureSlot, Greek, LegField, OptionRef, PriceField, QuantityField, Side, Source, Strike, Value,
};

const BOTH_KNOWN: Value = Value::Bool(true);

fn spot_at(second: u64, paise: i64) -> Tape {
    Tape::at(second).with_spot(paise)
}

fn unknown_at(second: u64) -> Tape {
    Tape::at(second)
}

#[test]
fn a_rupee_literal_compares_exactly_in_paise() {
    assert_eq!(
        once("spot > 24987.35", &spot_at(1, 2_498_735)),
        Value::Bool(false)
    );
    assert_eq!(once("spot > 24987.35", &spot_at(1, 2_498_736)), BOTH_KNOWN);
    assert_eq!(once("spot == 24987.35", &spot_at(1, 2_498_735)), BOTH_KNOWN);
    assert_eq!(once("24987.35 < spot", &spot_at(1, 2_498_736)), BOTH_KNOWN);
}

#[test]
fn a_negative_literal_is_still_rupees() {
    let mut tape = Tape::at(1);
    tape.mtm = Some(-500_001);
    assert_eq!(once("mtm < -5000", &tape), BOTH_KNOWN);
    assert_eq!(once("mtm < -(5000.01)", &tape), Value::Bool(false));
}

#[test]
fn prices_add_exactly_and_literals_join_as_rupees() {
    assert_eq!(once("spot + 1.05", &spot_at(1, 100)), Value::Price(205));
    assert_eq!(once("spot - 0.5", &spot_at(1, 100)), Value::Price(50));
    assert_eq!(once("2 - spot", &spot_at(1, 100)), Value::Price(100));
}

#[test]
fn literals_worked_together_beside_a_price_are_rupees_exactly() {
    let below = Value::Bool(false);
    assert_eq!(once("spot > 24900 + 50", &spot_at(1, 2_495_000)), below);
    assert_eq!(
        once("spot > 24900 + 50", &spot_at(1, 2_495_001)),
        BOTH_KNOWN
    );
    let level = r#"spot > param("level") + 0.65"#;
    assert_eq!(once(level, &spot_at(1, 2_498_800)), below);
    assert_eq!(once(level, &spot_at(1, 2_498_801)), BOTH_KNOWN);
    assert_eq!(once("spot < 2 * 12450", &spot_at(1, 2_489_999)), BOTH_KNOWN);
    assert_eq!(
        once("spot == 49800 / 2.5", &spot_at(1, 1_992_000)),
        BOTH_KNOWN
    );
    assert_eq!(
        once("spot - (0.1 + 0.2)", &spot_at(1, 100)),
        Value::Price(70)
    );
    assert_eq!(
        once("spot + (20 + 30)", &spot_at(1, 100)),
        Value::Price(5_100)
    );
    assert_eq!(
        once("spot + (50 - 50)", &spot_at(1, 100)),
        Value::Price(100)
    );
    assert_eq!(
        once("spot + -100 / 8", &spot_at(1, 100)),
        Value::Price(-1_150)
    );
    let whole = "spot > 24900.125 + 0.875";
    assert_eq!(once(whole, &spot_at(1, 2_490_100)), below);
    assert_eq!(once(whole, &spot_at(1, 2_490_101)), BOTH_KNOWN);
    let mut tape = Tape::at(1);
    tape.mtm = Some(-500_001);
    assert_eq!(once("mtm < -(2500 + 2500)", &tape), BOTH_KNOWN);
    assert_eq!(once("mtm < -2500 - 2500.01", &tape), below);
}

#[test]
fn literals_worked_together_beside_a_number_are_that_number() {
    assert_eq!(once("spot * 2 > 150 + 49", &spot_at(1, 100)), BOTH_KNOWN);
    assert_eq!(
        once("spot * 2 > 150 + 50", &spot_at(1, 100)),
        Value::Bool(false)
    );
    assert_eq!(once("100 / 8 + 1", &spot_at(1, 100)), Value::Number(13.5));
    assert_eq!(once("0.1 + 0.2 == 0.3", &spot_at(1, 100)), BOTH_KNOWN);
    assert_eq!(once("1 / 0 + 1 > 1", &spot_at(1, 100)), Value::Unknown);
}

#[test]
fn a_price_multiplied_or_divided_is_a_number_of_paise() {
    assert_eq!(once("spot * 2", &spot_at(1, 100)), Value::Number(200.0));
    assert_eq!(once("spot / 8", &spot_at(1, 100)), Value::Number(12.5));
    assert_eq!(once("spot * 2 > 150", &spot_at(1, 100)), BOTH_KNOWN);
}

#[test]
fn a_number_meeting_a_price_reads_the_price_as_paise() {
    assert_eq!(
        once("spot * 2 - spot", &spot_at(1, 100)),
        Value::Number(100.0)
    );
    assert_eq!(once("spot < spot * 2", &spot_at(1, 100)), BOTH_KNOWN);
}

#[test]
fn division_by_zero_is_unknown_never_infinite() {
    assert_eq!(once("spot / 0", &spot_at(1, 100)), Value::Unknown);
    assert_eq!(once("1 / 0 > 1", &spot_at(1, 100)), Value::Unknown);
}

#[test]
fn a_sum_past_what_paise_hold_is_unknown() {
    let tape = spot_at(1, i64::MAX);
    assert_eq!(once("spot + spot", &tape), Value::Unknown);
    let mut lowest = Tape::at(1);
    lowest.mtm = Some(i64::MIN);
    assert_eq!(once("-mtm", &lowest), Value::Unknown);
    assert_eq!(once("mtm - spot", &lowest), Value::Unknown);
}

#[test]
fn unknown_propagates_through_arithmetic_and_comparison() {
    let tape = unknown_at(1);
    assert_eq!(once("spot + 1", &tape), Value::Unknown);
    assert_eq!(once("-spot", &tape), Value::Unknown);
    assert_eq!(once("spot > 1", &tape), Value::Unknown);
    assert_eq!(once("spot * 2", &tape), Value::Unknown);
    assert!(!once("spot > 1", &tape).is_true());
}

#[test]
fn and_or_not_follow_three_valued_logic() {
    let tape = unknown_at(1);
    let unknown = "spot > 1";
    let cases = [
        (format!("{unknown} and true"), Value::Unknown),
        (format!("{unknown} and false"), Value::Bool(false)),
        (format!("false and {unknown}"), Value::Bool(false)),
        (format!("{unknown} or true"), Value::Bool(true)),
        (format!("true or {unknown}"), Value::Bool(true)),
        (format!("{unknown} or false"), Value::Unknown),
        (format!("not ({unknown})"), Value::Unknown),
        (format!("{unknown} and {unknown}"), Value::Unknown),
        ("true and true".to_string(), Value::Bool(true)),
        ("false or false".to_string(), Value::Bool(false)),
        ("not false".to_string(), Value::Bool(true)),
    ];
    for (text, expected) in cases {
        assert_eq!(once(&text, &tape), expected, "{text}");
    }
}

#[test]
fn scalars_read_the_second_they_are_at() {
    let mut tape = Tape::at(1);
    tape.time = 33_600;
    tape.dte = Some(2);
    tape.weekday = "tue";
    assert_eq!(once("time >= 09:20:00", &tape), BOTH_KNOWN);
    assert_eq!(once("time < 09:20:00", &tape), Value::Bool(false));
    assert_eq!(once("dte <= 2", &tape), BOTH_KNOWN);
    assert_eq!(once(r#"weekday == "tue""#, &tape), BOTH_KNOWN);
    assert_eq!(once(r#"weekday != param("day")"#, &tape), BOTH_KNOWN);
    assert_eq!(once("time", &tape), Value::Time(33_600));
    assert_eq!(once("dte", &unknown_at(1)), Value::Unknown);
}

#[test]
fn parameters_fold_to_their_values() {
    let tape = spot_at(1, 2_498_736);
    assert_eq!(once(r#"spot > param("level")"#, &tape), BOTH_KNOWN);
    assert_eq!(once(r#"param("pct") * 2"#, &tape), Value::Number(50.0));
    assert_eq!(once(r#"param("wait") == 5m"#, &tape), BOTH_KNOWN);
    assert_eq!(once(r#"param("start")"#, &tape), Value::Time(33_300));
}

#[test]
fn a_future_reads_its_slot_and_fields() {
    let slot = Source::Future(FutureSlot::Far);
    let mut tape = Tape::at(1);
    tape.prices.push((slot, PriceField::Ltp, 100));
    tape.prices.push((slot, PriceField::Bid, 90));
    tape.prices.push((slot, PriceField::Ask, 110));
    tape.quantities.push((slot, QuantityField::Oi, 7));
    tape.quantities.push((slot, QuantityField::Volume, 0));
    assert_eq!(once(r#"future("far")"#, &tape), Value::Price(100));
    assert_eq!(once(r#"future("far").ltp"#, &tape), Value::Price(100));
    assert_eq!(once(r#"future("far").bid"#, &tape), Value::Price(90));
    assert_eq!(once(r#"future("far").ask"#, &tape), Value::Price(110));
    assert_eq!(once(r#"future("far").oi"#, &tape), Value::Number(7.0));
    assert_eq!(once(r#"future("far").volume"#, &tape), Value::Number(0.0));
    assert_eq!(once(r#"future("mid").ltp"#, &tape), Value::Unknown);
    assert_eq!(once(r#"future("current").oi"#, &tape), Value::Unknown);
}

#[test]
fn an_option_reference_is_passed_whole_and_read_each_second() {
    let atm = OptionRef {
        strike: Strike::Atm(0),
        side: Side::Call,
    };
    let source = Source::Option(atm);
    let mut run = evaluator(r#"option("atm","CE").ltp"#);
    let mut first = Tape::at(1);
    first.prices.push((source, PriceField::Ltp, 100));
    let mut second = Tape::at(2);
    second.prices.push((source, PriceField::Ltp, 250));
    assert_eq!(run.step(&first, 1), Value::Price(100));
    assert_eq!(run.step(&second, 2), Value::Price(250));
}

#[test]
fn the_other_strike_references_name_their_strikes() {
    let mut tape = Tape::at(1);
    let put = |strike| {
        Source::Option(OptionRef {
            strike,
            side: Side::Put,
        })
    };
    tape.prices.push((put(Strike::Atm(2)), PriceField::Ltp, 1));
    tape.prices.push((put(Strike::Atm(-3)), PriceField::Ltp, 2));
    tape.prices
        .push((put(Strike::Exact(2_500_050)), PriceField::Ltp, 3));
    assert_eq!(once(r#"option("atm+2","PE")"#, &tape), Value::Price(1));
    assert_eq!(once(r#"option("atm-3","PE")"#, &tape), Value::Price(2));
    assert_eq!(
        once(r#"option("strike:25000.5","PE")"#, &tape),
        Value::Price(3)
    );
}

#[test]
fn the_mid_is_exact_to_the_half_paisa_and_needs_both_sides() {
    let source = Source::Option(OptionRef {
        strike: Strike::Atm(0),
        side: Side::Call,
    });
    let mut tape = Tape::at(1);
    tape.prices.push((source, PriceField::Bid, 101));
    assert_eq!(once(r#"option("atm","CE").mid"#, &tape), Value::Unknown);
    tape.prices.push((source, PriceField::Ask, 104));
    assert_eq!(
        once(r#"option("atm","CE").mid"#, &tape),
        Value::Number(102.5)
    );
    assert_eq!(once(r#"option("atm","CE").mid > 1.02"#, &tape), BOTH_KNOWN);
    assert_eq!(
        once(r#"option("atm","CE").mid + 1"#, &tape),
        Value::Number(202.5)
    );
}

#[test]
fn iv_and_delta_are_numbers_and_stay_unknown_when_undefined() {
    let atm = OptionRef {
        strike: Strike::Atm(0),
        side: Side::Put,
    };
    let mut tape = Tape::at(1);
    tape.greeks.push((atm, Greek::Iv, 0.1525));
    assert_eq!(
        once(r#"option("atm","PE").iv"#, &tape),
        Value::Number(0.1525)
    );
    assert_eq!(once(r#"option("atm","PE").delta"#, &tape), Value::Unknown);
}

#[test]
fn vix_reads_its_origin_when_one_is_named() {
    let mut tape = Tape::at(1);
    tape.vix.push((None, 15.25));
    tape.vix.push((Some("BANKNIFTY".into()), 16.5));
    assert_eq!(once("vix", &tape), Value::Number(15.25));
    assert_eq!(once(r#"vix("BANKNIFTY")"#, &tape), Value::Number(16.5));
    assert_eq!(once(r#"vix("SENSEX")"#, &tape), Value::Unknown);
}

#[test]
fn a_leg_is_unknown_while_it_is_not_open() {
    let mut tape = Tape::at(1);
    tape.legs.push(("l1".into(), LegField::Premium, 500));
    tape.legs.push(("l1".into(), LegField::Pnl, -20));
    tape.combined_premium = Some(900);
    tape.mtm = Some(-35);
    assert_eq!(once(r#"leg("l1").premium"#, &tape), Value::Price(500));
    assert_eq!(once(r#"leg("l1").pnl"#, &tape), Value::Price(-20));
    assert_eq!(once(r#"leg("l2").pnl"#, &tape), Value::Unknown);
    assert_eq!(once("combined_premium", &tape), Value::Price(900));
    assert_eq!(once("mtm", &tape), Value::Price(-35));
}

#[test]
fn a_literal_negated_twice_is_still_rupees() {
    assert_eq!(once("spot > - -1", &spot_at(1, 101)), BOTH_KNOWN);
    assert_eq!(once("spot > - -1", &spot_at(1, 100)), Value::Bool(false));
}

#[test]
fn two_prices_multiplied_or_divided_are_a_number() {
    assert_eq!(
        once("spot * spot", &spot_at(1, 100)),
        Value::Number(10_000.0)
    );
    assert_eq!(once("spot / spot", &spot_at(1, 100)), Value::Number(1.0));
}

#[test]
fn conditions_compare_for_equality() {
    assert_eq!(once("(spot > 1) == true", &spot_at(1, 101)), BOTH_KNOWN);
    assert_eq!(
        once("(spot > 1) != true", &spot_at(1, 101)),
        Value::Bool(false)
    );
    assert_eq!(
        once("(spot > 1) == true", &spot_at(1, 100)),
        Value::Bool(false)
    );
    assert_eq!(once("(spot > 1) == true", &unknown_at(1)), Value::Unknown);
}
