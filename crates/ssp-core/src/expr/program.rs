use super::check::check;
use super::compared::Compared;
use super::env::Env;
use super::error::ExprError;
use super::evaluator::Evaluator;
use super::market::{MinuteSeries, Source, Strike};
use super::op::{Op, Slot};
use super::parser::parse;
use super::value::ValueType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Timeframe {
    Minutes(u16),
    Day,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedKind {
    Derived,
    Candle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeriesUse {
    Seconds,
    DerivedBars(Timeframe),
    BrokerCandles(Timeframe),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtraColumn {
    Oi,
    Volume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarFeed {
    pub source: Source,
    pub timeframe: Timeframe,
    pub kind: FeedKind,
    pub samples: usize,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub(super) compared: Vec<Compared>,
    pub(super) slots: Vec<Slot>,
    pub(super) root: usize,
    pub(super) result: ValueType,
    pub(super) uses: Vec<SeriesUse>,
    pub(super) columns: Vec<ExtraColumn>,
    pub(super) feeds: Vec<BarFeed>,
    pub(super) previous_days: Vec<Source>,
    pub(super) sources: Vec<Source>,
    pub(super) named_sources: Vec<Source>,
    pub(super) vix_origins: Vec<Option<String>>,
    pub(super) straddle_vwaps: Vec<Strike>,
}

impl Program {
    pub fn result_type(&self) -> ValueType {
        self.result
    }

    pub fn series_uses(&self) -> &[SeriesUse] {
        &self.uses
    }

    pub fn extra_columns(&self) -> &[ExtraColumn] {
        &self.columns
    }

    pub fn bar_feeds(&self) -> &[BarFeed] {
        &self.feeds
    }

    pub fn previous_days(&self) -> &[Source] {
        &self.previous_days
    }

    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    pub fn named_sources(&self) -> &[Source] {
        &self.named_sources
    }

    pub fn vix_origins(&self) -> &[Option<String>] {
        &self.vix_origins
    }

    pub fn straddle_vwaps(&self) -> &[Strike] {
        &self.straddle_vwaps
    }

    pub fn comparisons(&self) -> &[Compared] {
        &self.compared
    }

    pub fn minute_reads(&self) -> Vec<(MinuteSeries, usize)> {
        let rules = self.slots.iter().filter_map(|slot| match &slot.op {
            Op::Spike(_, spike) => Some(spike.rule()),
            _ => None,
        });
        rules.map(|rule| (rule.series, rule.days)).collect()
    }

    pub fn reads_atm_iv(&self) -> bool {
        let spiked = self
            .minute_reads()
            .iter()
            .any(|(series, _)| *series == MinuteSeries::AtmIv);
        spiked || self.slots.iter().any(|slot| matches!(slot.op, Op::AtmIv))
    }

    pub fn reads_whole_chain(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| matches!(slot.op, Op::PutCallRatio(..) | Op::IvRank(_)))
    }

    pub fn reads_option_chain(&self) -> bool {
        let of_an_option =
            |source: &Source| matches!(source, Source::Option(_) | Source::Straddle(_));
        let mut sources = self.sources.iter().chain(&self.named_sources);
        sources.any(of_an_option) || self.reads_whole_chain()
    }

    pub fn weighs_volume(&self) -> bool {
        !self.straddle_vwaps.is_empty()
            || self.slots.iter().any(|slot| matches!(slot.op, Op::Vwap(_)))
    }

    pub fn remembers(&self) -> bool {
        self.slots.iter().any(|slot| slot.op.remembers())
    }

    pub fn annualises(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| matches!(slot.op, Op::RealisedVol(..)))
    }

    pub fn evaluator(&self) -> Evaluator {
        Evaluator::new(&self.slots, self.feeds.len(), self.root)
    }
}

pub fn compile(text: &str, env: &Env) -> Result<Program, Vec<ExprError>> {
    let expr = parse(text).map_err(|error| vec![error])?;
    check(&expr, env, text)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/program.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/named.rs"]
mod named_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/straddle_vwap.rs"]
mod straddle_vwap_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/compared.rs"]
mod compared_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/rungs.rs"]
mod rungs_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/straddle_bars.rs"]
mod straddle_bar_tests;
