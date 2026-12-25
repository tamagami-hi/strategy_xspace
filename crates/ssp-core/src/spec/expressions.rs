use super::crossing_walk::Sampled;
use super::document::{Document, Underlying as Traded};
use super::expr_texts::{Role, Text, env_of, run_env, texts};
use super::levels::Bound;
use super::series::RunData;
use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::backtest::vix::VixDay;
use crate::calendar::market::Unannualised;
use crate::exposure::holding::date_of;
use crate::expr::{
    Bar, BarFeed, Compared, DayRange, Env, Evaluator, FeedKind, FutureSlot, OptionRef, Program,
    Side, Source, StraddleRef, Strike, Timeframe, compile,
};
use crate::view::bars::{Bar as ViewBar, Timeframe as ViewTimeframe};
use crate::view::series::PriceSeries;
use crate::view::straddle::StraddlePick;
use crate::view::straddle_vwap::StraddleOf;
use crate::view::{Holds, View};
use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::sync::Mutex;
use time::{Date, Time};

#[derive(Debug, Clone, Copy)]
pub struct ExpressionDay<'a> {
    pub state: &'a Mutex<Expressions>,
    pub sessions_per_year: Result<f64, Unannualised>,
}

#[derive(Debug, Clone)]
pub(super) struct Condition {
    pub(super) evaluator: Evaluator,
    pub(super) tracks: Vec<Option<usize>>,
    pub(super) compared: Vec<Compared>,
    pub(super) feeds: Vec<BarFeed>,
    pub(super) last: Option<Sampled>,
}

#[derive(Debug, Clone)]
pub(super) struct Level {
    leg: usize,
    bound: Bound,
    pub(super) paise: Option<i64>,
    pub(super) condition: Condition,
}

#[derive(Debug, Clone, Default)]
pub struct Expressions {
    pub(super) entries: Vec<Condition>,
    pub(super) exits: Vec<Condition>,
    pub(super) exit_owners: Vec<Option<usize>>,
    pub(super) levels: Vec<Level>,
    pub(super) previous: BTreeMap<Source, DayRange>,
    pub(super) named_vix: Vec<(String, VixDay)>,
    previous_sources: Vec<Source>,
    session_tracks: Vec<(Source, usize)>,
    straddle_vwaps: Vec<StraddleOf>,
    annualises: bool,
    on_candles: bool,
    pub(super) reads_spot: bool,
}

pub(crate) fn leg_of(slot: FutureSlot) -> Leg {
    match slot {
        FutureSlot::Current => Leg::FutCurrent,
        FutureSlot::Mid => Leg::FutMid,
        FutureSlot::Far => Leg::FutFar,
    }
}

pub(super) fn matrix_of(document: &Document) -> (MatrixKind, &str) {
    match &document.underlying {
        Traded::Index { name } => (MatrixKind::IndexFno, name),
        Traded::Stock { symbol } => (MatrixKind::Stocks, symbol),
    }
}

pub(super) fn straddle_of(strike: Strike) -> Option<StraddleOf> {
    match strike {
        Strike::Atm(0) => Some(StraddleOf::Atm),
        Strike::Exact(paise) => Some(StraddleOf::Strike(paise)),
        Strike::Atm(_) => None,
    }
}

pub(super) fn chain_side(side: Side) -> ChainSide {
    match side {
        Side::Call => ChainSide::Call,
        Side::Put => ChainSide::Put,
    }
}

pub(super) fn pick_of(reference: StraddleRef) -> StraddlePick {
    match reference {
        StraddleRef::At(Strike::Atm(offset)) => StraddlePick::Atm(offset),
        StraddleRef::At(Strike::Exact(paise)) => StraddlePick::Strike(paise),
        StraddleRef::Cheapest => StraddlePick::Cheapest,
    }
}

pub(super) fn matrix_leg(source: &Source) -> Option<Leg> {
    match source {
        Source::Spot => Some(Leg::Spot),
        Source::Future(slot) => Some(leg_of(*slot)),
        Source::Option(_) | Source::Straddle(_) => None,
    }
}

