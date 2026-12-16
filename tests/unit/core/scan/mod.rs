use super::{Holding, ScanKind, ScanRecord, ScanState};
use crate::instrument::InstrumentKey;
use crate::scan::ScanIndex;
use serde_json::json;
use time::macros::date;

#[test]
fn a_holding_is_written_with_its_key_and_token_as_text() {
    let holding = Holding {
        key: InstrumentKey::parse("SFUT:NFO:M&M:2026-11-24").unwrap(),
        kite_token: Some(12_345_678),
        lot: Some(700),
    };
    let written = serde_json::to_value(holding).unwrap();
    assert_eq!(
        written,
        json!({"key": "SFUT:NFO:M&M:2026-11-24", "lot": 700, "kite_token": "12345678"})
    );
    assert_eq!(serde_json::from_value::<Holding>(written).unwrap(), holding);
    let unknown = json!({"key": "IDX:NSE:NIFTY", "lot": null, "kite_token": null});
    let read: Holding = serde_json::from_value(unknown).unwrap();
    assert_eq!((read.kite_token, read.lot), (None, None));
    let numeric = json!({"key": "12", "lot": null, "kite_token": null});
    assert!(serde_json::from_value::<Holding>(numeric).is_err());
}

#[test]
fn the_index_answers_for_archive_records_only() {
    let day = date!(2026 - 10 - 29);
    let mut index = ScanIndex::default();
    assert!(index.is_unread());
    let left = ScanRecord::not_accepted(
        day,
        "INDICES/NIFTYNXT50".to_string(),
        ScanKind::ArchiveChain,
        ScanState::LeftOut,
        "unclassified".to_string(),
    );
    index.insert(&left);
    assert!(index.is_unread());
    let accepted = ScanRecord {
        reason: None,
        state: ScanState::Accepted,
        source: "INDICES/NIFTY".to_string(),
        ..left.clone()
    };
    index.insert(&accepted);
    let candle = ScanRecord {
        kind: ScanKind::Candle,
        source: "OHLC/1MIN/EQUITY/NSE".to_string(),
        ..accepted.clone()
    };
    index.insert(&candle);
    assert!(!index.is_unread());
    assert!(index.accepted(day, "INDICES/NIFTY"));
    assert!(!index.accepted(day, "INDICES/NIFTYNXT50"));
    assert_eq!(
        index.state(day, "INDICES/NIFTYNXT50"),
        Some((ScanKind::ArchiveChain, ScanState::LeftOut))
    );
    assert_eq!(index.state(day, "OHLC/1MIN/EQUITY/NSE"), None);
    let on: Vec<&str> = index.accepted_sources_on(day).collect();
    assert_eq!(on, ["INDICES/NIFTY"]);
    assert_eq!(index.accepted_sources_on(date!(2026 - 10 - 28)).count(), 0);
}
