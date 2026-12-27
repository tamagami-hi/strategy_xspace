use super::*;
use crate::archive::chain::columns::{Column, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{manifest, named};
use crate::live::day::RunningDay;
use crate::live::rows::KEPT;
use crate::live::support::*;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;
use serde_json::Value;

const LATER: u64 = 100;

fn read(running: &Running, now: u64) -> (Vec<Minute>, Recorder) {
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let minutes = recorder.read_on(now).unwrap();
    (minutes, recorder)
}

fn day_of(recorder: &Recorder, minutes: Vec<Minute>) -> RunningDay {
    let mut day = RunningDay::begun(*recorder.day().unwrap());
    for minute in minutes {
        let ends = minute.ends;
        assert!(day.add(minute), "{ends} was handed over twice");
    }
    day
}

fn ends_of(minutes: &[Minute]) -> Vec<u64> {
    let since = |minute: &Minute| (minute.ends - open()) / MINUTE;
    minutes.iter().map(since).collect()
}

fn assert_equals_the_archive(running: &Running, day: &RunningDay) -> usize {
    let archive = running.archived();
    let archived = DayColumns::open(archive.path(), named("NIFTY"), DATE, &KEPT).unwrap();
    assert_eq!(PlayedDay::date(day), PlayedDay::date(&archived));
    assert_eq!(PlayedDay::expiry(day), PlayedDay::expiry(&archived));
    assert_eq!(day.opened(open()), archived.opened(open()));
    let mut held = 0;
    for ends in (after(1)..=after(12)).step_by(MINUTE as usize) {
        let label = format!("minute {}", (ends - open()) / MINUTE);
        assert_eq!(day.closes(ends), archived.closes(ends), "{label}");
        assert_eq!(
            day.traded(open(), ends),
            archived.traded(open(), ends),
            "{label}"
        );
        let Some(minute) = day.minute(ends) else {
            continue;
        };
        held += 1;
        let from = archived.first_from(ends - MINUTE);
        for frame in 0..minute.rows.len() {
            assert_same_row(&minute.rows, frame, &archived, from + frame);
        }
        assert_eq!(
            archived.first_from(ends),
            from + minute.rows.len(),
            "{label}"
        );
    }
    held
}

fn assert_same_row(ours: &DayColumns, frame: usize, archived: &DayColumns, at: usize) {
    assert_eq!(ours.timestamp_ms(frame), archived.timestamp_ms(at));
    assert_eq!(ours.spot(frame), archived.spot(at));
    assert_eq!(ours.vix(frame), archived.vix(at));
    assert_eq!(ours.strikes(frame), archived.strikes(at));
    for side in [Side::Call, Side::Put] {
        for place in 0..ours.width(frame) {
            for column in KEPT {
                let same = match column {
                    Column::Price(field) => {
                        ours.price(frame, side, field, place)
                            == archived.price(at, side, field, place)
                    }
                    Column::Quantity(field) => {
                        ours.quantity(frame, side, field, place)
                            == archived.quantity(at, side, field, place)
                    }
                };
                assert!(same, "{side:?} {place} {} of frame {at}", column.name());
            }
        }
    }
}

#[test]
fn the_newest_row_of_the_file_is_told_before_its_minute_is_over() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    assert!(recorder.newest().is_none());
    running.write(1, &raw_of(&every_second(0, 76), EXPIRY));
    recorder.read_on(open() + 76).unwrap();
    let newest = recorder.newest().unwrap();
    assert_eq!(newest.second, open() + 75);
    assert_eq!(newest.closes.index, Some(24_552.25));
}

#[test]
fn every_minute_of_the_running_file_is_the_minute_that_the_archive_gives() {
    let running = Running::empty();
    running.write(1, &raw_of(&a_morning(), EXPIRY));
    let (minutes, recorder) = read(&running, after(LATER));
    assert_eq!(ends_of(&minutes), [1, 2, 3, 5, 6, 7, 8]);
    let day = day_of(&recorder, minutes);
    assert_eq!(assert_equals_the_archive(&running, &day), 7);
    assert_eq!(day.missing(after(8)), [after(4)]);
}

