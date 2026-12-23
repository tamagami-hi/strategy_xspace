use super::ground::{Asked, Ground, bytes_of, folders, trials};
use super::{refused, walk_groups};
use crate::backtest::candle_run::{self, run_on_candles};
use crate::backtest::candle_sources::grouped;
use crate::backtest::candle_trials::Told;
use crate::backtest::candle_walk;
use crate::backtest::days::{Keep, Simulated, Wave, simulate, simulate_wave};
use crate::backtest::groups::grouped_by;
use crate::backtest::hybrid::Prefer;
use crate::backtest::hybrid_walk::hybrid_key;
use crate::backtest::input::RunInput;
use crate::backtest::ohlc_support::{entering_on, ohlc_fields};
use crate::backtest::support::{fields, read_only};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::expressions::Expressions;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::spec::values::ParamValues;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::macros::date;

const FIVE_MINUTE_BARS: &str = r#"time >= 09:30:00 and ema(bar(spot, "5m").close, 3) > 0"#;
const DAILY_BARS: &str = r#"time >= 09:30:00 and spot > 0 and sma(bar(spot, "1d").close, 2) > 0"#;

fn needing_none() -> Document {
    read_only(&entering_on("time >= 09:30:00 and spot > 0"))
}

fn checked_on_closes() -> Document {
    let mut spec = entering_on("time >= 09:30:00 and spot > 0");
    let risk = &mut spec["legs"][0]["risk"];
    risk["stop_loss"] = json!({ "type": "pct", "value": 20 });
    risk["check_on"] = json!({ "type": "candle_close", "timeframe": "5m" });
    read_only(&spec)
}

fn on(condition: &str) -> Document {
    read_only(&entering_on(condition))
}

fn warms(document: &Document, mode: DataMode) -> bool {
    let bar = (mode != DataMode::PerSecond).then_some(BarTimeframe::M1);
    let state = Expressions::of_run(document, (mode, bar)).unwrap();
    state.is_some_and(|state| state.needs_warm_up())
}

fn filled(folder: &Path) -> bool {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    !fills.is_empty()
}

fn but_its_prefetch(simulated: Simulated) -> Simulated {
    Simulated {
        days_opened_cold: 0,
        ..simulated
    }
}

#[test]
fn a_per_second_trial_that_needs_no_warm_up_equals_its_own_run_beside_ones_that_do() {
    let documents = [
        needing_none(),
        on(FIVE_MINUTE_BARS),
        on(DAILY_BARS),
        checked_on_closes(),
    ];
    let warm = documents
        .each_ref()
        .map(|one| warms(one, DataMode::PerSecond));
    assert_eq!(warm, [false, true, true, false]);
    let ground = Ground::new();
    let range = (date!(2026 - 10 - 22), date!(2026 - 10 - 26));
    let asked = Asked {
        range,
        ..Asked::of(&documents[0], Prefer::Seconds)
    };
    let scratch = tempdir().unwrap();
    ground.walked(asked, scratch.path(), |input, _, extras| {
        let input = RunInput {
            fields: fields(range.0, range.1),
            ..*input
        };
        let quiet = AtomicBool::new(false);
        let own = documents.each_ref().map(|one| {
            let ran = simulate(&input, one, None, extras, &mut |_| {}, &quiet);
            but_its_prefetch(ran.unwrap())
        });
        let fills = own.each_ref().map(|one| one.fills.len());
        assert!(fills.iter().all(|count| *count > 0), "{fills:?}");
        for order in [[0, 1, 2, 3], [3, 2, 1, 0]] {
            let together = order.map(|place| documents[place].clone());
            for threads in [1, 3] {
                let wave = Wave {
                    documents: &together,
                    in_run: None,
                    risk_free_rates: extras.risk_free_rates,
                    market_rows: &[],
                    minute_rows: &[],
                    threads,
                    keep: Keep::RUN,
                    entries_end: &[],
                    ticks: None,
                    prepared: None,
                    daily: None,
                };
                let ran = simulate_wave(&input, &wave, &mut |_| {}, &quiet).unwrap();
                for (place, one) in order.into_iter().zip(ran) {
                    assert!(but_its_prefetch(one) == own[place], "{place} in {order:?}");
                }
            }
        }
    });
}

#[test]
fn a_candle_trial_without_daily_bars_equals_its_own_run_beside_one_with_them() {
    let documents = [needing_none(), on(DAILY_BARS), needing_none()];
    let ground = Ground::new();
    let range = (date!(2026 - 09 - 02), date!(2026 - 09 - 03));
    let asked = Asked {
        range,
        ..Asked::of(&documents[0], Prefer::Minutes)
    };
    let scratch = tempdir().unwrap();
    ground.walked(asked, scratch.path(), |input, hybrid, extras| {
        let run = &hybrid.candles;
        let input = RunInput {
            fields: ohlc_fields(range.0, range.1),
            catalogue: hybrid.candle_catalogue,
            ..*input
        };
        let quiet = AtomicBool::new(false);
        let checked = documents.each_ref().map(|document| {
            let one = RunInput { document, ..input };
            candle_run::refused(&one, run, extras.accepted).unwrap()
        });
        let sessions = input.tables.sessions;
        let groups = grouped(run, &checked, input.fields.bar_timeframe, sessions).unwrap();
        assert_eq!(groups.len(), 1);
        let written = folders(documents.len());
        let values = vec![ParamValues::new(); documents.len()];
        let trials = trials(&values, &written);
        let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
        let given = (checked.as_slice(), trials.as_slice());
        candle_walk::walk_groups(&input, run, extras, given, 2, told, &quiet).unwrap();
        for (document, folder) in documents.iter().zip(&written) {
            let own = tempdir().unwrap();
            let one = RunInput {
                document,
                folder: own.path(),
                ..input
            };
            run_on_candles(&one, run, extras, &mut |_| {}, &quiet).unwrap();
            assert!(filled(own.path()));
            assert!(bytes_of(folder.path()) == bytes_of(own.path()));
        }
    });
}

#[test]
fn a_hybrid_trial_that_needs_no_warm_up_equals_its_own_run_beside_one_that_does() {
    let documents = [needing_none(), on(FIVE_MINUTE_BARS), needing_none()];
    let warm = documents.each_ref().map(|one| warms(one, DataMode::Hybrid));
    assert_eq!(warm, [false, true, false]);
    let ground = Ground::new();
    let own = ParamValues::new();
    for prefer in Prefer::ALL {
        let asked = Asked::of(&documents[0], prefer);
        let written = folders(documents.len());
        let scratch = tempdir().unwrap();
        ground.walked(asked, scratch.path(), |input, hybrid, extras| {
            let checked = documents.each_ref().map(|document| {
                let one = RunInput { document, ..*input };
                refused(&one, hybrid, extras.accepted).unwrap()
            });
            let groups = grouped_by(&checked, |applied| hybrid_key(input, hybrid, applied));
            assert_eq!(groups.unwrap().len(), 1);
            let values = vec![own.clone(); documents.len()];
            let trials = trials(&values, &written);
            let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
            let quiet = AtomicBool::new(false);
            walk_groups(input, hybrid, extras, (&checked, &trials), 2, told, &quiet).unwrap();
        });
        for (document, folder) in documents.iter().zip(&written) {
            let (alone, _) = ground.alone(Asked::of(document, prefer), &own);
            assert!(filled(alone.path()));
            assert!(
                bytes_of(folder.path()) == bytes_of(alone.path()),
                "{prefer:?}"
            );
        }
    }
}
