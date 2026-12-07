use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField, WIRE_ORDER};
use crate::archive::layout::chain_day_files;
use crate::archive::support::{day_file, day_files, days, named, write_day_file};
use crate::backtest::input::DAY_BUDGET_BYTES;
use serde_json::Value;
use time::macros::date;

const SOME: [Column; 4] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::Oi),
    Column::Quantity(QuantityField::AskQty),
];

const SECOND: u64 = 1_000;
const OPEN_MS: u64 = 1_793_160_000_000;

fn two_pass(files: ChainDayFiles, columns: &[Column]) -> (usize, DayColumns) {
    let plan = plan_day(files, columns).unwrap();
    (plan.heap_bytes(), plan.build().unwrap())
}

fn marks(values: &[Value], key: &str) -> Vec<Value> {
    values.iter().map(|value| value[key].clone()).collect()
}

fn kept_in_file_order(day: &Value) -> bool {
    let [segment] = day["segments"].as_array().unwrap().as_slice() else {
        return false;
    };
    let frames = day_file(day, segment.as_str().unwrap())["frames"]
        .as_array()
        .unwrap();
    let valid: Vec<Value> = frames
        .iter()
        .filter(|frame| frame["expect"] == "kept" || frame["expect"] == "duplicate")
        .cloned()
        .collect();
    marks(&valid, "mark") == marks(day["kept"].as_array().unwrap(), "mark")
}

