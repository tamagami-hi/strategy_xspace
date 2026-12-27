use super::*;
use crate::live::keeper::Keeper;
use crate::live::keeper::tests::{hear, of_the_day, told};
use crate::live::minute::Source;
use crate::live::support::*;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;

fn followed(running: &Running) -> Followed {
    Followed::of(Some(running.path().to_path_buf()), asked())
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
    assert_eq!(followed.take_in(open() + 59, false), Ok(0));
    assert_eq!(newest(&followed), None);
    for minute in 1..=4 {
        running.write_over(1, &raw(minute * MINUTE + 2));
        assert_eq!(followed.take_in(after(minute) + 2, false), Ok(1));
        assert_eq!(newest(&followed), Some(after(minute)));
        assert_eq!(followed.take_in(after(minute) + 3, false), Ok(0));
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
    assert_eq!(
        followed.take_in(open(), false),
        Err(RecorderError::NotThere)
    );
    assert!(followed.day().is_none());
    running.write_over(1, &raw_of(&every_second(0, 130), EXPIRY));
    assert_eq!(followed.take_in(after(2), false), Ok(2));
    std::fs::remove_file(running.file(1)).unwrap();
    assert_eq!(
        followed.take_in(after(3), false),
        Err(RecorderError::NotThere)
    );
    assert_eq!(newest(&followed), Some(after(2)));
}

#[test]
fn a_file_of_another_expiry_in_its_place_is_named_and_adds_nothing() {
    let running = Running::empty();
    let mut followed = followed(&running);
    running.write_over(1, &raw_of(&every_second(0, 70), EXPIRY));
    assert_eq!(followed.take_in(after(1), false), Ok(1));
    std::fs::remove_file(running.file(1)).unwrap();
    running.write_over(1, &raw_of(&every_second(0, 130), "2026-11-10"));
    let refused = followed.take_in(after(2), false).unwrap_err();
    assert_eq!(refused.name(), "two_expiries");
    assert_eq!(newest(&followed), Some(after(1)));
}

struct Both {
    running: Running,
    followed: Followed,
    keeper: Keeper,
}

impl Both {
    fn new() -> Self {
        let running = Running::empty();
        Self {
            followed: followed(&running),
            keeper: Keeper::of(of_the_day()),
            running,
        }
    }

    fn step(&mut self, now: u64, (file, line): (bool, bool)) -> Result<usize, RecorderError> {
        if file {
            let raw = raw_of(&every_second(0, now - open()), EXPIRY);
            self.running.write_over(1, &raw);
        }
        if line {
            hear(&mut self.keeper, now);
        }
        self.keeper.turn(now);
        let (of, made) = (*self.keeper.day(), self.keeper.made());
        let ours = self.followed.take_line(&of, made)?;
        Ok(ours + self.followed.take_in(now, line)?)
    }

    fn sources(&self) -> Vec<Source> {
        let day = self.followed.day().unwrap();
        day.minutes().map(|minute| minute.source).collect()
    }
}

fn from_the_file_alone(until: u64) -> RunningDay {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, until + 1), EXPIRY));
    let mut alone = followed(&running);
    alone.take_in(open() + until + 1, false).unwrap();
    alone.day().unwrap().clone()
}

fn assert_whole(day: &RunningDay, minutes: u64) {
    let alone = from_the_file_alone(minutes * MINUTE);
    assert_eq!(day.missing(after(minutes)), Vec::<u64>::new());
    let all = |day: &RunningDay| day.minutes().map(|minute| told(minute)).collect::<Vec<_>>();
    assert_eq!(all(day), all(&alone));
    assert_eq!(day.minutes().count() as u64, minutes);
}

#[test]
fn the_seam_leaves_no_minute_out_and_takes_none_twice() {
    for turned_on in [181, 200, 239, 240, 241] {
        let mut both = Both::new();
        let mut added = 0;
        for second in turned_on..=422 {
            let now = open() + second;
            added += both.step(now, (true, true)).unwrap();
        }
        assert_eq!(added, 7, "turned on at {turned_on}");
        assert_whole(both.followed.day().unwrap(), 7);
        let joined = 7 - (419 - turned_on) as usize / 60;
        let sources = both.sources();
        let from_the_file = sources.iter().take_while(|from| **from == Source::Recorder);
        assert_eq!(from_the_file.count(), joined, "turned on at {turned_on}");
        assert!(sources[joined..].iter().all(|from| *from == Source::Line));
    }
}

#[test]
fn a_hole_of_the_line_is_filled_from_the_file_and_then_the_line_goes_on() {
    let mut both = Both::new();
    for second in 0..=425 {
        let line = !(150..200).contains(&second);
        both.step(open() + second, (true, line)).unwrap();
    }
    assert_whole(both.followed.day().unwrap(), 7);
    use Source::{Line as L, Recorder as R};
    assert_eq!(both.sources(), [L, L, R, R, L, L, L]);
}

#[test]
fn while_the_line_stands_the_file_waits_five_seconds_for_it() {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 62), EXPIRY));
    let mut waits = followed(&running);
    assert_eq!(waits.take_in(after(1) + 4, true), Ok(0));
    assert_eq!(waits.take_in(after(1) + 5, true), Ok(1));
    let mut alone = followed(&running);
    assert_eq!(alone.take_in(after(1) + 2, false), Ok(1));
}

#[test]
fn a_line_without_a_file_carries_the_day_and_the_missing_file_is_named() {
    let mut both = Both::new();
    for second in 0..=182 {
        let refused = both.step(open() + second, (false, true));
        assert_eq!(refused, Err(RecorderError::NotThere));
    }
    assert_eq!(both.sources(), [Source::Line; 3]);
}

#[test]
fn a_line_of_another_expiry_than_the_file_adds_nothing() {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 62), "2026-11-10"));
    let mut followed = followed(&running);
    followed.take_in(after(1) + 2, false).unwrap();
    let refused = followed.take_line(&of_the_day(), Vec::new()).unwrap_err();
    assert_eq!(refused.name(), "two_expiries");
}

#[test]
fn without_a_folder_the_ticks_alone_make_the_day() {
    let mut followed = Followed::of(None, asked());
    let mut keeper = Keeper::of(of_the_day());
    for second in 0..=121 {
        hear(&mut keeper, open() + second);
    }
    assert_eq!(followed.take_line(&of_the_day(), keeper.made()), Ok(2));
    assert_eq!(followed.take_in(after(2) + 1, true), Ok(0));
    assert!(followed.recorder().is_none());
    assert_eq!(newest(&followed), Some(after(2)));
}
