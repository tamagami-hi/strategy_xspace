use super::*;
use crate::archive::support::{file, files, fixtures, read_failed};
use std::io::Read;

#[test]
fn each_fixture_streams_to_exactly_its_raw_bytes() {
    let mut checked = 0;
    for entry in files().iter().filter(|f| !read_failed(f)) {
        let path = fixtures().join(entry["path"].as_str().unwrap());
        let mut source = open(&path).unwrap();
        assert_eq!(
            source.compressed_bytes,
            entry["compressed_bytes"].as_u64().unwrap()
        );
        let mut raw = Vec::new();
        source.reader.read_to_end(&mut raw).unwrap();
        assert_eq!(
            raw.len() as u64,
            entry["raw_bytes"].as_u64().unwrap(),
            "{path:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, 27);
}

#[test]
fn every_fixture_frame_declares_no_content_size_as_the_archive_does() {
    for entry in files() {
        let bytes = std::fs::read(fixtures().join(entry["path"].as_str().unwrap())).unwrap();
        assert!(
            matches!(zstd::zstd_safe::get_frame_content_size(&bytes), Ok(None)),
            "{}",
            entry["path"]
        );
    }
}

#[test]
fn read_all_decompresses_a_whole_file() {
    let entry = file("archive/INDICES/NIFTY/2026-09-01.bin.zst");
    let path = fixtures().join("archive/INDICES/NIFTY/2026-09-01.bin.zst");
    let raw = open(&path).unwrap().read_all().unwrap();
    assert_eq!(raw.len() as u64, entry["raw_bytes"].as_u64().unwrap());
}

#[test]
fn a_zstd_stream_cut_short_fails_with_an_error() {
    let path = fixtures().join("broken/zstd_truncated/INDICES/NIFTY/2026-09-02.bin.zst");
    let mut source = open(&path).unwrap();
    let mut raw = Vec::new();
    let error = source.reader.read_to_end(&mut raw).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(open(&path).unwrap().read_all().is_err());
}

#[test]
fn a_missing_file_fails_to_open() {
    assert!(open(&fixtures().join("archive/INDICES/NIFTY/2026-08-28.bin.zst")).is_err());
}
