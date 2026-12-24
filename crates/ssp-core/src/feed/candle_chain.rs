use super::FeedError;
use super::candle_files::CandleFiles;
use super::chain::Strikes;
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::header::ist_date;
use crate::archive::layout::Underlying;
use crate::candles::close_greeks::{CandleGreeks, SideGreeks};
use crate::candles::frame::Cell;
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::read::read_chain;
use crate::candles::replay_day::{CandleDayError, CandleReplayDay};
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::market_table::minutes::Pricing;
use crate::view::atm::{NoAtm, atm_of};
use std::ops::Range;
use time::Date;

const MILLIS: u64 = 1_000;
const MINUTE_MS: u64 = 60_000;
const PERCENT: f64 = 100.0;
const LAST_PRICES: [Column; 1] = [Column::Price(PriceField::Ltp)];
pub const NOT_COMPUTED: &str = "not_computed";

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CandleLeg {
    pub cell: Cell,
    pub greeks: Option<SideGreeks>,
    pub not_computed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandleChainRow {
    pub strike_paise: i64,
    pub call: CandleLeg,
    pub put: CandleLeg,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandleChain {
    pub ts_ms: u64,
    pub expiry: Date,
    pub spot_paise: Option<i64>,
    pub vix_x100: Option<i64>,
    pub strikes: Vec<CandleChainRow>,
    pub refused_frames: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ChainAsk {
    pub ts_ms: u64,
    pub strikes: Strikes,
    pub greeks: bool,
}

impl CandleFiles {
    pub fn chain_at(
        &self,
        name: &str,
        ask: ChainAsk,
        pricing: Pricing<'_>,
    ) -> Result<CandleChain, FeedError> {
        let date = ist_date(ask.ts_ms)
            .ok_or_else(|| FeedError::BadTime(format!("{} is out of range", ask.ts_ms)))?;
        if let Some(underlying) = Underlying::from_name(name)
            .filter(|_| exchange_of(UnderlyingKind::Index, name).is_some())
        {
            return self.index_chain(underlying, date, ask, pricing);
        }
        if exchange_of(UnderlyingKind::Index, name).is_some() {
            return Err(FeedError::BadRequest(format!(
                "{name} has no option chain here"
            )));
        }
        self.stock_chain(name, date, ask)
    }

    pub fn holds_chain_day(&self, name: &str, date: Date) -> bool {
        let kind = match exchange_of(UnderlyingKind::Index, name) {
            Some(_) => UnderlyingKind::Index,
            None => UnderlyingKind::Stock,
        };
        exchange_of(kind, name).is_some_and(|exchange| {
            self.root
                .join(chain_place(exchange, name, date).relative())
                .is_file()
        })
    }

    fn index_chain(
        &self,
        underlying: Underlying,
        date: Date,
        ask: ChainAsk,
        pricing: Pricing<'_>,
    ) -> Result<CandleChain, FeedError> {
        let name = underlying.name();
        let day = match CandleReplayDay::open_index(&self.root, underlying, date, &LAST_PRICES) {
            Ok(day) => day,
            Err(CandleDayError::Missing { .. }) => return Err(no_file(name, date)),
            Err(error) => return Err(FeedError::SourceRefused(error.to_string())),
        };
        let expiry = match (day.has_chain(), day.expiry()) {
            (true, Some(expiry)) => expiry,
            _ => {
                return Err(FeedError::NoData(format!(
                    "{name} has a spot and no chain on {date}"
                )));
            }
        };
        let second = ask.ts_ms / MILLIS;
        let frame = day
            .closed_by(second)
            .ok_or_else(|| no_minute(name, ask.ts_ms))?;
        let spot = day.spot(frame).close();
        let range = window(day.strikes(), spot, ask.strikes)?;
        let greeks = ask
            .greeks
            .then(|| CandleGreeks::at(day.days(), second, pricing));
        let leg = |side: Side, position: usize| {
            let cell = day.leg(frame, side, position).unwrap_or_default();
            CandleLeg {
                cell,
                greeks: greeks
                    .as_ref()
                    .map(|greeks| greeks.side(cell, side, position)),
                not_computed: false,
            }
        };
        Ok(CandleChain {
            ts_ms: day.second(frame) * MILLIS,
            expiry,
            spot_paise: spot,
            vix_x100: day.vix(frame).close(),
            strikes: range
                .map(|position| CandleChainRow {
                    strike_paise: day.strikes()[position],
                    call: leg(Side::Call, position),
                    put: leg(Side::Put, position),
                })
                .collect(),
            refused_frames: day.refused().values().sum(),
        })
    }

    fn stock_chain(&self, name: &str, date: Date, ask: ChainAsk) -> Result<CandleChain, FeedError> {
        let exchange = exchange_of(UnderlyingKind::Stock, name)
            .ok_or_else(|| FeedError::UnknownSecurity(format!("{name} is no underlying")))?;
        let place = chain_place(exchange, name, date);
        if !self.is_held(&place.relative())? {
            return Err(no_file(name, date));
        }
        let chain = read_chain(&self.root, &place).map_err(|error| {
            FeedError::SourceRefused(format!(
                "{} is refused: {error}",
                place.relative().display()
            ))
        })?;
        let frames = &chain.reading.frames;
        let at = frames.partition_point(|frame| frame.timestamp_ms + MINUTE_MS <= ask.ts_ms);
        let frame = at
            .checked_sub(1)
            .and_then(|at| frames.get(at))
            .ok_or_else(|| no_minute(name, ask.ts_ms))?;
        let spot = frame.spot.close();
        let range = stock_window(name, &frame.strikes, spot, ask.strikes)?;
        let leg = |cell: Cell| {
            let read = SideGreeks {
                iv: cell.iv().map(|iv| iv / PERCENT),
                delta: cell.delta(),
                ..SideGreeks::default()
            };
            CandleLeg {
                cell,
                greeks: ask.greeks.then_some(read),
                not_computed: ask.greeks
                    && cell.exists()
                    && (read.iv.is_none() || read.delta.is_none()),
            }
        };
        Ok(CandleChain {
            ts_ms: frame.timestamp_ms + MINUTE_MS,
            expiry: chain.header.expiry_date,
            spot_paise: spot,
            vix_x100: frame.vix.close(),
            strikes: range
                .map(|position| CandleChainRow {
                    strike_paise: frame.strikes[position],
                    call: leg(frame.calls.get(position).copied().unwrap_or_default()),
                    put: leg(frame.puts.get(position).copied().unwrap_or_default()),
                })
                .collect(),
            refused_frames: chain.reading.refused_frames(),
        })
    }
}

fn chain_place(exchange: crate::exchange::Exchange, name: &str, date: Date) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment: Segment::Chain,
        exchange,
        folder: Some(folder_name(name)),
        date,
    }
}

fn stock_window(
    name: &str,
    strikes: &[i64],
    spot: Option<i64>,
    asked: Strikes,
) -> Result<Range<usize>, FeedError> {
    let outside = spot
        .filter(|_| asked != Strikes::All)
        .filter(|spot| atm_of(strikes, *spot) == Err(NoAtm::OffAxis));
    match (outside, strikes) {
        (Some(spot), [lowest, .., highest]) => Err(FeedError::NoData(format!(
            "{name}'s cash price of {spot} paise lies outside the strikes listed that day, {lowest} to {highest} paise, so no strike is at the money. This happens before a split or bonus: the cash candles are adjusted for it and the strikes are not. Ask strikes=all and choose the strikes by price"
        ))),
        _ => window(strikes, spot, asked),
    }
}

fn window(strikes: &[i64], spot: Option<i64>, asked: Strikes) -> Result<Range<usize>, FeedError> {
    let width = strikes.len();
    let Strikes::Atm(count) = asked else {
        return Ok(0..width);
    };
    let spot = spot.ok_or_else(|| FeedError::NoData("no spot to find the money by".to_string()))?;
    let atm = atm_of(strikes, spot).map_err(|refusal| match refusal {
        NoAtm::OffAxis => FeedError::NoData(NoAtm::OffAxis.words().to_string()),
        _ => FeedError::NoData("no spot to find the money by".to_string()),
    })?;
    let past = atm.saturating_add(count).saturating_add(1);
    Ok(atm.saturating_sub(count)..past.min(width))
}

fn no_file(name: &str, date: Date) -> FeedError {
    FeedError::NoData(format!(
        "the candle files hold no chain of {name} on {date}"
    ))
}

fn no_minute(name: &str, ts_ms: u64) -> FeedError {
    FeedError::NoData(format!("no minute of {name}'s chain had closed by {ts_ms}"))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_chain.rs"]
mod tests;