fn price_series(document: &Document, source: &Source, chain: bool) -> Option<PriceSeries> {
    let (kind, symbol) = matrix_of(document);
    let symbol = symbol.to_string();
    match source {
        Source::Spot if chain => Some(PriceSeries::ChainSpot),
        Source::Spot | Source::Future(_) => Some(PriceSeries::Matrix {
            kind,
            symbol,
            leg: matrix_leg(source)?,
        }),
        Source::Option(OptionRef {
            strike: Strike::Exact(strike_paise),
            side,
        }) => Some(PriceSeries::Option {
            side: chain_side(*side),
            strike_paise: *strike_paise,
        }),
        Source::Option(_) => None,
        Source::Straddle(reference) => Some(PriceSeries::Straddle(pick_of(*reference))),
    }
}

fn timeframe_of(timeframe: Timeframe) -> Option<ViewTimeframe> {
    match timeframe {
        Timeframe::Minutes(minutes) => NonZeroU16::new(minutes).map(ViewTimeframe::Minutes),
        Timeframe::Day => Some(ViewTimeframe::Session),
    }
}

pub(super) fn bar_of(bar: &ViewBar) -> Bar {
    Bar {
        end: bar.end,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
    }
}

fn range_of(bar: &ViewBar) -> DayRange {
    let ViewBar {
        high, low, close, ..
    } = *bar;
    DayRange { high, low, close }
}

struct Track<'d> {
    document: &'d Document,
    close: Time,
}

#[derive(Debug)]
pub struct WarmTracks {
    conditions: Vec<Vec<Option<usize>>>,
    sessions: Vec<(Source, Option<usize>)>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Warming<'d> {
    pub(super) document: &'d Document,
    pub(super) today: Time,
    pub(super) previous: Option<Date>,
}

impl Track<'_> {
    fn bars<D: Holds>(&self, view: &mut View<D>, feed: &BarFeed, lookback: usize) -> Option<usize> {
        if feed.kind != FeedKind::Derived {
            return None;
        }
        let series = price_series(self.document, &feed.source, view.has_chain())?;
        let timeframe = timeframe_of(feed.timeframe)?;
        Some(view.track_bars(series, timeframe, self.close, lookback))
    }

    fn session<D: Holds>(
        &self,
        view: &mut View<D>,
        source: &Source,
        lookback: usize,
    ) -> Option<usize> {
        let series = price_series(self.document, source, view.has_chain())?;
        Some(view.track_bars(series, ViewTimeframe::Session, self.close, lookback))
    }
}

impl Condition {
    fn of(program: &Program) -> Self {
        Self {
            evaluator: program.evaluator(),
            tracks: Vec::new(),
            compared: program.comparisons().to_vec(),
            feeds: program.bar_feeds().to_vec(),
            last: None,
        }
    }
}

impl Expressions {
    pub fn of(document: &Document) -> Result<Option<Self>, String> {
        Self::in_env(document, &env_of(document))
    }

    pub fn of_run(document: &Document, run: RunData) -> Result<Option<Self>, String> {
        Self::in_env(document, &run_env(document, run.0, run.1))
    }

    fn in_env(document: &Document, env: &Env) -> Result<Option<Self>, String> {
        let mut compiled = Vec::new();
        for Text { path, text, role } in texts(document) {
            let program = compile(text, env).map_err(|errors| {
                let first = errors.first().map_or("", |error| error.message.as_str());
                format!("{}: {first}", path.text())
            })?;
            compiled.push((role, program));
        }
        if compiled.is_empty() {
            return Ok(None);
        }
        let mut previous_sources: Vec<Source> = compiled
            .iter()
            .flat_map(|(_, program)| program.previous_days().iter().copied())
            .collect();
        previous_sources.sort_unstable();
        previous_sources.dedup();
        let mut straddle_vwaps: Vec<StraddleOf> = compiled
            .iter()
            .flat_map(|(_, program)| program.straddle_vwaps().iter().copied())
            .filter_map(straddle_of)
            .collect();
        straddle_vwaps.sort_unstable();
        straddle_vwaps.dedup();
        let mut held = Self {
            previous_sources,
            straddle_vwaps,
            annualises: compiled.iter().any(|(_, program)| program.annualises()),
            on_candles: env.data_mode == Some(crate::expr::DataMode::Ohlc),
            reads_spot: compiled
                .iter()
                .any(|(_, program)| program.sources().contains(&Source::Spot)),
            ..Self::default()
        };
        for (role, program) in &compiled {
            let condition = Condition::of(program);
            match *role {
                Role::Entry => held.entries.push(condition),
                Role::Exit(owner) => {
                    held.exits.push(condition);
                    held.exit_owners.push(owner);
                }
                Role::Level(leg, bound) => held.levels.push(Level {
                    leg,
                    bound,
                    paise: None,
                    condition,
                }),
            }
        }
        Ok(Some(held))
    }

