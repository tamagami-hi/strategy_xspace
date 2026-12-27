use super::*;
use crate::live::minute::Source;
use crate::live::recorder::Recorder;
use crate::live::support::*;

fn whole() -> (RunningDay, Vec<Minute>) {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 200), EXPIRY));
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let minutes = recorder.read_on(after(1)).unwrap();
    (RunningDay::begun(*recorder.day().unwrap()), minutes)
}

#[test]
fn a_minute_is_taken_once_and_stays_as_it_was_first() {
    let (mut day, minutes) = whole();
    let (again, _) = (whole().1, ());
    for minute in minutes {
        assert_eq!(minute.source, Source::Recorder);
        assert!(day.add(minute));
    }
    let first = Arc::clone(day.minute(after(1)).unwrap());
    for minute in again {
        assert!(!day.add(minute));
    }
    assert!(Arc::ptr_eq(day.minute(after(1)).unwrap(), &first));
    assert_eq!(day.minutes().count(), 3);
}

#[test]
fn a_minute_outside_the_session_or_not_whole_is_not_taken() {
    let (mut day, minutes) = whole();
    let close = day.of().close;
    let ends = [open(), after(1) + 30, close + MINUTE];
    for (minute, ends) in minutes.into_iter().zip(ends) {
        assert!(!day.add(Minute { ends, ..minute }), "{ends}");
    }
    assert_eq!(day.minutes().count(), 0);
}

#[test]
fn the_missing_minutes_are_named_up_to_the_moment_asked_and_never_past_the_close() {
    let (mut day, minutes) = whole();
    assert_eq!(day.missing(open()), Vec::<u64>::new());
    assert_eq!(day.missing(after(2) + 59), [after(1), after(2)]);
    for minute in minutes {
        day.add(minute);
    }
    assert_eq!(day.missing(after(5)), [after(4), after(5)]);
    let all = (day.of().close - open()) / MINUTE - 3;
    assert_eq!(day.missing(u64::MAX).len() as u64, all);
}

#[test]
fn a_minute_that_is_not_held_is_unknown_and_never_the_one_before() {
    let (mut day, minutes) = whole();
    for minute in minutes {
        day.add(minute);
    }
    assert!(day.closes(after(3)).index.is_some());
    assert_eq!(day.closes(after(4)), Closes::default());
    assert_eq!(day.traded(open(), after(4)), None);
}
