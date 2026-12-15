use super::expressions::{chain_side, matrix_leg, matrix_of, pick_of, straddle_of};
use super::strategy::{Moment, Strategy};
use crate::archive::chain::columns::{PriceField as ChainPrice, QuantityField as ChainQuantity};
use crate::backtest::vix::{CANONICAL_SOURCE, VixDay};
use crate::clock::unix_second;
use crate::expr::{
    Bar, DayRange, Greek, IvRange, LegField, Market, MinuteSeries, OptionRef, PriceField,
    QuantityField, Side, Since, Source, StraddleRef, Strike,
};
use crate::greeks::{FramePricing, Unknown, frame_pricing};
use crate::registry::minutes::{Pricing, earlier_days, minute_value, session_minutes};
use crate::results::settings::DayOfWeek;
use crate::sim::book::Sim;
use crate::spec::document::Action;
use crate::tables::rate_in_force;
use crate::view::bars::BAR_ORIGIN;
use crate::view::matrix::MatrixSnapshot;
use crate::view::vwap::MINUTE;
use crate::view::wave_pricing::DayPricing;
use crate::view::{Holds, Snapshot, View};
use std::collections::BTreeMap;
use time::macros::time;

const VIX_SCALE: f64 = 100.0;

pub(super) struct RunMarket<'s, 'a, 'r, 'm, D> {
    pub(super) strategy: &'s Strategy<'a>,
    pub(super) view: &'s View<'r, D>,
    pub(super) sim: &'s Sim<'m>,
    pub(super) now: Moment,
    pub(super) tracks: &'s [Option<usize>],
    pub(super) previous: &'s BTreeMap<Source, DayRange>,
    pub(super) named_vix: &'s [(String, VixDay)],
}

fn chain_price(field: PriceField) -> ChainPrice {
    match field {
        PriceField::Ltp => ChainPrice::Ltp,
        PriceField::Bid => ChainPrice::Bid,
        PriceField::Ask => ChainPrice::Ask,
    }
}

fn chain_quantity(field: QuantityField) -> ChainQuantity {
    match field {
        QuantityField::Oi => ChainQuantity::Oi,
        QuantityField::Volume => ChainQuantity::Volume,
    }
}

pub(super) fn position(snapshot: &Snapshot<'_>, option: &OptionRef) -> Option<usize> {
    match option.strike {
        Strike::Exact(paise) => snapshot.position_of(paise),
        Strike::Atm(offset) => {
            let found = i64::try_from(snapshot.atm()?).ok()? + i64::from(offset);
            usize::try_from(found)
                .ok()
                .filter(|position| *position < snapshot.strikes().len())
        }
    }
}

impl<D: Holds> RunMarket<'_, '_, '_, '_, D> {
    fn matrix(&self) -> Option<(MatrixSnapshot<'_>, usize)> {
        let (kind, symbol) = matrix_of(self.strategy.rules.document);
        let matrix = self.view.matrix_latest(kind)?;
        let row = matrix.row_of(symbol)?;
        Some((matrix, row))
    }

    fn matrix_then(&self, second: u64) -> Option<(MatrixSnapshot<'_>, usize)> {
        let (kind, symbol) = matrix_of(self.strategy.rules.document);
        let matrix = self.view.matrix_at(kind, second)?;
        let row = matrix.row_of(symbol)?;
        Some((matrix, row))
    }

    fn oi_then(&self, source: &Source, second: u64) -> Option<u64> {
        match source {
            Source::Option(option) => {
                let now = self.view.latest()?;
                let strike = now.strikes()[position(&now, option)?];
                let then = self.view.at(second)?;
                let found = then.position_of(strike)?;
                Some(then.quantity(chain_side(option.side), ChainQuantity::Oi, found))
            }
            _ => {
                let (matrix, row) = self.matrix_then(second)?;
                matrix.quantity(row, matrix_leg(source)?, ChainQuantity::Oi)
            }
        }
    }

    fn priced(&self, snapshot: &Snapshot<'_>) -> Result<FramePricing, Unknown> {
        let stamp = snapshot.timestamp_ms();
        let held = self.strategy.frame_pricing.get();
        if let Some((_, pricing)) = held.filter(|(at, _)| *at == stamp) {
            return pricing;
        }
        let rules = &self.strategy.rules;
        let pricing = match self.shared(snapshot) {
            Some(day) => day.pricing(snapshot, self.inputs()),
            None => frame_pricing(snapshot, rules.risk_free_rates, rules.sessions),
        };
        self.strategy.frame_pricing.set(Some((stamp, pricing)));
        pricing
    }

    fn shared(&self, snapshot: &Snapshot<'_>) -> Option<&DayPricing> {
        self.view.shared_pricing(snapshot)
    }

