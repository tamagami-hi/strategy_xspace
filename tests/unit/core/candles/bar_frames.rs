use super::*;
use crate::candles::calendar::{index_days, index_days_at};
use crate::candles::names::Timeframe;
use crate::candles::read::read_chain;
use crate::candles::support::{candle_fixtures, place};
use crate::clock::unix_second;
use std::path::PathBuf;
use time::Date;
use time::macros::{date, time};

const FIVE_DAY: Date = date!(2026 - 07 - 24);
const MINUTE_DAY: Date = date!(2026 - 07 - 27);
const FIVE_CHAIN: &str = "5MIN/CHAIN/NSE/NIFTY/2026/2026-07-24.bin.zst";
const MINUTE_CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-27.bin.zst";

fn bar_root() -> PathBuf {
    candle_fixtures().join("RUN_5M")
}

fn minutes(count: u32) -> FrameGrid {
    FrameGrid::of(Timeframe::of_minutes(count).unwrap())
}

fn chain(relative: &str) -> ChainDay {
    read_chain(&bar_root(), &place(relative)).unwrap()
}

#[test]
fn a_five_minute_bar_is_four_frames_at_75_150_225_and_300_seconds() {
    let day = path_columns(
        &chain(FIVE_CHAIN),
        Underlying::from_name("NIFTY").unwrap(),
        PathOrder::Adverse,
    );
    let open = unix_second(FIVE_DAY, time!(09:15));
    let seconds: Vec<u64> = (0..8).map(|frame| day.second(frame)).collect();
    let expected: Vec<u64> = (1..=8).map(|point| open + 75 * point).collect();
    assert_eq!(seconds, expected);
    assert_eq!(day.len(), 4 * 75);
}

#[test]
fn the_grid_steps_a_quarter_bar_and_closes_bars_counted_from_0915() {
    let open = unix_second(FIVE_DAY, time!(09:15));
    let five = minutes(5);
    assert_eq!((five.bar_seconds(), five.point_seconds()), (300, 75));
    assert!(five.opens(open + 75) && five.closes(open + 300));
    assert!(!five.closes(open + 60) && !five.opens(open + 15));
    let ten = minutes(10);
    assert!(ten.closes(open + 600) && ten.opens(open + 150));
    assert!(!ten.closes(open + 300));
    assert_eq!(FrameGrid::MINUTE, minutes(1));
    assert!(FrameGrid::MINUTE.opens(open + 15) && FrameGrid::MINUTE.closes(open + 60));
}

#[test]
fn a_day_whose_candles_leave_its_folders_grid_is_named() {
    assert!(!off_grid(&chain(FIVE_CHAIN)));
    let mut one_minute_read_as_five = chain(MINUTE_CHAIN);
    one_minute_read_as_five.place.timeframe = Timeframe::of_minutes(5).unwrap();
    assert!(off_grid(&one_minute_read_as_five));
}

#[test]
fn each_timeframes_calendar_reads_its_own_folder() {
    let five = index_days_at(&bar_root(), "NIFTY", Timeframe::of_minutes(5).unwrap()).unwrap();
    let dates = |days: &[crate::candles::calendar::CandleDate]| -> Vec<(Date, bool, bool)> {
        days.iter()
            .map(|day| (day.date, day.chain, day.spot))
            .collect()
    };
    assert_eq!(dates(&five.days), [(FIVE_DAY, true, true)]);
    let minute = index_days(&bar_root(), "NIFTY").unwrap();
    assert_eq!(dates(&minute.days), [(MINUTE_DAY, true, true)]);
}

#[test]
fn a_bar_timeframe_names_its_folder_and_a_day_names_none() {
    use crate::spec::series::BarTimeframe;
    let folders: Vec<Option<String>> = BarTimeframe::ALL
        .iter()
        .map(|bar| Timeframe::of_bar(*bar).map(Timeframe::folder))
        .collect();
    let named = ["1MIN", "3MIN", "5MIN", "10MIN", "15MIN", "30MIN", "60MIN"];
    let mut expected: Vec<Option<String>> = named.iter().map(|f| Some(f.to_string())).collect();
    expected.push(None);
    assert_eq!(folders, expected);
}

#[test]
fn a_bar_cut_by_the_close_is_short_and_spreads_its_four_frames_inside_the_session() {
    let at = |clock| unix_second(MINUTE_DAY, clock);
    let regular = minutes(60);
    let sixty = regular.closing_at(Some(at(time!(15:30))));
    assert_eq!((sixty.bar_seconds(), sixty.point_seconds()), (3_600, 900));
    assert_eq!(sixty.length(at(time!(15:15))), 900);
    assert_eq!(sixty.length(at(time!(14:15))), 3_600);
    assert!(sixty.is_short(at(time!(15:15))) && !sixty.is_short(at(time!(14:15))));
    let stamps: Vec<u64> = sixty.stamps(at(time!(15:15)) * 1_000).collect();
    let quarter = [
        time!(15:18:45),
        time!(15:22:30),
        time!(15:26:15),
        time!(15:30),
    ];
    assert_eq!(stamps, quarter.map(|clock| at(clock) * 1_000));
    assert_eq!(sixty.point_seconds_at(at(time!(15:30))), 225);
    assert_eq!(sixty.point_seconds_at(at(time!(15:15))), 900);
    assert!(sixty.opens(at(time!(15:18:45))) && sixty.closes(at(time!(15:30))));
    assert!(!sixty.closes(at(time!(16:15))) && !sixty.opens(at(time!(15:30))));
    assert!(sixty.closes(at(time!(15:15))) && sixty.opens(at(time!(14:30))));
    assert!(regular.opens(at(time!(15:30))) && regular.closes(at(time!(16:15))));
    assert_eq!(regular.closing_at(None), regular);
}
