use crate::archive::support::{Cell, vix_frame, write_day_file};
use crate::clock::unix_second;
use crate::live::recorder::Asked;
use crate::whatif::spot::MINUTE;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::{date, time};

pub const DATE: Date = date!(2026 - 10 - 28);
pub const EXPIRY: &str = "2026-11-03";
const LOWEST: i64 = 2_440_000;
const STEP: i64 = 5_000;

pub fn open() -> u64 {
    unix_second(DATE, time!(09:15))
}

pub fn asked() -> Asked {
    Asked {
        underlying: crate::archive::support::named("NIFTY"),
        date: DATE,
        open: open(),
        close: unix_second(DATE, time!(15:40)),
    }
}

pub fn legs_at(second: i64, moved: i64) -> Vec<(i64, Cell, Cell)> {
    let slides = i64::from(second >= 150);
    (0..5)
        .map(|at| {
            let cell = |side: i64| {
                let trades_until = 40 * (at + side + 1);
                let has_traded = second.min(trades_until).max(0);
                Cell {
                    ltp: has_traded.min(1) * (10_000 + 100 * at + 10 * side + has_traded + moved),
                    oi: 7 * (at + 1),
                    volume: 75 * has_traded,
                    bid: 9_990 + at,
                    ask: 10_010 + at,
                }
            };
            (LOWEST + STEP * (at + slides), cell(0), cell(1))
        })
        .collect()
}

pub fn indices_at(second: i64, moved: i64) -> (i64, i64) {
    (2_455_000 + 3 * second + moved, 1_200 + second)
}

pub fn frame_at(millis: u64, moved: i64) -> Vec<u8> {
    let second = (millis / 1_000) as i64 - open() as i64;
    vix_frame(millis, indices_at(second, moved), &legs_at(second, moved))
}

pub fn every_second(from: u64, until: u64) -> Vec<Vec<u8>> {
    let seconds = open() + from..open() + until;
    seconds.map(|second| frame_at(second * 1_000, 0)).collect()
}

pub fn a_morning() -> Vec<Vec<u8>> {
    let mut frames = vec![frame_at((open() - 1) * 1_000, 0)];
    frames.extend(every_second(0, 130));
    frames.extend(every_second(250, 430));
    frames
}

pub fn raw_of(frames: &[Vec<u8>], expiry: &str) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(folder.path(), "NIFTY", &DATE.to_string(), expiry, &frames);
    let written = format!("INDICES/NIFTY/{DATE}.bin.zst");
    crate::archive::support::decompressed(&folder.path().join(written))
}

pub struct Running {
    pub root: TempDir,
}

impl Running {
    pub fn empty() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("INDICES/NIFTY")).unwrap();
        Self { root }
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    pub fn file(&self, segment: u32) -> PathBuf {
        let part = match segment {
            1 => String::new(),
            segment => format!(".p{segment}"),
        };
        self.path().join(format!("INDICES/NIFTY/{DATE}{part}.bin"))
    }

    pub fn write(&self, segment: u32, raw: &[u8]) {
        std::fs::write(self.file(segment), raw).unwrap();
    }

    pub fn write_over(&self, segment: u32, raw: &[u8]) {
        let mut options = std::fs::OpenOptions::new();
        let file = options.write(true).create(true).truncate(false);
        let mut file = file.open(self.file(segment)).unwrap();
        file.set_len(raw.len() as u64).unwrap();
        std::io::Write::write_all(&mut file, raw).unwrap();
    }

    pub fn archived(&self) -> TempDir {
        let archive = tempfile::tempdir().unwrap();
        let folder = archive.path().join("INDICES/NIFTY");
        std::fs::create_dir_all(&folder).unwrap();
        for entry in std::fs::read_dir(self.path().join("INDICES/NIFTY")).unwrap() {
            let path = entry.unwrap().path();
            let raw = std::fs::read(&path).unwrap();
            let name = format!("{}.zst", path.file_name().unwrap().to_str().unwrap());
            std::fs::write(folder.join(name), zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
        }
        archive
    }
}

pub fn after(minutes: u64) -> u64 {
    open() + minutes * MINUTE
}
