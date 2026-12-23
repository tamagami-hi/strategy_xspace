use super::ground::{Asked, Ground, folders, picked, trials};
use crate::backtest::candle_run::run_on_candles;
use crate::backtest::candle_trials::{Told, run_trials_hybrid, run_trials_on_candles};
use crate::backtest::groups::{Walking, walk_trials};
use crate::backtest::hybrid::{HybridRun, Prefer, run_hybrid};
use crate::backtest::input::{Extras, RunError, RunInput};
use crate::backtest::ohlc_support::{ohlc_fields, put_credit};
use crate::backtest::support::read_only;
use crate::spec::document::Document;
use serde_json::json;
use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::macros::date;

const BUG: &str = "a bug on the day's way";

fn heard<T: Debug>(walk: impl FnOnce() -> Result<T, RunError>) -> String {
    match catch_unwind(AssertUnwindSafe(walk)) {
        Ok(Err(RunError::Unsupported(why))) => why,
        Ok(ended) => format!("{ended:?}"),
        Err(_) => "the panic left the engine".to_string(),
    }
}

fn swept() -> Document {
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 2, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    read_only(&spec)
}

fn over_both<T>(
    walk: impl Fn(&RunInput<'_>, &RunInput<'_>, &HybridRun<'_>, &Extras<'_>) -> T,
) -> T {
    let ground = Ground::new();
    let document = swept();
    let range = (date!(2026 - 09 - 01), date!(2026 - 09 - 03));
    let asked = Asked {
        range,
        ..Asked::of(&document, Prefer::Seconds)
    };
    let scratch = tempdir().unwrap();
    let (told, _) = ground.walked(asked, scratch.path(), |input, hybrid, extras| {
        let on_candles = RunInput {
            fields: ohlc_fields(range.0, range.1),
            catalogue: hybrid.candle_catalogue,
            ..*input
        };
        walk(input, &on_candles, hybrid, extras)
    });
    told
}

#[test]
fn a_panic_between_a_group_s_days_fails_its_sweep_with_the_engine_s_message() {
    let picks = picked("lots", &["1", "2"]);
    let seen = over_both(|input, on_candles, hybrid, extras| {
        let quiet = AtomicBool::new(false);
        let written = folders(picks.len());
        let trials = trials(&picks, &written);
        [1, 2].map(|threads| {
            let hybrids = heard(|| {
                let told: Told<'_> = (&mut |_| panic!("{BUG}"), &mut |_, _| {});
                run_trials_hybrid(input, hybrid, extras, &trials, threads, told, &quiet)
            });
            let candles = heard(|| {
                let told: Told<'_> = (&mut |_| panic!("{BUG}"), &mut |_, _| {});
                let on = &hybrid.candles;
                run_trials_on_candles(on_candles, on, extras, &trials, threads, told, &quiet)
            });
            [hybrids, candles]
        })
    });
    assert_eq!(
        seen,
        [[(); 2]; 2].map(|kinds| kinds.map(|()| format!("the engine panicked: {BUG}")))
    );
}

#[test]
fn a_panic_between_a_single_run_s_days_ends_it_with_the_same_message() {
    let seen = over_both(|input, on_candles, hybrid, extras| {
        let quiet = AtomicBool::new(false);
        [
            heard(|| run_hybrid(input, hybrid, extras, &mut |_| panic!("{BUG}"), &quiet)),
            heard(|| {
                let on = &hybrid.candles;
                run_on_candles(on_candles, on, extras, &mut |_| panic!("{BUG}"), &quiet)
            }),
        ]
    });
    assert_eq!(
        seen,
        [(); 2].map(|()| format!("the engine panicked: {BUG}"))
    );
}

#[test]
fn a_panic_while_a_group_s_days_are_surveyed_fails_its_sweep_with_the_engine_s_message() {
    let picks = picked("lots", &["1", "2"]);
    let documents = [swept(), swept()];
    let seen = over_both(|input, _, hybrid, extras| {
        let written = folders(picks.len());
        let trials = trials(&picks, &written);
        let walking = Walking {
            input,
            candles: &hybrid.candles,
            extras,
            threads: 2,
            stop: &AtomicBool::new(false),
        };
        heard(|| {
            let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
            let surveyed = |_: (), _: &[Document]| panic!("{BUG}");
            walk_trials(
                &walking,
                (&documents, &trials),
                vec![((), vec![0, 1])],
                surveyed,
                told,
            )
        })
    });
    assert_eq!(seen, format!("the engine panicked: {BUG}"));
}
