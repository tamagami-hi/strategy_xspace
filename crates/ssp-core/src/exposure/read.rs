use super::holding::Contract;
use crate::archive::chain::columns::{PriceField, Side};
use crate::archive::matrix::columns::Leg;
use crate::candles::iv::{CandleIv, IvForm};
use crate::greeks::{FramePricing, Greeks, PriceBasis, black76, frame_pricing_by, usable_mid};
use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::view::matrix::MatrixSnapshot;
use crate::view::{Holds, Snapshot, View};
use time::Date;

const FUTURE_DELTA: f64 = 1.0;
const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy)]
pub enum ReadBasis<'a> {
    Quotes,
    Minutes {
        form: Option<IvForm>,
        iv: Option<&'a CandleIv>,
    },
}

impl ReadBasis<'_> {
    fn price_basis(&self) -> PriceBasis {
        match self {
            Self::Quotes => PriceBasis::Mid,
            Self::Minutes { .. } => PriceBasis::Close,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Read {
    pub second: u64,
    pub mid: f64,
    pub forward: f64,
    pub years: f64,
    pub sigma: f64,
    pub delta: f64,
    pub gamma: f64,
    pub theta: f64,
    pub vega: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastTraded {
    pub second: u64,
    pub ltp: Option<i64>,
}

pub fn pricing_at<D: Holds>(
    view: &View<'_, D>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
    basis: ReadBasis<'_>,
) -> Option<FramePricing> {
    frame_pricing_by(&view.latest()?, rates, sessions, basis.price_basis()).ok()
}

fn minute_greeks(
    chain: &Snapshot<'_>,
    pricing: &FramePricing,
    (side, position): (Side, usize),
    (form, iv): (Option<IvForm>, Option<&CandleIv>),
) -> Option<Greeks> {
    match form? {
        IvForm::Fyers => {}
        _ => return pricing.greeks(chain, side, position).ok(),
    }
    let strike = chain.strikes()[position];
    let sigma = iv?.at(chain.second(), strike, side)?;
    let forward = pricing.forward_paise / PAISE;
    let values = black76(
        side,
        forward,
        strike as f64 / PAISE,
        pricing.years,
        pricing.rate,
        sigma,
    )
    .ok()?;
    Some(Greeks {
        iv: sigma,
        delta: values.delta,
        gamma: values.gamma,
        theta: values.theta,
        vega: values.vega,
        rho: values.rho,
    })
}

fn priced(
    chain: &Snapshot<'_>,
    pricing: &FramePricing,
    (side, position): (Side, usize),
    basis: ReadBasis<'_>,
) -> Option<(f64, Greeks)> {
    match basis {
        ReadBasis::Quotes => Some((
            usable_mid(chain, side, position)?,
            pricing.greeks(chain, side, position).ok()?,
        )),
        ReadBasis::Minutes { form, iv } => {
            let close = chain.price(side, PriceField::Ltp, position)?;
            let greeks = minute_greeks(chain, pricing, (side, position), (form, iv))?;
            Some((close as f64, greeks))
        }
    }
}

pub fn read_contract<D: Holds>(
    view: &View<'_, D>,
    pricing: Option<&FramePricing>,
    contract: &Contract,
    basis: ReadBasis<'_>,
) -> Option<Read> {
    match contract {
        Contract::Option {
            side,
            strike,
            expiry,
        } => {
            let chain = view
                .latest()
                .filter(|chain| chain.expiry_date() == *expiry)?;
            let pricing = pricing?;
            let position = chain.position_of(*strike)?;
            let (mid, greeks) = priced(&chain, pricing, (*side, position), basis)?;
            Some(Read {
                second: chain.second(),
                mid,
                forward: pricing.forward_paise,
                years: pricing.years,
                sigma: greeks.iv,
                delta: greeks.delta,
                gamma: greeks.gamma,
                theta: greeks.theta,
                vega: greeks.vega,
            })
        }
        Contract::Quoted {
            kind,
            symbol,
            expiry,
        } => quoted_read(&view.matrix_latest(*kind)?, symbol, *expiry, basis),
    }
}

pub(super) fn leg_of(
    snapshot: &MatrixSnapshot<'_>,
    row: usize,
    expiry: Option<Date>,
) -> Option<Leg> {
    match expiry {
        Some(expiry) => snapshot.leg_of(row, expiry),
        None => Some(Leg::Spot),
    }
}

fn quoted_price(
    snapshot: &MatrixSnapshot<'_>,
    row: usize,
    leg: Leg,
    basis: ReadBasis<'_>,
) -> Option<f64> {
    if let ReadBasis::Minutes { .. } = basis {
        return snapshot
            .price(row, leg, PriceField::Ltp)
            .map(|close| close as f64);
    }
    let bid = snapshot.price(row, leg, PriceField::Bid)?;
    let ask = snapshot.price(row, leg, PriceField::Ask)?;
    (bid > 0 && ask > 0 && ask >= bid).then(|| (bid + ask) as f64 / 2.0)
}

fn quoted_read(
    snapshot: &MatrixSnapshot<'_>,
    symbol: &str,
    expiry: Option<Date>,
    basis: ReadBasis<'_>,
) -> Option<Read> {
    let row = snapshot.row_of(symbol)?;
    let leg = leg_of(snapshot, row, expiry)?;
    let mid = quoted_price(snapshot, row, leg, basis)?;
    Some(Read {
        second: snapshot.second(),
        mid,
        forward: mid,
        years: 0.0,
        sigma: 0.0,
        delta: FUTURE_DELTA,
        gamma: 0.0,
        theta: 0.0,
        vega: 0.0,
    })
}

pub fn frame_second<D: Holds>(view: &View<'_, D>, contract: &Contract) -> Option<u64> {
    match contract {
        Contract::Option { .. } => view.latest().map(|chain| chain.second()),
        Contract::Quoted { kind, .. } => view.matrix_latest(*kind).map(|day| day.second()),
    }
}

fn last_traded<D: Holds>(view: &View<'_, D>, contract: &Contract) -> Option<LastTraded> {
    match contract {
        Contract::Option {
            side,
            strike,
            expiry,
        } => {
            let chain = view.latest()?;
            let ltp = chain
                .position_of(*strike)
                .filter(|_| chain.expiry_date() == *expiry)
                .and_then(|position| chain.price(*side, PriceField::Ltp, position));
            Some(LastTraded {
                second: chain.second(),
                ltp,
            })
        }
        Contract::Quoted {
            kind,
            symbol,
            expiry,
        } => {
            let day = view.matrix_latest(*kind)?;
            let ltp = day.row_of(symbol).and_then(|row| {
                let leg = leg_of(&day, row, *expiry)?;
                day.price(row, leg, PriceField::Ltp)
            });
            Some(LastTraded {
                second: day.second(),
                ltp,
            })
        }
    }
}

pub fn closing_value<D: Holds>(
    view: &mut View<'_, D>,
    contract: &Contract,
    close: u64,
    from: u64,
) -> Option<i64> {
    let mut at = close;
    loop {
        view.advance(at);
        let found = last_traded(view, contract)?;
        if found.second < from {
            return None;
        }
        if found.ltp.is_some() {
            return found.ltp;
        }
        at = found.second.checked_sub(1)?;
    }
}
