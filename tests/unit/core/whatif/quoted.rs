use std::path::Path;

pub(crate) type Rows = Vec<(i64, [i64; 2], [i64; 2])>;

pub(crate) fn frame(ms: u64, index: i64, rows: &Rows) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(index.to_le_bytes());
    frame.extend(1_400i64.to_le_bytes());
    let mut vector = |values: Vec<i64>| {
        frame.extend((values.len() as u64).to_le_bytes());
        for value in values {
            frame.extend(value.to_le_bytes());
        }
    };
    let quoted = |vector: usize, [bid, ask]: [i64; 2]| match vector {
        5 => bid,
        7 => ask,
        _ => 1,
    };
    for at in 0..15 {
        vector(rows.iter().map(|(_, call, _)| quoted(at, *call)).collect());
    }
    vector(rows.iter().map(|(strike, _, _)| *strike).collect());
    for at in 0..15 {
        vector(rows.iter().map(|(_, _, put)| quoted(at, *put)).collect());
    }
    frame
}

pub(crate) fn write_day(root: &Path, date: &str, expiry: &str, frames: &[Vec<u8>]) {
    let mut header = 0u32.to_le_bytes().to_vec();
    header.extend(2u32.to_le_bytes());
    for text in [date, "NIFTY", expiry] {
        header.extend((text.len() as u64).to_le_bytes());
        header.extend(text.as_bytes());
    }
    header.extend(0.06f64.to_le_bytes());
    let mut raw = Vec::new();
    for record in std::iter::once(&header).chain(frames) {
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    let folder = root.join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    let packed = zstd::encode_all(&raw[..], 1).unwrap();
    std::fs::write(folder.join(format!("{date}.bin.zst")), packed).unwrap();
}
