use crate::archive::chain::columns::{PriceField, Side};
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::tables::{InstrumentKind, RiskFreeRateRow, SessionRow, rate_in_force, session_for};
use crate::view::Snapshot;
use blackscholes::{Greeks as _, ImpliedVolatility as _, Inputs, OptionType, Pricing as _};
use time::Date;

pub const MS_PER_YEAR: f64 = 365.0 * 86_400_000.0;
const CRATE_DAYS_PER_YEAR: f64 = 365.25;
const DAYS_PER_YEAR: f64 = 365.0;
const PPB: f64 = 1e9;
const PAISE: f64 = 100.0;
const ABOVE_MAXIMUM: f64 = f64::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unknown {
    #[error("no risk-free rate is in force on the day")]
    NoRiskFreeRate,
    #[error("no exchange is classified for the underlying")]
    Unclassified,
    #[error("no session is in force on the expiry date")]
    NoSession,
    #[error("the frame is at or after the expiry instant")]
    Expired,
    #[error("no strike has a usable mid on both sides")]
    NoForward,
    #[error("the strike has no bid and no ask")]
    NoQuote,
    #[error("the strike has no bid")]
    NoBid,
    #[error("the strike has no ask")]
    NoAsk,
    #[error("the strike's ask is under its bid")]
    AskUnderBid,
    #[error("the mid is at or under the option's discounted intrinsic value")]
    UnderIntrinsic,
    #[error("the mid is at or over the option's upper bound")]
    OverUpperBound,
    #[error("the solver found no volatility")]
    Solver,
}

