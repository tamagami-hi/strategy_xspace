use crate::app::{Auth, TestApp};
use crate::archive::{PRICED_DAY, archive_copy, write_priced_day};
use crate::market_days::{
    OCTOBER_29, SESSION_MINUTES, expected, market, market_scans, row, settled, start,
};
use crate::special_sessions::{SPECIAL, entered};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::layout::Underlying;
use ssp_core::market_table::minutes::{minutes_file, read_minutes};
use std::path::Path;
use tempfile::TempDir;
use time::Date;

const SESSIONS: &str = "/api/v1/admin/sessions";
const UNTIL_NOON: u64 = 165;
const UNTIL_THREE: u64 = 345;

fn minutes_on(data: &Path, date: Date) -> u64 {
    let file = minutes_file(data, Underlying::from_name("NIFTY").unwrap());
    let rows = read_minutes(&file).unwrap();
    rows.iter().filter(|row| row.date == date).count() as u64
}

fn written(minute_rows: u64, rows: u64) -> Value {
    let merges = u64::from(rows > 0);
    json!({"rows": rows, "minute_rows": minute_rows, "refused": [], "merges": merges})
}

async fn scanned_app() -> (TempDir, TestApp, Auth) {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let app = start(archive.path()).await;
    let admin = app.admin().await;
    settled(&app, 1).await;
    assert_eq!(minutes_on(app.data_path(), PRICED_DAY), SESSION_MINUTES);
    (archive, app, admin)
}

async fn row_as_written(app: &TestApp, archive: &Path) {
    let want = expected(app, archive).await;
    let data = app.data_path();
    assert_eq!(
        row(data, "NIFTY", PRICED_DAY),
        row(want.path(), "NIFTY", PRICED_DAY)
    );
}

#[tokio::test]
async fn a_special_session_entered_or_removed_writes_its_scanned_day_again() {
    let (archive, app, admin) = scanned_app().await;
    let data = app.data_path();
    let noon = json!({
        "date": "2026-10-28", "exchange": "NSE", "segment": "fo", "open": "09:15",
        "close": "12:00", "label": "Muhurat", "source": "NSE circular"
    });
    let added = entered(&app, &admin, noon).await;
    assert_eq!(added.status, 201, "{}", added.text);
    let checks = settled(&app, 2).await;
    let the_day = json!({"market_days": {"from": "2026-10-28", "to": "2026-10-28"}});
    assert_eq!(checks[1].0, the_day);
    assert_eq!(market(&checks[1]), &written(UNTIL_NOON, 1));
    assert_eq!(minutes_on(data, PRICED_DAY), UNTIL_NOON);
    assert_eq!(minutes_on(data, OCTOBER_29), SESSION_MINUTES);
    row_as_written(&app, archive.path()).await;
    let one = format!("{SPECIAL}/{}", added.body["id"]);
    let removed = app.call(Method::DELETE, &one, &admin, None).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    let checks = settled(&app, 3).await;
    assert_eq!(checks[2].0, the_day);
    assert_eq!(market(&checks[2]), &written(SESSION_MINUTES, 1));
    assert_eq!(minutes_on(data, PRICED_DAY), SESSION_MINUTES);
    row_as_written(&app, archive.path()).await;
    app.stop().await;
}

#[tokio::test]
async fn a_session_row_entered_or_moved_writes_the_days_it_governs_again() {
    let (archive, app, admin) = scanned_app().await;
    let data = app.data_path();
    let entry = json!({"exchange": "NSE", "segment": "fo", "open": "09:15", "close": "15:00",
                       "effective_from": "2026-10-28"});
    let added = app
        .call(Method::POST, SESSIONS, &admin, Some(entry.clone()))
        .await;
    assert_eq!(added.status, 201, "{}", added.text);
    let checks = settled(&app, 2).await;
    let onward = json!({"market_days": {"from": "2026-10-28", "to": null}});
    assert_eq!(checks[1].0, onward);
    assert_eq!(market(&checks[1]), &written(2 * UNTIL_THREE, 2));
    assert_eq!(minutes_on(data, PRICED_DAY), UNTIL_THREE);
    assert_eq!(minutes_on(data, OCTOBER_29), UNTIL_THREE);
    row_as_written(&app, archive.path()).await;
    let path = format!("{SESSIONS}/{}", added.body["id"]);
    let mut noted = entry.clone();
    noted["note"] = json!("the circular read again");
    let changed = app.call(Method::PATCH, &path, &admin, Some(noted)).await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    assert_eq!(market_scans(&app).await.len(), 2);
    let mut later = entry;
    later["effective_from"] = json!("2026-10-29");
    let moved = app.call(Method::PATCH, &path, &admin, Some(later)).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    let checks = settled(&app, 3).await;
    assert_eq!(checks[2].0, onward);
    assert_eq!(minutes_on(data, PRICED_DAY), SESSION_MINUTES);
    assert_eq!(minutes_on(data, OCTOBER_29), UNTIL_THREE);
    row_as_written(&app, archive.path()).await;
    app.stop().await;
}
