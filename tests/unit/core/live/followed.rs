use super::*;
use crate::live::support::*;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;

fn followed(running: &Running) -> Followed {
    Followed::of(running.path().to_path_buf(), asked())
}

fn newest(followed: &Followed) -> Option<u64> {
    followed.day().and_then(RunningDay::newest)
}

#[test]
fn a_day_is_followed_minute_by_minute_as_the_recorder_writes_it() {
    let running = Running::empty();
    let mut followed = followed(&running);
    let raw = |until| raw_of(&every_second(0, until), EXPIRY);
    running.write_over(1, &raw(59));
    assert_eq!(followed.take_in(open() + 59), Ok(0));
    assert_eq!(newest(&followed), None);
    for minute in 1..=4 {
        running.write_over(1, &raw(minute * MINUTE + 2));
        assert_eq!(followed.take_in(after(minute) + 2), Ok(1));
        assert_eq!(newest(&followed), Some(after(minute)));
        assert_eq!(followed.take_in(after(minute) + 3), Ok(0));
    }
    let day = followed.day().unwrap();
    assert_eq!(day.missing(after(4)), Vec::<u64>::new());
    let index = |minute: u64| 24_550.0 + 0.03 * (minute * MINUTE - 1) as f64;
    for minute in 1..=4 {
        let found = day.closes(after(minute)).index.unwrap();
        assert!((found - index(minute)).abs() < 1e-6, "minute {minute}");
    }
}

#[test]
fn a_file_that_goes_away_leaves_the_day_as_it_stood() {
    let running = Running::empty();
    let mut followed = followed(&running);
    assert_eq!(followed.take_in(open()), Err(RecorderError::NotThere));
    assert!(followed.day().is_none());
    running.write_over(1, &raw_of(&every_second(0, 130), EXPIRY));
    assert_eq!(followed.take_in(after(2)), Ok(2));
    std::fs::remove_file(running.file(1)).unwrap();
    assert_eq!(followed.take_in(after(3)), Err(RecorderError::NotThere));
    assert_eq!(newest(&followed), Some(after(2)));
}

#[test]
fn a_file_of_another_expiry_in_its_place_is_named_and_adds_nothing() {
    let running = Running::empty();
    let mut followed = followed(&running);
    running.write_over(1, &raw_of(&every_second(0, 70), EXPIRY));
    assert_eq!(followed.take_in(after(1)), Ok(1));
    std::fs::remove_file(running.file(1)).unwrap();
    running.write_over(1, &raw_of(&every_second(0, 130), "2026-11-10"));
    let refused = followed.take_in(after(2)).unwrap_err();
    assert_eq!(refused.name(), "two_expiries");
    assert_eq!(newest(&followed), Some(after(1)));
}