impl Unknown {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRiskFreeRate => "no_risk_free_rate",
            Self::Unclassified => "unclassified",
            Self::NoSession => "no_session",
            Self::Expired => "expired",
            Self::NoForward => "no_forward",
            Self::NoQuote => "no_quote",
            Self::NoBid => "no_bid",
            Self::NoAsk => "no_ask",
            Self::AskUnderBid => "ask_under_bid",
            Self::UnderIntrinsic => "under_intrinsic",
            Self::OverUpperBound => "over_upper_bound",
            Self::Solver => "solver",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Values {
    pub price: f64,
    pub delta: f64,
    pub gamma: f64,
    pub theta: f64,
    pub vega: f64,
    pub rho: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Greeks {
    pub iv: f64,
    pub delta: f64,
    pub gamma: f64,
    pub theta: f64,
    pub vega: f64,
    pub rho: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePricing {
    pub rate: f64,
    pub years: f64,
    pub forward_paise: f64,
    pub risk_free_rate_id: i64,
    pub basis: PriceBasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceBasis {
    Mid,
    Close,
}

pub fn frame_pricing(
    chain: &Snapshot<'_>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> Result<FramePricing, Unknown> {
    frame_pricing_by(chain, rates, sessions, PriceBasis::Mid)
}

pub fn frame_pricing_by(
    chain: &Snapshot<'_>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
    basis: PriceBasis,
) -> Result<FramePricing, Unknown> {
    let row = rate_in_force(rates, chain.date()).ok_or(Unknown::NoRiskFreeRate)?;
    let rate = row.rate_ppb as f64 / PPB;
    let exchange = exchange_of(UnderlyingKind::Index, chain.underlying().name())
        .ok_or(Unknown::Unclassified)?;
    let expiry_ms =
        expiry_instant_ms(chain.expiry_date(), exchange, sessions).ok_or(Unknown::NoSession)?;
    let years = years_between(chain.timestamp_ms(), expiry_ms).ok_or(Unknown::Expired)?;
    let forward_paise = forward_by(chain, rate, years, basis).ok_or(Unknown::NoForward)?;
    Ok(FramePricing {
        rate,
        years,
        forward_paise,
        risk_free_rate_id: row.id,
        basis,
    })
}

impl FramePricing {
    pub fn greeks(
        &self,
        chain: &Snapshot<'_>,
        side: Side,
        position: usize,
    ) -> Result<Greeks, Unknown> {
        let mid = price_by(chain, side, position, self.basis)?;
        let strike = chain.strikes()[position] as f64;
        let forward = self.forward_paise;
        let discount = (-self.rate * self.years).exp();
        let (intrinsic, bound) = match side {
            Side::Call => ((forward - strike).max(0.0) * discount, forward * discount),
            Side::Put => ((strike - forward).max(0.0) * discount, strike * discount),
        };
        if mid <= intrinsic {
            return Err(Unknown::UnderIntrinsic);
        }
        if mid >= bound {
            return Err(Unknown::OverUpperBound);
        }
        let (forward, strike, mid) = (forward / PAISE, strike / PAISE, mid / PAISE);
        let iv = implied_volatility(side, forward, strike, self.years, self.rate, mid)?;
        let values = black76(side, forward, strike, self.years, self.rate, iv)?;
        Ok(Greeks {
            iv,
            delta: values.delta,
            gamma: values.gamma,
            theta: values.theta,
            vega: values.vega,
            rho: values.rho,
        })
    }

    pub fn atm_iv(&self, chain: &Snapshot<'_>) -> Option<f64> {
        let atm = chain.atm()?;
        let call = self.greeks(chain, Side::Call, atm).ok()?.iv;
        let put = self.greeks(chain, Side::Put, atm).ok()?.iv;
        Some((call + put) / 2.0)
    }
}

pub fn expiry_instant_ms(expiry: Date, exchange: Exchange, sessions: &[SessionRow]) -> Option<u64> {
    let kind = InstrumentKind::IndexOption;
    let row = session_for(sessions, exchange, kind, expiry)?;
    Some(unix_second(expiry, row.close_for(kind, Some(expiry), expiry)) * 1000)
}

pub fn years_between(timestamp_ms: u64, expiry_ms: u64) -> Option<f64> {
    (expiry_ms > timestamp_ms).then(|| (expiry_ms - timestamp_ms) as f64 / MS_PER_YEAR)
}

fn forward_by(chain: &Snapshot<'_>, rate: f64, years: f64, basis: PriceBasis) -> Option<f64> {
    let closest = (0..chain.strikes().len())
        .filter_map(|position| {
            let call = price_by(chain, Side::Call, position, basis).ok()?;
            let put = price_by(chain, Side::Put, position, basis).ok()?;
            Some((position, call - put))
        })
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let (position, difference) = closest;
    Some(chain.strikes()[position] as f64 + (rate * years).exp() * difference)
}

pub fn usable_mid(chain: &Snapshot<'_>, side: Side, position: usize) -> Option<f64> {
    quote_mid(chain, side, position).ok()
}

fn price_by(
    chain: &Snapshot<'_>,
    side: Side,
    position: usize,
    basis: PriceBasis,
) -> Result<f64, Unknown> {
    match basis {
        PriceBasis::Mid => quote_mid(chain, side, position),
        PriceBasis::Close => chain
            .price(side, PriceField::Ltp, position)
            .map(|close| close as f64)
            .ok_or(Unknown::NoQuote),
    }
}

fn quote_mid(chain: &Snapshot<'_>, side: Side, position: usize) -> Result<f64, Unknown> {
    mid_of(
        chain.price(side, PriceField::Bid, position),
        chain.price(side, PriceField::Ask, position),
    )
}

pub fn mid_of(bid: Option<i64>, ask: Option<i64>) -> Result<f64, Unknown> {
    let bid = bid.filter(|bid| *bid > 0);
    let ask = ask.filter(|ask| *ask > 0);
    match (bid, ask) {
        (None, None) => Err(Unknown::NoQuote),
        (None, Some(_)) => Err(Unknown::NoBid),
        (Some(_), None) => Err(Unknown::NoAsk),
        (Some(bid), Some(ask)) if ask < bid => Err(Unknown::AskUnderBid),
        (Some(bid), Some(ask)) => Ok((bid + ask) as f64 / 2.0),
    }
}

pub fn implied_volatility(
    side: Side,
    forward: f64,
    strike: f64,
    years: f64,
    rate: f64,
    price: f64,
) -> Result<f64, Unknown> {
    let inputs = inputs(side, forward, strike, years, rate, Some(price), None);
    let iv = inputs.calc_rational_iv().map_err(|_| Unknown::Solver)?;
    if iv == ABOVE_MAXIMUM {
        return Err(Unknown::OverUpperBound);
    }
    (iv.is_finite() && iv > 0.0)
        .then_some(iv)
        .ok_or(Unknown::Solver)
}

pub fn black76(
    side: Side,
    forward: f64,
    strike: f64,
    years: f64,
    rate: f64,
    sigma: f64,
) -> Result<Values, Unknown> {
    let inputs = inputs(side, forward, strike, years, rate, None, Some(sigma));
    let solved = |value: Result<f32, String>| {
        value
            .ok()
            .map(f64::from)
            .filter(|value| value.is_finite())
            .ok_or(Unknown::Solver)
    };
    let price = solved(inputs.calc_price())?;
    Ok(Values {
        price,
        delta: solved(inputs.calc_delta())?,
        gamma: solved(inputs.calc_gamma())?,
        theta: solved(inputs.calc_theta())? * CRATE_DAYS_PER_YEAR / DAYS_PER_YEAR,
        vega: solved(inputs.calc_vega())?,
        rho: -0.01 * years * price,
    })
}

fn inputs(
    side: Side,
    forward: f64,
    strike: f64,
    years: f64,
    rate: f64,
    price: Option<f64>,
    sigma: Option<f64>,
) -> Inputs {
    let option_type = match side {
        Side::Call => OptionType::Call,
        Side::Put => OptionType::Put,
    };
    Inputs::new(
        option_type,
        forward as f32,
        strike as f32,
        price.map(|price| price as f32),
        rate as f32,
        rate as f32,
        years as f32,
        sigma.map(|sigma| sigma as f32),
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/core/greeks/candle.rs"]
mod candle_tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks_priced.rs"]
pub(crate) mod priced;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks.rs"]
mod tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks_unknown.rs"]
mod unknown_tests;
