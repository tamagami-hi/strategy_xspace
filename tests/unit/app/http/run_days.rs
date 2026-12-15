use super::*;
use serde_json::{Value, json};
use time::macros::date;

#[test]
fn a_session_run_s_view_gets_each_day_s_and_trade_s_session_dte_for_the_worker() {
    let folder = tempfile::tempdir().unwrap();
    let sessions = Sessions {
        days: BTreeMap::from([
            (date!(2025 - 01 - 31), Some(2)),
            (date!(2025 - 02 - 03), None),
        ]),
        trades: BTreeMap::from([(1, Some(2)), (2, None)]),
    };
    write_session_dte(folder.path(), &sessions).unwrap();
    let written: Value =
        serde_json::from_slice(&std::fs::read(folder.path().join(SESSION_DTE_FILE)).unwrap())
            .unwrap();
    assert_eq!(
        written,
        json!({
            "days": { "2025-01-31": 2, "2025-02-03": null },
            "trades": { "1": 2, "2": null },
            "ssp_schema": 1
        })
    );
    assert!(!folder.path().join(".session_dte.json.partial").exists());
}
