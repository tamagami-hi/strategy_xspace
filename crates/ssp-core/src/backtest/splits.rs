use super::input::{LeftOut, RunInput};
use super::matrix::{expression_sources, name, named_sources, trades_options};
use super::session::RunDays;
use crate::catalogue::object::{Catalogue, Reason};
use crate::clock::unix_second;
use crate::expr::{Program, Source};
use crate::results::events::Event;
use crate::spec::document::{BreakoutSource, Document, Entry, Instrument};
use crate::spec::expr_texts::programs;
use crate::spec::underlying::listed;
use crate::splits::StockSplit;
use serde_json::json;
use time::{Date, Time};

pub const BEFORE_SPLIT: &str = "before_split";
pub const SPLIT_CROSSED: &str = "split_crossed";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Splits {
    confirmed: Vec<StockSplit>,
    reads_derivatives: bool,
}

pub fn rows_of(document: &Document, catalogue: &Catalogue) -> Vec<StockSplit> {
    listed(document, catalogue).map_or_else(Vec::new, |entry| entry.splits.clone())
}

pub fn reads_derivatives(document: &Document) -> bool {
    let trades = document
        .every_leg()
        .any(|leg| leg.instrument != Instrument::Equity);
    let breaks_out = matches!(
        &document.entry,
        Entry::RangeBreakout(rule) if matches!(rule.source, BreakoutSource::Future(_))
    );
    let mut sources = expression_sources(document);
    sources.extend(named_sources(document));
    let reads = sources.iter().any(|source| *source != Source::Spot);
    let whole = programs(document).iter().any(Program::reads_whole_chain);
    trades || trades_options(document) || breaks_out || reads || whole
}

fn before(split: &StockSplit) -> String {
    format!(
        "{}: before its {}; its shares, futures and options are on two price scales",
        split.symbol,
        split.words()
    )
}

impl Splits {
    pub fn new(document: &Document, rows: &[StockSplit]) -> Self {
        let mut confirmed: Vec<StockSplit> = rows
            .iter()
            .filter(|split| split.confirmed && split.symbol == name(document))
            .cloned()
            .collect();
        confirmed.sort_by_key(|split| split.first_day);
        Self {
            reads_derivatives: !confirmed.is_empty() && reads_derivatives(document),
            confirmed,
        }
    }

    pub(super) fn of(input: &RunInput<'_>, document: &Document) -> Self {
        Self::new(document, &rows_of(document, input.catalogue))
    }

    fn after(&self, date: Date) -> Option<&StockSplit> {
        self.confirmed.iter().find(|split| date < split.first_day)
    }

    pub fn leaves_out(&self, date: Date) -> Option<Reason> {
        let split = self.after(date).filter(|_| self.reads_derivatives)?;
        Some(Reason::new(BEFORE_SPLIT, None, before(split)).with("first_day", split.first_day))
    }

    pub fn unread_before(&self, date: Date) -> Option<&StockSplit> {
        self.confirmed.iter().rfind(|split| split.first_day <= date)
    }

    pub(super) fn leave_out(&self, days: &mut RunDays) {
        let left_out: Vec<(Date, Reason)> = days
            .dates
            .iter()
            .filter_map(|date| Some((*date, self.leaves_out(*date)?)))
            .collect();
        for (date, reason) in left_out {
            let out = LeftOut {
                date,
                status: BEFORE_SPLIT.to_string(),
                detail: reason.message,
                refused_candle: None,
            };
            days.left_out.entry(date).or_insert(out);
        }
    }

    pub(super) fn crossed(
        &self,
        (from, closed): (Date, Option<i64>),
        (to, opened): (Date, Option<i64>),
    ) -> Option<&StockSplit> {
        let on_its_day = self
            .unread_before(to)
            .filter(|split| from < split.first_day);
        on_its_day.or_else(|| {
            let split = self.after(from)?;
            let step = (opened? as f64 / closed? as f64).ln();
            (step.abs() > split.scale().abs() / 2.0).then_some(split)
        })
    }
}

pub(super) fn crossing(split: &StockSplit, date: Date) -> Event {
    Event {
        ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
        date,
        kind: SPLIT_CROSSED.to_string(),
        leg: None,
        key: None,
        detail: json!({
            "split": split.words(),
            "unread": "bars, ranges and positions from before this day",
        })
        .to_string(),
    }
}

pub fn unread(split: &StockSplit) -> Reason {
    let message = format!(
        "{}: a day before its {} is on another price scale",
        split.symbol,
        split.words()
    );
    Reason::new(BEFORE_SPLIT, None, message).with("first_day", split.first_day)
}

fn days_left_out(split: &StockSplit, from: Option<Date>, left_out: &[LeftOut]) -> Option<String> {
    let own = left_out.iter().filter(|out| {
        let since = from.is_none_or(|from| from <= out.date);
        out.status == BEFORE_SPLIT && since && out.date < split.first_day
    });
    let (count, days) = match own.count() {
        0 => return None,
        1 => (1, "day"),
        many => (many, "days"),
    };
    Some(format!(
        "{count} {days} left out: {} before its {}",
        split.symbol,
        split.words()
    ))
}

pub fn split_labels(rows: &[StockSplit], left_out: &[LeftOut], first: Date) -> Vec<String> {
    let mut labels = Vec::new();
    let mut since = None;
    for split in rows.iter().filter(|split| split.confirmed) {
        labels.extend(days_left_out(split, since, left_out));
        since = Some(split.first_day);
    }
    let proposed = rows
        .iter()
        .filter(|split| !split.confirmed && first < split.first_day);
    labels.extend(proposed.map(|split| {
        format!(
            "a {} of {} on {} is proposed and not confirmed",
            split.kind.name(),
            split.symbol,
            split.first_day
        )
    }));
    labels
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/splits.rs"]
mod tests;
