use crate::expr::support::{Tape, once};
use crate::expr::{
    FutureSlot, Greek, OptionRef, QuantityField, Side, Since, Source, Strike, Value,
};

const U: Value = Value::Unknown;

fn n(number: f64) -> Value {
    Value::Number(number)
}

fn chain() -> Tape {
    let mut tape = Tape::at(1);
    tape.chain = vec![
        (Some(100), Some(50)),
        (Some(200), Some(100)),
        (Some(300), Some(600)),
        (None, Some(10)),
        (Some(400), Some(400)),
    ];
    tape.atm = Some(2);
    tape
}

#[test]
fn pcr_over_every_strike_leaves_out_a_strike_with_an_unknown_value() {
    assert_eq!(once(r#"pcr("oi","all",0)"#, &chain()), n(1.15));
}

#[test]
fn pcr_around_the_atm_counts_each_side() {
    assert_eq!(once(r#"pcr("volume","atm_n",1)"#, &chain()), n(1.4));
}

#[test]
fn pcr_around_the_atm_includes_the_strike_above_it() {
    let mut tape = chain();
    tape.atm = Some(1);
    assert_eq!(once(r#"pcr("oi","atm_n",1)"#, &tape), n(1.25));
}

#[test]
fn pcr_around_the_atm_stops_at_the_chains_edge() {
    let mut tape = chain();
    tape.atm = Some(0);
    assert_eq!(once(r#"pcr("oi","atm_n",1)"#, &tape), n(0.5));
    tape.atm = Some(4);
    assert_eq!(once(r#"pcr("oi","atm_n",1)"#, &tape), n(1.0));
}

#[test]
fn pcr_is_unknown_when_the_calls_sum_to_zero_or_there_is_no_atm() {
    let mut tape = Tape::at(1);
    tape.chain = vec![(Some(0), Some(50))];
    assert_eq!(once(r#"pcr("oi","all",0)"#, &tape), U);
    assert_eq!(once(r#"pcr("oi","all",0)"#, &Tape::at(1)), U);
    assert_eq!(once(r#"pcr("oi","atm_n",1)"#, &tape), U);
}

#[test]
fn oi_change_is_now_minus_the_named_earlier_point() {
    let slot = Source::Future(FutureSlot::Current);
    let mut tape = Tape::at(1);
    tape.quantities.push((slot, QuantityField::Oi, 1_500));
    tape.oi_points.push((slot, Since::DayOpen, 1_000));
    tape.oi_points.push((slot, Since::Ago(300), 1_800));
    assert_eq!(
        once(r#"oi_change(future("current"), "day_open")"#, &tape),
        n(500.0)
    );
    assert_eq!(
        once(r#"oi_change(future("current"), 5m)"#, &tape),
        n(-300.0)
    );
    assert_eq!(once(r#"oi_change(future("current"), 1m)"#, &tape), U);
}

#[test]
fn oi_change_is_unknown_without_the_oi_now() {
    let slot = Source::Future(FutureSlot::Far);
    let mut tape = Tape::at(1);
    tape.oi_points.push((slot, Since::DayOpen, 1_000));
    assert_eq!(once(r#"oi_change(future("far"), "day_open")"#, &tape), U);
}

fn atm(side: Side) -> OptionRef {
    OptionRef {
        strike: Strike::Atm(0),
        side,
    }
}

#[test]
fn iv_and_delta_read_the_option_named() {
    let mut tape = Tape::at(1);
    tape.greeks.push((atm(Side::Call), Greek::Iv, 0.25));
    tape.greeks.push((atm(Side::Put), Greek::Delta, -0.4));
    assert_eq!(once(r#"iv(option("atm","CE"))"#, &tape), n(0.25));
    assert_eq!(once(r#"delta(option("atm","PE"))"#, &tape), n(-0.4));
    assert_eq!(once(r#"delta(option("atm","CE"))"#, &tape), U);
}

fn ranked(call: f64, put: f64, closes: Vec<f64>) -> Tape {
    let mut tape = Tape::at(1);
    tape.greeks.push((atm(Side::Call), Greek::Iv, call));
    tape.greeks.push((atm(Side::Put), Greek::Iv, put));
    tape.iv_closes = closes;
    tape
}

#[test]
fn iv_rank_places_the_atm_iv_in_the_previous_days_range() {
    let tape = ranked(0.25, 0.20, vec![0.10, 0.20, 0.15, 0.30]);
    let rank = once("iv_rank(3)", &tape).number().unwrap();
    assert!((rank - 50.0).abs() < 1e-9, "{rank}");
}

#[test]
fn iv_rank_is_unknown_with_too_few_days_or_no_range() {
    assert_eq!(once("iv_rank(5)", &ranked(0.25, 0.2, vec![0.1, 0.2])), U);
    assert_eq!(once("iv_rank(2)", &ranked(0.25, 0.2, vec![0.2, 0.2])), U);
}

#[test]
fn iv_rank_needs_both_sides_of_the_atm() {
    let mut tape = Tape::at(1);
    tape.greeks.push((atm(Side::Call), Greek::Iv, 0.25));
    tape.iv_closes = vec![0.1, 0.2];
    assert_eq!(once("iv_rank(2)", &tape), U);
}
