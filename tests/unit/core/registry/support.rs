use crate::archive::matrix::support::{matrix_day, matrix_file};
use crate::archive::support::{day, day_file, days, fixtures, manifest_kept_axes, named_counts};
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::record::DayRecord;
use crate::registry::register::{Registration, register_archive};
use crate::registry::writer::RegistryWriter;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedSegment {
    pub name: String,
    pub schema_version: u64,
    pub frames: u64,
    pub rate_bits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedDay {
    pub date: String,
    pub source: String,
    pub segments: Vec<ExpectedSegment>,
    pub expiry_date: String,
    pub frames: u64,
    pub duplicates: u64,
    pub refused: u64,
    pub axis_untrusted: bool,
    pub ids: Vec<u32>,
}

pub struct Expected {
    pub keys: Vec<String>,
    pub days: Vec<ExpectedDay>,
}

const SOURCE_ORDER: [&str; 6] = [
    "BANKEX",
    "BANKNIFTY",
    "FINNIFTY",
    "MIDCPNIFTY",
    "NIFTY",
    "SENSEX",
];

fn exchanges(underlying: &str) -> (&'static str, &'static str) {
    match underlying {
        "BANKEX" | "SENSEX" => ("BSE", "BFO"),
        _ => ("NSE", "NFO"),
    }
}

fn rate_bits(hex: &str) -> u64 {
    let bytes: Vec<u8> = (0..16)
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    u64::from_le_bytes(bytes.try_into().unwrap())
}

pub fn archive_days() -> Vec<&'static Value> {
    days()
        .iter()
        .filter(|day| day["root"] == "archive")
        .collect()
}

pub fn manifest_day(root: &str, underlying: &str, date: &str) -> &'static Value {
    day(root, underlying, date)
}

pub fn expected(selected: &[&Value]) -> Expected {
    expected_with(selected, &[])
}

fn source_rank(day: &Value) -> usize {
    match day["kind"].as_str() {
        Some("INDICES_FnO") => SOURCE_ORDER.len(),
        Some(_) => SOURCE_ORDER.len() + 1,
        None => {
            let underlying = day["underlying"].as_str().unwrap();
            let rank = SOURCE_ORDER.iter().position(|name| *name == underlying);
            rank.unwrap()
        }
    }
}

fn assign(keys: &mut Vec<String>, ids: &mut HashMap<String, u32>, key: String) -> u32 {
    let next = keys.len() as u32 + 1;
    *ids.entry(key.clone()).or_insert_with(|| {
        keys.push(key);
        next
    })
}

pub fn expected_with(chains: &[&Value], matrices: &[&Value]) -> Expected {
    let mut ordered: Vec<&Value> = chains.iter().chain(matrices).copied().collect();
    ordered.sort_by_key(|day| (day["date"].as_str().unwrap().to_string(), source_rank(day)));
    let mut keys: Vec<String> = Vec::new();
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut expected_days = Vec::new();
    for day in ordered.into_iter().filter(|day| day["day_error"].is_null()) {
        if day["kind"].is_string() {
            let seen = matrix_keys(day)
                .into_iter()
                .map(|key| assign(&mut keys, &mut ids, key))
                .collect();
            expected_days.push(expected_matrix_day(day, seen));
            continue;
        }
        let underlying = day["underlying"].as_str().unwrap();
        let (exchange, derivatives) = exchanges(underlying);
        let expiry = day["expiry_date"].as_str().unwrap();
        let mut seen = BTreeSet::new();
        for axis in manifest_kept_axes(day) {
            let mut contributed = vec![
                format!("IDX:{exchange}:{underlying}"),
                "IDX:NSE:INDIAVIX".to_string(),
            ];
            for strike in axis {
                for side in ["CE", "PE"] {
                    contributed.push(format!(
                        "OPT:{derivatives}:{underlying}:{expiry}:{strike}:{side}"
                    ));
                }
            }
            for key in contributed {
                seen.insert(assign(&mut keys, &mut ids, key));
            }
        }
        expected_days.push(ExpectedDay {
            date: day["date"].as_str().unwrap().to_string(),
            source: format!("INDICES/{underlying}"),
            segments: day["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|relative| expected_segment(day, relative.as_str().unwrap()))
                .collect(),
            expiry_date: expiry.to_string(),
            frames: day["kept"].as_array().unwrap().len() as u64,
            duplicates: day["duplicates"].as_u64().unwrap(),
            refused: named_counts(&day["refused"]).values().sum(),
            axis_untrusted: day["axis_untrusted"].as_bool().unwrap(),
            ids: seen.into_iter().collect(),
        });
    }
    Expected {
        keys,
        days: expected_days,
    }
}

pub fn matrix_rows(path: &str) -> &'static [Value] {
    matrix_file(path)["tickvault_reader"]["refs"]
        .as_array()
        .unwrap()
}

