use crate::archive::support::fixtures;
use crate::backtest::days::Simulated;
use crate::backtest::input::{Extras, LeftOut, RunError, RunSummary};
use crate::backtest::run_source::run_source;
use crate::backtest::support::{Bench, example, fields};
use crate::backtest::trials::{Trial, run_trials};
use crate::calendar::days::UNTRUSTED_AXIS;
use crate::candles::support::copied;
use crate::clock::Opens;
use crate::results::daily::DayStatus;
use crate::spec::values::ParamValues;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 19);
const BROKEN: Date = date!(2026 - 10 - 20);
const LAST: Date = date!(2026 - 10 - 21);

fn unreadable(file: &Path) {
    fs::remove_file(file).unwrap();
    symlink("/proc/self/mem", file).unwrap();
}

fn with(damage: impl FnOnce(&Path)) -> Bench {
    let archive = copied(&fixtures().join("examples"));
    let name = format!("INDICES/NIFTY/{BROKEN}.bin.zst");
    damage(&archive.path().join(name));
    Bench::written(archive)
}

fn failed_on(result: Result<RunSummary, RunError>, date: Date) {
    let named = |cause: &str| cause.contains("INDICES/NIFTY") && cause.contains("Input/output");
    let failed = matches!(
        &result,
        Err(RunError::DayFailed { date: on, cause }) if *on == date && named(cause)
    );
    assert!(failed, "{result:?}");
}

#[test]
fn a_header_the_disk_will_not_read_fails_an_index_s_run_naming_the_day_and_the_file() {
    let bench = with(unreadable);
    let (_folder, result) = bench.run(&example(), fields(FIRST, LAST));
    failed_on(result, BROKEN);
}

#[test]
fn a_sweep_s_trials_fail_as_the_run_does() {
    let bench = with(unreadable);
    let document = example();
    let asked = fields(FIRST, LAST);
    let (own, scratch) = (tempdir().unwrap(), tempdir().unwrap());
    let trials = [Trial {
        values: &ParamValues::new(),
        folder: own.path(),
    }];
    let catalogue = bench.catalogue(&asked);
    let input = bench.input(&document, asked, &catalogue, scratch.path());
    let quiet = AtomicBool::new(false);
    let extras = Extras::default();
    let done = &mut |_: usize, _: &RunSummary| {};
    let ran = run_trials(&input, &extras, &trials, 1, &mut |_| {}, done, &quiet);
    assert!(
        matches!(ran, Err(RunError::DayFailed { date: BROKEN, .. })),
        "{ran:?}"
    );
}

#[test]
fn a_run_that_never_asks_for_the_day_does_not_fail() {
    let bench = with(unreadable);
    let (_folder, result) = bench.run(&example(), fields(FIRST, FIRST));
    assert!(result.unwrap().left_out.is_empty());
}

#[test]
fn a_file_that_is_missing_or_refused_still_leaves_its_day_out_by_name() {
    let refused = |bytes: &'static [u8]| move |file: &Path| fs::write(file, bytes).unwrap();
    let named = |bench: Bench, why: &str| {
        let out: Simulated = bench.simulate(&example(), fields(FIRST, LAST), None);
        let left: Vec<_> = out
            .left_out
            .iter()
            .map(|out| (out.date, &out.status))
            .collect();
        assert_eq!(left, [(BROKEN, &DayStatus::NoData.name().to_string())]);
        assert!(out.left_out[0].detail.contains(why), "{:?}", out.left_out);
    };
    named(with(refused(b"not a day")), "Unknown frame descriptor");
    named(with(refused(b"")), "incomplete frame");
    let gone = |file: &Path| {
        fs::remove_file(file).unwrap();
        symlink("/no/such/file", file).unwrap();
    };
    named(with(gone), "No such file");
}

#[test]
fn a_day_whose_header_was_read_only_as_it_opened_is_asked_whether_its_axis_is_trusted() {
    let bench = Bench::archive();
    let document = example();
    let (untrusted, trusted) = (date!(2026 - 08 - 27), date!(2026 - 09 - 01));
    let scratch = tempdir().unwrap();
    let opened = |date: Date, allowed: bool| {
        let mut asked = fields(date, date);
        asked.include_untrusted_days = allowed;
        let catalogue = bench.catalogue(&asked);
        let input = bench.input(&document, asked, &catalogue, scratch.path());
        let source = run_source(&input, std::slice::from_ref(&document)).unwrap();
        source.open(date).map(|day| day.date())
    };
    let left_out = |error| LeftOut::of_failed_open(untrusted, error).unwrap();
    let expected = LeftOut::new(untrusted, DayStatus::AxisUntrusted, UNTRUSTED_AXIS);
    assert_eq!(opened(untrusted, false).map_err(left_out), Err(expected));
    assert_eq!(opened(untrusted, true), Ok(untrusted));
    assert_eq!(opened(trusted, false), Ok(trusted));
}
