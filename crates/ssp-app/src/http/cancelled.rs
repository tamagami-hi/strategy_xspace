use crate::http::error::ApiError;
use crate::http::results::{Opened, table};
use serde_json::Value;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{Fill, FillReason};
use ssp_core::results::view::ViewTrade;
use std::collections::BTreeSet;

const KIND: &str = "entry_cancelled";

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Cancelled {
    exits: BTreeSet<(i64, u16)>,
}

fn closed_legs(event: &Event) -> Vec<u16> {
    let detail: Value = serde_json::from_str(&event.detail).unwrap_or_default();
    let legs = detail["closed_legs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    legs.iter()
        .filter_map(|leg| u16::try_from(leg.as_u64()?).ok())
        .collect()
}

impl Cancelled {
    pub(crate) fn of(events: &[Event]) -> Self {
        let cancels = events.iter().filter(|event| event.kind == KIND);
        let exits = cancels
            .flat_map(|event| closed_legs(event).into_iter().map(|leg| (event.ts, leg)))
            .collect();
        Self { exits }
    }

    pub(crate) fn read(opened: &Opened) -> Result<Self, ApiError> {
        let path = opened.folder.join(EVENTS_FILE);
        match opened.trial || !path.is_file() {
            true => Ok(Self::default()),
            false => Ok(Self::of(&table::<Event>(&path)?)),
        }
    }

    fn holds(&self, fill: &Fill) -> bool {
        !fill.opens
            && fill.reason == FillReason::Signal
            && self.exits.contains(&(fill.decision_ts, fill.leg))
    }

    pub(crate) fn on_fills(&self, fills: &mut [Fill]) {
        for fill in fills.iter_mut().filter(|fill| self.holds(fill)) {
            fill.reason = FillReason::EntryCancelled;
        }
    }

    pub(crate) fn on_trades(&self, trades: &mut [ViewTrade], fills: &[Fill]) {
        let ids: BTreeSet<u32> = fills
            .iter()
            .filter(|fill| self.holds(fill))
            .map(|fill| fill.fill_id)
            .collect();
        for viewed in trades {
            if viewed
                .trade
                .exit_fill_id
                .is_some_and(|id| ids.contains(&id))
            {
                viewed.trade.exit_reason = FillReason::EntryCancelled;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/cancelled.rs"]
mod tests;
