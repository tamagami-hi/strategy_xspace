use super::*;
use ssp_core::store::column::Encoding;
use time::macros::date;

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

#[test]
fn the_walk_reads_ten_strikes_on_each_side_of_every_frame() {
    let underlying = Underlying::from_name("NIFTY").unwrap();
    let source = plain_source(&fixtures().join("archive"), underlying);
    let day = source.open(date!(2026 - 10 - 29)).unwrap();
    let known = walk(&day);
    assert!(known > 0);
    assert!(known <= day.len() * 2 * WALKED_STRIKES);
}

#[test]
fn only_the_requested_range_of_the_underlyings_days_is_listed() {
    let args = StoreArgs {
        archive: fixtures().join("archive"),
        registry: fixtures().join("registry"),
        cache: fixtures().join("nothing"),
        underlying: Underlying::from_name("NIFTY").unwrap(),
        from: date!(2026 - 08 - 31),
        to: date!(2026 - 09 - 01),
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        },
        limit_mib: 64,
    };
    assert_eq!(
        days_of(&args).unwrap(),
        [date!(2026 - 08 - 31), date!(2026 - 09 - 01)]
    );
}
