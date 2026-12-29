use ssp_core::archive::chain::columns::Side;
use ssp_core::candles::close_greeks::CloseGreeks;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::exchange::Exchange;
use ssp_core::feed::chain::{Cell, ChainAnswer};
use ssp_core::greeks::{Unknown, expiry_instant_ms, frame_pricing, years_between};
use ssp_core::market_table::minutes::Pricing;
use ssp_core::tables::{RiskFreeRateRow, SessionRow, rate_in_force};
use ssp_core::view::Snapshot;
use ssp_core::view::atm::{NoAtm, atm_of};
use time::Date;

const PAISE: f64 = 100.0;
const PPB: f64 = 1e9;
const MILLIS: u64 = 1_000;
const MID: &str = "the mid of the strike's bid and ask at the second, from the archive";
const OWN: &str = "our own, Black-76 on the closes of the minute that holds the second at the repo \
     rate, never FYERS's; an option whose close leaves no room for a volatility takes the other \
     side's at its strike (SRC-16)";
const NOT_TRADED: &str = "the option did not trade in the minute that holds the second";
const NO_TWO_CLOSES: &str = "no strike has a close on both sides";
const UNDER_INTRINSIC: &str = "its close is at or under what it is worth exercised, and the other \
     side of its strike has no IV either";
const OVER_UPPER_BOUND: &str = "its close is at or over the most it can be worth, and the other \
     side of its strike has no IV either";
const NO_FIT: &str =
    "no volatility gives its close, and the other side of its strike has no IV either";
const NO_CANDLE: &str = "no candle has closed by the second";
const NO_CHAIN: &str = "the day has no option chain";
const UNTRUSTED: &str = "the day's strike axis is untrusted, so no option is priced from it";
const NOT_READ: &str = "the ATM IV is read for the payoff, not for an alert's delta";
const FROM_CLOSES: &str = "the options' own, by put-call parity at the strike where the call's and \
     the put's closes are nearest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    pub code: &'static str,
    pub words: String,
}

impl Cause {
    pub fn new(code: &'static str, words: &str) -> Self {
        Self {
            code,
            words: words.to_string(),
        }
    }

