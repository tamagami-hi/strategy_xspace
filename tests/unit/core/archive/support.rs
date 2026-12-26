use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::framing::{Framer, Step};
use crate::archive::layout::{ChainDayFiles, Underlying, chain_day_files, parse_date};
use crate::archive::source;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use time::Date;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

pub fn write_day_file(root: &Path, underlying: &str, date: &str, expiry: &str, frames: &[&[u8]]) {
    write_day_file_with(root, (underlying, date, expiry), None, frames);
}

pub fn write_day_file_with(
    root: &Path,
    (underlying, date, expiry): (&str, &str, &str),
    header_axis: Option<&[i64]>,
    frames: &[&[u8]],
) {
    let mut header = 0u32.to_le_bytes().to_vec();
    header.extend(
        match header_axis {
            Some(_) => 1u32,
            None => 2u32,
        }
        .to_le_bytes(),
    );
    for text in [date, underlying, expiry] {
        header.extend((text.len() as u64).to_le_bytes());
        header.extend(text.as_bytes());
    }
    header.extend(0.052603f64.to_le_bytes());
    if let Some(axis) = header_axis {
        header.extend((axis.len() as u64).to_le_bytes());
        for strike in axis {
            header.extend(strike.to_le_bytes());
        }
    }
    let mut raw = Vec::new();
    for record in std::iter::once(&header[..]).chain(frames.iter().copied()) {
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    let folder = root.join("INDICES").join(underlying);
    std::fs::create_dir_all(&folder).unwrap();
    let compressed = zstd::encode_all(&raw[..], 3).unwrap();
    std::fs::write(folder.join(format!("{date}.bin.zst")), compressed).unwrap();
}

pub fn one_frame_day(
    underlying: &str,
    date: &str,
    expiry: &str,
    frame: &[u8],
) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    write_day_file(root.path(), underlying, date, expiry, &[frame]);
    root
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Cell {
    pub ltp: i64,
    pub oi: i64,
    pub volume: i64,
    pub bid: i64,
    pub ask: i64,
}

pub fn ltp_frame(timestamp_ms: u64, spot: i64, rows: &[(i64, i64, i64)]) -> Vec<u8> {
    let cell = |ltp| Cell {
        ltp,
        volume: i64::from(ltp != 0),
        ..Cell::default()
    };
    let cells: Vec<_> = rows
        .iter()
        .map(|(strike, call, put)| (*strike, cell(*call), cell(*put)))
        .collect();
    cell_frame(timestamp_ms, spot, &cells)
}

const VIX: i64 = 1_234;

pub fn cell_frame(timestamp_ms: u64, spot: i64, rows: &[(i64, Cell, Cell)]) -> Vec<u8> {
    frame_of(timestamp_ms, (spot, VIX), rows, true)
}

pub fn vix_frame(timestamp_ms: u64, prices: (i64, i64), rows: &[(i64, Cell, Cell)]) -> Vec<u8> {
    frame_of(timestamp_ms, prices, rows, true)
}

pub fn header_axis_frame(timestamp_ms: u64, spot: i64, rows: &[(i64, Cell, Cell)]) -> Vec<u8> {
    frame_of(timestamp_ms, (spot, VIX), rows, false)
}

fn frame_of(
    timestamp_ms: u64,
    (spot, vix): (i64, i64),
    rows: &[(i64, Cell, Cell)],
    axis: bool,
) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(timestamp_ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(vix.to_le_bytes());
    for side in 0..2 {
        for vector in 0..15 {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (_, call, put) in rows {
                let cell = if side == 0 { call } else { put };
                let value = match vector {
                    0 => cell.ltp,
                    1 => cell.oi,
                    2 => cell.volume,
                    5 => cell.bid,
                    7 => cell.ask,
                    _ => 0,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == 0 && axis {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (strike, _, _) in rows {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

pub fn ltp_day(frames: &[Vec<u8>]) -> (tempfile::TempDir, Arc<DayColumns>) {
    let root = tempfile::tempdir().unwrap();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &frames);
    let date = parse_date("2026-10-28").unwrap();
    let day = DayColumns::open(root.path(), named("NIFTY"), date, &WIRE_ORDER);
    (root, Arc::new(day.unwrap()))
}

pub fn decompressed(path: &Path) -> Vec<u8> {
    zstd::decode_all(std::fs::File::open(path).unwrap()).unwrap()
}

pub fn named(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap_or_else(|| panic!("{name} is not an underlying's name"))
}

pub fn manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let text = std::fs::read_to_string(fixtures().join("manifest.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    })
}

pub fn files() -> &'static [Value] {
    manifest()["files"].as_array().unwrap()
}

pub fn file(path: &str) -> &'static Value {
    files()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("{path} is not in the manifest"))
}

pub fn read_failed(file: &Value) -> bool {
    file["file_error"] == "read"
}

pub fn days() -> &'static [Value] {
    manifest()["days"].as_array().unwrap()
}

pub fn day(root: &str, underlying: &str, date: &str) -> &'static Value {
    days()
        .iter()
        .find(|d| d["root"] == root && d["underlying"] == underlying && d["date"] == date)
        .unwrap_or_else(|| panic!("{root} {underlying} {date} is not in the manifest"))
}

pub fn day_identity(day: &Value) -> (PathBuf, Underlying, Date) {
    (
        fixtures().join(day["root"].as_str().unwrap()),
        Underlying::from_name(day["underlying"].as_str().unwrap()).unwrap(),
        parse_date(day["date"].as_str().unwrap()).unwrap(),
    )
}

pub fn day_files(day: &Value) -> ChainDayFiles {
    let (root, underlying, date) = day_identity(day);
    chain_day_files(&root, underlying, date).unwrap().unwrap()
}

pub fn day_file(day: &Value, relative: &str) -> &'static Value {
    file(&format!("{}/{relative}", day["root"].as_str().unwrap()))
}

pub fn refusal_counts(frames: &[Value]) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for frame in frames {
        let expect = frame["expect"].as_str().unwrap();
        if !["kept", "duplicate", "not_read"].contains(&expect) {
            *counts.entry(expect.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

pub fn named_counts(map: &Value) -> BTreeMap<String, u64> {
    map.as_object()
        .unwrap()
        .iter()
        .map(|(kind, n)| (kind.clone(), n.as_u64().unwrap()))
        .collect()
}

pub fn records(entry: &Value) -> Vec<(u64, Vec<u8>)> {
    let path = fixtures().join(entry["path"].as_str().unwrap());
    let mut framer = Framer::new(source::open(&path).unwrap().reader);
    let mut found = Vec::new();
    while let Step::Record(record) = framer.next_step().unwrap() {
        found.push((record.offset, record.payload.to_vec()));
    }
    found
}

pub fn strikes_of(frame: &Value) -> Vec<i64> {
    if let Some(strikes) = frame["strikes"].as_array() {
        return strikes.iter().map(|s| s.as_i64().unwrap()).collect();
    }
    let first = frame["first_strike"].as_i64().unwrap();
    let step = frame["step"].as_i64().unwrap();
    (0..frame["width"].as_i64().unwrap())
        .map(|k| first + k * step)
        .collect()
}

pub fn manifest_kept_axes(day: &Value) -> Vec<Vec<i64>> {
    day["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kept| {
            day["segments"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|relative| {
                    let file = day_file(day, relative.as_str().unwrap());
                    let frame = file["frames"].as_array().unwrap().iter().find(|frame| {
                        frame["mark"] == kept["mark"]
                            && frame["timestamp_ms"] == kept["timestamp_ms"]
                    })?;
                    Some(match file["header"]["schema_version"].as_u64() {
                        Some(1) => strikes_of(&file["header"]),
                        _ => strikes_of(frame),
                    })
                })
                .unwrap_or_else(|| panic!("{kept} is in none of the day's files"))
        })
        .collect()
}

pub fn flag(frame: &Value, name: &str) -> bool {
    frame[name].as_bool().unwrap_or(false)
}

pub fn zero_cell(frame: &Value, side: &str, column: &str, position: usize) -> bool {
    frame["zero_cells"].as_array().is_some_and(|cells| {
        cells.iter().any(|cell| {
            cell["side"] == side && cell["column"] == column && cell["position"] == position
        })
    })
}

pub fn spot_value(frame: &Value, mark: i64) -> i64 {
    frame["spot_base"].as_i64().unwrap_or(2_456_705) + mark
}

pub fn price_value(strike: i64, mark: i64, price_index: i64, side: i64) -> i64 {
    strike + 100 * mark + 10 * price_index + side
}

pub fn quantity_value(mark: u64, quantity_index: u64, position: u64, side: u64) -> u64 {
    1_000_000 * (quantity_index + 1) + 10_000 * mark + 10 * position + side
}

pub struct Fails;

impl Read for Fails {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "incomplete frame",
        ))
    }
}

pub const ARCHIVE_FILES: [&str; 6] = [
    "archive/INDICES/BANKNIFTY/2026-09-01.bin.zst",
    "archive/INDICES/NIFTY/2026-08-27.bin.zst",
    "archive/INDICES/NIFTY/2026-08-31.bin.zst",
    "archive/INDICES/NIFTY/2026-08-31.p2.bin.zst",
    "archive/INDICES/NIFTY/2026-09-01.bin.zst",
    "archive/INDICES/NIFTY/2026-10-29.bin.zst",
];

pub const SENSEX_FILE: &str = "sensex/INDICES/SENSEX/2026-10-29.bin.zst";

pub const MATRIX_FILES: [&str; 3] = [
    "matrix/INDICES_FnO/2026-10-29.bin.zst",
    "matrix/STOCKS/2026-10-29.bin.zst",
    "matrix/STOCKS/2026-10-29.p2.bin.zst",
];

pub fn fixture_archive() -> PathBuf {
    fixtures().join("archive")
}

fn inside_archive(relative: &str) -> &str {
    let at = ["INDICES/", "INDICES_FnO/", "STOCKS/"]
        .iter()
        .filter_map(|folder| relative.find(folder))
        .min()
        .unwrap_or_else(|| panic!("{relative} is in no archive folder"));
    &relative[at..]
}

pub fn copy_into(root: &Path, relatives: &[&str]) {
    for relative in relatives {
        let target = root.join(inside_archive(relative));
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(fixtures().join(relative), target).unwrap();
    }
}

pub fn archive_copy(relatives: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    copy_into(root.path(), relatives);
    root
}

pub fn three_roots() -> tempfile::TempDir {
    let mut files = ARCHIVE_FILES.to_vec();
    files.push(SENSEX_FILE);
    files.extend(MATRIX_FILES);
    archive_copy(&files)
}

pub fn matrix_rows(path: &str) -> &'static [Value] {
    crate::archive::matrix::support::matrix_file(path)["tickvault_reader"]["refs"]
        .as_array()
        .unwrap()
}
