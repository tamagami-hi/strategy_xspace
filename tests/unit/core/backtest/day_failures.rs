use crate::archive::error::{DayError, FileError};
use crate::archive::layout::Underlying;
use crate::backtest::input::{LeftOut, RunError};
use crate::backtest::support::Bench;
use crate::backtest::vix::VixSource;
use crate::clock::{Clock, ClockError, DaySource, Opens};
use crate::results::daily::DayStatus;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 19);
const SECOND: Date = date!(2026 - 10 - 20);

#[derive(Debug)]
struct PanicsOnTheSecondDay;

impl Opens for PanicsOnTheSecondDay {
    type Day = ();

    fn open(&self, date: Date) -> Result<(), ClockError> {
        assert_ne!(date, SECOND, "a decoder bug on {date}");
        Ok(())
    }
}

fn io_error() -> ClockError {
    ClockError::Day(DayError::FileRefused {
        file: "INDICES/NIFTY/2026-10-20.bin.zst".to_string(),
        error: FileError::Read("Input/output error (os error 5)".to_string()),
    })
}

fn failed_on(result: Result<LeftOut, RunError>) -> (Date, String) {
    match result {
        Err(RunError::DayFailed { date, cause }) => (date, cause),
        other => panic!("expected the run to fail, got {other:?}"),
    }
}

#[test]
fn a_day_whose_open_panics_fails_the_run_naming_the_day() {
    let mut clock = Clock::new(PanicsOnTheSecondDay, [FIRST, SECOND]);
    assert!(clock.next_day().unwrap().1.is_ok());
    let (date, opened) = clock.next_day().unwrap();
    let (failed, cause) = failed_on(LeftOut::of_failed_open(date, opened.unwrap_err()));
    assert_eq!(failed, SECOND);
    assert!(cause.contains("prefetch"), "{cause}");
    assert!(cause.contains("a decoder bug on 2026-10-20"), "{cause}");
    assert!(
        RunError::DayFailed {
            date: failed,
            cause
        }
        .to_string()
        .contains("2026-10-20")
    );
}

#[test]
fn a_day_whose_file_cannot_be_read_or_listed_fails_the_run() {
    let (date, cause) = failed_on(LeftOut::of_failed_open(SECOND, io_error()));
    assert_eq!(date, SECOND);
    assert!(cause.contains("os error 5"), "{cause}");
    let listing = ClockError::Day(DayError::Listing("Too many open files".to_string()));
    assert_eq!(
        failed_on(LeftOut::of_failed_open(SECOND, listing)).0,
        SECOND
    );
}

#[test]
fn a_day_without_its_file_is_still_left_out_as_no_data() {
    let missing = ClockError::Day(DayError::Missing {
        underlying: "INDICES_FnO".to_string(),
        date: SECOND,
    });
    let out = LeftOut::of_failed_open(SECOND, missing).unwrap();
    assert_eq!(out.status, DayStatus::NoData.name());
    assert!(out.detail.contains("no INDICES_FnO file"), "{}", out.detail);
    let over = ClockError::OverBudget {
        bytes: 2,
        budget: 1,
    };
    assert!(matches!(
        LeftOut::of_failed_open(SECOND, over),
        Err(RunError::OverBudget { date: SECOND, .. })
    ));
}

fn truncated_archive(into: &Path) {
    let from = Bench::examples().archive.join("INDICES/NIFTY");
    let folder = into.join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    for date in [FIRST, SECOND] {
        let name = format!("{date}.bin.zst");
        let bytes = std::fs::read(from.join(&name)).unwrap();
        let kept = match date == SECOND {
            true => &bytes[..bytes.len() * 2 / 3],
            false => &bytes[..],
        };
        std::fs::write(folder.join(&name), kept).unwrap();
    }
}

#[test]
fn a_vix_day_that_cannot_be_read_fails_the_run_and_a_missing_one_stays_unknown() {
    let archive = tempfile::tempdir().unwrap();
    truncated_archive(archive.path());
    let dates = [FIRST, SECOND, date!(2026 - 10 - 21)];
    let mut vix = VixSource::new(archive.path(), None, "BANKNIFTY", None, &dates, true);
    assert!(
        vix.next_sources(None, &AtomicBool::new(false))
            .unwrap()
            .at_or_before(u64::MAX)
            .is_some()
    );
    match vix.next_sources(None, &AtomicBool::new(false)) {
        Err(RunError::DayFailed { date, .. }) => assert_eq!(date, SECOND),
        other => panic!("expected the VIX day to fail the run, got {other:?}"),
    }
    let missing = vix.next_sources(None, &AtomicBool::new(false)).unwrap();
    assert_eq!(missing.at_or_before(u64::MAX), None);
    let source = DaySource {
        archive: archive.path().to_path_buf(),
        underlying: Underlying::from_name("NIFTY").unwrap(),
        columns: Vec::new(),
        day_budget_bytes: usize::MAX,
    };
    assert!(source.open(SECOND).unwrap_err().is_failure());
}

#[test]
fn a_day_whose_open_was_stopped_stops_the_run() {
    let stopped = LeftOut::of_failed_open(SECOND, ClockError::Stopped);
    assert!(matches!(stopped, Err(RunError::Stopped)), "{stopped:?}");
}
