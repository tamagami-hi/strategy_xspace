use super::support::{attribute, base_of, parts_sum, rates, row_on};
use crate::archive::support::fixtures;
use crate::backtest::support::{Bench, example, fields};
use crate::exposure::attribution::{Attributed, STEP_SECONDS};
use crate::exposure::leg::step;
use crate::exposure::read::Read;
use crate::exposure::rows::{DAY_END, FILL};
use serde_json::Value;
use std::fs;
use time::Date;
use time::macros::date;

const DAY_1: Date = date!(2026 - 10 - 26);
const DAY_2: Date = date!(2026 - 10 - 28);
const ROUNDING_OF_FIVE_PARTS: i64 = 3;
const F32_PAISE: f64 = 25.0;

fn example_a() -> Attributed {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&example(), fields(DAY_1, DAY_2));
    summary.unwrap();
    let stored = base_of(folder.path());
    attribute(&bench.archive, &stored, &rates()).attributed
}

fn worked() -> Value {
    let path = fixtures().join("exposure/steps.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn read(forward: f64, years: f64, sigma: f64) -> Read {
    Read {
        second: 0,
        mid: 0.0,
        forward,
        years,
        sigma,
        delta: 0.5,
        gamma: 0.001,
        theta: -20.0,
        vega: 10.0,
    }
}

#[test]
fn one_step_s_four_parts_are_the_formula_worked_by_hand() {
    let (from, to) = (
        read(2_450_000.0, 6.0 / 365.0, 0.12),
        read(2_450_500.0, 5.5 / 365.0, 0.13),
    );
    let parts = step(&from, &to, -65.0);
    let near = |found: f64, want: f64| assert!((found - want).abs() < 1e-6, "{found} for {want}");
    near(parts.delta, -16_250.0);
    near(parts.gamma, -81.25);
    near(parts.theta, 65_000.0);
    near(parts.vega, -65_000.0);
}

#[test]
fn the_fixture_s_step_is_the_step_the_code_reads_on() {
    assert_eq!(worked()["step_seconds"], STEP_SECONDS);
}

#[test]
fn example_a_s_days_agree_with_the_attribution_worked_apart_with_scipy() {
    let attributed = example_a();
    let days = worked();
    for day in days["days"].as_array().unwrap() {
        let date = if day["date"] == "2026-10-26" {
            DAY_1
        } else {
            DAY_2
        };
        let row = row_on(&attributed, date);
        assert_eq!(row.gross_pnl, day["gross_pnl"].as_i64());
        assert_eq!(row.unknown, None);
        assert_eq!(row.unread, Some(0));
        assert_eq!(i64::from(row.reads), day["reads"].as_i64().unwrap());
        let found = [
            ("delta", row.delta),
            ("gamma", row.gamma),
            ("theta", row.theta),
            ("vega", row.vega),
            ("execution", row.execution),
            ("residual", row.residual),
        ];
        for (name, value) in found {
            let want = day[name].as_f64().unwrap();
            let off = (value.unwrap() as f64 - want).abs();
            assert!(off <= F32_PAISE, "{name} on {date}: {value:?} for {want}");
        }
    }
}

#[test]
fn the_parts_and_the_residual_equal_the_day_s_gross_exactly_on_every_row() {
    let attributed = example_a();
    assert_eq!(attributed.rows.len(), 2);
    for row in &attributed.rows {
        let total = parts_sum(row) + row.residual.unwrap();
        assert_eq!(Some(total), row.gross_pnl, "{row:?}");
    }
}

#[test]
fn the_residual_is_the_mid_path_summed_apart_less_the_parts() {
    let attributed = example_a();
    let days = worked();
    for (row, day) in attributed.rows.iter().zip(days["days"].as_array().unwrap()) {
        let path = day["path"].as_f64().unwrap().round() as i64;
        let used = parts_sum(row) - row.execution.unwrap();
        let off = (path - used - row.residual.unwrap()).abs();
        assert!(off <= ROUNDING_OF_FIVE_PARTS, "{off} on {}", row.date);
    }
}

#[test]
fn execution_is_the_fills_against_the_mids_of_their_own_frames_worked_by_hand() {
    let attributed = example_a();
    let first = [10_150.0 - 10_140.0, 9_692.5 - 9_685.0, 10_132.5 - 10_125.0];
    let closing = [12_710.0 - 12_700.0, 12_120.0 - 12_110.0, 9_020.0 - 9_010.0];
    let lost: f64 = first.iter().chain(&closing).sum();
    let want = (-65.0 * lost) as i64;
    assert_eq!(row_on(&attributed, DAY_1).execution, Some(want));
}

#[test]
fn the_book_has_a_row_at_each_fill_with_the_legs_left_open_after_it() {
    let attributed = example_a();
    let fills: Vec<_> = attributed
        .book
        .iter()
        .filter(|row| row.date == DAY_1)
        .collect();
    assert!(fills.iter().all(|row| row.kind == FILL));
    let open: Vec<i32> = fills.iter().map(|row| row.open_legs).collect();
    assert_eq!(open, [1, 2, 1, 2, 1, 0]);
    let both = fills[1];
    let days = worked();
    let want = &days["days"][0]["book_after_entry"];
    let near = |found: Option<f64>, name: &str| {
        let want = want[name].as_f64().unwrap();
        let off = (found.unwrap() - want).abs() / want.abs();
        assert!(off < 1e-3, "{name}: {found:?} for {want}");
    };
    near(both.delta, "delta");
    near(both.gamma, "gamma");
    near(both.theta, "theta");
    near(both.vega, "vega");
    near(both.forward_paise, "forward_paise");
    let flat = fills.last().unwrap();
    assert_eq!((flat.delta, flat.forward_paise), (Some(0.0), None));
    assert!(!attributed.book.iter().any(|row| row.kind == DAY_END));
}

#[test]
fn the_record_names_the_convention_the_clock_and_the_row_it_read() {
    let record = example_a().record;
    assert_eq!(record.convention, "sticky_strike");
    assert_eq!(record.time_basis, "calendar");
    assert_eq!(record.step_seconds, 300);
    assert_eq!((record.days_held, record.days_read), (2, 2));
    let ids: Vec<i64> = record.risk_free_rates.iter().map(|row| row.id).collect();
    assert_eq!(ids, [super::support::RATE_ID]);
}
