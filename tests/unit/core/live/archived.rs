use super::*;
use crate::archive::support::named;
use crate::live::recorder::Recorder;
use crate::live::support::*;

const UNTIL: u64 = 12;

fn read(running: &Running) -> RunningDay {
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let minutes = recorder.read_on(after(100)).unwrap();
    let mut day = RunningDay::begun(*recorder.day().unwrap());
    for minute in minutes {
        day.add(minute);
    }
    day
}

fn again(running: &Running) -> RunningDay {
    let archive = running.archived();
    let hours = Hours {
        open: open(),
        close: after(UNTIL),
    };
    archived_day(archive.path(), (named("NIFTY"), DATE), hours).unwrap()
}

fn sums(day: &RunningDay) -> Vec<(u64, u32)> {
    let minutes = day.minutes();
    minutes.map(|held| (held.ends, held.checksum())).collect()
}

#[test]
fn the_archive_gives_the_minutes_that_the_running_file_gave() {
    let running = Running::empty();
    running.write(1, &raw_of(&a_morning(), EXPIRY));
    let (live, archived) = (read(&running), again(&running));
    assert_eq!(sums(&archived), sums(&live));
    assert_eq!(archived.minutes().count(), 7);
    assert_eq!(archived.of().expiry, live.of().expiry);
    for (one, two) in live.minutes().zip(archived.minutes()) {
        assert_eq!((one.opened, one.index), (two.opened, two.index));
        assert_eq!((&one.calls, &one.puts), (&two.calls, &two.puts));
        assert_eq!(one.rows.len(), two.rows.len());
    }
}

#[test]
fn a_checksum_is_of_the_minute_s_prices_and_of_nothing_else() {
    let whole = Running::empty();
    whole.write(1, &raw_of(&every_second(0, 200), EXPIRY));
    let moved = Running::empty();
    let later = (70..200).map(|at| frame_at((open() + at) * 1_000, 5));
    let mut frames = every_second(0, 70);
    frames.extend(later);
    moved.write(1, &raw_of(&frames, EXPIRY));
    let (one, two) = (sums(&read(&whole)), sums(&read(&moved)));
    assert_eq!((one.len(), two.len()), (4, 4));
    assert_eq!(one[0], two[0]);
    let differ = one.iter().zip(&two).skip(1);
    assert!(differ.clone().count() == 3 && differ.clone().all(|(one, two)| one.1 != two.1));
    let mut each: Vec<u32> = one.iter().map(|(_, sum)| *sum).collect();
    each.dedup();
    assert_eq!(each.len(), 4);
}

#[test]
fn an_unknown_price_is_not_a_price_of_nought() {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 70), EXPIRY));
    let day = read(&running);
    let minute = day.minute(after(1)).unwrap();
    let with = |vix| Minute {
        ends: minute.ends,
        source: minute.source,
        opened: minute.opened,
        index: minute.index,
        vix,
        strikes: Arc::clone(&minute.strikes),
        calls: minute.calls.clone(),
        puts: minute.puts.clone(),
        rows: Arc::clone(&minute.rows),
    };
    assert_eq!(with(minute.vix).checksum(), minute.checksum());
    assert_ne!(with(None).checksum(), with(Some(0)).checksum());
}