fn frame(timestamp_ms: u64, rows: &[(i64, i64, u64)]) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(timestamp_ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(2_450_000i64.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in 0..2 {
        for vector in 0..15 {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (_, ltp, oi) in rows {
                let value = match vector {
                    0 => *ltp + side,
                    1 => *oi as i64,
                    _ => 7 + vector + side,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == 0 {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (strike, _, _) in rows {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

fn crafted(frames: &[Vec<u8>]) -> (tempfile::TempDir, ChainDayFiles) {
    let root = tempfile::tempdir().unwrap();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &frames);
    let files = chain_day_files(root.path(), named("NIFTY"), date!(2026 - 10 - 28));
    (root, files.unwrap().unwrap())
}

fn read_both_ways(files: ChainDayFiles, columns: &[Column]) -> (bool, DayColumns) {
    let read = open_day(files.clone(), columns, DAY_BUDGET_BYTES).unwrap();
    let once = matches!(read, ReadDay::Built { .. });
    let (planned, built) = two_pass(files, columns);
    assert_eq!(read.heap_bytes(), planned);
    let day = read.build().unwrap();
    assert_eq!(day.heap_bytes(), built.heap_bytes());
    assert_eq!(day, built);
    (once, day)
}

#[test]
fn every_fixture_day_read_in_one_pass_equals_its_two_pass_build() {
    let none: [Column; 0] = [];
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let label = format!("{} {}", day["root"], day["date"]);
        for columns in [&none[..], &SOME[..], &WIRE_ORDER[..]] {
            let (once, _) = read_both_ways(day_files(day), columns);
            assert_eq!(once, kept_in_file_order(day), "{label}");
        }
    }
}

#[test]
fn wide_values_read_in_one_pass_equal_the_two_pass_build() {
    let wide = i64::from(i32::MAX) + 5;
    let frames = [
        frame(OPEN_MS, &[(2_440_000, 900, 10), (2_450_000, wide, 1 << 40)]),
        frame(
            OPEN_MS + SECOND,
            &[(2_450_000, i64::from(i32::MIN), u64::from(u32::MAX))],
        ),
        frame(OPEN_MS + 2 * SECOND, &[(2_450_000, 640, 4)]),
    ];
    let (_root, files) = crafted(&frames);
    let (once, day) = read_both_ways(files, &WIRE_ORDER);
    assert!(once);
    assert_eq!(day.len(), 3);
}

#[test]
fn a_repeated_or_earlier_second_leaves_the_day_to_its_two_pass_build() {
    let rows = [(2_450_000, 650, 4)];
    let repeated = [
        frame(OPEN_MS, &rows),
        frame(OPEN_MS + SECOND, &rows),
        frame(OPEN_MS + SECOND + 400, &[(2_450_000, 660, 5)]),
    ];
    let earlier = [
        frame(OPEN_MS + 2 * SECOND, &rows),
        frame(OPEN_MS, &[(2_450_000, 660, 5)]),
        frame(OPEN_MS + 3 * SECOND, &rows),
    ];
    for (frames, duplicates) in [(&repeated, 1), (&earlier, 0)] {
        let (_root, files) = crafted(frames);
        let (once, day) = read_both_ways(files, &WIRE_ORDER);
        assert!(!once);
        assert_eq!(day.duplicates(), duplicates);
    }
}

#[test]
fn a_day_over_its_budget_is_left_to_the_two_pass_plan_that_refuses_it() {
    let rows: Vec<(i64, i64, u64)> = (0..40).map(|at| (2_400_000 + at * 5_000, 500, 9)).collect();
    let frames: Vec<Vec<u8>> = (0..30)
        .map(|second| frame(OPEN_MS + second * SECOND, &rows))
        .collect();
    let (_root, files) = crafted(&frames);
    let (planned, built) = two_pass(files.clone(), &WIRE_ORDER);
    let under = open_day(files.clone(), &WIRE_ORDER, planned - 1).unwrap();
    assert!(matches!(under, ReadDay::Planned(_)));
    assert_eq!(under.heap_bytes(), planned);
    let cells_over = open_day(files.clone(), &WIRE_ORDER, 30 * 40 * 30 * 4 - 1).unwrap();
    assert!(matches!(cells_over, ReadDay::Planned(_)));
    assert_eq!(cells_over.build().unwrap(), built);
    let exact = open_day(files, &WIRE_ORDER, planned).unwrap();
    assert!(matches!(exact, ReadDay::Built { .. }));
    assert_eq!(exact.build().unwrap(), built);
}

#[test]
fn a_refused_day_is_refused_as_its_plan_refuses_it() {
    for day in days().iter().filter(|d| !d["day_error"].is_null()) {
        let once = open_day(day_files(day), &SOME, DAY_BUDGET_BYTES).err();
        let planned = plan_day(day_files(day), &SOME).err();
        assert!(once.is_some(), "{} {}", day["root"], day["date"]);
        assert_eq!(once, planned, "{} {}", day["root"], day["date"]);
    }
}

#[test]
fn a_projection_lets_go_of_its_cells_once_they_pass_its_room() {
    let rows: Vec<(i64, i64, u64)> = (0..40).map(|at| (2_400_000 + at * 5_000, 500, 9)).collect();
    let frames: Vec<Vec<u8>> = (0..3)
        .map(|second| frame(OPEN_MS + second * SECOND, &rows))
        .collect();
    let (_root, files) = crafted(&frames);
    let cells_bytes = 3 * 40 * 30 * 4;
    for (budget, holds) in [(cells_bytes, true), (cells_bytes - 1, false)] {
        let mut projection = Projection::new(Layout::of(&WIRE_ORDER), budget);
        scan_segment_axes_with(
            &files.segments[0],
            files.underlying,
            files.date,
            &mut |entry, payload, header| projection.record(entry, payload, header),
        );
        assert_eq!(projection.kept.is_some(), holds, "{budget}");
    }
}

#[test]
fn a_day_whose_room_cannot_be_reserved_is_left_to_its_two_pass_build() {
    let day = days()
        .iter()
        .find(|d| d["day_error"].is_null() && kept_in_file_order(d))
        .unwrap();
    for budget in [usize::MAX, usize::MAX / 2] {
        let read = open_day(day_files(day), &WIRE_ORDER, budget).unwrap();
        assert!(matches!(read, ReadDay::Planned(_)), "{budget}");
        assert_eq!(
            read.build().unwrap(),
            two_pass(day_files(day), &WIRE_ORDER).1
        );
    }
}
