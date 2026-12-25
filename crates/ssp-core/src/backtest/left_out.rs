use super::day::DayOutcome;
use super::days::Simulated;
use crate::clock::unix_second;
use crate::metrics::positions::{Books, numbered};
use crate::results::daily::DailyRow;
use crate::results::events::Event;
use crate::results::fills::{COMPONENTS, Fill};
use crate::results::settings::iso_date;
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use crate::sim::cycle::Cycle;
use crate::spec::document::Document;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use time::{Date, Time};

pub const CYCLE_LEFT_OUT: &str = "cycle_left_out";
const UNPRICED: &str = "left out: an exit had no price";
const ACROSS_SPLIT: &str = "left out: held across a split or bonus";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleDay {
    pub date: Date,
    pub without: Option<DailyRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CycleDays {
    pub cycle: Cycle,
    pub days: Vec<CycleDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOutCycle {
    #[serde(with = "iso_date")]
    pub entered: Date,
    pub from_ts: i64,
    pub until_ts: i64,
    pub legs: Vec<String>,
    pub trades: Vec<u32>,
    pub last_mark_paise: Option<i64>,
    pub last_mark_ts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

fn held_across(split: &str) -> String {
    format!("held across its {split}")
}

fn named(document: &Document, cycle: &Cycle) -> Vec<String> {
    let legs = cycle.legs.iter();
    legs.filter_map(|leg| document.leg_at(usize::from(*leg)))
        .map(|leg| leg.id.clone())
        .collect()
}

pub(super) fn told(document: &Document, cycle: &Cycle, date: Date, second: u64) -> Option<Event> {
    let entered = cycle.entered.filter(|_| cycle.spoiled && !cycle.told)?;
    let mark = cycle.last_mark;
    let mut detail = json!({
        "entered": entered.to_string(),
        "legs": named(document, cycle),
        "last_mark_paise": mark.map(|mark| mark.paise),
        "last_mark_ts": mark.map(|mark| mark.ts),
    });
    if let Some(split) = &cycle.split {
        detail["reason"] = json!(held_across(split));
    }
    Some(Event {
        ts: (second * 1000) as i64,
        date,
        kind: CYCLE_LEFT_OUT.to_string(),
        leg: None,
        key: None,
        detail: detail.to_string(),
    })
}

pub fn left_out_cycles(
    cycles: &[Cycle],
    trades: &[Trade],
    document: &Document,
) -> Vec<LeftOutCycle> {
    let within = |cycle: &Cycle, trade: &Trade| {
        let from = trade.entry_fill_id >= cycle.first_fill;
        from && cycle
            .until_fill
            .is_none_or(|until| trade.entry_fill_id < until)
    };
    let of = |cycle: &Cycle| {
        let own = trades.iter().filter(|trade| within(cycle, trade));
        Some(LeftOutCycle {
            entered: cycle.entered?,
            from_ts: cycle.from_ts,
            until_ts: cycle.until_ts,
            legs: named(document, cycle),
            trades: own.map(|trade| trade.trade_id).collect(),
            last_mark_paise: cycle.last_mark.map(|mark| mark.paise),
            last_mark_ts: cycle.last_mark.map(|mark| mark.ts),
            reason: cycle.split.as_deref().map(held_across),
        })
    };
    cycles.iter().filter_map(of).collect()
}

pub fn unpriced_label(trades: &[Trade], left_out: &BTreeSet<u32>, books: &Books) -> Option<String> {
    positions_left_out(trades, left_out, books, UNPRICED)
}

pub fn cycle_labels(trades: &[Trade], cycles: &[LeftOutCycle], books: &Books) -> Vec<String> {
    let (across, unpriced): (Vec<_>, Vec<_>) = cycles
        .iter()
        .cloned()
        .partition(|cycle| cycle.reason.is_some());
    [(unpriced, UNPRICED), (across, ACROSS_SPLIT)]
        .into_iter()
        .filter_map(|(cycles, why)| {
            positions_left_out(trades, &left_out_trades(&cycles), books, why)
        })
        .collect()
}

fn positions_left_out(
    trades: &[Trade],
    left_out: &BTreeSet<u32>,
    books: &Books,
    why: &str,
) -> Option<String> {
    let own = trades
        .iter()
        .filter(|trade| left_out.contains(&trade.trade_id));
    let own: Vec<ViewTrade> = own
        .map(|trade| ViewTrade {
            trade: trade.clone(),
            pct_slippage: None,
        })
        .collect();
    match numbered(&own, books).into_iter().max()? {
        1 => Some(format!("1 position {why}")),
        many => Some(format!("{many} positions {why}")),
    }
}

pub fn left_out_trades(cycles: &[LeftOutCycle]) -> BTreeSet<u32> {
    let trades = cycles.iter().flat_map(|cycle| &cycle.trades);
    trades.copied().collect()
}

pub fn left_out_fills(trades: &[Trade], left_out: &BTreeSet<u32>) -> BTreeSet<u32> {
    let own = trades
        .iter()
        .filter(|trade| left_out.contains(&trade.trade_id));
    own.flat_map(|trade| [Some(trade.entry_fill_id), trade.exit_fill_id])
        .flatten()
        .collect()
}

pub fn counted_fills(fills: Vec<Fill>, trades: &[Trade], left_out: &BTreeSet<u32>) -> Vec<Fill> {
    if left_out.is_empty() {
        return fills;
    }
    let gone = left_out_fills(trades, left_out);
    let fills = fills.into_iter();
    fills.filter(|fill| !gone.contains(&fill.fill_id)).collect()
}

pub fn counted_events(mut events: Vec<Event>, cycles: &[LeftOutCycle]) -> Vec<Event> {
    let spans = cycles.iter().map(|cycle| cycle.from_ts..=cycle.until_ts);
    let spans: Vec<RangeInclusive<i64>> = spans.collect();
    events.retain(|event| !spans.iter().any(|span| span.contains(&event.ts)));
    events
}

impl DayOutcome {
    pub fn left_out_trades(&self, document: &Document) -> BTreeSet<u32> {
        left_out_trades(&self.left_out_cycles(document))
    }

    pub fn left_out_cycles(&self, document: &Document) -> Vec<LeftOutCycle> {
        let cycles = self.cycle.iter();
        let cycles = cycles.flat_map(|today| today.left_out.iter().chain([&today.cycle]));
        let spoiled: Vec<Cycle> = cycles.filter(|cycle| cycle.spoiled).cloned().collect();
        left_out_cycles(&spoiled, &self.trades, document)
    }
}

impl Simulated {
    pub(super) fn note_left_out(&mut self, found: CycleDays) {
        let first = found.cycle.first_fill;
        match self
            .left_out_cycles
            .iter_mut()
            .find(|held| held.cycle.first_fill == first)
        {
            Some(held) => *held = found,
            None => self.left_out_cycles.push(found),
        }
        self.leave_out_cycles();
    }

    pub(super) fn count_kept_charges(&mut self, left_out: &[LeftOutCycle]) {
        if left_out.is_empty() {
            return;
        }
        let gone = left_out_fills(&self.trades, &left_out_trades(left_out));
        let kept = self
            .fills
            .iter()
            .filter(|fill| !gone.contains(&fill.fill_id));
        let unknown = kept.flat_map(|fill| {
            let parts = COMPONENTS.iter().zip(fill.charges.each());
            parts.filter(|(_, part)| part.is_none())
        });
        self.unknown_charges = unknown.map(|(name, _)| name.to_string()).collect();
        self.unverified_rates = false;
    }

    pub(super) fn leave_out_cycles(&mut self) {
        self.leave_out_unmarked();
        let cycles = &self.left_out_cycles;
        if cycles.is_empty() {
            return;
        }
        let mut without: BTreeMap<Date, Option<&DailyRow>> = BTreeMap::new();
        let mut from: BTreeMap<Date, i64> = BTreeMap::new();
        for held in cycles {
            for day in &held.days {
                without.insert(day.date, day.without.as_ref());
                from.insert(
                    day.date,
                    match day.without {
                        Some(_) => held.cycle.from_ts,
                        None => (unix_second(day.date, Time::MIDNIGHT) * 1000) as i64,
                    },
                );
            }
        }
        for row in &mut self.days {
            if let Some(kept) = without.get(&row.date) {
                *row = kept.cloned().unwrap_or_else(|| row.clone().lost());
            }
        }
        let counts = |date: Date, ts: i64| from.get(&date).is_none_or(|from| ts <= *from);
        self.equity.retain(|point| counts(point.date, point.ts));
        self.path
            .retain(|stretch| counts(stretch.date, stretch.from_ts));
    }
}
