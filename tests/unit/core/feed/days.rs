use super::*;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::day_source::StoreAccess;
use crate::store::layout::Orientation;
use crate::store::transcode::tests::publish;
use std::fs;
use std::sync::Arc;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;

fn feed(store: Option<StoreAccess>) -> Feed {
    let log = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    Feed {
        archive: fixtures().join("archive"),
        store,
        registry: Arc::new(read_log(&log).registry),
    }
}

fn nifty() -> Origin {
    Origin::Chain(Underlying::from_name("NIFTY").unwrap())
}

#[test]
fn a_chains_days_carry_their_expiry_and_trust_and_only_the_range_asked() {
    let days = feed(None)
        .days(nifty(), date!(2026 - 08 - 27), date!(2026 - 09 - 01))
        .unwrap();
    assert_eq!(days.len(), 3);
    assert_eq!(days[0].date, date!(2026 - 08 - 27));
    assert!(days[0].axis_untrusted);
    assert!(days.iter().any(|day| !day.axis_untrusted));
    assert!(days[0].expiry.is_some());
    assert_eq!(days[0].seconds, None);
    assert!(!days[0].in_store);
}

#[test]
fn a_stored_day_says_so_with_its_captured_seconds() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let encoding = Encoding {
        capacity: 1024,
        orientation: Orientation::SecurityMajor,
        codec: Codec::Lz4,
    };
    let archive = fixtures().join("archive");
    publish(cache.path(), &archive, date, encoding, BIG).unwrap();
    let store = StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: true,
    };
    let stored = feed(Some(store));
    let days = stored.days(nifty(), date, date).unwrap();
    assert_eq!(days[0].seconds, Some(3));
    assert!(days[0].in_store);
    assert_eq!(stored.stored_days(), Some(1));
    assert_eq!(feed(None).stored_days(), None);
}

#[test]
fn a_matrix_lists_its_days_and_a_folder_with_none_lists_nothing() {
    let mut matrix = feed(None);
    matrix.archive = fixtures().join("matrix");
    let origin = Origin::Matrix(MatrixKind::Stocks);
    let days = matrix
        .days(origin, date!(2026 - 10 - 01), date!(2026 - 10 - 31))
        .unwrap();
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].expiry, None);
    assert!(
        feed(None)
            .days(nifty(), date!(2020 - 01 - 01), date!(2020 - 01 - 02))
            .unwrap()
            .is_empty()
    );
}
