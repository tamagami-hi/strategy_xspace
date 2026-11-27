use super::*;
use crate::replay::series::{Of, series_view};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use std::path::Path;
use time::macros::date;

fn day_of(column: Column) -> DayColumns {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let nifty = Underlying::from_name("NIFTY").unwrap();
    DayColumns::open(&root, nifty, date!(2026 - 10 - 29), &[column]).unwrap()
}

fn volumes() -> DayColumns {
    day_of(Column::Quantity(QuantityField::Volume))
}

fn pair(day: &DayColumns, frame: usize, strike: i64) -> Option<u64> {
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    let call = day.quantity(frame, Side::Call, QuantityField::Volume, position);
    Some(call + day.quantity(frame, Side::Put, QuantityField::Volume, position))
}

fn values(answer: &Value) -> Vec<Option<u64>> {
    let values = answer["value"].as_array().unwrap();
    values.iter().map(Value::as_u64).collect()
}

fn path_of(asked: Option<Result<VolumeOf, Refused>>) -> Option<Result<VolumeOf, &'static str>> {
    asked.map(|asked| asked.map_err(|(path, _)| path))
}

#[test]
fn a_straddles_volume_is_its_ce_and_pe_cumulative_volume_each_frame() {
    let day = volumes();
    let strikes = day.strikes(0);
    let strike = strikes[strikes.len() / 2];
    let answer = volume_view(&day, VolumeOf::Straddle { strike });
    let expected: Vec<Option<u64>> = (0..day.len())
        .map(|frame| pair(&day, frame, strike))
        .collect();
    assert_eq!(values(&answer), expected);
    assert!(
        expected.iter().flatten().any(|volume| *volume > 0),
        "the fixture trades at {strike}"
    );
    assert_eq!(answer["from_ts"], day.second(0) * 1_000);
    assert!(answer.get("strike").is_none());
}

#[test]
fn the_atm_straddles_volume_follows_the_atm_straddles_own_strike() {
    let day = volumes();
    let atm = series_view(&day_of(Column::Price(PriceField::Ltp)), &Of::AtmStraddle);
    let answer = volume_view(&day, VolumeOf::AtmStraddle);
    assert_eq!(answer["strike"], atm["strike"]);
    assert_eq!(answer["after"], atm["after"]);
    let strikes = answer["strike"].as_array().unwrap();
    let expected: Vec<Option<u64>> = strikes
        .iter()
        .enumerate()
        .map(|(frame, strike)| strike.as_i64().and_then(|strike| pair(&day, frame, strike)))
        .collect();
    assert_eq!(values(&answer), expected);
}

#[test]
fn a_straddles_volume_asks_for_a_strike_of_the_day() {
    let day = volumes();
    let strike = day.strikes(0)[0];
    assert_eq!(
        path_of(volume_asked(&day, "straddle_volume", Some(strike))),
        Some(Ok(VolumeOf::Straddle { strike }))
    );
    assert_eq!(
        path_of(volume_asked(&day, "atm_straddle_volume", None)),
        Some(Ok(VolumeOf::AtmStraddle))
    );
    assert_eq!(
        path_of(volume_asked(&day, "straddle_volume", None)),
        Some(Err("strike_paise"))
    );
    assert_eq!(
        path_of(volume_asked(&day, "straddle_volume", Some(1))),
        Some(Err("strike_paise"))
    );
    assert_eq!(path_of(volume_asked(&day, "straddle", Some(strike))), None);
}
