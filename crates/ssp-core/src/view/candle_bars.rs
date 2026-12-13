use crate::candles::built::Built;
use crate::candles::names::Timeframe as CandleTimeframe;
use crate::candles::path_day::FrameGrid;
use crate::view::bars::{Bar, Sample, Timeframe};
use std::collections::BTreeMap;

const MINUTE: u64 = 60;

pub(super) type Traded = [(u64, Option<u64>)];

struct RunBar {
    open: Option<i64>,
    high: i64,
    low: i64,
    close: i64,
}

impl RunBar {
    fn add(&mut self, ltp: i64) {
        if self.open.is_none() {
            self.open = Some(ltp);
            self.high = ltp;
            self.low = ltp;
        }
        self.high = self.high.max(ltp);
        self.low = self.low.min(ltp);
        self.close = ltp;
    }
}

pub(super) fn target_grid(timeframe: Timeframe, close: u64) -> Option<FrameGrid> {
    let Timeframe::Minutes(minutes) = timeframe else {
        return None;
    };
    let candles = CandleTimeframe::of_minutes(u32::from(minutes.get()))?;
    Some(FrameGrid::of(candles).closing_at(Some(close)))
}

pub(super) fn candle_bars(
    (run, target): (FrameGrid, FrameGrid),
    (built, volumes): (Option<&Built>, Option<&Traded>),
    samples: &[Sample],
) -> Vec<Bar> {
    let mut runs: BTreeMap<u64, RunBar> = BTreeMap::new();
    for sample in samples {
        let held = runs.entry(run.start_of(sample.second)).or_insert(RunBar {
            open: None,
            high: 0,
            low: 0,
            close: 0,
        });
        if let Some(ltp) = sample.ltp {
            held.add(ltp);
        }
    }
    let missing: Vec<u64> = built.map_or_else(Vec::new, |built| built.missing_minutes().collect());
    let mut bars: BTreeMap<u64, (Bar, u64)> = BTreeMap::new();
    for (start, held) in runs {
        let Some(open) = held.open else {
            continue;
        };
        let length = run.length(start);
        let lost = missing
            .iter()
            .filter(|minute| (start..start + length).contains(minute))
            .count() as u64
            * MINUTE;
        let at = target.bar_start(start);
        let (bar, known) = bars.entry(at).or_insert_with(|| {
            let bar = Bar {
                start: at,
                end: at + target.length(at),
                open,
                high: held.high,
                low: held.low,
                close: held.close,
                volume: None,
                gapped: 0,
                partial: target.is_short(at),
            };
            (bar, 0)
        });
        bar.high = bar.high.max(held.high);
        bar.low = bar.low.min(held.low);
        bar.close = held.close;
        *known += length.saturating_sub(lost);
    }
    bars.into_values()
        .map(|(bar, known)| Bar {
            gapped: u32::try_from((bar.end - bar.start).saturating_sub(known)).unwrap_or(u32::MAX),
            volume: volumes.and_then(|volumes| traded_in(volumes, &bar)),
            ..bar
        })
        .collect()
}

fn traded_in(volumes: &Traded, bar: &Bar) -> Option<u64> {
    volumes
        .iter()
        .filter(|(end, _)| bar.start < *end && *end <= bar.end)
        .try_fold(0u64, |sum, (_, volume)| sum.checked_add((*volume)?))
}
