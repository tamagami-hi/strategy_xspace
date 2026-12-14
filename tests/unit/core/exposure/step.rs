use super::support::{base_of, rates};
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::{Bench, example, fields, files_in, sessions};
use crate::exposure::attribution::{Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::minutes::MinuteBasis;
use crate::exposure::rows::{ATTRIBUTION_FILE, BOOK_FILE, RECORD_FILE};
use crate::exposure::step::{Place, StepError, read_market};
use crate::exposure::stored::StoredView;
use crate::exposure::walk::Stopped;
use crate::results::view::VIEW_DIR;
use crate::tables::{RiskFreeRateRow, SessionRow};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::date;

fn part<'a>(
    stored: &'a StoredView,
    rates: &'a [RiskFreeRateRow],
    sessions: &'a [SessionRow],
) -> Attribution<'a> {
    Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates,
            sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes: MinuteBasis::default(),
    })
}

fn step(
    bench: &Bench,
    folder: &Path,
    output: &Path,
    stored: &StoredView,
    stop: bool,
) -> Result<(), StepError> {
    let (rates, sessions) = (rates(), sessions());
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    let place = Place {
        view: &view,
        output,
        sources: stored.sources(&bench.archive),
        store: None,
        minutes: None,
    };
    read_market(
        part(stored, &rates, &sessions),
        place,
        &mut |_, _| {},
        &AtomicBool::new(stop),
    )
}

fn run() -> (Bench, tempfile::TempDir) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28)),
    );
    summary.unwrap();
    (bench, folder)
}

#[test]
fn a_step_writes_the_part_s_files_beside_a_copy_of_the_view_and_leaves_the_run_alone() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let before = files_in(folder.path());
    let out = tempfile::tempdir().unwrap();
    step(&bench, folder.path(), out.path(), &stored, false).unwrap();
    assert_eq!(files_in(folder.path()), before);
    let mut names = files_in(&out.path().join(VIEW_DIR));
    names.sort();
    let mut want = vec![
        ATTRIBUTION_FILE,
        BOOK_FILE,
        RECORD_FILE,
        "daily.parquet",
        "trades.parquet",
        "view.json",
    ];
    want.sort();
    assert_eq!(names, want);
    let view = folder
        .path()
        .join(ANALYSIS_DIR)
        .join(BASE_VIEW)
        .join(VIEW_DIR);
    let copied = fs::read(out.path().join(VIEW_DIR).join("view.json")).unwrap();
    assert_eq!(copied, fs::read(view.join("view.json")).unwrap());
}

#[test]
fn a_second_step_replaces_the_first_and_a_stopped_one_keeps_what_was_there() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let out = tempfile::tempdir().unwrap();
    let stray = out.path().join(VIEW_DIR).join("stale.parquet");
    fs::create_dir_all(stray.parent().unwrap()).unwrap();
    fs::write(&stray, b"old").unwrap();
    let stopped = step(&bench, folder.path(), out.path(), &stored, true);
    assert!(
        matches!(stopped, Err(StepError::Stopped(Stopped))),
        "{stopped:?}"
    );
    assert!(stray.is_file());
    fs::create_dir(out.path().join(format!(".{VIEW_DIR}.partial"))).unwrap();
    step(&bench, folder.path(), out.path(), &stored, false).unwrap();
    assert!(!stray.exists());
    assert!(!out.path().join(format!(".{VIEW_DIR}.partial")).exists());
}
