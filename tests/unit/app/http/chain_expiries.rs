use super::*;
use ssp_core::candles::calendar::{chain_dates, index_days};
use std::fs;
use std::path::PathBuf;
use time::macros::date;

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026";

fn run_chain(day: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/candles/RUN")
        .join(CHAIN)
        .join(format!("{day}.bin.zst"))
}

#[test]
fn an_expiry_read_once_is_kept_and_a_refused_header_is_read_again() {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join(CHAIN);
    fs::create_dir_all(&year).unwrap();
    for day in ["2026-07-27", "2026-07-28"] {
        fs::copy(run_chain(day), year.join(format!("{day}.bin.zst"))).unwrap();
    }
    fs::write(year.join("2026-07-29.bin.zst"), b"not yet written").unwrap();
    let days = chain_dates(&index_days(root.path(), "NIFTY").unwrap().days);
    let kept = ChainExpiries::default();
    let first = kept.of(root.path(), UnderlyingKind::Index, "NIFTY", &days);
    let read = BTreeMap::from([
        (date!(2026 - 07 - 27), date!(2026 - 07 - 28)),
        (date!(2026 - 07 - 28), date!(2026 - 07 - 28)),
    ]);
    assert_eq!(first, read);
    fs::remove_file(year.join("2026-07-27.bin.zst")).unwrap();
    fs::copy(run_chain("2026-07-29"), year.join("2026-07-29.bin.zst")).unwrap();
    let again = kept.of(root.path(), UnderlyingKind::Index, "NIFTY", &days);
    let mut expected = read;
    expected.insert(date!(2026 - 07 - 29), date!(2026 - 08 - 04));
    assert_eq!(again, expected);
}

#[test]
fn a_rewritten_chain_file_is_read_again() {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join(CHAIN);
    fs::create_dir_all(&year).unwrap();
    let file = year.join("2026-07-27.bin.zst");
    fs::copy(run_chain("2026-07-27"), &file).unwrap();
    let relative = Path::new(CHAIN).join("2026-07-27.bin.zst");
    let place = Place::of_relative(&relative).unwrap();
    let kept = ChainExpiries::default();
    let read = Some(date!(2026 - 07 - 28));
    assert_eq!(kept.expiry(root.path(), &place), read);
    fs::write(&file, b"rewritten by a top-up").unwrap();
    assert_eq!(kept.expiry(root.path(), &place), None);
    fs::copy(run_chain("2026-07-27"), &file).unwrap();
    assert_eq!(kept.expiry(root.path(), &place), read);
}
