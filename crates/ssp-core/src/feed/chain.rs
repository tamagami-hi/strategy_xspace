use super::address::Origin;
use super::read_archive::walk_chain_frames;
use super::series::{Range, date_of};
use super::{Feed, FeedError};
use crate::archive::chain::columns::{Column, Side, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::header::ist_date;
use crate::archive::layout::Underlying;
use crate::greeks::{Greeks, Unknown, frame_pricing};
use crate::registry::table::Registry;
use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::view::atm::NoAtm;
use crate::view::{Snapshot, View};
use std::ops::ControlFlow;
use std::sync::Arc;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strikes {
    All,
    Atm(usize),
}

impl Strikes {
    pub fn parse(text: &str) -> Result<Self, FeedError> {
        if text == "all" {
            return Ok(Self::All);
        }
        text.strip_prefix("atm±")
            .or_else(|| text.strip_prefix("atm+-"))
            .and_then(|count| count.parse().ok())
            .map(Self::Atm)
            .ok_or_else(|| FeedError::BadRequest(format!("{text} is not all or atm±N")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainQuery {
    pub underlying: Underlying,
    pub ts_ms: u64,
    pub strikes: Strikes,
    pub greeks: bool,
    pub allow_untrusted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainWalk {
    pub underlying: Underlying,
    pub strikes: Strikes,
    pub range: Range,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub prices: Vec<(Column, Option<i64>)>,
    pub quantities: Vec<(Column, u64)>,
    pub greeks: Option<Result<Greeks, Unknown>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainRow {
    pub strike_paise: i64,
    pub call: Cell,
    pub put: Cell,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainAnswer {
    pub ts_ms: u64,
    pub spot_paise: Option<i64>,
    pub vix_x100: Option<i64>,
    pub expiry: Date,
    pub forward_paise: Option<i64>,
    pub strikes: Vec<ChainRow>,
    pub stored: bool,
    pub axis_untrusted: bool,
}

fn cell(
    chain: &Snapshot<'_>,
    side: Side,
    position: usize,
    greeks: Option<Result<Greeks, Unknown>>,
) -> Cell {
    let (mut prices, mut quantities) = (Vec::new(), Vec::new());
    for column in WIRE_ORDER {
        match column {
            Column::Price(field) => prices.push((column, chain.price(side, field, position))),
            Column::Quantity(field) => {
                quantities.push((column, chain.quantity(side, field, position)));
            }
        }
    }
    Cell {
        prices,
        quantities,
        greeks,
    }
}

fn window(chain: &Snapshot<'_>, strikes: Strikes) -> Result<std::ops::Range<usize>, NoAtm> {
    let width = chain.strikes().len();
    match strikes {
        Strikes::All => Ok(0..width),
        Strikes::Atm(count) => {
            let atm = chain.atm_or_why()?;
            let past_atm = atm.saturating_add(count).saturating_add(1);
            Ok(atm.saturating_sub(count)..past_atm.min(width))
        }
    }
}

fn answer(
    day: DayColumns,
    registry: &Registry,
    query: &ChainQuery,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
    (stored, strict): (bool, bool),
) -> Result<ChainAnswer, FeedError> {
    let axis_untrusted = day.axis_untrusted();
    let second = day.second(0);
    let mut view = View::new(Arc::new(day), registry);
    view.advance(second);
    let chain = view
        .latest()
        .ok_or_else(|| FeedError::Internal("the frame has no view".to_string()))?;
    let pricing = query.greeks.then(|| frame_pricing(&chain, rates, sessions));
    let greeks = |side: Side, position: usize| {
        pricing.as_ref().map(|pricing| {
            pricing
                .as_ref()
                .map_err(|unknown| *unknown)
                .and_then(|pricing| pricing.greeks(&chain, side, position))
        })
    };
    let positions = match (window(&chain, query.strikes), strict) {
        (Ok(positions), _) => positions,
        (Err(_), false) => 0..0,
        (Err(NoAtm::OffAxis), true) => {
            return Err(FeedError::NoData(NoAtm::OffAxis.words().to_string()));
        }
        (Err(_), true) => {
            return Err(FeedError::NoData(
                "no spot to find the money by".to_string(),
            ));
        }
    };
    let strikes = positions
        .map(|position| ChainRow {
            strike_paise: chain.strikes()[position],
            call: cell(&chain, Side::Call, position, greeks(Side::Call, position)),
            put: cell(&chain, Side::Put, position, greeks(Side::Put, position)),
        })
        .collect();
    Ok(ChainAnswer {
        ts_ms: chain.timestamp_ms(),
        spot_paise: chain.spot(),
        vix_x100: chain.vix(),
        expiry: chain.expiry_date(),
        forward_paise: pricing
            .and_then(Result::ok)
            .map(|pricing| pricing.forward_paise.round() as i64),
        strikes,
        stored,
        axis_untrusted,
    })
}

impl Feed {
    pub fn chain(
        &self,
        query: &ChainQuery,
        rates: &[RiskFreeRateRow],
        sessions: &[SessionRow],
    ) -> Result<ChainAnswer, FeedError> {
        let date = ist_date(query.ts_ms)
            .ok_or_else(|| FeedError::BadTime(format!("{} is out of range", query.ts_ms)))?;
        let (day, stored) = self.frame_day(query, date)?;
        if day.axis_untrusted() && !query.allow_untrusted {
            return Err(FeedError::AxisUntrusted(format!(
                "{date} needs allow_untrusted=1"
            )));
        }
        answer(day, &self.registry, query, rates, sessions, (stored, true))
    }

    fn frame_day(&self, query: &ChainQuery, date: Date) -> Result<(DayColumns, bool), FeedError> {
        if let Some(stored) = self.stored_source(Origin::Chain(query.underlying), date) {
            let capture = stored
                .grid()
                .captured()
                .partition_point(|(_, timestamp_ms)| *timestamp_ms <= query.ts_ms)
                .checked_sub(1)
                .ok_or_else(|| FeedError::NoData("no frame by then".to_string()))?;
            let day = stored
                .chain_at(capture, &WIRE_ORDER)
                .map_err(|error| FeedError::Internal(error.to_string()))?;
            return Ok((day, true));
        }
        let ts_ms = query.ts_ms;
        let mut found = None;
        walk_chain_frames(
            self,
            query.underlying,
            date,
            |kept| {
                let after = kept.partition_point(|frame| frame.timestamp_ms <= ts_ms);
                after.saturating_sub(1)..after
            },
            &WIRE_ORDER,
            &mut |day| {
                found = Some(day);
                ControlFlow::Break(())
            },
        )?;
        let day = found.ok_or_else(|| FeedError::NoData("no frame by then".to_string()))?;
        Ok((day, false))
    }

    pub fn walk_chain(
        &self,
        walk: &ChainWalk,
        step: &mut dyn FnMut(ChainAnswer) -> ControlFlow<()>,
    ) -> Result<(), FeedError> {
        let date = date_of(&walk.range)?;
        let query = ChainQuery {
            underlying: walk.underlying,
            ts_ms: walk.range.to_ms,
            strikes: walk.strikes,
            greeks: false,
            allow_untrusted: walk.range.allow_untrusted,
        };
        let mut failed = None;
        let stored = self.stored_source(Origin::Chain(walk.underlying), date);
        let is_stored = stored.is_some();
        let mut visit = |day: DayColumns| match answer(
            day,
            &self.registry,
            &query,
            &[],
            &[],
            (is_stored, false),
        ) {
            Ok(chain) => step(chain),
            Err(error) => {
                failed = Some(error);
                ControlFlow::Break(())
            }
        };
        let (from_ms, to_ms) = (walk.range.from_ms, walk.range.to_ms);
        match &stored {
            Some(source) => {
                let captured = source.grid().captured();
                let first = captured.partition_point(|(_, at)| *at < from_ms);
                let last = captured.partition_point(|(_, at)| *at <= to_ms);
                source
                    .walk_chain(first..last, &WIRE_ORDER, &mut visit)
                    .map_err(|error| FeedError::Internal(error.to_string()))?;
            }
            None => walk_chain_frames(
                self,
                walk.underlying,
                date,
                |kept| {
                    kept.partition_point(|frame| frame.timestamp_ms < from_ms)
                        ..kept.partition_point(|frame| frame.timestamp_ms <= to_ms)
                },
                &WIRE_ORDER,
                &mut visit,
            )?,
        }
        failed.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/chain.rs"]
mod tests;
