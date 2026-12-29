use std::fs;
use std::path::Path;
use time::Date;
use time::macros::date;

const LENDS: Date = date!(2024 - 03 - 27);
const A_DAY_MS: i64 = 86_400_000;
const LENGTH: usize = 4;
const STAMP: usize = 4;

pub(crate) fn lend_shares(year: &Path, to: &Path, dates: &[Date]) {
    let file = |root: &Path, date: Date| {
        let folder = root.join(format!("1MIN/EQUITY/NSE/{}", date.year()));
        folder.join(format!("{date}.bin.zst"))
    };
    let lent = fs::File::open(file(year, LENDS)).unwrap();
    let lent = zstd::decode_all(lent).unwrap();
    let length = |at: usize| u32::from_le_bytes(lent[at..at + LENGTH].try_into().unwrap()) as usize;
    let first = LENGTH + length(0);
    for date in dates {
        let mut raw = lent.clone();
        let (then, now) = (LENDS.to_string(), date.to_string());
        let named = lent[..first]
            .windows(then.len())
            .position(|bytes| bytes == then.as_bytes());
        let named = named.unwrap();
        raw[named..named + now.len()].copy_from_slice(now.as_bytes());
        let later = (*date - LENDS).whole_days() * A_DAY_MS;
        let mut at = first;
        while at < lent.len() {
            let stamp = at + LENGTH + STAMP..at + LENGTH + STAMP + 8;
            let then = i64::from_le_bytes(lent[stamp.clone()].try_into().unwrap());
            raw[stamp].copy_from_slice(&(then + later).to_le_bytes());
            at += LENGTH + length(at);
        }
        let file = file(to, *date);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
    }
}
