use super::books::spike_pair;
use super::condition_sides::PUT_DAY;
use crate::backtest::support::{Bench, edited, example, fields};
use crate::metrics::joint::{Joined, RunFiles, joint};
use crate::metrics::value::Metric;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::positions::{POSITIONS_FILE, Position};
use crate::results::table::{Table, read_table};
use crate::results::trades::{TRADES_FILE, Trade};
use serde_json::Value;
use std::path::Path;
use time::Date;
use time::macros::date;

const FROM: Date = date!(2026 - 10 - 19);
const TO: Date = date!(2026 - 10 - 28);

fn read<T: Table>(folder: &Path, name: &str) -> Vec<T> {
    read_table(&folder.join(name)).unwrap()
}

fn base_positions(folder: &Path) -> Vec<Position> {
    read(&folder.join("analysis/base/view"), POSITIONS_FILE)
}

fn single_leg() -> crate::spec::document::Document {
    edited(|json| {
        let call = json["legs"][0].clone();
        json["legs"] = Value::Array(vec![call]);
    })
}

#[test]
fn a_single_leg_run_counts_each_leg_as_its_own_position() {
    let bench = Bench::examples();
    let (_folder, summary) = bench.run(&single_leg(), fields(FROM, TO));
    let metrics = summary.unwrap().metrics;
    assert!(
        metrics
            .legs
            .value
            .is_some_and(|legs| legs == metrics.trades.value.unwrap())
    );
}

#[test]
fn the_kept_single_leg_metrics_at_ssp_schema_1_is_refused_naming_its_version() {
    let kept =
        crate::archive::support::fixtures().join("examples/metrics/single-leg-run-metrics.json");
    let refused = read_json::<serde_json::Value>(&kept).unwrap_err();
    assert!(
        matches!(
            &refused,
            crate::results::ResultsError::UnknownSchema { found, expected: 2 } if found == "1"
        ),
        "{refused}"
    );
}

#[test]
fn a_single_leg_s_open_p_and_l_read_from_the_second_path_is_its_own_excursion() {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&single_leg(), fields(FROM, TO));
    summary.unwrap();
    let at = folder.path();
    let (trades, path, fills): (Vec<Trade>, Vec<Stretch>, Vec<Fill>) = (
        read(at, TRADES_FILE),
        read(at, PATH_FILE),
        read(at, FILLS_FILE),
    );
    let files = RunFiles {
        fills: &fills,
        trades: &trades,
        path: &path,
        intraday: true,
    };
    assert_eq!(trades.len(), 8);
    let joined = Joined::of(&files);
    for trade in &trades {
        assert_eq!(
            joint(&[trade], &joined),
            Ok((trade.mae, trade.mfe)),
            "{trade:?}"
        );
    }
}

#[test]
fn example_a_s_straddle_with_its_re_entries_is_one_position_a_day_with_its_legs_together() {
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, summary) = bench.run(&example(), range);
    let metrics = summary.unwrap().metrics;
    let rows = base_positions(folder.path());
    let legs: Vec<u16> = rows.iter().map(|row| row.legs).collect();
    assert_eq!(legs.iter().sum::<u16>(), 5);
    assert_eq!(rows.len(), 2);
    assert!(rows[0].entry_date < rows[1].entry_date);
    assert!(
        rows.iter()
            .all(|row| row.mae.is_some() && row.mfe.is_some())
    );
    assert!(metrics.edge_ratio.value.is_some());
    assert_eq!(metrics.edge_ratio.cause, None);
}

#[test]
fn the_spike_pair_s_put_and_its_call_handed_over_in_one_second_are_two_positions() {
    let bench = Bench::sides();
    let (folder, summary) = bench.run(&spike_pair(), fields(PUT_DAY, PUT_DAY));
    let metrics = summary.unwrap().metrics;
    let rows = base_positions(folder.path());
    let shape: Vec<(u32, u16, u16)> = rows
        .iter()
        .map(|row| (row.position, row.book, row.legs))
        .collect();
    assert_eq!(shape, vec![(1, 0, 2), (2, 1, 2)]);
    assert_eq!(rows[0].exit_ts, Some(rows[1].entry_ts));
    assert!(rows.iter().all(|row| row.mae.is_some()));
    assert_eq!(metrics.trades, Metric::count(2, 2));
    assert_eq!(metrics.legs, Metric::count(4, 4));
}
