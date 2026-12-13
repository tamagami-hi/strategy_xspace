use crate::candles::built::Built;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::results::events::Event;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Date;

const KIND: &str = "candle_bars";
const MILLIS: u64 = 1_000;

#[derive(Debug, Clone)]
pub(super) struct DayBars {
    first_ms: u64,
    bars: usize,
    built: Option<Built>,
    short: Option<(u64, u64)>,
}

impl DayBars {
    pub(super) fn of(source: &PathSource, day: &ChainDay) -> Option<Self> {
        let starts: Vec<u64> = day
            .reading
            .frames
            .iter()
            .map(|frame| frame.timestamp_ms)
            .collect();
        Self::of_starts(source.grid_of(day), &starts, day.built.clone())
    }

    pub(super) fn of_starts(grid: FrameGrid, starts: &[u64], built: Option<Built>) -> Option<Self> {
        let (first, last) = (starts.first()?, starts.last()?);
        let start = last / MILLIS;
        Some(Self {
            first_ms: *first,
            bars: starts.len(),
            built,
            short: grid.is_short(start).then(|| (*last, grid.length(start))),
        })
    }

    fn flagged(&self) -> bool {
        self.built.is_some() || self.short.is_some()
    }

    fn detail(&self, minutes: u64) -> Value {
        let partial: Vec<Value> = self
            .built
            .iter()
            .flat_map(|built| &built.partial)
            .map(|bar| json!({ "start_ms": bar.start_ms, "missing_minutes": bar.missing_ms.len() }))
            .collect();
        let mut detail = json!({
            "timeframe": format!("{minutes}m"),
            "derived": self.built.is_some(),
            "bars": self.bars,
            "partial": partial,
            "short": self.short.map(|(start_ms, seconds)| json!({ "start_ms": start_ms, "seconds": seconds })),
        });
        if let Some(built) = &self.built {
            detail["from"] = json!(built.from.relative().display().to_string());
        }
        detail
    }
}

pub(super) fn bar_labels(minutes: u64, days: &BTreeMap<Date, DayBars>) -> Vec<String> {
    let total = days.len();
    let built: Vec<&Built> = days.values().filter_map(|day| day.built.as_ref()).collect();
    let partial: usize = built.iter().map(|built| built.partial.len()).sum();
    let short = days.values().filter(|day| day.short.is_some()).count();
    let mut labels = Vec::new();
    if !built.is_empty() {
        labels.push(format!(
            "{minutes}m bars built from 1-minute candles on {} of {total} days (derived, BAR-8): {partial} bars partial",
            built.len()
        ));
    }
    if short > 0 {
        labels.push(format!(
            "{short} of {total} days end on a short last bar, its four frames stamped inside the session (BAR-8)"
        ));
    }
    labels
}

pub(super) fn with_bar_events(
    events: &mut Vec<Event>,
    minutes: u64,
    days: &BTreeMap<Date, DayBars>,
) {
    let flagged = days.iter().filter(|(_, day)| day.flagged());
    events.extend(flagged.map(|(date, day)| Event {
        ts: i64::try_from(day.first_ms).unwrap_or(i64::MAX),
        date: *date,
        kind: KIND.to_string(),
        leg: None,
        security_id: None,
        detail: day.detail(minutes).to_string(),
    }));
    events.sort_by_key(|event| (event.date, event.kind != KIND));
}
