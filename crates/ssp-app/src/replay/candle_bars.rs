use crate::replay::iv::IvOf;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::candles::close_greeks::own_greeks;
use ssp_core::candles::iv::close_pricing;
use ssp_core::candles::path::{POINTS, PathOrder};
use ssp_core::greeks::Unknown;
use ssp_core::market_table::minutes::Pricing;
use ssp_core::view::atm::NoAtm;
use ssp_core::view::straddle::{StraddlePick, straddle_by};
use ssp_core::view::straddle_vwap::atm_strike;
use ssp_core::view::{Snapshot, View};
use std::sync::Arc;

pub const PATH_ORDER: PathOrder = PathOrder::LowFirst;
pub const NO_FRAME: &str = "no_frame";
const NO_STRIKE: &str = "no_strike";
const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;
const CLOSE: usize = POINTS - 1;

pub type IvPoint = (Result<i64, &'static str>, Option<i64>);

pub fn bar_of(points: &[Option<i64>]) -> [Option<i64>; 3] {
    let (Some(Some(open)), Some(Some(_))) = (points.first(), points.last()) else {
        return [None; 3];
    };
    let known = || points.iter().flatten().copied();
    [Some(*open), known().max(), known().min()]
}

pub fn closes<T: Copy>(points: &[T]) -> Vec<T> {
    points.iter().skip(CLOSE).step_by(POINTS).copied().collect()
}

pub fn bars(points: &[Option<i64>]) -> Value {
    let bars: Vec<[Option<i64>; 3]> = points.chunks(POINTS).map(bar_of).collect();
    let part = |at: usize| bars.iter().map(|bar| bar[at]).collect::<Vec<_>>();
    json!({
        "value": closes(points),
        "open": part(0),
        "high": part(1),
        "low": part(2),
    })
}

pub fn straddle_points(path: &DayColumns, pick: StraddlePick) -> Vec<Option<i64>> {
    (0..path.len())
        .map(|at| straddle_by(path, at, pick))
        .collect()
}

pub fn atm_closes(path: &DayColumns) -> Vec<Option<i64>> {
    (CLOSE..path.len())
        .step_by(POINTS)
        .map(|at| atm_strike(path, at))
        .collect()
}

pub fn iv_of(snapshot: &Snapshot<'_>, of: IvOf, pricing: Pricing<'_>) -> Result<f64, &'static str> {
    let priced = close_pricing(snapshot, pricing);
    let side_iv = |side, position| {
        let own = own_greeks(&priced?, snapshot, side, position);
        own.map(|own| own.greeks.iv)
    };
    let both = |place| {
        let call = side_iv(Side::Call, place).map_err(Unknown::code)?;
        let put = side_iv(Side::Put, place).map_err(Unknown::code)?;
        Ok((call + put) / 2.0)
    };
    let place = |strike: i64| {
        let place = snapshot.strikes().binary_search(&strike);
        place.map_err(|_| NO_STRIKE)
    };
    match of {
        IvOf::Atm => both(snapshot.atm_or_why().map_err(NoAtm::code)?),
        IvOf::Both { strike } => both(place(strike.ok_or(NoAtm::NoSpot.code())?)?),
        IvOf::Option { side, strike } => side_iv(side, place(strike)?).map_err(Unknown::code),
    }
}

pub fn iv_points(path: DayColumns, of: IvOf, pricing: Pricing<'_>) -> Vec<IvPoint> {
    iv_points_by(path, |_| of, pricing)
}

pub fn iv_points_by(
    path: DayColumns,
    of: impl Fn(usize) -> IvOf,
    pricing: Pricing<'_>,
) -> Vec<IvPoint> {
    let path = Arc::new(path);
    let mut view = View::new(Arc::clone(&path));
    if let Some(last) = path.len().checked_sub(1) {
        view.advance(path.second(last));
    }
    (0..path.len())
        .map(|at| match view.at(path.second(at)) {
            Some(snapshot) => {
                let of = of(at);
                let iv = iv_of(&snapshot, of, pricing);
                (
                    iv.map(|iv| (iv * HUNDREDTHS_OF_A_PERCENT).round() as i64),
                    of.strike(&snapshot),
                )
            }
            None => (Err(NO_FRAME), None),
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/candle_bars.rs"]
mod tests;
