use super::*;
use crate::backtest::input::LeftOut;
use crate::candles::calendar::index_days;
use crate::candles::error::CandleFileError;
use crate::candles::names::Timeframe;
use crate::candles::support::{OVERLAP_CHAIN, candle_fixtures, path_week};
use crate::clock::Clock;
use crate::results::daily::DayStatus;
use std::os::unix::fs::PermissionsExt;
use time::macros::date;

const CHAIN_FILE: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn source(root: PathBuf) -> PathSource {
    PathSource::new(root, nifty(), PathOrder::Adverse).unwrap()
}

fn broken(case: &str) -> PathBuf {
    candle_fixtures().join("broken").join(case)
}

#[test]
fn a_chain_day_opens_as_its_path_with_the_chain_alone() {
    let opened = source(path_week()).open(date!(2026 - 09 - 02)).unwrap();
    let chain = opened.chain().unwrap();
    assert_eq!(opened.date(), date!(2026 - 09 - 02));
    assert!(opened.matrices().is_empty());
    assert_eq!((chain.len(), chain.spot(1)), (4 * 375, Some(2_519_400)));
    assert_eq!(opened.heap_bytes(), chain.heap_bytes());
}

#[test]
fn the_source_walks_its_order() {
    let high_first = PathSource::new(path_week(), nifty(), PathOrder::HighFirst).unwrap();
    let opened = high_first.open(date!(2026 - 09 - 02)).unwrap();
    assert_eq!(opened.chain().unwrap().spot(1), Some(2_520_800));
}

#[test]
fn a_date_with_a_spot_file_and_no_chain_file_is_no_data() {
    let friday = date!(2026 - 09 - 04);
    let listed = index_days(&path_week(), "NIFTY").unwrap();
    let held = listed.days.iter().find(|day| day.date == friday).unwrap();
    assert!(held.spot && !held.chain);
    let error = source(path_week()).open(friday).unwrap_err();
    assert_eq!(
        error,
        ClockError::Candles(PathDayError::NoChain {
            name: "NIFTY".into(),
            date: friday,
        })
    );
    assert!(!error.is_failure());
    assert_eq!(
        error.to_string(),
        "no candle chain file for NIFTY on 2026-09-04, which a run with legs reads"
    );
    let left_out = LeftOut::of_failed_open(friday, error).unwrap();
    assert_eq!(left_out.status, DayStatus::NoData.name());
}

#[test]
fn a_date_with_no_file_at_all_is_no_data_too() {
    let saturday = date!(2026 - 09 - 05);
    let error = source(path_week()).open(saturday).unwrap_err();
    assert!(matches!(
        error,
        ClockError::Candles(PathDayError::NoChain { .. })
    ));
}

#[test]
fn a_file_refused_whole_is_a_clock_error_naming_the_file() {
    let error = source(broken("torn_tail"))
        .open(date!(2026 - 10 - 29))
        .unwrap_err();
    let ClockError::Candles(PathDayError::Refused { file, error: why }) = &error else {
        panic!("a torn file is refused, not {error:?}");
    };
    assert_eq!(file, CHAIN_FILE);
    assert_eq!(why.kind(), "torn_tail");
    assert!(
        error
            .to_string()
            .starts_with(&format!("{CHAIN_FILE} is refused: "))
    );
    assert!(!error.is_failure());
}

#[test]
fn an_unreadable_file_fails_the_run_rather_than_leaving_its_day_out() {
    let root = tempfile::tempdir().unwrap();
    let copy = root.path().join(CHAIN_FILE);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::copy(candle_fixtures().join("OHLC").join(OVERLAP_CHAIN), &copy).unwrap();
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o000)).unwrap();
    let error = source(root.path().to_path_buf())
        .open(date!(2026 - 10 - 29))
        .unwrap_err();
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(
        &error,
        ClockError::Candles(PathDayError::Refused {
            error: CandleFileError::Read(_),
            ..
        })
    ));
    assert!(error.is_failure());
}

#[test]
fn refused_frames_are_counted_on_the_day() {
    let opened = source(broken("stamp_repeated"))
        .open(date!(2026 - 10 - 29))
        .unwrap();
    let chain = opened.chain().unwrap();
    assert_eq!((chain.len(), chain.refused_frames()), (4 * 9, 1));
}

#[test]
fn the_clock_opens_each_date_in_turn_and_names_the_one_without_a_chain() {
    let dates = [date!(2026 - 09 - 03), date!(2026 - 09 - 04)];
    let mut clock = Clock::new(source(path_week()), dates);
    let (first, opened) = clock.next_day().unwrap();
    assert_eq!(first, dates[0]);
    assert_eq!(
        opened.unwrap().chain().unwrap().expiry_date(),
        date!(2026 - 09 - 08)
    );
    let (second, opened) = clock.next_day().unwrap();
    assert_eq!(second, dates[1]);
    assert!(matches!(
        opened,
        Err(ClockError::Candles(PathDayError::NoChain { .. }))
    ));
}