    pub(super) fn inputs(&self) -> Pricing<'_> {
        let rules = &self.strategy.rules;
        Pricing {
            rates: rules.risk_free_rates,
            sessions: rules.sessions,
        }
    }

    fn signed_price(&self, index: u16) -> Option<i64> {
        let position = self.sim.position(index)?;
        let (_, ltp) = position.last_ltp?;
        let leg = self.strategy.rules.document.leg_at(usize::from(index))?;
        Some(match leg.action {
            Action::Sell => ltp,
            Action::Buy => -ltp,
        })
    }
}

impl<D: Holds> Market for RunMarket<'_, '_, '_, '_, D> {
    fn price(&self, source: &Source, field: PriceField) -> Option<i64> {
        let chain = self.view.has_chain();
        match source {
            Source::Spot if chain && field == PriceField::Ltp => self.view.latest()?.spot(),
            Source::Option(option) => {
                let snapshot = self.view.latest()?;
                let at = position(&snapshot, option)?;
                let side = chain_side(option.side);
                let volume = snapshot.held_quantity(side, ChainQuantity::Volume, at);
                let untraded = field == PriceField::Ltp && volume == Some(0);
                snapshot
                    .price(side, chain_price(field), at)
                    .filter(|_| !untraded)
            }
            _ => {
                let (matrix, row) = self.matrix()?;
                matrix.traded_price(row, matrix_leg(source)?, chain_price(field))
            }
        }
    }

    fn quantity(&self, source: &Source, field: QuantityField) -> Option<u64> {
        match source {
            Source::Option(option) => {
                let snapshot = self.view.latest()?;
                let at = position(&snapshot, option)?;
                Some(snapshot.quantity(chain_side(option.side), chain_quantity(field), at))
            }
            _ => {
                let (matrix, row) = self.matrix()?;
                matrix.quantity(row, matrix_leg(source)?, chain_quantity(field))
            }
        }
    }

    fn greek(&self, option: &OptionRef, greek: Greek) -> Option<f64> {
        if self.strategy.candle_frames.is_some() {
            return self.candle_greek(option, greek);
        }
        let snapshot = self.view.latest()?;
        let at = position(&snapshot, option)?;
        let pricing = self.priced(&snapshot).ok()?;
        self.strategy
            .risk_free_rate
            .set(Some(pricing.risk_free_rate_id));
        let side = chain_side(option.side);
        let greeks = match self.shared(&snapshot) {
            Some(day) => day.greeks(&snapshot, side, at, self.inputs()),
            None => pricing.greeks(&snapshot, side, at),
        };
        let greeks = greeks.ok()?;
        Some(match greek {
            Greek::Iv => greeks.iv,
            Greek::Delta => greeks.delta,
        })
    }

    fn straddle(&self, reference: StraddleRef) -> Option<i64> {
        self.view.latest()?.straddle_by(pick_of(reference))
    }

    fn straddle_vwap(&self, strike: Strike) -> Option<f64> {
        let of = straddle_of(strike)?;
        self.view.straddle_vwap_by(of, self.now.second)
    }

    fn vix(&self, origin: Option<&str>) -> Option<f64> {
        let filter = self.strategy.rules.document.filters.vix.as_ref();
        let own = filter.and_then(|vix| vix.origin.as_deref());
        let own = own.unwrap_or(CANONICAL_SOURCE);
        let name = origin.unwrap_or(CANONICAL_SOURCE);
        let scaled = if name == own || self.strategy.candle_frames.is_some() {
            self.now.vix
        } else {
            let named = self.named_vix.iter().find(|(named, _)| named == name);
            named.and_then(|(_, day)| day.at_or_before(self.now.second))
        };
        scaled.map(|vix| vix as f64 / VIX_SCALE)
    }

    fn leg(&self, id: &str, field: LegField) -> Option<i64> {
        let document = self.strategy.rules.document;
        let index = document.every_leg().position(|leg| leg.id == id)?;
        let position = self.sim.position(u16::try_from(index).ok()?)?;
        let (_, ltp) = position.last_ltp?;
        match field {
            LegField::Premium => Some(ltp),
            LegField::Pnl => position.pnl_at(ltp),
        }
    }

    fn combined_premium(&self) -> Option<i64> {
        let mut open = self.sim.positions().iter().peekable();
        open.peek()?;
        open.try_fold(0i64, |sum, position| {
            sum.checked_add(self.signed_price(position.leg)?)
        })
    }

    fn mtm(&self) -> Option<i64> {
        let realised = self.strategy.cycle_realised(self.now.realised)?;
        self.sim
            .positions()
            .iter()
            .try_fold(realised, |sum, position| {
                sum.checked_add(position.pnl_at(position.last_ltp?.1)?)
            })
    }

