use super::whatif_world::open_of;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};
use time::Date;

const FRAMES_A_MINUTE: usize = 3;
const HEADER: usize = 1;

fn records(raw: &[u8]) -> Vec<&[u8]> {
    let mut records = Vec::new();
    let mut rest = raw;
    while let Some((length, _)) = rest.split_first_chunk::<4>() {
        let (record, after) = rest.split_at(4 + u32::from_le_bytes(*length) as usize);
        records.push(record);
        rest = after;
    }
    records
}

pub fn record_until(day: (&Path, Date), running: &Path, minute: usize) {
    record_frames(day, running, (minute, 0));
}

pub fn record_frames(
    (archive, day): (&Path, Date),
    running: &Path,
    (minute, more): (usize, usize),
) {
    let folder = running.join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    let held = std::fs::File::open(archive.join(format!("INDICES/NIFTY/{day}.bin.zst"))).unwrap();
    let raw = zstd::decode_all(held).unwrap();
    let kept = HEADER + FRAMES_A_MINUTE * minute + 1 + more;
    let raw = records(&raw)[..kept].concat();
    let path = folder.join(format!("{day}.bin"));
    let mut options = std::fs::OpenOptions::new();
    let mut file = options
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .unwrap();
    std::io::Write::write_all(&mut file, &raw).unwrap();
    let written = open_of(day) + minute as u64 * 60;
    let written = UNIX_EPOCH + Duration::from_secs(written);
    file.set_modified(written).unwrap();
}
