use super::decimal::{span_seconds, time_of_day};
use super::document::{Document, Entry, Underlying as Traded};
use super::issue::{Code, Issue, Pointer};
use super::values::ParamValue as Declared;
use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::backtest::vix::VixDay;
use crate::clock::Opens;
use crate::expr::{
    Bar, BarFeed, DayRange, E_EXPR_PARSE, E_EXPR_TYPE, Env, Evaluator, FeedKind, FutureSlot,
    OptionRef, Param, ParamValue, Program, Side, Source, Strike, Timeframe, Underlying, ValueType,
    compile,
};
use crate::registry::market::MarketRow;
use crate::view::bars::{Bar as ViewBar, Timeframe as ViewTimeframe};
use crate::view::series::PriceSeries;
use crate::view::warmup::warm_up;
use crate::view::{Holds, View};
use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};
use time::{Date, Time};

#[derive(Debug, Clone, Copy)]
pub struct ExpressionDay<'a> {
    pub state: &'a Mutex<Expressions>,
    pub market_rows: &'a [MarketRow],
    pub sessions_per_year: Option<f64>,
}

#[derive(Debug, Clone)]
pub(super) struct Condition {
    pub(super) evaluator: Evaluator,
    pub(super) tracks: Vec<Option<usize>>,
    feeds: Vec<BarFeed>,
}

#[derive(Debug, Clone, Default)]
pub struct Expressions {
    pub(super) entry: Option<Condition>,
    pub(super) exits: Vec<Condition>,
    pub(super) previous: BTreeMap<Source, DayRange>,
    pub(super) named_vix: Vec<(String, VixDay)>,
    previous_sources: Vec<Source>,
    session_tracks: Vec<(Source, usize)>,
}

fn declared(name: &str, value: &Declared) -> Param {
    let value = match value {
        Declared::Number(text) => ParamValue::Number(text.clone()),
        Declared::Text(text) => match (time_of_day(text), span_seconds(text)) {
            (Some(time), _) => {
                let (hour, minute, second) = time.as_hms();
                let seconds = u32::from(hour) * 3_600 + u32::from(minute) * 60 + u32::from(second);
                ParamValue::Time(seconds)
            }
            (None, Some(span)) => ParamValue::Duration(span as u32),
            (None, None) => ParamValue::Text(text.clone()),
        },
    };
    Param {
        name: name.to_string(),
        value,
    }
}

pub fn env_of(document: &Document) -> Env {
    Env {
        parameters: document
            .parameters
            .iter()
            .map(|(name, parameter)| declared(name, &parameter.value))
            .collect(),
        data_mode: None,
        underlying: match document.underlying {
            Traded::Index { .. } => Underlying::Index,
            Traded::Stock { .. } => Underlying::Stock,
        },
        leg_ids: document.every_leg().map(|leg| leg.id.clone()).collect(),
    }
}

fn texts(document: &Document) -> Vec<(Pointer, &str)> {
    let root = Pointer::root();
    let entry = match &document.entry {
        Entry::Condition { expr, .. } => Some((root.key("entry").key("expr"), expr.as_str())),
        _ => None,
    };
    let exits = root.key("exit_conditions");
    let conditions = document.exit_conditions.iter().enumerate();
    entry
        .into_iter()
        .chain(conditions.map(|(index, exit)| (exits.index(index).key("expr"), exit.expr.as_str())))
        .collect()
}

fn code_of(code: &str) -> Code {
    match code {
        E_EXPR_PARSE => Code::ExprParse,
        E_EXPR_TYPE => Code::ExprType,
        _ => Code::IndicatorInput,
    }
}

pub fn expression_issues(document: &Document) -> Vec<Issue> {
    let env = env_of(document);
    let mut issues = Vec::new();
    for (path, text) in texts(document) {
        match compile(text, &env) {
            Err(errors) => issues.extend(errors.into_iter().map(|error| {
                let message = format!("at {}: {}", error.offset, error.message);
                Issue::new(code_of(error.code), &path, message)
            })),
            Ok(program) if program.result_type() != ValueType::Bool => {
                let message = "a condition is true or false";
                issues.push(Issue::new(Code::ExprType, &path, message));
            }
            Ok(_) => {}
        }
    }
    issues
}

pub fn programs(document: &Document) -> Vec<Program> {
    let env = env_of(document);
    texts(document)
        .into_iter()
        .filter_map(|(_, text)| compile(text, &env).ok())
        .collect()
}

