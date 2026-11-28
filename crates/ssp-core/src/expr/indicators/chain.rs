use crate::expr::market::{
    DayRange, Greek, Market, OptionRef, QuantityField, Side, Since, Source, Strike,
};

const FULL_SCALE: f64 = 100.0;
const CAMARILLA_FACTOR: f64 = 1.1;
const CAMARILLA_DIVISOR: f64 = 12.0;
const FIBONACCI_RATIOS: [f64; 3] = [0.382, 0.618, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PivotKind {
    Classic,
    Camarilla,
    Fibonacci,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PivotLevel {
    Pivot,
    Resistance(usize),
    Support(usize),
}

pub(crate) fn pivot(range: &DayRange, kind: PivotKind, level: PivotLevel) -> f64 {
    let (high, low, close) = (range.high as f64, range.low as f64, range.close as f64);
    let pivot = (high + low + close) / 3.0;
    let span = high - low;
    let camarilla = |step: usize| span * CAMARILLA_FACTOR * step as f64 / CAMARILLA_DIVISOR;
    let fibonacci = |step: usize| FIBONACCI_RATIOS[step - 1] * span;
    match (kind, level) {
        (_, PivotLevel::Pivot) => pivot,
        (PivotKind::Classic, PivotLevel::Resistance(1)) => 2.0 * pivot - low,
        (PivotKind::Classic, PivotLevel::Support(1)) => 2.0 * pivot - high,
        (PivotKind::Classic, PivotLevel::Resistance(2)) => pivot + span,
        (PivotKind::Classic, PivotLevel::Support(2)) => pivot - span,
        (PivotKind::Classic, PivotLevel::Resistance(_)) => high + 2.0 * (pivot - low),
        (PivotKind::Classic, PivotLevel::Support(_)) => low - 2.0 * (high - pivot),
        (PivotKind::Camarilla, PivotLevel::Resistance(step)) => close + camarilla(step),
        (PivotKind::Camarilla, PivotLevel::Support(step)) => close - camarilla(step),
        (PivotKind::Fibonacci, PivotLevel::Resistance(step)) => pivot + fibonacci(step),
        (PivotKind::Fibonacci, PivotLevel::Support(step)) => pivot - fibonacci(step),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcrScope {
    All,
    Around(usize),
}

pub(crate) fn put_call_ratio(
    market: &dyn Market,
    field: QuantityField,
    scope: PcrScope,
) -> Option<f64> {
    let width = market.chain_width();
    let positions = match scope {
        PcrScope::All => 0..width,
        PcrScope::Around(strikes) => {
            let atm = market.atm_position()?;
            atm.saturating_sub(strikes)..(atm + strikes + 1).min(width)
        }
    };
    let (mut puts, mut calls) = (0.0, 0.0);
    for position in positions {
        let call = market.chain_quantity(position, Side::Call, field);
        let put = market.chain_quantity(position, Side::Put, field);
        if let (Some(call), Some(put)) = (call, put) {
            calls += call as f64;
            puts += put as f64;
        }
    }
    (calls > 0.0).then(|| puts / calls)
}

pub(crate) fn oi_change(market: &dyn Market, source: &Source, since: Since) -> Option<f64> {
    let now = market.quantity(source, QuantityField::Oi)?;
    let then = market.oi_at(source, since)?;
    Some(now as f64 - then as f64)
}

pub(crate) fn atm_iv(market: &dyn Market) -> Option<f64> {
    let iv = |side| {
        let option = OptionRef {
            strike: Strike::Atm(0),
            side,
        };
        market.greek(&option, Greek::Iv)
    };
    Some((iv(Side::Call)? + iv(Side::Put)?) / 2.0)
}

pub(crate) fn iv_rank(market: &dyn Market, days: usize) -> Option<f64> {
    let now = atm_iv(market)?;
    let range = market.atm_iv_closes(days)?;
    let spread = range.max - range.min;
    (spread > 0.0).then(|| FULL_SCALE * (now - range.min) / spread)
}
