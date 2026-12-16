use super::*;
use crate::instrument::InstrumentKey;
use crate::results::support::{MM_CALL, key, key_column};
use crate::results::table::{read_table, write_table};
use time::macros::date;

#[test]
fn every_column_of_an_event_round_trips() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(EVENTS_FILE);
    let rows = vec![
        Event {
            ts: 1_793_166_137_000,
            date: date!(2026 - 10 - 29),
            kind: "re_entry_armed".to_string(),
            leg: Some(0),
            key: Some(InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap()),
            detail: r#"{"waits_for":"re_cost","level_paise":10140}"#.to_string(),
        },
        Event {
            ts: 1_793_166_138_000,
            date: date!(2026 - 10 - 29),
            kind: "gap".to_string(),
            leg: None,
            key: None,
            detail: "{}".to_string(),
        },
    ];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Event>(&path).unwrap(), rows);
}

#[test]
fn a_fill_trade_and_event_key_is_written_as_text_and_read_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(EVENTS_FILE);
    let event = |key| Event {
        ts: 1_793_166_137_000,
        date: date!(2026 - 10 - 29),
        kind: "order".to_string(),
        leg: Some(0),
        key,
        detail: "{}".to_string(),
    };
    let rows = vec![event(Some(key(MM_CALL))), event(None)];
    write_table(&path, &rows).unwrap();
    assert_eq!(key_column(&path), [Some(MM_CALL.to_string()), None]);
    assert_eq!(read_table::<Event>(&path).unwrap(), rows);
}
