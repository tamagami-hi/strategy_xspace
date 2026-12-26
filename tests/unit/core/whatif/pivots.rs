use super::*;
use crate::whatif::days::Index;
use crate::whatif::held::tests::what_if;
use crate::whatif::lock::spot_of;
use crate::whatif::looking::{Asks, IndexLent};
use time::macros::date;

const TUESDAY: Date = date!(2021 - 01 - 05);

fn level(pivots: &Pivots, name: &str) -> f64 {
    let held = pivots.levels.iter().find(|(held, _)| *held == name);
    held.unwrap().1
}

#[test]
fn the_levels_are_worked_out_unrounded_and_rounded_once() {
    let pivots = Pivots::of(TUESDAY, [2_006_120.0, 1_990_285.0, 1_998_740.0]);
    let by_hand = [
        ("S3", 1_974_808.33, 1_974_810),
        ("S2", 1_982_546.67, 1_982_545),
        ("S1", 1_990_643.33, 1_990_645),
        ("low", 1_990_285.0, 1_990_285),
        ("close", 1_998_740.0, 1_998_740),
        ("P", 1_998_381.67, 1_998_380),
        ("central_upper", 1_998_560.83, 1_998_560),
        ("high", 2_006_120.0, 2_006_120),
        ("R1", 2_006_478.33, 2_006_480),
        ("R2", 2_014_216.67, 2_014_215),
        ("R3", 2_022_313.33, 2_022_315),
    ];
    for (name, wanted, rounded) in by_hand {
        let found = level(&pivots, name);
        assert!((found - wanted).abs() < 0.01, "{name}: {found}");
        assert_eq!(to_the_step(found), rounded, "{name}");
    }
    assert!((level(&pivots, "central_lower") - 1_998_202.5).abs() < 0.01);
}

#[test]
fn a_close_under_the_middle_of_the_day_and_one_over_it_keep_the_central_two_in_order() {
    for close in [1_991_000.0, 2_005_000.0] {
        let pivots = Pivots::of(TUESDAY, [2_006_120.0, 1_990_285.0, close]);
        let [lower, middle, upper] =
            ["central_lower", "P", "central_upper"].map(|name| level(&pivots, name));
        assert!(lower < middle && middle < upper, "{close}");
    }
}

#[test]
fn a_day_s_high_and_low_are_the_furthest_of_both_columns_and_its_close_the_last_minute_s() {
    let lent = IndexLent::of(Index::Nifty, TUESDAY, Asks::ToJudge).unwrap();
    let day = spot_of(&what_if(), &lent).unwrap();
    let cells = || day.reading.frames.iter().map(|frame| frame.cells[0]);
    let both = |cell: crate::candles::frame::Cell| [cell.high().unwrap(), cell.low().unwrap()];
    let pivots = Pivots::of_day(TUESDAY, &day).unwrap();
    let (highest, lowest) = (
        cells().flat_map(both).max().unwrap(),
        cells().flat_map(both).min().unwrap(),
    );
    assert_eq!(level(&pivots, "high"), highest as f64);
    assert_eq!(level(&pivots, "low"), lowest as f64);
    let close = cells().next_back().unwrap().close().unwrap();
    assert_eq!(level(&pivots, "close"), close as f64);
}
