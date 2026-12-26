use super::PAISE;
use crate::archive::chain::columns::Side;
use crate::candles::frame::{Cell, PRESENT, VOLUME};
use crate::greeks::black76;
use crate::whatif::average::{Moment, Settling};

const TICK: f64 = 0.05;

pub(super) fn worth(side: Side, strike: f64, moment: Moment, smile: impl Fn(f64) -> f64) -> f64 {
    let sign = match side {
        Side::Call => 1.0,
        Side::Put => -1.0,
    };
    let (share, forward, rest) = match moment.settling {
        Settling::Whole => (1.0, moment.index, strike),
        Settling::Part { left, mean } if left <= 0.0 => {
            return (sign * (mean - strike)).max(0.0);
        }
        Settling::Part { left, mean } => {
            (left, moment.index, (strike - (1.0 - left) * mean) / left)
        }
    };
    if rest <= 0.0 || moment.tau <= 0.0 {
        return share * (sign * (forward - rest)).max(0.0);
    }
    let sigma = smile((rest / forward).ln() / moment.tau.sqrt());
    let yearly = sigma * (moment.tau / moment.years).sqrt();
    share
        * black76(side, forward, rest, moment.years, moment.rate, yearly)
            .unwrap()
            .price
}

pub(super) fn cell(price: f64, traded: bool) -> Cell {
    let paise = ((price / TICK).round() * TICK * PAISE).round() as i64;
    Cell {
        flags: PRESENT | VOLUME,
        open: paise,
        high: paise,
        low: paise,
        close: paise,
        volume: if traded { 750 } else { 0 },
        ..Cell::default()
    }
}

pub(super) fn spot(price: f64) -> Cell {
    let paise = (price * PAISE).round() as i64;
    Cell {
        flags: PRESENT,
        open: paise,
        high: paise,
        low: paise,
        close: paise,
        ..Cell::default()
    }
}