    pub fn of(unknown: Unknown) -> Self {
        Self {
            code: unknown.code(),
            words: unknown.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rate {
    pub value: f64,
    pub row: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Market {
    pub ts_ms: u64,
    pub spot: Option<f64>,
    pub expiry: Option<Date>,
    pub forward: Result<f64, Cause>,
    pub rate: Result<Rate, Cause>,
    pub years: Result<f64, Cause>,
    pub ivs: Vec<(Side, i64, Result<f64, Cause>)>,
    pub atm_iv: Result<f64, Cause>,
    pub iv_source: &'static str,
    pub forward_source: Option<&'static str>,
    pub other_side: Vec<(Side, i64)>,
}

pub struct Tables<'a> {
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
    pub date: Date,
    pub exchange: Option<Exchange>,
}

impl Tables<'_> {
    pub fn rate(&self) -> Result<Rate, Cause> {
        let row = rate_in_force(self.rates, self.date).ok_or(Unknown::NoRiskFreeRate);
        let row = row.map_err(Cause::of)?;
        Ok(Rate {
            value: row.rate_ppb as f64 / PPB,
            row: row.id,
        })
    }

    pub fn close_ms(&self, expiry: Date) -> Result<u64, Cause> {
        let exchange = self.exchange.ok_or(Cause::of(Unknown::Unclassified))?;
        let close = expiry_instant_ms(expiry, exchange, self.sessions);
        close.ok_or(Cause::of(Unknown::NoSession))
    }

    pub fn years(&self, ts_ms: u64, expiry: Option<Date>) -> Result<f64, Cause> {
        let expiry = expiry.ok_or_else(|| Cause::new("no_chain", NO_CHAIN))?;
        let years = years_between(ts_ms, self.close_ms(expiry)?);
        years.ok_or(Cause::of(Unknown::Expired))
    }
}

impl Market {
    pub fn iv(&self, side: Side, strike: i64) -> Result<f64, Cause> {
        let found = self
            .ivs
            .iter()
            .find(|(at, held, _)| *at == side && *held == strike);
        let found = found.map(|(_, _, iv)| iv.clone());
        found.unwrap_or_else(|| Err(Cause::new("not_in_day", NO_CHAIN)))
    }

    pub fn takes_the_other_side(&self, side: Side, strike: i64) -> bool {
        self.other_side.contains(&(side, strike))
    }

    pub fn unpriced(ts_ms: u64, why: &Cause) -> Self {
        Self {
            ts_ms,
            spot: None,
            expiry: None,
            forward: Err(why.clone()),
            rate: Err(why.clone()),
            years: Err(why.clone()),
            ivs: Vec::new(),
            atm_iv: Err(why.clone()),
            iv_source: MID,
            forward_source: None,
            other_side: Vec::new(),
        }
    }

    pub fn of_chain(chain: &ChainAnswer, tables: &Tables<'_>) -> Self {
        let rate = tables.rate();
        let years = tables.years(chain.ts_ms, Some(chain.expiry));
        let forward = chain.forward_paise.map(|forward| forward as f64 / PAISE);
        let forward = forward.ok_or_else(|| first_cause(&rate, &years, Unknown::NoForward));
        let mut ivs = Vec::new();
        for row in &chain.strikes {
            ivs.push((Side::Call, row.strike_paise, cell_iv(&row.call)));
            ivs.push((Side::Put, row.strike_paise, cell_iv(&row.put)));
        }
        let strikes: Vec<i64> = chain.strikes.iter().map(|row| row.strike_paise).collect();
        let mut market = Self {
            ts_ms: chain.ts_ms,
            spot: chain.spot_paise.map(|spot| spot as f64 / PAISE),
            expiry: Some(chain.expiry),
            forward,
            rate,
            years,
            ivs,
            atm_iv: Err(Cause::of(Unknown::NoQuote)),
            iv_source: MID,
            forward_source: None,
            other_side: Vec::new(),
        };
        market.atm_iv = market.atm(&strikes, chain.spot_paise);
        market
    }

    pub fn of_candles(
        day: &CandleReplayDay,
        second: u64,
        tables: &Tables<'_>,
        wanted: &[(Side, i64)],
    ) -> Self {
        let Some(frame) = day.closed_by(second) else {
            return Self::unpriced(second * MILLIS, &Cause::new("no_candle", NO_CANDLE));
        };
        let ts_ms = day.second(frame) * MILLIS;
        let spot_paise = day.spot(frame).close();
        let (rate, years) = (tables.rate(), tables.years(ts_ms, day.expiry()));
        let pricing = Pricing {
            rates: tables.rates,
            sessions: tables.sessions,
        };
        let closes = CloseGreeks::at(day.days(), second, pricing);
        let forward = closes
            .pricing()
            .map(|pricing| pricing.forward_paise / PAISE);
        let forward = forward.map_err(|unknown| match (&rate, &years) {
            (Err(why), _) | (_, Err(why)) => why.clone(),
            _ => close_cause(unknown),
        });
        let at_the_money = spot_paise.and_then(|spot| atm_of(day.strikes(), spot).ok());
        let at_the_money = at_the_money.map(|position| day.strikes()[position]);
        let both = at_the_money
            .into_iter()
            .flat_map(|strike| [(Side::Call, strike), (Side::Put, strike)]);
        let (mut ivs, mut other_side) = (Vec::new(), Vec::new());
        for (side, strike) in wanted.iter().copied().chain(both) {
            let Ok(position) = day.strikes().binary_search(&strike) else {
                continue;
            };
            let own = closes.own(side, position);
            if own.is_ok_and(|own| own.other_side) {
                other_side.push((side, strike));
            }
            ivs.push((
                side,
                strike,
                own.map(|own| own.greeks.iv).map_err(close_cause),
            ));
        }
        let mut market = Self {
            ts_ms,
            spot: spot_paise.map(|spot| spot as f64 / PAISE),
            expiry: day.expiry(),
            forward,
            rate,
            years,
            ivs,
            atm_iv: Err(Cause::of(Unknown::NoQuote)),
            iv_source: OWN,
            forward_source: Some(FROM_CLOSES),
            other_side,
        };
        market.atm_iv = market.atm(day.strikes(), spot_paise);
        market
    }

    pub fn of_frame(snapshot: &Snapshot<'_>, tables: &Tables<'_>, wanted: &[(Side, i64)]) -> Self {
        let ts_ms = snapshot.timestamp_ms();
        if snapshot.columns().axis_untrusted() {
            return Self::unpriced(ts_ms, &Cause::new("axis_untrusted", UNTRUSTED));
        }
        let rate = tables.rate();
        let years = tables.years(ts_ms, Some(snapshot.expiry_date()));
        let pricing = frame_pricing(snapshot, tables.rates, tables.sessions);
        let forward = match &pricing {
            Ok(pricing) => Ok(pricing.forward_paise.round() / PAISE),
            Err(_) => Err(first_cause(&rate, &years, Unknown::NoForward)),
        };
        let ivs = wanted.iter().filter_map(|(side, strike)| {
            let position = snapshot.position_of(*strike)?;
            let greeks = pricing.as_ref().map_err(|unknown| *unknown);
            let greeks = greeks.and_then(|pricing| pricing.greeks(snapshot, *side, position));
            Some((
                *side,
                *strike,
                greeks.map(|greeks| greeks.iv).map_err(Cause::of),
            ))
        });
        Self {
            ts_ms,
            spot: snapshot.spot().map(|spot| spot as f64 / PAISE),
            expiry: Some(snapshot.expiry_date()),
            forward,
            rate,
            years,
            ivs: ivs.collect(),
            atm_iv: Err(Cause::new("not_read", NOT_READ)),
            iv_source: MID,
            forward_source: None,
            other_side: Vec::new(),
        }
    }

    fn atm(&self, strikes: &[i64], spot_paise: Option<i64>) -> Result<f64, Cause> {
        let spot = spot_paise.ok_or(Cause::of(Unknown::NoForward))?;
        let position = atm_of(strikes, spot).map_err(|no_atm| match no_atm {
            NoAtm::OffAxis => Cause::new(no_atm.code(), no_atm.words()),
            NoAtm::NoSpot | NoAtm::NoStrikes => Cause::of(Unknown::NoQuote),
        })?;
        let strike = strikes[position];
        let call = self.iv(Side::Call, strike)?;
        let put = self.iv(Side::Put, strike)?;
        Ok((call + put) / 2.0)
    }
}

fn close_cause(unknown: Unknown) -> Cause {
    let words = match unknown {
        Unknown::NoQuote => NOT_TRADED,
        Unknown::NoForward => NO_TWO_CLOSES,
        Unknown::UnderIntrinsic => UNDER_INTRINSIC,
        Unknown::OverUpperBound => OVER_UPPER_BOUND,
        Unknown::Solver => NO_FIT,
        _ => return Cause::of(unknown),
    };
    Cause::new(unknown.code(), words)
}

fn first_cause(rate: &Result<Rate, Cause>, years: &Result<f64, Cause>, last: Unknown) -> Cause {
    match (rate, years) {
        (Err(why), _) | (_, Err(why)) => why.clone(),
        _ => Cause::of(last),
    }
}

fn cell_iv(cell: &Cell) -> Result<f64, Cause> {
    match &cell.greeks {
        Some(Ok(greeks)) => Ok(greeks.iv),
        Some(Err(unknown)) => Err(Cause::of(*unknown)),
        None => Err(Cause::of(Unknown::NoQuote)),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/payoff_market.rs"]
mod tests;
