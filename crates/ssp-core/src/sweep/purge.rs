use super::error::SplitError;
use crate::spec::document::{Document, StrategyType};
use std::ops::Range;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldingSpan {
    pub entry: Date,
    pub exit: Date,
}

pub fn longest_holding(days: &[Date], spans: &[HoldingSpan]) -> usize {
    let place = |date: Date| days.partition_point(|day| *day < date);
    spans
        .iter()
        .map(|span| place(span.exit).saturating_sub(place(span.entry)))
        .max()
        .unwrap_or(0)
}

pub fn check_embargo(
    days: &[Date],
    spans: &[HoldingSpan],
    embargo: usize,
) -> Result<(), SplitError> {
    let longest = longest_holding(days, spans);
    if embargo < longest {
        return Err(SplitError::EmbargoTooShort { embargo, longest });
    }
    Ok(())
}

pub fn purged(days: &[Date], training: &[Range<usize>], spans: &[HoldingSpan]) -> Vec<usize> {
    let leaves_its_run = |span: &HoldingSpan| {
        let Ok(entered) = days.binary_search(&span.entry) else {
            return false;
        };
        training
            .iter()
            .find(|run| run.contains(&entered))
            .is_some_and(|run| span.exit > days[run.end - 1])
    };
    spans
        .iter()
        .enumerate()
        .filter(|(_, span)| leaves_its_run(span))
        .map(|(place, _)| place)
        .collect()
}

pub fn longest_possible(document: &Document) -> Option<usize> {
    match &document.strategy_type {
        StrategyType::Intraday => Some(0),
        StrategyType::Btst { .. } => Some(1),
        StrategyType::Positional {
            entry_dte,
            exit_dte,
            ..
        } => usize::try_from(entry_dte.literal()? - exit_dte.literal()?).ok(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/purge.rs"]
mod tests;
