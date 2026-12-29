use super::*;
use crate::whatif::days::Index;
use crate::whatif::looking::Asks;
use crate::whatif::played::tests::{Frames, one_strike, open_of, seconds_day};
use crate::whatif::spot::tests::sessions;
use time::macros::date;

const TUESDAY: Date = date!(2021 - 01 - 05);
const THURSDAY: Date = date!(2021 - 01 - 07);
const VIX: i64 = 1_987;

fn lent() -> IndexLent {
    IndexLent::of(Index::Nifty, TUESDAY, Asks::ToJudge).unwrap()
}

fn hours() -> Hours {
    Hours::of(&sessions(), Index::Nifty, TUESDAY).unwrap()
}

fn recorded(seconds: impl IntoIterator<Item = (u64, i64)>) -> Result<Recorded, String> {
    let rows = seconds.into_iter();
    let rows = rows.map(|(second, spot)| (open_of(TUESDAY) + second, (spot, VIX), one_strike()));
    let frames: Frames = rows.collect();
    let (root, _) = seconds_day(TUESDAY, THURSDAY, &frames);
    Recorded::read(root.path(), lent(), hours())
}

#[test]
fn a_recorded_day_says_its_minutes_and_its_pivots_by_its_seconds() {
    let every = (0..375 * 60).step_by(20);
    let level = |second: u64| match second {
        6_020 => 2_011_100,
        9_040 => 1_988_800,
        _ => 2_000_000 + second as i64 / 60,
    };
    let found = recorded(every.map(|second| (second, level(second)))).unwrap();
    let [index, vix] = &found.minutes;
    let ends = |minute: u64| open_of(TUESDAY) + minute * MINUTE;
    assert_eq!(index.opened(ends(0)), Some(20_000.0));
    assert_eq!(index.at(ends(1)), Some(20_000.0));
    assert_eq!(index.at(ends(100)), Some(20_000.99));
    assert_eq!(index.last(), Some((ends(375), 20_003.74)));
    assert_eq!(vix.at(ends(200)), Some(19.87));
    assert_eq!(index.within(0, u64::MAX).count(), 375);
    let pivots = Pivots::of(TUESDAY, [2_011_100.0, 1_988_800.0, 2_000_374.0]);
    assert_eq!(found.pivots, Some(pivots));
}

#[test]
fn a_minute_the_recorder_missed_stays_missing_and_a_day_it_does_not_hold_is_unread() {
    let held = (0..375 * 60).step_by(20);
    let held = held.filter(|second| !(600..720).contains(second));
    let found = recorded(held.map(|second| (second, 2_000_000))).unwrap();
    let open = open_of(TUESDAY);
    let at = |minute: u64| found.minutes[0].at(open + minute * MINUTE);
    assert_eq!(
        [10, 11, 12, 13].map(|minute| at(minute).is_some()),
        [true, false, false, true]
    );
    assert_eq!(found.pivots, None, "its highest and lowest are not known");
    let nowhere = tempfile::tempdir().unwrap();
    let why = Recorded::read(nowhere.path(), lent(), hours()).unwrap_err();
    assert!(why.contains("2021-01-05"), "{why}");
}
