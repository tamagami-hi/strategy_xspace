use super::document::{Action, CheckOn, Leg};
use super::levels::{side_of, watched};
use super::overall::Marked;
use super::series::{BarTimeframe, Series, series};
use super::strategy::{Moment, Strategy};
use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg as MatrixLeg;
use crate::instrument::InstrumentKey;
use crate::results::trades::OptionType;
use crate::sim::book::Sim;
use crate::sim::quote::{Contract, Instrument, Quotes, walked_side};
use crate::sim::record::Position;
use crate::view::series::PriceSeries;
use crate::view::{Holds, View};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BarSource {
    Spot,
    Contract(InstrumentKey),
}

type BarKey = (BarSource, BarTimeframe);

#[derive(Debug, Default)]
pub(super) struct BarWatch {
    tracks: BTreeMap<BarKey, usize>,
    closing: BTreeMap<BarKey, Vec<(u64, i64)>>,
    overall_seen: u64,
    pub(super) stepped: u64,
}

impl BarWatch {
    pub(super) fn new_day(&mut self) {
        self.tracks.clear();
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Watch<'l> {
    pub(super) index: usize,
    pub(super) instrument: &'l Instrument,
    pub(super) leg: &'l Leg,
    pub(super) action: Action,
}

pub(super) fn fill_second(position: &Position) -> u64 {
    u64::try_from(position.entry.ts / 1000).unwrap_or(0)
}

pub(super) fn series_of(instrument: &Instrument) -> PriceSeries {
    match &instrument.contract {
        Contract::IndexOption {
            option_type,
            strike_paise,
            ..
        }
        | Contract::StockOption {
            option_type,
            strike_paise,
            ..
        } => PriceSeries::Option {
            side: match option_type {
                OptionType::Ce => ChainSide::Call,
                OptionType::Pe => ChainSide::Put,
            },
            strike_paise: *strike_paise,
        },
        Contract::IndexFuture { symbol, expiry } => PriceSeries::MatrixFuture {
            kind: MatrixKind::IndexFno,
            symbol: symbol.clone(),
            expiry: *expiry,
        },
        Contract::StockFuture { symbol, expiry, .. } => PriceSeries::MatrixFuture {
            kind: MatrixKind::Stocks,
            symbol: symbol.clone(),
            expiry: *expiry,
        },
        Contract::EquityIntraday { symbol } | Contract::EquityDelivery { symbol } => {
            PriceSeries::Matrix {
                kind: MatrixKind::Stocks,
                symbol: symbol.clone(),
                leg: MatrixLeg::Spot,
            }
        }
    }
}

impl Strategy<'_> {
    fn track<D: Holds>(
        &mut self,
        view: &mut View<D>,
        instrument: &Instrument,
        timeframe: BarTimeframe,
    ) -> usize {
        let close = self.rules.session_close;
        *self
            .bars
            .tracks
            .entry((BarSource::Contract(instrument.key), timeframe))
            .or_insert_with(|| {
                view.track_bars(series_of(instrument), timeframe.derived(), close, 0)
            })
    }

    fn closes_after<D: Holds>(
        &mut self,
        view: &mut View<D>,
        instrument: &Instrument,
        timeframe: BarTimeframe,
        after: u64,
    ) -> Vec<(u64, i64)> {
        let track = self.track(view, instrument, timeframe);
        let today = view.bars(track).unwrap_or_default();
        let first = today.partition_point(|bar| bar.end <= after);
        let closing = self
            .bars
            .closing
            .get(&(BarSource::Contract(instrument.key), timeframe));
        closing
            .into_iter()
            .flatten()
            .copied()
            .filter(|(end, _)| *end > after)
            .chain(today[first..].iter().map(|bar| (bar.end, bar.close)))
            .collect()
    }

    pub(super) fn closes_of<D: Holds>(
        &mut self,
        view: &mut View<D>,
        series: PriceSeries,
        key: BarSource,
        timeframe: BarTimeframe,
        after: u64,
    ) -> Vec<(u64, i64)> {
        let close = self.rules.session_close;
        let track = *self
            .bars
            .tracks
            .entry((key, timeframe))
            .or_insert_with(|| view.track_bars(series, timeframe.derived(), close, 0));
        let today = view.bars(track).unwrap_or_default();
        let first = today.partition_point(|bar| bar.end <= after);
        today[first..]
            .iter()
            .map(|bar| (bar.end, bar.close))
            .collect()
    }

    pub(super) fn prices<D: Holds>(
        &mut self,
        view: &mut View<D>,
        watch: Watch<'_>,
        second: u64,
        after: u64,
    ) -> Vec<i64> {
        let Watch {
            index,
            instrument,
            leg,
            action,
        } = watch;
        let CheckOn::CandleClose { timeframe } = leg.risk.check_on else {
            let held = walked_side(view, side_of(action), after, second);
            return Quotes::held_at(view, instrument, second, held)
                .and_then(|quote| watched(&quote, leg.risk.check_on, action))
                .into_iter()
                .collect();
        };
        let after = after.max(self.legs[index].bar_seen);
        let closes = self.closes_after(view, instrument, timeframe, after);
        if let Some((end, _)) = closes.last() {
            self.legs[index].bar_seen = *end;
        }
        closes.into_iter().map(|(_, close)| close).collect()
    }

    pub(super) fn closed_mtm<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &Sim<'_>,
        now: Moment,
        timeframe: BarTimeframe,
    ) -> Option<Marked> {
        let mut marked = Marked::starting(self.cycle_start(now.realised)?);
        let mut ended = None;
        for position in sim.positions() {
            let filled = fill_second(position);
            let closes = self.closes_after(view, &position.instrument, timeframe, filled);
            let (end, close) = closes.last().copied()?;
            if ended.is_some_and(|ended| ended != end) {
                return None;
            }
            ended = Some(end);
            marked = marked.add(position, close, self.in_book(position))?;
        }
        if let Some(end) = ended {
            if end <= self.bars.overall_seen {
                return None;
            }
            self.bars.overall_seen = end;
        }
        Some(marked)
    }

    pub fn keep_closing_bars<D: Holds>(&mut self, view: &mut View<D>, sim: &Sim<'_>) {
        let timeframes: Vec<BarTimeframe> = series(self.rules.document)
            .into_iter()
            .filter_map(|series| match series {
                Series::Bars(timeframe) => Some(timeframe),
                Series::Seconds | Series::Candles(_) => None,
            })
            .collect();
        let stepped = self.bars.stepped;
        let mut closing = BTreeMap::new();
        for position in sim.positions() {
            for timeframe in &timeframes {
                let track = self.track(view, &position.instrument, *timeframe);
                let today = view.bars(track).unwrap_or_default();
                let first = today.partition_point(|bar| bar.end <= stepped);
                let bars = today[first..].iter().map(|bar| (bar.end, bar.close));
                closing.insert(
                    (BarSource::Contract(position.instrument.key), *timeframe),
                    bars.collect(),
                );
            }
        }
        self.bars.closing = closing;
    }
}