pub type Instrument = (String, Vec<(&'static str, String)>);

pub fn matrix_instruments(day: &Value) -> Vec<Instrument> {
    let root = day["root"].as_str().unwrap();
    let stocks = day["kind"] == "STOCKS";
    let text = |value: &Value| value.as_u64().unwrap().to_string();
    let mut contributed = Vec::new();
    let mut previous = None;
    for kept in day["kept"].as_array().unwrap() {
        let file = kept["file"].as_str().unwrap();
        if previous.replace(file) == Some(file) {
            continue;
        }
        for row in matrix_rows(&format!("{root}/{file}")) {
            let symbol = row["symbol"].as_str().unwrap();
            let (exchange, derivatives) = match stocks {
                true => ("NSE", "NFO"),
                false => exchanges(symbol),
            };
            let kind = if stocks { "EQ" } else { "IDX" };
            let mut values = vec![("kite_token", text(&row["spot_token"]))];
            if stocks {
                values.push(("lot_size", text(&row["lot_size"])));
            }
            contributed.push((format!("{kind}:{exchange}:{symbol}"), values));
            for future in row["futures"].as_array().unwrap() {
                let expiry = future["expiry"].as_str().unwrap();
                let values = vec![
                    ("kite_token", text(&future["token"])),
                    ("lot_size", text(&future["lot_size"])),
                ];
                contributed.push((format!("FUT:{derivatives}:{symbol}:{expiry}"), values));
            }
        }
    }
    contributed
}

pub fn matrix_keys(day: &Value) -> Vec<String> {
    matrix_instruments(day)
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

fn expected_matrix_day(day: &Value, ids: BTreeSet<u32>) -> ExpectedDay {
    let root = day["root"].as_str().unwrap();
    let segments = day["segments"].as_array().unwrap().iter().map(|relative| {
        let relative = relative.as_str().unwrap();
        let written = matrix_file(&format!("{root}/{relative}"));
        let valid = written["frames"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|frame| frame["expect"] == "kept" || frame["expect"] == "duplicate")
            .count();
        ExpectedSegment {
            name: relative.rsplit('/').next().unwrap().to_string(),
            schema_version: written["header"]["schema_version"].as_u64().unwrap(),
            frames: valid as u64,
            rate_bits: rate_bits(written["header"]["risk_free_rate_bits"].as_str().unwrap()),
        }
    });
    ExpectedDay {
        date: day["date"].as_str().unwrap().to_string(),
        source: day["kind"].as_str().unwrap().to_string(),
        segments: segments.collect(),
        expiry_date: String::new(),
        frames: day["kept"].as_array().unwrap().len() as u64,
        duplicates: day["duplicates"].as_u64().unwrap(),
        refused: named_counts(&day["refused"]).values().sum(),
        axis_untrusted: false,
        ids: ids.into_iter().collect(),
    }
}

fn expected_segment(day: &Value, relative: &str) -> ExpectedSegment {
    let written = day_file(day, relative);
    let valid = written["frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|frame| frame["expect"] == "kept" || frame["expect"] == "duplicate")
        .count();
    ExpectedSegment {
        name: relative.rsplit('/').next().unwrap().to_string(),
        schema_version: written["header"]["schema_version"].as_u64().unwrap(),
        frames: valid as u64,
        rate_bits: rate_bits(written["header"]["risk_free_rate_bits"].as_str().unwrap()),
    }
}

pub fn as_expected(day: &DayRecord) -> ExpectedDay {
    ExpectedDay {
        date: day.date.to_string(),
        source: day.source.clone(),
        segments: day
            .segments
            .iter()
            .map(|segment| ExpectedSegment {
                name: segment.name.clone(),
                schema_version: u64::from(segment.schema_version),
                frames: segment.frames,
                rate_bits: segment.tickvault_rate.to_bits(),
            })
            .collect(),
        expiry_date: day
            .expiry_date
            .map(|date| date.to_string())
            .unwrap_or_default(),
        frames: day.frames,
        duplicates: day.duplicates,
        refused: day.refused,
        axis_untrusted: day.axis_untrusted,
        ids: day.ids.clone(),
    }
}

pub fn logged(folder: &Path) -> (Vec<String>, Vec<ExpectedDay>) {
    let read = read_log(&fs::read(folder.join(LOG_FILE)).unwrap());
    assert_eq!(read.tail, Tail::Clean);
    let keys = read
        .registry
        .keys()
        .map(|(_, key)| key.spelling())
        .collect();
    let days = read
        .batches
        .iter()
        .map(|batch| as_expected(&batch.day))
        .collect();
    (keys, days)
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
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(relative), target).unwrap();
    }
}

pub fn archive_copy(relatives: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    copy_into(root.path(), relatives);
    root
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

pub fn three_roots() -> TempDir {
    let mut files = ARCHIVE_FILES.to_vec();
    files.push(SENSEX_FILE);
    files.extend(MATRIX_FILES);
    archive_copy(&files)
}

pub fn three_roots_days() -> (Vec<&'static Value>, Vec<&'static Value>) {
    let mut chains = archive_days();
    chains.push(manifest_day("sensex", "SENSEX", "2026-10-29"));
    let matrices = vec![
        matrix_day("matrix", "INDICES_FnO"),
        matrix_day("matrix", "STOCKS"),
    ];
    (chains, matrices)
}

pub fn archive_files_except(left_out: &str) -> Vec<&'static str> {
    ARCHIVE_FILES
        .into_iter()
        .filter(|relative| *relative != left_out)
        .collect()
}

pub fn fixture_archive() -> PathBuf {
    fixtures().join("archive")
}

pub fn registered(archive: &Path) -> (TempDir, Registration) {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let registration = register_archive(archive, &mut writer).unwrap();
    (folder, registration)
}

pub fn log_file(folder: &Path) -> Vec<u8> {
    fs::read(folder.join(LOG_FILE)).unwrap()
}
