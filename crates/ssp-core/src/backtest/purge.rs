use super::days::{Prepared, Simulated, Wave, simulate_wave};
use super::input::{Progress, RunError, RunInput};
use super::spill::RowSpill;
use crate::instrument::InstrumentKey;
use crate::results::fills::Fill;
use crate::results::trades::Trade;
use crate::sim::carry::HOLDING_UNCLOSED;
use crate::spec::document::Document;
use crate::sweep::purge::{HoldingSpan, check_embargo, purged};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use time::Date;

const MS_PER_SECOND: i64 = 1000;
const HELD_OUT: &str = "held out from the first spanning trade's decision on";

pub(super) struct Settled {
    pub(super) simulated: Simulated,
    pub(super) dropped: Option<usize>,
}

fn open_at_the_end(simulated: &Simulated) -> BTreeSet<u32> {
    let unclosed = simulated
        .events
        .iter()
        .filter(|event| event.kind == HOLDING_UNCLOSED);
    let last_of = |leg: Option<u16>, key: Option<InstrumentKey>| {
        let trades = simulated.trades.iter().rev();
        trades
            .filter(|trade| trade.exit_fill_id.is_none())
            .find(|trade| Some(trade.leg) == leg && Some(trade.key) == key)
    };
    unclosed
        .filter_map(|event| last_of(event.leg, event.key))
        .map(|trade| trade.trade_id)
        .collect()
}

fn holding(
    trade: &Trade,
    fills: &BTreeMap<u32, &Fill>,
    open: &BTreeSet<u32>,
    after: Date,
) -> HoldingSpan {
    let closed = trade.exit_fill_id.and_then(|id| fills.get(&id));
    let exit = match open.contains(&trade.trade_id) {
        true => after,
        false => closed.map_or(trade.entry_date, |fill| fill.date),
    };
    HoldingSpan {
        entry: trade.entry_date,
        exit,
    }
}

pub(super) fn spanning(simulated: &Simulated, embargo: usize) -> Result<Option<u64>, RunError> {
    let days: Vec<Date> = simulated.days.iter().map(|day| day.date).collect();
    let Some(after) = days.last().and_then(|last| last.next_day()) else {
        return Ok(None);
    };
    let fills: BTreeMap<u32, &Fill> = simulated
        .fills
        .iter()
        .map(|fill| (fill.fill_id, fill))
        .collect();
    let open = open_at_the_end(simulated);
    let spans: Vec<HoldingSpan> = simulated
        .trades
        .iter()
        .map(|trade| holding(trade, &fills, &open, after))
        .collect();
    check_embargo(&days, &spans, embargo)
        .map_err(|error| RunError::Unsupported(error.to_string()))?;
    let whole = 0..days.len();
    let dropped = purged(&days, std::slice::from_ref(&whole), &spans);
    Ok(dropped
        .iter()
        .filter_map(|place| fills.get(&simulated.trades[*place].entry_fill_id))
        .map(|fill| (fill.decision_ts / MS_PER_SECOND) as u64)
        .min())
}

pub(super) fn label_of(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some(format!("1 trade {HELD_OUT}")),
        many => Some(format!("{many} trades {HELD_OUT}")),
    }
}

fn spanned(
    wave: &Wave<'_>,
    place: usize,
    simulated: &Simulated,
    embargo: usize,
) -> Result<(Option<u64>, usize), RunError> {
    let folder = wave
        .prepared
        .and_then(|prepared| prepared.spill?.get(place));
    let Some(folder) = folder else {
        return Ok((spanning(simulated, embargo)?, simulated.trades.len()));
    };
    let mut whole = Simulated {
        events: simulated.events.clone(),
        ..Simulated::default()
    };
    RowSpill::of(folder).rows()?.into(&mut whole);
    Ok((spanning(&whole, embargo)?, whole.trades.len()))
}

fn again(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    results: &mut [Simulated],
    shortened: &[(usize, u64)],
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let documents: Vec<Document> = shortened
        .iter()
        .map(|(place, _)| wave.documents[*place].clone())
        .collect();
    let entries_end: Vec<Option<u64>> = shortened.iter().map(|(_, end)| Some(*end)).collect();
    for (place, _) in shortened {
        results[*place] = Simulated::default();
    }
    let spilled = wave.prepared.and_then(|prepared| prepared.spill);
    let folders: Option<Vec<PathBuf>> = spilled.map(|folders| {
        let place = |(place, _): &(usize, u64)| folders[*place].clone();
        shortened.iter().map(place).collect()
    });
    let prepared = wave.prepared.map(|prepared| Prepared {
        spill: folders.as_deref(),
        ..prepared
    });
    let shorter = Wave {
        documents: &documents,
        entries_end: &entries_end,
        prepared,
        ..*wave
    };
    let rerun = simulate_wave(input, &shorter, progress, stop)?;
    for ((place, _), simulated) in shortened.iter().zip(rerun) {
        results[*place] = simulated;
    }
    Ok(())
}

pub(super) fn settled(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    mut results: Vec<Simulated>,
    embargo: Option<usize>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Vec<Settled>, RunError> {
    let (mut entered, mut kept) = (Vec::new(), Vec::new());
    if let Some(embargo) = embargo {
        loop {
            kept.clear();
            let mut shortened = Vec::new();
            for (place, simulated) in results.iter().enumerate() {
                let (span, trades) = spanned(wave, place, simulated, embargo)?;
                kept.push(trades);
                if entered.len() < results.len() {
                    entered.push(trades);
                }
                if let Some(first_decision) = span {
                    shortened.push((place, first_decision));
                }
            }
            if shortened.is_empty() {
                break;
            }
            again(input, wave, &mut results, &shortened, progress, stop)?;
        }
    }
    let dropped = |place: usize| {
        let entered = entered.get(place).copied().unwrap_or(0);
        embargo.map(|_| entered.saturating_sub(kept.get(place).copied().unwrap_or(0)))
    };
    let settle = |(place, simulated): (usize, Simulated)| Settled {
        simulated,
        dropped: dropped(place),
    };
    Ok(results.into_iter().enumerate().map(settle).collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/purge.rs"]
mod tests;