    fn time(&self) -> u32 {
        let midnight = unix_second(self.strategy.rules.date, time!(00:00));
        self.now.second.saturating_sub(midnight) as u32
    }

    fn dte(&self) -> Option<i64> {
        self.strategy.rules.chosen_dte().map(i64::from)
    }

    fn weekday(&self) -> &'static str {
        DayOfWeek::of(self.strategy.rules.date).name()
    }

    fn closed_bar(&self, feed: usize, index: usize) -> Option<Bar> {
        let track = (*self.tracks.get(feed)?)?;
        let bars = self.view.bars(track)?;
        bars.get(index).map(super::expressions::bar_of)
    }

    fn vwap(&self, feed: usize, second: u64) -> Option<f64> {
        let track = (*self.tracks.get(feed)?)?;
        self.view.vwap_by(track, second)
    }

    fn previous_day(&self, source: &Source) -> Option<DayRange> {
        self.previous.get(source).copied()
    }

    fn oi_at(&self, source: &Source, since: Since) -> Option<u64> {
        let now = self.now.second;
        match since {
            Since::DayOpen => {
                let open = self.strategy.rules.session_open;
                (open..=now).find_map(|second| self.oi_then(source, second))
            }
            Since::Ago(seconds) => {
                let then = now.checked_sub(u64::from(seconds))?;
                let (first, _) = self.view.bounds()?;
                (first..=then)
                    .rev()
                    .find_map(|second| self.oi_then(source, second))
            }
        }
    }

    fn chain_width(&self) -> usize {
        self.view
            .latest()
            .map_or(0, |snapshot| snapshot.strikes().len())
    }

    fn atm_position(&self) -> Option<usize> {
        self.view.latest()?.atm()
    }

    fn chain_quantity(&self, position: usize, side: Side, field: QuantityField) -> Option<u64> {
        let snapshot = self.view.latest()?;
        (position < snapshot.strikes().len())
            .then(|| snapshot.quantity(chain_side(side), chain_quantity(field), position))
    }

    fn atm_iv_closes(&self, days: usize) -> Option<IvRange> {
        let rules = &self.strategy.rules;
        let rows = rules.market_rows;
        let known: Vec<f64> = rows
            .iter()
            .rev()
            .filter(|row| row.date < rules.date)
            .filter_map(|row| row.atm_iv_close)
            .take(days)
            .collect();
        (known.len() == days && days > 0).then(|| IvRange {
            min: known.iter().copied().fold(f64::INFINITY, f64::min),
            max: known.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    }

    fn minute(&self, series: MinuteSeries, minute: u32) -> Option<f64> {
        let rules = &self.strategy.rules;
        let start = unix_second(rules.date, BAR_ORIGIN) + u64::from(minute) * MINUTE;
        if start + MINUTE > self.now.second {
            return None;
        }
        if self.strategy.candle_frames.is_some() {
            return self.candle_minute(series, start);
        }
        let pricing = Pricing {
            rates: rules.risk_free_rates,
            sessions: rules.sessions,
        };
        let value = minute_value(self.view, series, start, pricing)?;
        if series == MinuteSeries::AtmIv {
            let rate = rate_in_force(rules.risk_free_rates, rules.date);
            self.strategy.risk_free_rate.set(rate.map(|row| row.id));
        }
        Some(value)
    }

    fn earlier_minutes(&self, series: MinuteSeries, days: usize) -> Option<Vec<Vec<Option<f64>>>> {
        let rules = &self.strategy.rules;
        let minutes = u16::try_from(self.session_minutes()?).ok()?;
        earlier_days(rules.minute_rows, rules.date, series, days, minutes)
    }

    fn session_minutes(&self) -> Option<u32> {
        let rules = &self.strategy.rules;
        let (_, name) = matrix_of(rules.document);
        session_minutes(rules.sessions, name, rules.date).map(u32::from)
    }

    fn session_open(&self) -> Option<u32> {
        let rules = &self.strategy.rules;
        let midnight = unix_second(rules.date, time!(00:00));
        let open = rules.session_open.checked_sub(midnight)?;
        u32::try_from(open).ok()
    }

    fn session_seconds_per_year(&self) -> Option<f64> {
        let rules = &self.strategy.rules;
        let close = unix_second(rules.date, rules.session_close);
        let seconds = close.checked_sub(rules.session_open)?;
        Some(rules.expressions?.sessions_per_year.ok()? * seconds as f64)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/run_market.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/straddle_flip.rs"]
mod flip_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/straddle_bars.rs"]
mod straddle_bar_tests;
