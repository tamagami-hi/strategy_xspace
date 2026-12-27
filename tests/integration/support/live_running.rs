use std::path::Path;

pub const STRIKES: [i64; 3] = [2_450_000, 2_455_000, 2_460_000];

fn text(record: &mut Vec<u8>, text: &str) {
    record.extend((text.len() as u64).to_le_bytes());
    record.extend(text.as_bytes());
}

fn header(date: &str, underlying: &str, expiry: &str) -> Vec<u8> {
    let mut record = 0u32.to_le_bytes().to_vec();
    record.extend(2u32.to_le_bytes());
    for part in [date, underlying, expiry] {
        text(&mut record, part);
    }
    record.extend(0.0526f64.to_le_bytes());
    record
}

fn frame(second: u64, open: u64) -> Vec<u8> {
    let since = second as i64 - open as i64;
    let mut record = 1u32.to_le_bytes().to_vec();
    record.extend((second * 1_000).to_le_bytes());
    record.extend(0u64.to_le_bytes());
    record.extend((2_455_000 + since).to_le_bytes());
    record.extend(1_250i64.to_le_bytes());
    for vector in 0..31 {
        record.extend((STRIKES.len() as u64).to_le_bytes());
        for (at, strike) in STRIKES.into_iter().enumerate() {
            let value = match vector {
                0 | 16 => 10_000 + at as i64 + since,
                2 | 18 => 75 * (since + 1),
                15 => strike,
                _ => 0,
            };
            record.extend(value.to_le_bytes());
        }
    }
    record
}

pub fn raw(names: (&str, &str, &str), open: u64, seconds: std::ops::Range<u64>) -> Vec<u8> {
    let (date, underlying, expiry) = names;
    let head = (seconds.start == 0).then(|| header(date, underlying, expiry));
    let frames = seconds.map(|second| frame(open + second, open));
    let records = head.into_iter().chain(frames);
    let mut raw = Vec::new();
    for record in records {
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    raw
}

pub fn write(root: &Path, names: (&str, &str, &str), (open, seconds): (u64, u64), at: u64) {
    grow(root, names, (open, 0..seconds), at);
}

pub fn grow(
    root: &Path,
    names: (&str, &str, &str),
    (open, seconds): (u64, std::ops::Range<u64>),
    written_at: u64,
) {
    let folder = root.join("INDICES").join(names.1);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{}.bin", names.0));
    let mut options = std::fs::OpenOptions::new();
    let is_new = seconds.start == 0;
    let options = options.create(true).write(true).append(!is_new);
    let mut file = options.open(path).unwrap();
    std::io::Write::write_all(&mut file, &raw(names, open, seconds)).unwrap();
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(written_at);
    file.set_modified(at).unwrap();
}
