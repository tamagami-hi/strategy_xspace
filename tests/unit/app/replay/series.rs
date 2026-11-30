use super::*;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::layout::Underlying;
use ssp_core::view::nearest_strike;
use std::path::Path;
use time::macros::date;

fn day() -> DayColumns {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    DayColumns::open(&root, nifty, date!(2026 - 10 - 29), &ltp).unwrap()
}

fn values(answer: &Value) -> Vec<Option<i64>> {
    let values = answer["value"].as_array().unwrap();
    values.iter().map(Value::as_i64).collect()
}

fn ltp(day: &DayColumns, frame: usize, side: Side, strike: i64) -> Option<i64> {
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    day.price(frame, side, PriceField::Ltp, position)
}

#[test]
fn the_spot_and_the_vix_are_the_days_own_second_by_second() {
    let day = day();
    let spot = series_view(&day, &Of::Spot);
    let vix = series_view(&day, &Of::Vix);
    let expected = |read: &dyn Fn(usize) -> Option<i64>| -> Vec<Option<i64>> {
        (0..day.len()).map(read).collect()
    };
    assert_eq!(values(&spot), expected(&|frame| day.spot(frame)));
    assert_eq!(values(&vix), expected(&|frame| day.vix(frame)));
    assert_eq!(spot["from_ts"], day.second(0) * 1_000);
    let after: Vec<u64> = (0..day.len())
        .map(|frame| day.second(frame) - day.second(0))
        .collect();
    assert_eq!(spot["after"], json!(after));
    assert!(spot.get("strike").is_none());
}

#[test]
fn one_strikes_side_is_its_last_price_and_unknown_where_the_frame_lacks_it() {
    let day = day();
    let strike = day.strikes(0)[day.width(0) / 2];
    for side in [Side::Call, Side::Put] {
        let answer = series_view(&day, &Of::Option { side, strike });
        let expected: Vec<Option<i64>> = (0..day.len())
            .map(|frame| ltp(&day, frame, side, strike))
            .collect();
        assert_eq!(values(&answer), expected);
        assert!(expected.iter().any(Option::is_some));
    }
    let nowhere = series_view(
        &day,
        &Of::Option {
            side: Side::Call,
            strike: 1,
        },
    );
    assert!(values(&nowhere).iter().all(Option::is_none));
}

#[test]
fn a_straddle_is_both_sides_together_and_unknown_when_either_is() {
    let day = day();
    for strike in day.strikes(0) {
        let answer = series_view(&day, &Of::Straddle { strike: *strike });
        let expected: Vec<Option<i64>> = (0..day.len())
            .map(|frame| {
                let call = ltp(&day, frame, Side::Call, *strike)?;
                Some(call + ltp(&day, frame, Side::Put, *strike)?)
            })
            .collect();
        assert_eq!(values(&answer), expected);
    }
}

#[test]
fn the_atm_straddle_follows_the_strike_nearest_the_spot_in_each_frame() {
    let day = day();
    let answer = series_view(&day, &Of::AtmStraddle);
    let strikes = answer["strike"].as_array().unwrap();
    assert_eq!(strikes.len(), day.len());
    for (frame, strike) in strikes.iter().enumerate() {
        let nearest = day
            .spot(frame)
            .and_then(|spot| nearest_strike(day.strikes(frame), spot))
            .map(|position| day.strikes(frame)[position]);
        assert_eq!(strike.as_i64(), nearest);
        let expected = nearest.and_then(|strike| {
            let call = ltp(&day, frame, Side::Call, strike)?;
            Some(call + ltp(&day, frame, Side::Put, strike)?)
        });
        assert_eq!(values(&answer)[frame], expected);
    }
}

#[test]
fn the_days_strikes_are_every_one_its_axis_held_in_order() {
    let day = day();
    let view = chain_view(&day);
    let strikes: Vec<i64> = view["strikes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|strike| strike.as_i64().unwrap())
        .collect();
    let mut held: Vec<i64> = (0..day.len())
        .flat_map(|frame| day.strikes(frame).to_vec())
        .collect();
    held.sort_unstable();
    held.dedup();
    assert_eq!(strikes, held);
    assert_eq!(view["expiry"], day.expiry_date().to_string());
}

#[test]
fn what_a_chart_is_of_is_read_from_its_name_and_its_strike() {
    let day = day();
    let strike = day.strikes(0)[0];
    let read = |of: &str, strike| asked_of(&day, of, strike);
    assert_eq!(read("spot", None), Ok(Of::Spot));
    assert_eq!(read("vix", None), Ok(Of::Vix));
    assert_eq!(read("atm_straddle", None), Ok(Of::AtmStraddle));
    let side = Side::Call;
    assert_eq!(read("ce", Some(strike)), Ok(Of::Option { side, strike }));
    let side = Side::Put;
    assert_eq!(read("pe", Some(strike)), Ok(Of::Option { side, strike }));
    assert_eq!(read("straddle", Some(strike)), Ok(Of::Straddle { strike }));
    assert_eq!(read("strangle", None).unwrap_err().0, "of");
    assert_eq!(read("ce", None).unwrap_err().0, "strike_paise");
    assert_eq!(read("straddle", Some(1)).unwrap_err().0, "strike_paise");
}