    pub fn annualises(&self) -> bool {
        self.annualises
    }

    pub fn needs_warm_up(&self) -> bool {
        let feeds = self.every().any(|condition| !condition.feeds.is_empty());
        !self.on_candles && (feeds || !self.previous_sources.is_empty())
    }

    pub fn set_named_vix(&mut self, named: Vec<(String, VixDay)>) {
        self.named_vix = named;
    }

    fn every(&self) -> impl Iterator<Item = &Condition> {
        let levels = self.levels.iter().map(|level| &level.condition);
        self.entries.iter().chain(&self.exits).chain(levels)
    }

    pub(super) fn every_mut(&mut self) -> impl Iterator<Item = &mut Condition> {
        let levels = self.levels.iter_mut().map(|level| &mut level.condition);
        self.entries.iter_mut().chain(&mut self.exits).chain(levels)
    }

    pub(super) fn distance(&self, leg: usize, bound: Bound) -> Option<i64> {
        let found = self
            .levels
            .iter()
            .find(|level| level.leg == leg && level.bound == bound);
        found.and_then(|level| level.paise)
    }

    pub(super) fn open_day<D: Holds>(
        &mut self,
        view: &mut View<D>,
        document: &Document,
        close: Time,
    ) {
        let track = Track { document, close };
        for of in &self.straddle_vwaps {
            view.track_straddle_vwap(*of);
        }
        for condition in self.every_mut() {
            condition.evaluator.start_day();
            condition.tracks = condition
                .feeds
                .iter()
                .map(|feed| track.bars(view, feed, 0))
                .collect();
        }
        let sources = self.previous_sources.clone();
        self.session_tracks = sources
            .iter()
            .filter_map(|source| Some((*source, track.session(view, source, 0)?)))
            .collect();
    }

    pub(super) fn end_day<D: Holds>(&mut self, view: &View<D>) {
        let ranges: Vec<(Source, Option<DayRange>)> = self
            .session_tracks
            .iter()
            .map(|(source, track)| {
                let bars = view.bars(*track).unwrap_or_default();
                (*source, bars.last().map(range_of))
            })
            .collect();
        self.previous.clear();
        self.previous.extend(
            ranges
                .into_iter()
                .filter_map(|(source, range)| Some((source, range?))),
        );
    }

    pub(super) fn warm_tracks<D: Holds>(
        &self,
        view: &mut View<D>,
        warming: Warming<'_>,
    ) -> WarmTracks {
        let track = Track {
            document: warming.document,
            close: warming.today,
        };
        let conditions = self
            .every()
            .map(|condition| {
                let feeds = condition.feeds.iter();
                feeds
                    .map(|feed| track.bars(view, feed, feed.samples))
                    .collect()
            })
            .collect();
        let sessions = self
            .previous_sources
            .iter()
            .map(|source| (*source, track.session(view, source, 1)))
            .collect();
        WarmTracks {
            conditions,
            sessions,
        }
    }

    pub(super) fn warm_seed<D: Holds>(
        &mut self,
        view: &View<D>,
        warming: Warming<'_>,
        tracks: WarmTracks,
    ) {
        for (condition, tracks) in self.every_mut().zip(tracks.conditions) {
            for (feed, track) in tracks.into_iter().enumerate() {
                let bars = track.map_or(&[][..], |track| view.warm_bars(track));
                let bars: Vec<Bar> = bars.iter().map(bar_of).collect();
                condition.evaluator.warm_up(feed, &bars);
            }
        }
        for (source, track) in tracks.sessions {
            let warmed = track.and_then(|track| view.warm_bars(track).last());
            let of_previous = |bar: &&ViewBar| {
                warming
                    .previous
                    .is_some_and(|day| date_of(bar.start) == Some(day))
            };
            if let Some(bar) = warmed.filter(of_previous) {
                self.previous.insert(source, range_of(bar));
            }
        }
    }
}
