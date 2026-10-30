use super::*;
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
            security_id: Some(72),
            detail: r#"{"waits_for":"re_cost","level_paise":10140}"#.to_string(),
        },
        Event {
            ts: 1_793_166_138_000,
            date: date!(2026 - 10 - 29),
            kind: "gap".to_string(),
            leg: None,
            security_id: None,
            detail: "{}".to_string(),
        },
    ];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Event>(&path).unwrap(), rows);
}