fn leg_of(slot: FutureSlot) -> Leg {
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

pub(super) fn chain_side(side: Side) -> ChainSide {
    match side {
        Side::Call => ChainSide::Call,
        Side::Put => ChainSide::Put,
    }
}

pub(super) fn matrix_leg(source: &Source) -> Option<Leg> {
    match source {
        Source::Spot => Some(Leg::Spot),
        Source::Future(slot) => Some(leg_of(*slot)),
        Source::Option(_) => None,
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
    DayRange {
        high: bar.high,
        low: bar.low,
        close: bar.close,
    }
}

struct Track<'d> {
    document: &'d Document,
    close: Time,
}

impl Track<'_> {
    fn bars<D: Holds>(
        &self,
        view: &mut View<'_, D>,
        feed: &BarFeed,
        lookback: usize,
    ) -> Option<usize> {
        if feed.kind != FeedKind::Derived {
            return None;
        }
        let series = price_series(self.document, &feed.source, view.has_chain())?;
        let timeframe = timeframe_of(feed.timeframe)?;
        Some(view.track_bars(series, timeframe, self.close, lookback))
    }

    fn session<D: Holds>(
        &self,
        view: &mut View<'_, D>,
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
            feeds: program.bar_feeds().to_vec(),
        }
    }
}

impl Expressions {
    pub fn of(document: &Document) -> Result<Option<Self>, String> {
        let env = env_of(document);
        let mut compiled = Vec::new();
        for (path, text) in texts(document) {
            let program = compile(text, &env).map_err(|errors| {
                let first = errors.first().map_or("", |error| error.message.as_str());
                format!("{}: {first}", path.text())
            })?;
            compiled.push(program);
        }
        if compiled.is_empty() {
            return Ok(None);
        }
        let mut previous_sources: Vec<Source> = compiled
            .iter()
            .flat_map(|program| program.previous_days().iter().copied())
            .collect();
        previous_sources.sort_unstable();
        previous_sources.dedup();
        let mut conditions = compiled.iter().map(Condition::of);
        let entry = matches!(document.entry, Entry::Condition { .. })
            .then(|| conditions.next())
            .flatten();
        Ok(Some(Self {
            entry,
            exits: conditions.collect(),
            previous_sources,
            ..Self::default()
        }))
    }

    pub fn needs_warm_up(&self) -> bool {
        !self.previous_sources.is_empty()
            || self.every().any(|condition| !condition.feeds.is_empty())
    }

    pub fn clear_previous(&mut self) {
        self.previous.clear();
    }

    pub fn set_named_vix(&mut self, named: Vec<(String, VixDay)>) {
        self.named_vix = named;
    }

    fn every(&self) -> impl Iterator<Item = &Condition> {
        self.entry.iter().chain(&self.exits)
    }

    fn every_mut(&mut self) -> impl Iterator<Item = &mut Condition> {
        self.entry.iter_mut().chain(&mut self.exits)
    }

    pub(super) fn open_day<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        document: &Document,
        close: Time,
    ) {
        let track = Track { document, close };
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

    pub(super) fn end_day<D: Holds>(&mut self, view: &View<'_, D>) {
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

    pub fn warm<S: Opens>(
        &mut self,
        source: &S,
        dates: Vec<Date>,
        view: &mut View<'_, Arc<S::Day>>,
        document: &Document,
        today: Time,
        close: impl FnMut(Date, &PriceSeries) -> Option<Time>,
    ) where
        Arc<S::Day>: Holds,
    {
        let track = Track {
            document,
            close: today,
        };
        let conditions: Vec<Vec<Option<usize>>> = self
            .every()
            .map(|condition| {
                let feeds = condition.feeds.iter();
                feeds
                    .map(|feed| track.bars(view, feed, feed.samples))
                    .collect()
            })
            .collect();
        let sessions: Vec<(Source, Option<usize>)> = self
            .previous_sources
            .iter()
            .map(|source| (*source, track.session(view, source, 1)))
            .collect();
        warm_up(source, dates, view, close);
        for (condition, tracks) in self.every_mut().zip(conditions) {
            for (feed, track) in tracks.into_iter().enumerate() {
                let bars = track.map_or(&[][..], |track| view.warm_bars(track));
                let bars: Vec<Bar> = bars.iter().map(bar_of).collect();
                condition.evaluator.warm_up(feed, &bars);
            }
        }
        for (source, track) in sessions {
            let warmed = track.and_then(|track| view.warm_bars(track).last());
            if let Some(bar) = warmed {
                self.previous.insert(source, range_of(bar));
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/expressions.rs"]
mod tests;
