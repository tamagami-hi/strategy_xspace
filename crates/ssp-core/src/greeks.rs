use crate::archive::chain::columns::{PriceField, Side};
use crate::clock::unix_second;
use crate::exchange::{Exchange, exchange_of};
use crate::tables::{InstrumentKind, RiskFreeRateRow, SessionRow, rate_in_force, session_for};
use crate::view::Snapshot;
use blackscholes::lets_be_rational::implied_volatility_from_a_transformed_rational_guess;
use time::Date;

pub mod lanes;
pub mod premium;

pub const MS_PER_YEAR: f64 = 365.0 * 86_400_000.0;
const DAYS_PER_YEAR: f64 = 365.0;
const PPB: f64 = 1e9;
const PAISE: f64 = 100.0;
const ABOVE_MAXIMUM: f64 = f64::MAX;
const NORMAL_NUMERATOR: [f64; 7] = [
    0.035_262_496_599_891_1,
    0.700_383_064_443_688,
    6.373_962_203_531_65,
    33.912_866_078_383,
    112.079_291_497_871,
    221.213_596_169_931,
    220.206_867_912_376,
];
const NORMAL_DENOMINATOR: [f64; 8] = [
    0.088_388_347_648_318_4,
    1.755_667_163_182_64,
    16.064_177_579_207,
    86.780_732_202_946_1,
    296.564_248_779_674,
    637.333_633_378_831,
    793.826_512_519_948,
    440.413_735_824_752,
];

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
    #[cfg(test)]
    pricings::note();
    let row = rate_in_force(rates, chain.date()).ok_or(Unknown::NoRiskFreeRate)?;
    let rate = row.rate_ppb as f64 / PPB;
    let held = chain.underlying_kind();
    let exchange = exchange_of(held, chain.underlying().name()).ok_or(Unknown::Unclassified)?;
    let kind = InstrumentKind::option_on(held);
    let expiry_ms = option_expiry_ms(chain.expiry_date(), (exchange, kind), sessions)
        .ok_or(Unknown::NoSession)?;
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
        self.at_iv(side, strike, iv)
    }

    pub fn at_iv(&self, side: Side, strike: f64, iv: f64) -> Result<Greeks, Unknown> {
        let forward = self.forward_paise / PAISE;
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
    option_expiry_ms(expiry, (exchange, InstrumentKind::IndexOption), sessions)
}

pub fn option_expiry_ms(
    expiry: Date,
    (exchange, kind): (Exchange, InstrumentKind),
    sessions: &[SessionRow],
) -> Option<u64> {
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
    let undiscounted = price * (rate * years).exp();
    let iv = implied_volatility_from_a_transformed_rational_guess(
        undiscounted,
        forward,
        strike,
        years,
        theta_of(side),
    );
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
    let spread = sigma * years.sqrt();
    if !(spread.is_finite() && spread > 0.0) {
        return Err(Unknown::Solver);
    }
    let d1 = ((forward / strike).ln() + spread * spread / 2.0) / spread;
    let d2 = d1 - spread;
    let discount = (-rate * years).exp();
    let density = (-d1 * d1 / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let sign = theta_of(side);
    let (near, far) = (normal(sign * d1), normal(sign * d2));
    let price = (sign * discount * (forward * near - strike * far)).max(0.0);
    let decay = forward * sigma * discount * density / (2.0 * years.sqrt());
    let carry = sign * rate * discount * (forward * near - strike * far);
    let values = Values {
        price,
        delta: sign * discount * near,
        gamma: discount * density / (forward * spread),
        theta: (carry - decay) / DAYS_PER_YEAR,
        vega: 0.01 * forward * discount * years.sqrt() * density,
        rho: -0.01 * years * price,
    };
    let finite = [values.delta, values.gamma, values.theta, values.vega]
        .iter()
        .all(|value| value.is_finite());
    (finite && price.is_finite())
        .then_some(values)
        .ok_or(Unknown::Solver)
}

fn horner(coefficients: &[f64], z: f64) -> f64 {
    coefficients
        .iter()
        .fold(0.0, |total, coefficient| total * z + coefficient)
}

fn theta_of(side: Side) -> f64 {
    match side {
        Side::Call => 1.0,
        Side::Put => -1.0,
    }
}

fn normal(x: f64) -> f64 {
    let z = x.abs();
    let tail = if z > 37.0 {
        0.0
    } else if z < 7.071_067_811_865_47 {
        let numerator = horner(&NORMAL_NUMERATOR, z);
        let denominator = horner(&NORMAL_DENOMINATOR, z);
        (-z * z / 2.0).exp() * numerator / denominator
    } else {
        let fraction = z + 1.0 / (z + 2.0 / (z + 3.0 / (z + 4.0 / (z + 0.65))));
        (-z * z / 2.0).exp() / (fraction * 2.506_628_274_631)
    };
    if x > 0.0 { 1.0 - tail } else { tail }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/greeks/candle.rs"]
mod candle_tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks_priced.rs"]
pub(crate) mod priced;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks_pricings.rs"]
pub(crate) mod pricings;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks/stock.rs"]
mod stock_tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks.rs"]
mod tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/greeks_unknown.rs"]
mod unknown_tests;
