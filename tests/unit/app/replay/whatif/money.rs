use super::*;
use crate::replay::candle_series::candle_series;
use crate::replay::series::{Of, series_view};
use crate::replay::whatif::installed::tests::{Ready, rows};
use crate::replay::whatif::whatif_files::{Made, strikes};
use crate::replay::whatif::whatif_world::{DAY, levels};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use ssp_core::archive::layout::Underlying;
use std::collections::BTreeMap;
use std::path::Path;

const AHEAD: i64 = 4_000;
const NEAR_HALFWAY: i64 = 100;
const COLUMNS: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn nearest(level: i64) -> Option<i64> {
    let away = |strike: &i64| (strike - level).abs();
    let mut each = strikes();
    each.sort_by_key(away);
    (away(&each[1]) - away(&each[0]) > NEAR_HALFWAY).then_some(each[0])
}

fn candles(folder: &Path) -> CandleReplayDay {
    let made = levels(DAY);
    Made {
        ahead: AHEAD,
        ..Made::of(&made)
    }
    .write_chain(folder);
    CandleReplayDay::open_index(folder, nifty(), DAY, &COLUMNS[..1]).unwrap()
}

fn row(view: &Value, name: &str) -> Vec<Option<i64>> {
    let row = view[name].as_array().unwrap().iter();
    row.map(Value::as_i64).collect()
}

fn told(strikes: &[Option<i64>], found: &[Option<i64>]) {
    assert_eq!(strikes.len(), found.len());
    let both = || {
        strikes
            .iter()
            .zip(found)
            .filter(|(wanted, _)| wanted.is_some())
    };
    assert!(both().count() > strikes.len() * 9 / 10);
    assert!(both().all(|(wanted, found)| wanted == found));
}

#[test]
fn the_real_straddle_takes_each_minute_s_strike_by_the_options_forward() {
    let (ready, folder) = (Ready::shared(), tempfile::tempdir().unwrap());
    let day = candles(folder.path());
    let view = straddle_candles(&day, &ready.start()).unwrap();
    let levels = levels(DAY);
    let wanted: Vec<Option<i64>> = levels[1..]
        .iter()
        .map(|level| nearest(level + AHEAD))
        .collect();
    let strikes = row(&view, "strike");
    told(&wanted, &strikes);
    let by_the_index = candle_series(&day, "atm_straddle", None).unwrap();
    let index = row(&by_the_index, "strike");
    let apart = index
        .iter()
        .zip(&strikes)
        .filter(|(one, other)| one != other);
    assert!(apart.count() > strikes.len() / 2);
    assert_eq!(view["after"], by_the_index["after"]);
    let mut each = BTreeMap::new();
    for (frame, strike) in strikes.iter().enumerate() {
        let of = |strike| candle_series(&day, "straddle", Some(strike)).unwrap();
        let alone = each
            .entry(strike.unwrap())
            .or_insert_with(|| of(strike.unwrap()));
        for name in ["open", "high", "low", "value"] {
            assert_eq!(view[name][frame], alone[name][frame], "{name} {frame}");
            assert_ne!(view[name][frame], Value::Null);
        }
    }
    assert!(each.len() > 3, "{}", each.len());
}

#[test]
fn a_day_by_the_second_takes_every_second_s_own_forward_from_the_first_on() {
    let (ready, folder) = (Ready::shared(), tempfile::tempdir().unwrap());
    let made = levels(DAY);
    Made {
        ahead: AHEAD,
        ..Made::of(&made)
    }
    .write_seconds(folder.path());
    let day = DayColumns::open(folder.path(), nifty(), DAY, &COLUMNS).unwrap();
    let view = straddle_seconds(&day, &ready.start()).unwrap();
    let wanted = (0..day.len()).map(|frame| nearest(day.spot(frame).unwrap() + AHEAD));
    let strikes = row(&view, "strike");
    told(&wanted.collect::<Vec<Option<i64>>>(), &strikes);
    let by_the_index = series_view(&day, &Of::AtmStraddle);
    for name in ["from_ts", "after"] {
        assert_eq!(view[name], by_the_index[name]);
    }
    let mut each = BTreeMap::new();
    for (frame, strike) in strikes.iter().enumerate() {
        let strike = strike.unwrap();
        let alone = each
            .entry(strike)
            .or_insert_with(|| series_view(&day, &Of::Straddle { strike }));
        assert_eq!(view["value"][frame], alone["value"][frame], "{frame}");
    }
    let seconds = each_second(&day, &ready.start());
    let told: Vec<Option<i64>> = seconds.iter().map(|(_, strike)| *strike).collect();
    assert_eq!((seconds[0].0, told), (day.second(0), strikes));
}

#[test]
fn the_real_volatility_is_read_at_the_same_strikes_as_the_straddle() {
    let (ready, folder) = (Ready::shared(), tempfile::tempdir().unwrap());
    let (day, rows) = (candles(folder.path()), rows());
    let pricing = Pricing {
        rates: &rows.rates,
        sessions: &rows.sessions,
    };
    let start = ready.start();
    let (view, straddle) = (
        iv_candles(&day, &start, pricing),
        straddle_candles(&day, &start).unwrap(),
    );
    assert_eq!(view["strike"], straddle["strike"]);
    let strikes = row(&view, "strike");
    let one = |side, strike| {
        let of = IvOf::Option { side, strike };
        candle_iv_view_by(&day, |_| of, pricing)
    };
    for frame in [0, 7, 190, 300] {
        let strike = strikes[frame].unwrap();
        let ivs = [Side::Call, Side::Put].map(|side| one(side, strike)["value"][frame].as_i64());
        let mean = (ivs[0].unwrap() + ivs[1].unwrap()) as f64 / 2.0;
        let found = view["value"][frame].as_i64().unwrap();
        assert!((found as f64 - mean).abs() <= 1.0, "{frame} {found} {mean}");
    }
    let nowhere = candle_iv_view_by(&day, |_| IvOf::Both { strike: None }, pricing);
    assert_eq!(
        (&nowhere["value"][5], &nowhere["unknown"][5]),
        (&Value::Null, &json!("no_atm"))
    );
}