#[test]
fn a_file_read_while_it_grows_gives_the_same_minutes_each_of_them_once() {
    let running = Running::empty();
    let raw = raw_of(&a_morning(), EXPIRY);
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let mut minutes = Vec::new();
    for until in (0..raw.len()).step_by(9_973).chain([raw.len()]) {
        running.write_over(1, &raw[..until]);
        minutes.extend(recorder.read_on(open()).unwrap());
    }
    assert_eq!(ends_of(&minutes), [1, 2, 3, 5, 6, 7]);
    minutes.extend(recorder.read_on(after(LATER)).unwrap());
    let day = day_of(&recorder, minutes);
    assert_eq!(assert_equals_the_archive(&running, &day), 7);
}

#[test]
fn a_minute_is_handed_over_when_a_row_after_its_end_is_there() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    running.write_over(1, &raw_of(&every_second(0, 60), EXPIRY));
    assert!(recorder.read_on(after(1)).unwrap().is_empty());
    running.write_over(1, &raw_of(&every_second(0, 61), EXPIRY));
    assert_eq!(ends_of(&recorder.read_on(after(1)).unwrap()), [1]);
}

#[test]
fn a_recorder_that_stopped_gives_its_last_minute_half_a_minute_later() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    running.write(1, &raw_of(&every_second(0, 50), EXPIRY));
    assert!(recorder.read_on(after(1) + 29).unwrap().is_empty());
    assert_eq!(ends_of(&recorder.read_on(after(1) + 30).unwrap()), [1]);
}

#[test]
fn the_files_of_a_restarted_recorder_are_joined_as_the_archive_joins_them() {
    let running = Running::empty();
    let mut second: Vec<_> = (100..190)
        .map(|at| frame_at((open() + at) * 1_000 + 7, 5))
        .collect();
    second.insert(40, frame_at((open() + 95) * 1_000, 9));
    running.write(1, &raw_of(&every_second(0, 110), EXPIRY));
    running.write(2, &raw_of(&second, EXPIRY));
    let (minutes, recorder) = read(&running, after(LATER));
    let day = day_of(&recorder, minutes);
    assert_eq!(assert_equals_the_archive(&running, &day), 4);
    assert_eq!(recorder.late_rows(), 0);
}

#[test]
fn a_second_file_that_comes_while_the_first_is_read_is_found() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    running.write(1, &raw_of(&every_second(0, 70), EXPIRY));
    let mut minutes = recorder.read_on(open()).unwrap();
    running.write(2, &raw_of(&every_second(80, 130), EXPIRY));
    minutes.extend(recorder.read_on(after(LATER)).unwrap());
    assert_eq!(ends_of(&minutes), [1, 2, 3]);
    let day = day_of(&recorder, minutes);
    assert_eq!(assert_equals_the_archive(&running, &day), 3);
}

#[test]
fn a_row_of_a_minute_that_is_handed_over_is_counted_and_changes_nothing() {
    let running = Running::empty();
    let mut frames = every_second(0, 130);
    frames.push(frame_at((open() + 30) * 1_000 + 500, 400));
    frames.extend(every_second(130, 190));
    running.write(1, &raw_of(&frames, EXPIRY));
    let (minutes, recorder) = read(&running, after(LATER));
    assert_eq!(recorder.late_rows(), 1);
    let plain = Running::empty();
    plain.write(1, &raw_of(&every_second(0, 190), EXPIRY));
    let day = day_of(&recorder, minutes);
    assert_equals_the_archive(&plain, &day);
}

