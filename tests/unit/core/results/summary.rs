use super::*;
use crate::results::table::{read_table, write_table};

#[test]
fn a_summary_reads_back_with_its_unknowns_still_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(SUMMARY_FILE);
    let rows = vec![
        TrialSummary {
            run_id: "a".to_string(),
            trial_index: 0,
            is_oos: None,
            window_index: None,
            parameters: r#"{"sl_pct":15}"#.to_string(),
            metrics: "{}".to_string(),
        },
        TrialSummary {
            run_id: "b".to_string(),
            trial_index: 1,
            is_oos: Some(true),
            window_index: Some(2),
            parameters: "{}".to_string(),
            metrics: r#"{"net_pnl":{"value":5}}"#.to_string(),
        },
    ];

    write_table(&path, &rows).unwrap();

    assert_eq!(read_table::<TrialSummary>(&path).unwrap(), rows);
}
