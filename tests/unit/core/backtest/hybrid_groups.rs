use super::ground::{
    Asked, FROM, Ground, Swept, TO, bytes_of, decodes, folders, laid, picked, trials,
};
use super::stock_tests::{CANDLE_DAY, SECOND_DAY, StockBench, opening_at_0915};
use crate::archive::source::opens::take;
use crate::archive::support::fixtures;
use crate::backtest::candle_trials::{Told, run_trials_hybrid};
use crate::backtest::hybrid::Prefer;
use crate::backtest::input::RunError;
use crate::backtest::ohlc_support::{entering_on, put_credit, spiked};
use crate::backtest::support::{files_in, read_only};
use crate::backtest::trials::trial_document;
use crate::metrics::report::METRICS_FILE;
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource};
use crate::results::entry_iv::read_entry_ivs;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tempfile::tempdir;
use time::Date;
use time::macros::date;

fn stops() -> Document {
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    read_only(&spec)
}

fn overnight() -> Document {
    let mut spec = put_credit();
    spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    spec["timing"]["exit_time"] = Value::Null;
    spec["timing"]["no_reentry_after"] = Value::Null;
    spec["overall_risk"] = Value::Null;
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 3, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    read_only(&spec)
}

fn remembering() -> Document {
    let mut spec = entering_on(r#"spot >= ema(bar(spot, "5m").close, param("n"))"#);
    spec["parameters"] = json!({
        "n": { "value": 2, "sweep": { "values": [2, 9, 90] } }
    });
    read_only(&spec)
}

fn sources(folder: &Path) -> Vec<(Date, Option<DataSource>)> {
    let days: Vec<DailyRow> = read_table(&folder.join(DAILY_FILE)).unwrap();
    days.iter().map(|day| (day.date, day.data_source)).collect()
}

fn changes(folder: &Path) -> usize {
    let walked = sources(folder);
    walked
        .windows(2)
        .filter(|pair| pair[0].1 != pair[1].1)
        .count()
}

fn fills_in(folder: &Path) -> Vec<Fill> {
    read_table(&folder.join(FILLS_FILE)).unwrap()
}

#[test]
fn the_range_changes_source_five_times_seconds_first_and_three_times_minutes_first() {
    let ground = Ground::new();
    let document = stops();
    let picks = picked("sl_pct", &["30"]);
    let changed = Prefer::ALL.map(|prefer| {
        let (folder, _) = ground.alone(Asked::of(&document, prefer), &picks[0]);
        let walked = sources(folder.path());
        assert!(
            walked.iter().all(|(_, source)| source.is_some()),
            "{walked:?}"
        );
        changes(folder.path())
    });
    assert_eq!(changed, [5, 3]);
}

#[test]
fn a_hybrid_sweep_decodes_an_archive_day_once_and_a_candle_day_for_its_survey_and_its_walk() {
    let ground = Ground::new();
    let document = stops();
    let picks = picked("sl_pct", &["10", "20", "30"]);
    for prefer in Prefer::ALL {
        for threads in [1, 3] {
            let asked = Asked {
                range: (date!(2026 - 10 - 16), TO),
                ..Asked::of(&document, prefer)
            };
            let read = ground.swept(asked, &picks, threads).read;
            let under = |folder: &str| -> Vec<u32> {
                let held = read.iter().filter(|(file, _)| file.starts_with(folder));
                held.map(|(_, decodes)| *decodes).collect()
            };
            let (archive, candles) = (under("INDICES"), under("1MIN/CHAIN"));
            assert_eq!((archive, candles), (vec![1; 8], vec![2; 2]), "{read:?}");
        }
    }
}

#[test]
fn a_hybrid_sweep_opens_each_day_as_often_as_one_run_does() {
    let ground = Ground::new();
    let document = remembering();
    let picks = picked("n", &["2", "9", "90"]);
    for prefer in Prefer::ALL {
        let asked = Asked::of(&document, prefer);
        let (_folder, own) = ground.alone(asked, &picks[2]);
        assert!(own.len() > 10, "{own:?}");
        for threads in [1, 3] {
            let swept = ground.swept(asked, &picks, threads);
            assert_eq!(swept.read, own, "{prefer:?} {threads}");
        }
    }
}

#[test]
fn trials_walked_together_across_every_change_of_source_equal_their_own_runs() {
    let ground = Ground::new();
    let picks = picked("sl_pct", &["10", "20", "30"]);
    let every = ground.each_equals_its_own_run(&stops(), &picks);
    assert_ne!(every[0], every[2]);
}

#[test]
fn trials_that_hold_overnight_across_a_change_equal_their_own_runs() {
    let ground = Ground::new();
    let document = overnight();
    let picks = picked("lots", &["1", "2", "3"]);
    ground.each_equals_its_own_run(&document, &picks);
    let (folder, _) = ground.alone(Asked::of(&document, Prefer::Seconds), &picks[0]);
    let fills = fills_in(folder.path());
    let on = |date: Date, opens: bool| {
        let found = fills.iter().filter(|fill| fill.date == date);
        found.filter(|fill| fill.opens == opens).count()
    };
    assert!(on(date!(2026 - 10 - 16), true) > 0, "{fills:?}");
    assert!(on(date!(2026 - 10 - 19), false) > 0, "{fills:?}");
}

#[test]
fn trials_whose_expressions_remember_days_equal_their_own_runs() {
    let ground = Ground::new();
    let picks = picked("n", &["2", "9", "90"]);
    let every = ground.each_equals_its_own_run(&remembering(), &picks);
    assert_ne!(every[0], every[2]);
    let (folder, _) = ground.alone(Asked::of(&remembering(), Prefer::Seconds), &picks[0]);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let restarted = events
        .iter()
        .filter(|event| event.kind == crate::backtest::WARM_UP_RESTARTED);
    assert_eq!(restarted.count(), 5);
}

#[test]
fn trials_that_read_a_minute_profile_equal_their_own_runs() {
    let ground = Ground::new();
    let picks = picked("k", &["1", "3", "1000"]);
    ground.each_equals_its_own_run(&spiked(8), &picks);
}

#[test]
fn trials_under_a_vix_filter_equal_their_own_runs() {
    let ground = Ground::new();
    let mut spec = serde_json::to_value(stops()).unwrap();
    spec["filters"]["vix"] = json!({ "op": "below", "value_x100": 1_400, "at": "day_open" });
    ground.each_equals_its_own_run(&read_only(&spec), &picked("sl_pct", &["10", "30"]));
}

fn by_delta() -> Document {
    let mut spec = entering_on(r#"atm_iv > param("rise") * ago(atm_iv, 1m)"#);
    spec["legs"][0]["strike"] = json!({ "type": "closest_delta", "target": 0.3 });
    spec["parameters"] = json!({ "rise": { "value": 1, "sweep": null } });
    read_only(&spec)
}

#[test]
fn trials_that_price_each_frame_once_for_all_equal_their_own_runs() {
    let ground = Ground::new();
    let picks = picked("rise", &["0.5", "1", "1.001"]);
    ground.each_equals_its_own_run(&by_delta(), &picks);
    let (folder, _) = ground.alone(Asked::of(&by_delta(), Prefer::Seconds), &picks[0]);
    let ivs = read_entry_ivs(folder.path()).unwrap();
    let known = |source: DataSource| {
        let days: Vec<Date> = sources(folder.path())
            .into_iter()
            .filter_map(|(date, found)| (found == Some(source)).then_some(date))
            .collect();
        let fills = fills_in(folder.path()).into_iter();
        let on = fills.filter(|fill| days.contains(&fill.date));
        on.filter(|fill| {
            let mut kept = ivs.iter().filter(|row| row.atm_iv.is_some());
            kept.any(|row| row.fill_id == fill.fill_id)
        })
        .count()
    };
    let (minutes, seconds) = (known(DataSource::Candles), known(DataSource::Archive));
    assert!(minutes > 0 && seconds > 0, "{minutes} {seconds}");
}

#[test]
fn stock_trials_share_one_vix_day_and_equal_their_own_runs() {
    let bench = StockBench::both_days();
    let mut spec = opening_at_0915();
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 3, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    spec["filters"]["vix"] = json!({ "op": "above", "value_x100": 1, "at": "day_open" });
    let document = read_only(&spec);
    let picks = picked("lots", &["1", "2", "3"]);
    let quiet = AtomicBool::new(false);
    let vix = Path::new("INDICES/NIFTY/2026-10-30.bin.zst");
    for prefer in Prefer::ALL {
        let written = folders(picks.len());
        let scratch = tempdir().unwrap();
        let walking = (&document, (CANDLE_DAY, SECOND_DAY), prefer, scratch.path());
        let read = bench.walked(walking, |input, hybrid, extras| {
            let regular = fixtures().join("examples/matrix-runs/regular");
            laid(&regular, input.archive, vix.to_str().unwrap());
            take(input.archive);
            let trials = trials(&picks, &written);
            let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
            run_trials_hybrid(input, hybrid, extras, &trials, 3, told, &quiet).unwrap();
            decodes(take(input.archive))
        });
        assert_eq!(read.get(vix), Some(&1), "{prefer:?} {read:?}");
        assert!(read.values().all(|decodes| *decodes == 1), "{read:?}");
        for (values, folder) in picks.iter().zip(&written) {
            let own = trial_document(&document, values).unwrap();
            let alone = bench.hybrid(&own, (CANDLE_DAY, SECOND_DAY), prefer);
            alone.1.unwrap();
            assert!(!fills_in(folder.path()).is_empty(), "{prefer:?}");
            assert!(bytes_of(folder.path()) == bytes_of(alone.0.path()));
        }
    }
}

#[test]
fn a_window_s_embargo_rewalks_its_trials_together_and_drops_what_each_alone_drops() {
    let ground = Ground::new();
    let document = overnight();
    let picks = picked("lots", &["1", "2", "3"]);
    let windows = [
        (FROM, date!(2026 - 10 - 16)),
        (date!(2026 - 10 - 16), date!(2026 - 10 - 28)),
    ];
    for prefer in Prefer::ALL {
        for range in windows {
            let asked = Asked {
                range,
                embargo: Some(1),
                ..Asked::of(&document, prefer)
            };
            let alone: Vec<Swept> = picks
                .iter()
                .map(|values| ground.swept(asked, std::slice::from_ref(values), 1))
                .collect();
            for threads in [1, 3] {
                let swept = ground.swept(asked, &picks, threads);
                assert_eq!(swept.read, alone[0].read, "{prefer:?} {range:?} {threads}");
                for (folder, own) in swept.folders.iter().zip(&alone) {
                    let own = own.folders[0].path();
                    assert!(
                        bytes_of(folder.path()) == bytes_of(own),
                        "{prefer:?} {range:?}"
                    );
                }
                let metrics = fs::read(swept.folders[0].path().join(METRICS_FILE)).unwrap();
                let metrics: Value = serde_json::from_slice(&metrics).unwrap();
                assert!(metrics["trades_dropped"].as_u64() > Some(0), "{range:?}");
            }
        }
    }
}

#[test]
fn a_hybrid_sweep_stopped_while_it_walks_writes_no_trial() {
    let ground = Ground::new();
    let document = stops();
    let picks = picked("sl_pct", &["10", "20", "30"]);
    for threads in [1, 3] {
        let written = folders(picks.len());
        let scratch = tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let mut done = 0;
        let asked = Asked::of(&document, Prefer::Seconds);
        let (result, _) = ground.walked(asked, scratch.path(), |input, hybrid, extras| {
            let trials = trials(&picks, &written);
            let told: Told<'_> = (&mut |_| stop.store(true, Ordering::Relaxed), &mut |_, _| {
                done += 1
            });
            run_trials_hybrid(input, hybrid, extras, &trials, threads, told, &stop)
        });
        assert!(matches!(result, Err(RunError::Stopped)), "{result:?}");
        assert_eq!(done, 0);
        assert!(
            written
                .iter()
                .all(|folder| files_in(folder.path()).is_empty())
        );
    }
}
