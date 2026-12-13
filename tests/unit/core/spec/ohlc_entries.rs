use crate::backtest::support::example;
use crate::candles::names::Timeframe;
use crate::candles::path_day::FrameGrid;
use crate::expr::{Market, MinuteSeries};
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{
    ABOVE, BELOW, Bench, HIGHER, Judged, Minute, OPEN, document, moment, spot_only,
};
use crate::spec::run_market::RunMarket;
use std::collections::BTreeMap;

#[derive(Debug, Default, PartialEq, Eq)]
struct Decided {
    entries: Vec<u64>,
    exits: Vec<u64>,
}

fn walk(document: Document, minutes: &[Minute], judged: Judged) -> Decided {
    let bench = Bench::new(document, &spot_only(minutes));
    let mut strategy = bench.strategy(judged);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    let mut decided = Decided::default();
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        let held = sim.position(0).is_some();
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
        if strategy.condition_day.entered_at == Some(second) {
            decided.entries.push(second);
        }
        if held && sim.has_pending(0) {
            decided.exits.push(second);
        }
    }
    decided
}

fn spike_minute(minutes: &[Minute], judged: Judged, second: u64) -> Option<f64> {
    let bench = Bench::new(
        document("09:15:00", "spot > 1", "spot > 99999"),
        &spot_only(minutes),
    );
    let strategy = bench.strategy(judged);
    let (sim, mut view) = (bench.sim(), bench.view());
    view.advance(second);
    let previous = BTreeMap::new();
    let market = RunMarket {
        strategy: &strategy,
        view: &view,
        sim: &sim,
        now: moment(second, None),
        tracks: &[],
        previous: &previous,
        named_vix: &[],
    };
    market.minute(MinuteSeries::Spot, 0)
}

fn entry_at_on(minutes: u32, judged: Judged) -> Vec<(u64, String, String)> {
    let bench = Bench::new(example(), &spot_only(&[[BELOW; 4]; 60]));
    let grid = FrameGrid::of(Timeframe::of_minutes(minutes).unwrap());
    let mut strategy = bench.strategy(judged).with_candle_frames(grid);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    let frames = bench.seconds.iter().copied();
    for second in frames.filter(|second| grid.offset(*second).is_multiple_of(grid.point_seconds()))
    {
        view.advance(second);
        sim.fill_pending(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, None));
    }
    let entries = ["entry_delayed", "entry_missed"];
    strategy
        .events()
        .iter()
        .filter(|event| entries.contains(&event.kind.as_str()))
        .map(|event| {
            (
                event.ts as u64 / 1_000,
                event.kind.clone(),
                event.detail.clone(),
            )
        })
        .collect()
}

#[test]
fn an_entry_at_a_time_fires_at_the_first_frame_after_it_within_one_frame_of_the_run() {
    let delayed = |second: u64, seconds: u64| {
        let detail = format!(r#"{{"seconds":{seconds}}}"#);
        vec![(second, "entry_delayed".to_string(), detail)]
    };
    assert_eq!(
        entry_at_on(15, Judged::EveryFrame),
        delayed(OPEN + 450, 150)
    );
    assert_eq!(entry_at_on(15, Judged::Closes), delayed(OPEN + 900, 600));
    assert_eq!(entry_at_on(10, Judged::Closes), delayed(OPEN + 600, 300));
    assert_eq!(
        entry_at_on(60, Judged::EveryFrame),
        delayed(OPEN + 900, 600)
    );
    assert_eq!(entry_at_on(1, Judged::EveryFrame), []);
}

fn entries(from: &str, minutes: &[Minute], judged: Judged) -> Vec<u64> {
    walk(
        document(from, "spot > 25000", "spot > 99999"),
        minutes,
        judged,
    )
    .entries
}

#[test]
fn an_entry_true_only_at_an_open_or_an_extreme_frame_enters_there_unless_iv_is_known_at_closes_only()
 {
    let minutes = [[ABOVE, ABOVE, ABOVE, BELOW], [BELOW, BELOW, BELOW, ABOVE]];
    assert_eq!(
        entries("09:15:00", &minutes, Judged::EveryFrame),
        [OPEN + 15]
    );
    assert_eq!(entries("09:15:00", &minutes, Judged::Seconds), [OPEN + 15]);
    assert_eq!(entries("09:15:00", &minutes, Judged::Closes), [OPEN + 120]);
    let at_the_extreme = [[BELOW, ABOVE, BELOW, BELOW]];
    assert_eq!(
        entries("09:15:00", &at_the_extreme, Judged::EveryFrame),
        [OPEN + 30]
    );
    assert!(entries("09:15:00", &at_the_extreme, Judged::Closes).is_empty());
}

#[test]
fn an_entry_s_edge_is_measured_from_the_previous_frame_or_from_the_last_close() {
    let held_across = [
        [BELOW, BELOW, BELOW, ABOVE],
        [BELOW, BELOW, BELOW, ABOVE],
        [BELOW, BELOW, BELOW, BELOW],
        [BELOW, BELOW, BELOW, ABOVE],
    ];
    assert_eq!(
        entries("09:16:10", &held_across, Judged::EveryFrame),
        [OPEN + 120]
    );
    assert_eq!(
        entries("09:16:10", &held_across, Judged::Closes),
        [OPEN + 240]
    );
    let risen_since = [[BELOW, BELOW, BELOW, BELOW], [ABOVE, ABOVE, ABOVE, ABOVE]];
    assert_eq!(
        entries("09:16:10", &risen_since, Judged::EveryFrame),
        [OPEN + 75]
    );
    assert_eq!(
        entries("09:16:10", &risen_since, Judged::Closes),
        [OPEN + 120]
    );
}

#[test]
fn an_exit_condition_is_judged_at_every_frame() {
    let document = document("09:15:00", "spot > 25000", "spot > 25200");
    let minutes = [[BELOW, BELOW, BELOW, ABOVE], [ABOVE, HIGHER, ABOVE, ABOVE]];
    let decided = walk(document, &minutes, Judged::EveryFrame);
    assert_eq!(
        decided,
        Decided {
            entries: vec![OPEN + 60],
            exits: vec![OPEN + 90],
        }
    );
}

#[test]
fn spike_s_minute_for_today_on_candle_frames_is_the_close_frame_s_value() {
    let minutes = [[2_501_000, 2_499_000, 2_503_000, 2_502_000]];
    let frames = Judged::EveryFrame;
    assert_eq!(spike_minute(&minutes, frames, OPEN + 60), Some(2_502_000.0));
    assert_eq!(
        spike_minute(&minutes, Judged::Seconds, OPEN + 60),
        Some(2_503_000.0)
    );
    assert_eq!(spike_minute(&minutes, frames, OPEN + 45), None);
}