#[test]
fn an_underlying_with_no_exchange_opens_no_source() {
    let unknown = Underlying::from_name("NIFTY100").unwrap();
    let error = PathSource::new(path_week(), unknown, PathOrder::Adverse).unwrap_err();
    assert_eq!(error.name, "NIFTY100");
}

#[test]
fn a_candle_day_over_the_day_budget_refuses_the_run_naming_it() {
    let day = date!(2026 - 09 - 02);
    assert_eq!(
        source(path_week()).day_budget_bytes(),
        crate::backtest::input::DAY_BUDGET_BYTES
    );
    let bytes = source(path_week()).open(day).unwrap().heap_bytes();
    let at_size = source(path_week()).with_budget(bytes);
    assert_eq!(at_size.open(day).unwrap().heap_bytes(), bytes);
    let error = source(path_week())
        .with_budget(bytes - 1)
        .open(day)
        .unwrap_err();
    assert_eq!(
        error,
        ClockError::OverBudget {
            bytes,
            budget: bytes - 1,
        }
    );
    let refused = LeftOut::of_failed_open(day, error).unwrap_err();
    assert_eq!(
        refused.to_string(),
        format!(
            "{day}: the day needs {bytes} bytes open, more than the {} a day may hold",
            bytes - 1
        )
    );
}

fn bar_source(minutes: u32) -> PathSource {
    source(candle_fixtures().join("RUN_5M"))
        .at(Timeframe::of_minutes(minutes).unwrap())
        .with_sessions(crate::backtest::support::sessions().into())
}

#[test]
fn a_coarse_day_with_its_own_file_reads_it_and_one_with_only_minutes_is_built_from_them() {
    let own = bar_source(5).read(date!(2026 - 07 - 24)).unwrap();
    assert!(own.built.is_none());
    assert_eq!(
        own.place.relative(),
        PathBuf::from("5MIN/CHAIN/NSE/NIFTY/2026/2026-07-24.bin.zst")
    );
    let built = bar_source(5).read(date!(2026 - 07 - 27)).unwrap();
    let from = built.built.as_ref().unwrap();
    assert_eq!(
        from.from.relative(),
        PathBuf::from("1MIN/CHAIN/NSE/NIFTY/2026/2026-07-27.bin.zst")
    );
    assert_eq!(built.place.timeframe, Timeframe::of_minutes(5).unwrap());
    assert_eq!(built.reading.frames.len(), 75);
    let error = bar_source(5).read(date!(2026 - 07 - 25)).unwrap_err();
    assert!(matches!(error, PathDayError::NoChain { .. }));
}

#[test]
fn a_short_last_bar_is_walked_inside_the_session() {
    let day = date!(2026 - 07 - 27);
    let opened = bar_source(60).open(day).unwrap();
    let chain = opened.chain().unwrap();
    assert_eq!(chain.len(), 4 * 7);
    let at = |clock| crate::clock::unix_second(day, clock);
    let last: Vec<u64> = (24..28).map(|frame| chain.second(frame)).collect();
    assert_eq!(
        last,
        [
            at(time::macros::time!(15:18:45)),
            at(time::macros::time!(15:22:30)),
            at(time::macros::time!(15:26:15)),
            at(time::macros::time!(15:30)),
        ]
    );
    let grid = opened.walked().unwrap().grid;
    assert!(grid.closes(at(time::macros::time!(15:30))));
    assert!(opened.built().is_some());
}

#[test]
fn a_day_held_both_at_its_timeframe_and_at_1min_builds_its_bars_from_1min_and_never_opens_the_coarse_file()
 {
    let root = tempfile::tempdir().unwrap();
    let day = date!(2026 - 07 - 27);
    for segment in ["CHAIN", "INDEX"] {
        let relative = format!("1MIN/{segment}/NSE/NIFTY/2026/{day}.bin.zst");
        let copy = root.path().join(&relative);
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::copy(candle_fixtures().join("RUN_5M").join(&relative), &copy).unwrap();
    }
    let coarse = root
        .path()
        .join(format!("5MIN/CHAIN/NSE/NIFTY/2026/{day}.bin.zst"));
    fs::create_dir_all(coarse.parent().unwrap()).unwrap();
    let elsewhere = "RUN_5M/5MIN/CHAIN/NSE/NIFTY/2026/2026-07-24.bin.zst";
    fs::copy(candle_fixtures().join(elsewhere), &coarse).unwrap();
    let both = source(root.path().to_path_buf())
        .at(Timeframe::of_minutes(5).unwrap())
        .with_sessions(crate::backtest::support::sessions().into());
    let read = both.read(day).unwrap();
    let from = read.built.as_ref().unwrap();
    assert_eq!(
        from.from.relative(),
        PathBuf::from(format!("1MIN/CHAIN/NSE/NIFTY/2026/{day}.bin.zst"))
    );
    assert_eq!(read.reading.frames.len(), 75);
    let listed = crate::candles::calendar::chain_days_at(
        root.path(),
        "NIFTY",
        Timeframe::of_minutes(5).unwrap(),
    )
    .unwrap();
    assert_eq!(listed.get(&day), Some(&Timeframe::MINUTE));
}
