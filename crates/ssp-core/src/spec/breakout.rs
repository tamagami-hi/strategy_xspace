use super::document::{
    BreakoutKind, BreakoutSide, BreakoutSource, Buffer, CheckOn, Document, Entry, Leg, LegStrike,
    RangeBreakout, RangeStop, Underlying,
};
use super::levels::ONE;
use super::recheck::Recheck;
use super::strategy::{EntrySeconds, Moment, Strategy};
use super::underlying_price::cash_price;
use super::values::{Clock, ParamOr, Percent};
use super::watch::{BarSource, series_of};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg as MatrixLeg;
use crate::clock::unix_second;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::quote::{Instrument, Quotes};
use crate::view::series::PriceSeries;
use crate::view::{Holds, View};
use serde_json::json;
use std::collections::BTreeSet;
use time::Date;

const IN_THE_RANGE: &str = "in the range's window, so the range is unknown";

pub type DayRange = Option<(i64, i64)>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Feed {
    Spot,
    Contract(Instrument),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RangeLevel {
    above: bool,
    level: i64,
}

impl RangeLevel {
    pub(super) fn level(self) -> i64 {
        self.level
    }

    pub(super) fn crossed(self, price: i64) -> bool {
        if self.above {
            price >= self.level
        } else {
            price <= self.level
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct BreakoutWatch {
    feed: Option<Feed>,
    tried: bool,
    high: Option<i64>,
    low: Option<i64>,
    seen: u64,
    pub(super) prices: Vec<i64>,
    fired: bool,
    fired_high: bool,
    reported: bool,
}

impl BreakoutWatch {
    pub(super) fn new_day(&mut self) {
        *self = Self {
            fired: self.fired,
            ..Self::default()
        };
    }

    pub(super) fn has_fired(&self) -> Option<bool> {
        self.fired.then_some(self.fired_high)
    }

    pub(super) fn own_range(&self) -> DayRange {
        self.high.zip(self.low)
    }

    pub(super) fn after_held_exit(self) -> Self {
        Self {
            fired: false,
            ..self
        }
    }
}

pub fn range_days(document: &Document) -> Option<usize> {
    let Entry::RangeBreakout(rule) = &document.entry else {
        return None;
    };
    match rule.kind {
        BreakoutKind::Intraday => None,
        BreakoutKind::Btst => Some(1),
        BreakoutKind::Positional => rule
            .range_days
            .as_ref()
            .and_then(ParamOr::literal)
            .map(|days| days as usize),
    }
}

pub fn prior_dates(document: &Document, archived: &BTreeSet<Date>, day: Date) -> Vec<Date> {
    let Some(days) = range_days(document) else {
        return Vec::new();
    };
    let earlier: Vec<Date> = archived.range(..day).copied().collect();
    earlier[earlier.len().saturating_sub(days)..].to_vec()
}

pub fn prior_range(document: &Document, past: &[DayRange]) -> DayRange {
    let days = range_days(document)?;
    let first = past.len().checked_sub(days)?;
    past[first..]
        .iter()
        .copied()
        .try_fold(None, |seen: DayRange, day| {
            let (high, low) = day?;
            Some(Some(seen.map_or((high, low), |(most, least)| {
                (most.max(high), least.min(low))
            })))
        })?
}

pub(super) fn triggers(rule: &RangeBreakout, high: i64, low: i64) -> Option<(i128, i128)> {
    Some(match &rule.buffer {
        Buffer::Points { value_paise } => {
            let room = i128::from(value_paise.literal()?);
            (
                (i128::from(high) + room) * ONE,
                (i128::from(low) - room) * ONE,
            )
        }
        Buffer::Pct { value } => {
            let Percent(ppb) = value.literal()?;
            let ppb = i128::from(ppb);
            (
                i128::from(high) * (ONE + ppb),
                i128::from(low) * (ONE - ppb),
            )
        }
    })
}

fn crossed(rule: &RangeBreakout, high: i64, low: i64, price: i64) -> Option<BreakoutSide> {
    let (up, down) = triggers(rule, high, low)?;
    let scaled = i128::from(price) * ONE;
    if rule.breakout != BreakoutSide::Low && scaled > up {
        Some(BreakoutSide::High)
    } else if rule.breakout != BreakoutSide::High && scaled < down {
        Some(BreakoutSide::Low)
    } else {
        None
    }
}

impl Strategy<'_> {
    pub(super) fn second_of(&self, clock: &ParamOr<Clock>) -> Option<u64> {
        clock
            .literal()
            .map(|clock| unix_second(self.rules.date, clock.0))
    }

    fn feed_from<D: Holds>(
        &mut self,
        view: &View<D>,
        rule: &RangeBreakout,
        t: u64,
    ) -> Option<Feed> {
        let document = self.rules.document;
        let found = match &rule.source {
            BreakoutSource::Spot => return Some(Feed::Spot),
            BreakoutSource::Future(slot) => {
                self.future_at(view, *slot, t).map(|(found, _, _)| found)
            }
            BreakoutSource::Leg(id) => {
                let leg = document.every_leg().find(|leg| leg.id == *id)?;
                let followed = Leg {
                    strike: leg.strike.as_ref().map(LegStrike::unfloored),
                    ..leg.clone()
                };
                self.resolve(view, &followed, leg.action, t)
                    .map(|(found, _, _, _)| found)
            }
        };
        match found {
            Ok(contract) => Some(Feed::Contract(contract)),
            Err(why) => {
                self.event(
                    t,
                    "source_unresolved",
                    None,
                    json!({ "reason": why.name() }),
                );
                None
            }
        }
    }

    fn feed_price<D: Holds>(&self, view: &View<D>, feed: &Feed, t: u64) -> Option<i64> {
        match (feed, &self.rules.document.underlying) {
            (Feed::Contract(contract), _) => {
                let quote = Quotes::at(view, contract, t)?;
                quote.ltp.filter(|_| !quote.untraded())
            }
            (Feed::Spot, Underlying::Stock { symbol }) if !self.ranges_on_the_chain(view) => {
                cash_price(&view.matrix_at(MatrixKind::Stocks, t)?, symbol)
            }
            (Feed::Spot, _) => view.at(t)?.spot(),
        }
    }

    pub(super) fn track_range<D: Holds>(&mut self, view: &View<D>, t: u64) {
        let Entry::RangeBreakout(rule) = &self.rules.document.entry else {
            return;
        };
        let (Some(start), Some(end)) = (
            self.second_of(&rule.range_start),
            self.second_of(&rule.range_end),
        ) else {
            return;
        };
        if t < start {
            return;
        }
        if !self.breakout.tried {
            self.breakout.tried = true;
            self.breakout.feed = self.feed_from(view, rule, t);
        }
        if t >= end {
            return;
        }
        let Some(feed) = self.breakout.feed.clone() else {
            return;
        };
        if let Some(price) = self.feed_price(view, &feed, t) {
            let watch = &mut self.breakout;
            watch.high = Some(watch.high.map_or(price, |high| high.max(price)));
            watch.low = Some(watch.low.map_or(price, |low| low.min(price)));
        }
    }

    fn feed_series<D: Holds>(&self, view: &View<D>, feed: &Feed) -> (PriceSeries, BarSource) {
        match (feed, &self.rules.document.underlying) {
            (Feed::Contract(contract), _) => {
                (series_of(contract), BarSource::Contract(contract.key))
            }
            (Feed::Spot, Underlying::Stock { symbol }) if !self.ranges_on_the_chain(view) => (
                PriceSeries::Matrix {
                    kind: MatrixKind::Stocks,
                    symbol: symbol.clone(),
                    leg: MatrixLeg::Spot,
                },
                BarSource::Spot,
            ),
            (Feed::Spot, _) => (PriceSeries::ChainSpot, BarSource::Spot),
        }
    }

    pub(super) fn check_source<D: Holds>(&mut self, view: &mut View<D>, t: u64) {
        let Entry::RangeBreakout(rule) = &self.rules.document.entry else {
            return;
        };
        let EntrySeconds::Between(start, _) = self.entry else {
            return;
        };
        self.breakout.prices.clear();
        let Some(feed) = self.breakout.feed.clone().filter(|_| t >= start) else {
            return;
        };
        self.breakout.prices = match rule.check_on {
            CheckOn::CandleClose { timeframe } => {
                let (series, key) = self.feed_series(view, &feed);
                let after = self.breakout.seen.max(start);
                let closes = self.closes_of(view, series, key, timeframe, after);
                if let Some((end, _)) = closes.last() {
                    self.breakout.seen = *end;
                }
                closes.into_iter().map(|(_, close)| close).collect()
            }
            CheckOn::Ltp | CheckOn::Touch => self.feed_price(view, &feed, t).into_iter().collect(),
        };
    }

    pub(super) fn range(&self, rule: &RangeBreakout) -> DayRange {
        if rule.kind == BreakoutKind::Intraday {
            self.breakout.own_range()
        } else {
            self.rules.prior_range
        }
    }

    pub(super) fn breakout_holds<D: Holds>(
        &self,
        view: &View<D>,
        t: u64,
        (high, low): (i64, i64),
        side: BreakoutSide,
    ) -> Option<bool> {
        let Entry::RangeBreakout(rule) = &self.rules.document.entry else {
            return None;
        };
        if matches!(rule.check_on, CheckOn::CandleClose { .. }) {
            return None;
        }
        let price = self.feed_price(view, self.breakout.feed.as_ref()?, t)?;
        Some(crossed(rule, high, low, price) == Some(side))
    }

    pub(super) fn unfire(&mut self, index: usize) {
        self.breakout.fired = false;
        self.legs[index].range_stop = None;
    }

    pub(super) fn breakout_entry<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        rule: &RangeBreakout,
    ) {
        let EntrySeconds::Between(start, end) = self.entry else {
            return;
        };
        let t = now.second;
        if t < start {
            return;
        }
        self.started = true;
        if t > end || self.breakout.fired {
            return;
        }
        let Some((high, low)) = self.range(rule) else {
            if !self.breakout.reported {
                self.breakout.reported = true;
                self.event(t, "range_unknown", None, json!({}));
                let own_day = rule.kind == BreakoutKind::Intraday;
                let on_spot = rule.source == BreakoutSource::Spot;
                if self.trades_a_stock() && own_day && on_spot {
                    self.spot_unknown(t, None, self.no_spot(view, IN_THE_RANGE));
                }
            }
            return;
        };
        let side = self
            .breakout
            .prices
            .iter()
            .find_map(|price| crossed(rule, high, low, *price));
        let Some(side) = side else {
            return;
        };
        self.breakout.fired = true;
        self.breakout.fired_high = side == BreakoutSide::High;
        let (named, stop) = if side == BreakoutSide::High {
            let stop = RangeLevel {
                above: false,
                level: low,
            };
            (&rule.on_high.open, stop)
        } else {
            let stop = RangeLevel {
                above: true,
                level: high,
            };
            (&rule.on_low.open, stop)
        };
        let detail = json!({ "high_paise": high, "low_paise": low });
        self.event(t, "breakout", None, detail);
        let document = self.rules.document;
        let indices: Vec<usize> = named
            .iter()
            .filter_map(|id| document.every_leg().position(|leg| leg.id == *id))
            .collect();
        for (index, found) in self.resolve_legs(view, t, &indices) {
            self.adopt(index, found, t);
            if rule.stop_loss_at_range == Some(RangeStop::OppositeEnd) {
                self.legs[index].range_stop = Some(stop);
            }
            let opened = document
                .leg_at(index)
                .is_some_and(|leg| self.open(view, sim, now, index, FillReason::Entry, leg.action));
            if opened {
                self.note_recheck(sim, index, Recheck::Breakout { high, low, side });
            }
        }
    }
}
