use crate::archive::chain::columns::Side;
use crate::candles::close_values::CloseValues;
use crate::candles::frame::Cell;
use crate::candles::read::ChainDay;
use crate::expr::MinuteSeries;
use crate::greeks::{FramePricing, PriceBasis, Unknown, frame_pricing_by};
use crate::market_table::minutes::{Pricing, series_value};
use crate::view::Snapshot;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryIvForm {
    Own,
    Fyers,
}

impl EntryIvForm {
    pub fn name(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Fyers => "fyers",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Own, Self::Fyers]
            .into_iter()
            .find(|form| form.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CandleIv(CloseValues);

impl CandleIv {
    pub fn of(day: &ChainDay) -> Self {
        let fraction = |cell: &Cell| cell.iv().map(|iv| iv / PERCENT);
        Self(CloseValues::of(
            day,
            |frame| day.close_second(frame),
            fraction,
        ))
    }

    pub fn at(&self, second: u64, strike_paise: i64, side: Side) -> Option<f64> {
        self.0.at(second, strike_paise, side)
    }

    pub fn heap_bytes(&self) -> usize {
        self.0.heap_bytes()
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

pub type ClosePriced<'p> = &'p dyn Fn() -> Result<FramePricing, Unknown>;

pub fn close_pricing(
    snapshot: &Snapshot<'_>,
    pricing: Pricing<'_>,
) -> Result<FramePricing, Unknown> {
    frame_pricing_by(snapshot, pricing.rates, pricing.sessions, PriceBasis::Close)
}

pub fn side_iv(
    snapshot: &Snapshot<'_>,
    side: (Side, usize),
    form: IvForm,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    side_iv_priced(snapshot, side, (form, seen), &|| {
        close_pricing(snapshot, pricing)
    })
}

pub fn side_iv_priced(
    snapshot: &Snapshot<'_>,
    (side, position): (Side, usize),
    (form, seen): (IvForm, Option<SeenIv<'_>>),
    priced: ClosePriced<'_>,
) -> Option<f64> {
    match form {
        IvForm::Fyers => seen?.at(snapshot.second(), snapshot.strikes()[position], side),
        IvForm::Black76 | IvForm::Black76Frames => {
            Some(priced().ok()?.greeks(snapshot, side, position).ok()?.iv)
        }
    }
}

pub fn atm_iv(
    snapshot: &Snapshot<'_>,
    form: IvForm,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    atm_iv_priced(snapshot, (form, seen), &|| close_pricing(snapshot, pricing))
}

pub fn atm_iv_priced(
    snapshot: &Snapshot<'_>,
    (form, seen): (IvForm, Option<SeenIv<'_>>),
    priced: ClosePriced<'_>,
) -> Option<f64> {
    let atm = snapshot.atm()?;
    let (call, put) = match form {
        IvForm::Fyers => (
            side_iv_priced(snapshot, (Side::Call, atm), (form, seen), priced)?,
            side_iv_priced(snapshot, (Side::Put, atm), (form, seen), priced)?,
        ),
        IvForm::Black76 | IvForm::Black76Frames => {
            let priced = priced().ok()?;
            let iv = |side| {
                priced
                    .greeks(snapshot, side, atm)
                    .ok()
                    .map(|greeks| greeks.iv)
            };
            (iv(Side::Call)?, iv(Side::Put)?)
        }
    };
    Some((call + put) / 2.0)
}

pub fn close_value(
    snapshot: &Snapshot<'_>,
    series: MinuteSeries,
    form: Option<IvForm>,
    seen: Option<SeenIv<'_>>,
    pricing: Pricing<'_>,
) -> Option<f64> {
    let priced = || close_pricing(snapshot, pricing);
    close_value_priced(snapshot, series, (form, seen), (pricing, &priced))
}

pub fn close_value_priced(
    snapshot: &Snapshot<'_>,
    series: MinuteSeries,
    (form, seen): (Option<IvForm>, Option<SeenIv<'_>>),
    (pricing, priced): (Pricing<'_>, ClosePriced<'_>),
) -> Option<f64> {
    match series {
        MinuteSeries::AtmIv => atm_iv_priced(snapshot, (form?, seen), priced),
        _ => series_value(snapshot, series, pricing),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/iv.rs"]
mod tests;
