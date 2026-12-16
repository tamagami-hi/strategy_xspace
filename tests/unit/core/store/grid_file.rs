use super::*;
use crate::archive::matrix::scan::scan_matrix_day;
use crate::archive::support::fixtures;
use crate::instrument::{DayKeys, InstrumentKey};
use crate::store::manifest::tests::{artifact_files, facts, ok};
use crate::store::manifest::{Provenance, SourceManifest};
use time::macros::date;

const LIMIT: usize = 1024 * 1024;

fn tiny_chain() -> SourceGrid {
    SourceGrid {
        identity: Identity {
            qualifier: "INDICES/NIFTY".to_string(),
            date: date!(2026 - 10 - 29),
            axis_untrusted: false,
            duplicates: 0,
            refused_frames: 0,
        },
        captures: vec![
            Capture {
                timestamp_ms: 1_793_245_500_500,
                second: 33_300,
                axis: 0,
            },
            Capture {
                timestamp_ms: 1_793_245_502_700,
                second: 33_302,
                axis: 0,
            },
        ],
        axes: vec![Axis::Chain {
            expiry: date!(2026 - 11 - 03),
            strikes: vec![2_420_000],
            slots: vec![0, 1, 2, 3],
        }],
        keys: DayKeys::from_keys(
            [
                "IDX:NSE:NIFTY",
                "IDX:NSE:INDIAVIX",
                "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
                "OPT:NFO:NIFTY:2026-11-03:2420000:PE",
            ]
            .iter()
            .map(|text| InstrumentKey::parse(text).unwrap())
            .collect(),
        )
        .unwrap(),
        lots: vec![None; 4],
        presence: vec![0b101; 4],
    }
}

#[test]
fn the_three_files_are_exactly_the_bytes_the_plan_fixes() {
    let grid = tiny_chain();
    let mut expected = b"SSPGRID\0\x02\0\x01\0".to_vec();
    expected.extend([2, 0, 0, 0, 1, 0, 0, 0]);
    expected.extend(33_300u32.to_le_bytes());
    expected.extend([0, 0, 0, 0]);
    expected.extend(33_302u32.to_le_bytes());
    expected.extend([0, 0, 0, 0]);
    expected.extend(20_261_103u32.to_le_bytes());
    expected.extend([1, 0, 0, 0]);
    expected.extend(2_420_000i64.to_le_bytes());
    expected.extend([4, 0, 0, 0]);
    for slot in 0u32..4 {
        expected.extend(slot.to_le_bytes());
    }
    assert_eq!(grid.grid_bytes().unwrap(), expected);
    let mut expected = b"SSPTIME\0\x02\0\0\0\x02\0\0\0".to_vec();
    expected.extend(1_793_245_500_500u64.to_le_bytes());
    expected.extend(1_793_245_502_700u64.to_le_bytes());
    assert_eq!(grid.time_bytes().unwrap(), expected);
    let mut expected = b"SSPKEYS\0\x02\0\0\0\x04\0\0\0\x01\0\0\0".to_vec();
    for text in [
        "IDX:NSE:NIFTY",
        "IDX:NSE:INDIAVIX",
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
        "OPT:NFO:NIFTY:2026-11-03:2420000:PE",
    ] {
        expected.extend((text.len() as u16).to_le_bytes());
        expected.extend(text.as_bytes());
        expected.extend([0, 0, 0, 0, 0]);
    }
    expected.extend([0b101; 4]);
    assert_eq!(grid.key_bytes().unwrap(), expected);
}

fn read_back(grid: &SourceGrid, manifest: &SourceManifest) -> Result<SourceGrid, GridError> {
    let (bytes, times, keys) = (
        grid.grid_bytes().unwrap(),
        grid.time_bytes().unwrap(),
        grid.key_bytes().unwrap(),
    );
    SourceGrid::read(
        grid.source(),
        grid.date(),
        manifest,
        [&bytes, &times, &keys],
        LIMIT,
    )
}

#[test]
fn a_chain_grid_reads_back_with_every_second_axis_and_bit_and_a_digest_refusal() {
    let (grid, provenance, _) = facts("2026-10-29");
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ));
    let read = read_back(&grid, &manifest).unwrap();
    assert_eq!(read.keys(), grid.keys());
    let (first, last) = grid.bounds().unwrap();
    for second in first..=last {
        assert_eq!(read.timestamp_ms(second), grid.timestamp_ms(second));
        assert_eq!(read.axis(second), grid.axis(second));
        for slot in 0..grid.keys().len() as u32 {
            assert_eq!(read.present(slot, second), grid.present(slot, second));
        }
    }
    let mut other = manifest.clone();
    other.grid_sha256[0] ^= 1;
    assert_eq!(read_back(&grid, &other).unwrap_err().kind(), "manifest");
    let times = {
        let mut bytes = grid.time_bytes().unwrap();
        let at = bytes.len() - 1;
        bytes[at] ^= 1;
        bytes
    };
    let (bytes, keys) = (grid.grid_bytes().unwrap(), grid.key_bytes().unwrap());
    assert!(
        SourceGrid::read(
            grid.source(),
            grid.date(),
            &manifest,
            [&bytes, &times, &keys],
            LIMIT
        )
        .is_err()
    );
}

#[test]
fn a_matrix_grid_keeps_each_segments_rows_slots_and_expiries() {
    let root = fixtures().join("matrix");
    let files = crate::archive::layout::matrix_day_files(
        &root,
        crate::archive::layout::MatrixKind::Stocks,
        date!(2026 - 10 - 29),
    )
    .unwrap()
    .unwrap();
    let scan = scan_matrix_day(&files);
    let grid = SourceGrid::matrix(&scan, LIMIT).unwrap();
    let provenance: Vec<Provenance> = files
        .segments
        .iter()
        .zip(&scan.segments)
        .map(|(file, scan)| ok(Provenance::capture(&root, file, scan)))
        .collect();
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ));
    let read = read_back(&grid, &manifest).unwrap();
    let (first, last) = grid.bounds().unwrap();
    for second in first..=last {
        assert_eq!(read.axis(second), grid.axis(second));
    }
}

#[test]
fn every_short_foreign_or_trailing_file_is_refused_without_a_panic() {
    let (grid, provenance, _) = facts("2026-10-29");
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ));
    let files = [
        grid.grid_bytes().unwrap(),
        grid.time_bytes().unwrap(),
        grid.key_bytes().unwrap(),
    ];
    for (which, file) in files.iter().enumerate() {
        let mut variants = vec![file[..file.len() - 1].to_vec()];
        variants.push([&file[..], &[0]].concat());
        let mut foreign = file.clone();
        foreign[0] ^= 1;
        variants.push(foreign);
        let mut version = file.clone();
        version[8] = 1;
        variants.push(version);
        for variant in variants {
            let mut given: [&[u8]; 3] = [&files[0], &files[1], &files[2]];
            given[which] = &variant;
            assert!(
                SourceGrid::read(grid.source(), grid.date(), &manifest, given, LIMIT).is_err(),
                "file {which} was accepted"
            );
        }
    }
    let given: [&[u8]; 3] = [&files[0], &files[1], &files[2]];
    assert_eq!(
        SourceGrid::read(grid.source(), grid.date(), &manifest, given, 8)
            .unwrap_err()
            .kind(),
        "block"
    );
}
