use super::*;
use ssp_core::backtest::input::LeftOut;
use ssp_core::clock::{Clock, ClockError, Opens, panic_text};
use std::fs;
use time::Date;
use time::macros::date;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn bytes_under_adds_every_file_at_every_depth() {
    let folder = tempfile::tempdir().unwrap();
    write(&folder.path().join("report.json"), "12345");
    write(&folder.path().join("tables/one/two.parquet"), "123");
    assert_eq!(bytes_under(folder.path()).unwrap(), 8);
}

#[test]
fn a_folder_that_is_not_there_holds_no_bytes() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(bytes_under(&folder.path().join("gone")).unwrap(), 0);
    assert_eq!(output_bytes(&folder.path().join("gone")), Some(0));
}

#[test]
fn a_folder_that_cannot_be_read_is_an_error_and_never_zero() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a-file");
    write(&file, "12345");
    assert!(bytes_under(&file).is_err());
    assert_eq!(output_bytes(&file), None);
}

#[test]
fn an_output_folder_leaves_out_only_its_own_view() {
    let folder = tempfile::tempdir().unwrap();
    write(
        &folder.path().join("view/daily.parquet"),
        "the run counts these",
    );
    write(&folder.path().join("report.json"), "12345");
    write(&folder.path().join("tables/view/kept.parquet"), "123");
    assert_eq!(output_bytes(folder.path()), Some(8));
}

const DAY: Date = date!(2026 - 10 - 20);

#[derive(Debug)]
struct PanicsOnOpen;

impl Opens for PanicsOnOpen {
    type Day = ();

    fn open(&self, date: Date) -> Result<(), ClockError> {
        panic!("a decoder bug on {date}")
    }
}

fn engine_opening_its_first_day() -> Result<RunSummary, RunError> {
    let mut clock = Clock::new(PanicsOnOpen, [DAY]);
    let (date, opened) = clock.next_day().ok_or(RunError::Stopped)?;
    let error = opened.err().ok_or(RunError::Stopped)?;
    Err(LeftOut::of_failed_open(date, error)
        .err()
        .unwrap_or(RunError::Stopped))
}

fn half_written(root: &Path) -> PartialFolder {
    let partial = PartialFolder::replace(root, "r1").unwrap();
    fs::write(partial.path().join("fills.parquet"), b"half written").unwrap();
    partial
}

#[tokio::test]
async fn a_job_whose_engine_panics_on_its_thread_fails_with_the_panic_and_leaves_no_partial_folder()
{
    let root = tempfile::tempdir().unwrap();
    let partial = half_written(root.path());
    let ended = tokio::task::spawn_blocking(move || {
        run_into(partial, || panic!("an engine bug on the job's thread"))
    })
    .await;
    let joined = ended.err().unwrap();
    assert!(joined.is_panic());
    assert_eq!(
        panic_text(joined.into_panic().as_ref()),
        "an engine bug on the job's thread"
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_job_whose_day_open_panics_fails_naming_the_day_and_leaves_no_partial_folder() {
    let root = tempfile::tempdir().unwrap();
    let partial = half_written(root.path());
    let ended =
        tokio::task::spawn_blocking(move || run_into(partial, engine_opening_its_first_day)).await;
    assert_eq!(
        ended.unwrap().err().as_deref(),
        Some(
            "2026-10-20 could not be opened: the day's prefetch panicked: a decoder bug on 2026-10-20"
        )
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}