#[test]
fn a_file_put_in_anothers_place_is_read_anew_from_its_beginning() {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 130), EXPIRY));
    let (first, mut recorder) = read(&running, open());
    assert_eq!(ends_of(&first), [1, 2]);
    std::fs::remove_file(running.file(1)).unwrap();
    running.write(1, &raw_of(&every_second(0, 70), EXPIRY));
    assert_eq!(ends_of(&recorder.read_on(open()).unwrap()), [1]);
}

#[test]
fn what_is_not_there_and_what_disagrees_is_named() {
    let nothing = tempfile::tempdir().unwrap();
    let mut recorder = Recorder::of(nothing.path().to_path_buf(), asked());
    let error = recorder.read_on(open()).err().unwrap();
    assert_eq!(
        (&error, error.name()),
        (&RecorderError::NotThere, "not_there")
    );
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    assert_eq!(
        recorder.read_on(open()).err(),
        Some(RecorderError::NotThere)
    );
    running.write(1, &raw_of(&every_second(0, 70), EXPIRY));
    running.write(2, &raw_of(&every_second(80, 90), "2026-11-10"));
    let error = recorder.read_on(open()).err().unwrap();
    assert_eq!(error.name(), "two_expiries");
    std::fs::remove_file(running.file(1)).unwrap();
    assert_eq!(
        recorder.read_on(open()).err(),
        Some(RecorderError::NotThere)
    );
}

#[test]
fn a_frame_that_the_archive_refuses_is_counted_and_never_a_row() {
    let running = Running::empty();
    let mut frames = every_second(0, 70);
    let cut_short = frames[59][..200].to_vec();
    frames[59] = cut_short;
    running.write(1, &raw_of(&frames, EXPIRY));
    let (minutes, recorder) = read(&running, open());
    assert_eq!(recorder.refused_frames(), 1);
    assert_eq!(minutes[0].rows.len(), 59);
}

#[test]
fn the_recorders_own_days_of_the_fixtures_give_the_archives_minutes() {
    let days = manifest()["days"].as_array().unwrap();
    let is_whole = |day: &&Value| day["root"] == "archive" && day["date"] == "2026-10-29";
    let mut seen = 0;
    for day in days.iter().filter(is_whole) {
        let (root, underlying, date) = crate::archive::support::day_identity(day);
        let file = format!("INDICES/{}/{date}.bin", underlying.name());
        let running = tempfile::tempdir().unwrap();
        let raw = crate::archive::support::decompressed(&root.join(format!("{file}.zst")));
        std::fs::create_dir_all(running.path().join(&file).parent().unwrap()).unwrap();
        std::fs::write(running.path().join(&file), raw).unwrap();
        let archived = DayColumns::open(&root, underlying, date, &KEPT).unwrap();
        let first = archived.second(0) - archived.second(0) % MINUTE;
        let asked = Asked {
            underlying,
            date,
            open: first,
            close: first + 600 * MINUTE,
        };
        let mut recorder = Recorder::of(running.path().to_path_buf(), asked);
        for minute in recorder.read_on(asked.close).unwrap() {
            let ends = minute.ends;
            assert_eq!(
                Some(minute.prices()),
                archived.traded(first, ends),
                "{ends}"
            );
            seen += 1;
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_file_that_stops_being_records_is_named_once_and_the_next_one_goes_on() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let mut raw = raw_of(&every_second(0, 61), EXPIRY);
    raw.extend(u32::MAX.to_le_bytes());
    raw.extend([0; 64]);
    running.write(1, &raw);
    let refused = recorder.read_on(open() + 61).unwrap_err();
    assert_eq!(refused.name(), "not_a_record");
    let frames = |from, until| raw_of(&every_second(from, until), EXPIRY);
    running.write(2, &frames(61, 122));
    let minutes = recorder.read_on(open() + 122).unwrap();
    let ends: Vec<u64> = minutes.iter().map(|minute| minute.ends).collect();
    assert_eq!(ends, [after(1), after(2)]);
}
