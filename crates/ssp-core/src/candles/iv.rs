use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;
use crate::candles::read::ChainDay;
use crate::expr::MinuteSeries;
use crate::greeks::{PriceBasis, Unknown, frame_pricing_by};
use crate::market_table::minutes::{Pricing, series_value};
use crate::view::Snapshot;
use std::mem::size_of;

const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IvForm {
    Fyers,
    Black76,
    Black76Frames,
}

impl IvForm {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fyers => "fyers",
            Self::Black76 => "black76",
            Self::Black76Frames => "black76_frames",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Fyers, Self::Black76, Self::Black76Frames]
            .into_iter()
            .find(|form| form.name() == name)
    }

    pub fn at_every_frame(self) -> bool {
        self == Self::Black76Frames
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CandleIv {
    closes: Vec<u64>,
    strikes: Vec<i64>,
    calls: Vec<Option<f64>>,
    puts: Vec<Option<f64>>,
}

impl CandleIv {
    pub fn of(day: &ChainDay) -> Self {
        let frames = &day.reading.frames;
        let fraction = |cell: &Cell| cell.iv().map(|iv| iv / PERCENT);
        Self {
            closes: (0..frames.len())
                .map(|frame| day.close_second(frame))
                .collect(),
            strikes: frames
                .first()
                .map(|frame| frame.strikes.clone())
                .unwrap_or_default(),
            calls: frames
                .iter()
                .flat_map(|frame| frame.calls.iter().map(fraction))
                .collect(),
            puts: frames
                .iter()
                .flat_map(|frame| frame.puts.iter().map(fraction))
                .collect(),
        }
    }

    pub fn at(&self, second: u64, strike_paise: i64, side: Side) -> Option<f64> {
        let frame = self.closes.binary_search(&second).ok()?;
        let position = self
            .strikes
            .iter()
            .position(|strike| *strike == strike_paise)?;
        let cells = match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        };
        cells[frame * self.strikes.len() + position]
    }

    pub fn heap_bytes(&self) -> usize {
        (self.closes.len() + self.strikes.len()) * size_of::<u64>()
            + (self.calls.len() + self.puts.len()) * size_of::<Option<f64>>()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SeenIv<'a> {
    iv: &'a CandleIv,
    now: u64,
}

impl<'a> SeenIv<'a> {
    pub(crate) fn new(iv: &'a CandleIv, now: u64) -> Self {
        Self { iv, now }
    }

    pub fn at(&self, second: u64, strike_paise: i64, side: Side) -> Option<f64> {
        (second <= self.now)
            .then(|| self.iv.at(second, strike_paise, side))
            .flatten()
    }
}

pub fn side_iv(
    snapshot: &Snapshot<'_>,
    (side, position): (Side, usize),
    form: IvForm,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    match form {
        IvForm::Fyers => seen?.at(snapshot.second(), snapshot.strikes()[position], side),
        IvForm::Black76 | IvForm::Black76Frames => close_iv(snapshot, side, position, pricing).ok(),
    }
}

pub fn close_iv(
    snapshot: &Snapshot<'_>,
    side: Side,
    position: usize,
    pricing: Pricing<'_>,
) -> Result<f64, Unknown> {
    let (rates, sessions) = (pricing.rates, pricing.sessions);
    let priced = frame_pricing_by(snapshot, rates, sessions, PriceBasis::Close)?;
    Ok(priced.greeks(snapshot, side, position)?.iv)
}

pub fn atm_iv(
    snapshot: &Snapshot<'_>,
    form: IvForm,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    let atm = snapshot.atm()?;
    let call = side_iv(snapshot, (Side::Call, atm), form, seen, pricing)?;
    let put = side_iv(snapshot, (Side::Put, atm), form, seen, pricing)?;
    Some((call + put) / 2.0)
}

pub fn close_value(
    snapshot: &Snapshot<'_>,
    series: MinuteSeries,
    form: Option<IvForm>,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    match series {
        MinuteSeries::AtmIv => atm_iv(snapshot, form?, seen, pricing),
        _ => series_value(snapshot, series, pricing),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/iv.rs"]
mod tests;
