use super::*;
use crate::archive::chain::header::ChainHeader;
use crate::archive::chain::scan::ChainFormat;
use crate::archive::support::named;
use crate::live::support::{DATE, EXPIRY, Running, every_second, raw_of};

fn tail(running: &Running) -> Tail<ChainFormat> {
    let file = SegmentFile {
        path: running.file(1),
        relative: "INDICES/NIFTY/the-day.bin".to_string(),
        segment: 1,
    };
    let format = ChainFormat {
        underlying: named("NIFTY"),
        date: DATE,
    };
    Tail::of(file, format)
}

fn read(tail: &mut Tail<ChainFormat>) -> Result<Vec<u64>, TailError> {
    let mut offsets = Vec::new();
    tail.read_on(&mut |entry: &FrameEntry, _: &[u8], _: &ChainHeader| offsets.push(entry.offset))?;
    Ok(offsets)
}

fn three() -> Vec<u8> {
    raw_of(&every_second(0, 3), EXPIRY)
}

fn length_of_a_frame() -> usize {
    raw_of(&every_second(0, 3), EXPIRY).len() - raw_of(&every_second(0, 2), EXPIRY).len()
}

#[test]
fn a_torn_last_frame_ends_the_reading_and_is_read_when_it_is_whole() {
    let (running, raw, frame) = (Running::empty(), three(), length_of_a_frame());
    let mut tail = tail(&running);
    for cut in [frame - 2, 1] {
        running.write_over(1, &raw[..raw.len() - cut]);
        let found = read(&mut tail).unwrap();
        assert_eq!(found.len(), if cut == 1 { 0 } else { 2 });
        assert_eq!(tail.offset(), (raw.len() - frame) as u64);
    }
    running.write_over(1, &raw);
    assert_eq!(read(&mut tail), Ok(vec![(raw.len() - frame) as u64]));
    assert_eq!(read(&mut tail), Ok(Vec::new()));
}

#[test]
fn a_header_that_is_not_whole_yet_is_waited_for() {
    let (running, raw) = (Running::empty(), three());
    let mut tail = tail(&running);
    running.write_over(1, &raw[..10]);
    assert_eq!(read(&mut tail), Ok(Vec::new()));
    assert!(tail.header().is_none());
    running.write_over(1, &raw);
    assert_eq!(read(&mut tail).unwrap().len(), 3);
    assert_eq!(tail.header().unwrap().trading_date, DATE);
}

#[test]
fn a_file_that_shrank_vanished_or_is_another_is_told_apart() {
    let (running, raw) = (Running::empty(), three());
    let mut tail = tail(&running);
    let name = || "INDICES/NIFTY/the-day.bin".to_string();
    assert_eq!(read(&mut tail), Err(TailError::Vanished(name())));
    running.write_over(1, &raw);
    read(&mut tail).unwrap();
    running.write_over(1, &raw[..raw.len() - 1]);
    assert_eq!(read(&mut tail), Err(TailError::Replaced(name())));
    let aside = running.path().join("aside");
    std::fs::write(&aside, &raw).unwrap();
    std::fs::rename(&aside, running.file(1)).unwrap();
    assert_eq!(read(&mut tail), Err(TailError::Replaced(name())));
}

#[test]
fn a_file_put_in_the_place_of_a_deleted_one_is_another_each_time() {
    let (running, raw) = (Running::empty(), three());
    let name = "INDICES/NIFTY/the-day.bin".to_string();
    running.write_over(1, &raw);
    for _ in 0..200 {
        let mut tail = tail(&running);
        read(&mut tail).unwrap();
        std::fs::remove_file(running.file(1)).unwrap();
        running.write_over(1, &raw);
        assert_eq!(read(&mut tail), Err(TailError::Replaced(name.clone())));
    }
}

#[test]
fn a_length_that_no_record_has_is_refused_and_not_waited_for() {
    let (running, mut raw) = (Running::empty(), three());
    let at = raw.len();
    raw.extend(u32::MAX.to_le_bytes());
    raw.extend([0; 64]);
    running.write_over(1, &raw);
    let expected = TailError::NotARecord {
        file: "INDICES/NIFTY/the-day.bin".to_string(),
        offset: at as u64,
    };
    assert_eq!(read(&mut tail(&running)), Err(expected));
}

#[test]
fn a_header_of_another_day_refuses_the_file() {
    let running = Running::empty();
    running.write_over(1, &three());
    let mut other = tail(&running);
    other.format.date = DATE.next_day().unwrap();
    let refused = read(&mut other).unwrap_err();
    let TailError::Refused { error, .. } = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(error.kind(), "header_mismatch");
}

#[test]
fn a_reading_never_changes_the_file() {
    let (running, raw) = (Running::empty(), three());
    running.write_over(1, &raw);
    let mut allowed = std::fs::metadata(running.file(1)).unwrap().permissions();
    allowed.set_readonly(true);
    std::fs::set_permissions(running.file(1), allowed).unwrap();
    assert_eq!(read(&mut tail(&running)).unwrap().len(), 3);
    assert_eq!(std::fs::read(running.file(1)).unwrap(), raw);
}
