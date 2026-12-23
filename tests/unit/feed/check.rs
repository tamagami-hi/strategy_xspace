use super::*;
use std::path::Path;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn every_flag_is_named_and_only_the_store_may_be_left_out() {
    let whole = parse(&words("--archive /a --admin /m --requests /q --cache /c")).unwrap();
    assert_eq!(whole.cache, Some(PathBuf::from("/c")));
    let bare = parse(&words("--archive /a --admin /m --requests /q")).unwrap();
    assert_eq!(bare.cache, None);
    assert_eq!(bare.candles, None);
    let candles = parse(&words("--archive /a --admin /m --requests /q --candles /k")).unwrap();
    assert_eq!(candles.candles, Some(PathBuf::from("/k")));
    assert_eq!(candles.cache, None);
    assert_eq!(
        parse(&words("--archive /a --admin /m")).unwrap_err(),
        "check needs --requests"
    );
    assert_eq!(
        parse(&words("--other /a")).unwrap_err(),
        "unknown flag: --other"
    );
    assert_eq!(
        parse(&words("--archive /a --registry x --admin /m --requests /q")).unwrap_err(),
        "unknown flag: --registry"
    );
    assert_eq!(
        parse(&words("--archive")).unwrap_err(),
        "--archive needs a value"
    );
    assert_eq!(
        parse(&words("--archive /a --archive /b")).unwrap_err(),
        "--archive is given twice"
    );
}

#[tokio::test]
async fn each_request_is_answered_through_the_router_with_its_status_and_source() {
    let folder = tempfile::tempdir().unwrap();
    let admin = folder.path().join("admin.json");
    fs::write(
        &admin,
        r#"{"market_sessions":[{"id":1,"exchange":"NSE","segment":"fo","open":"09:15:00","close":"15:30:00","expiring_index_close":null,"effective_from":"2026-01-01"}]}"#,
    )
    .unwrap();
    let requests = folder.path().join("requests.txt");
    fs::write(
        &requests,
        "/api/feed/v1/days?source=index:NIFTY&from=2026-10-29&to=2026-10-29\n\n\
         /api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30&source=derived\n\
         /api/feed/v1/underlyings\n\
         /api/feed/v1/days?source=nothing&from=2026-10-29&to=2026-10-29\n\
         /api/feed/v1/indices\n",
    )
    .unwrap();
    let args = CheckArgs {
        archive: fixtures().join("archive"),
        admin,
        requests,
        cache: None,
        candles: Some(fixtures().join("candles/OHLC")),
    };
    let mut out = Vec::new();
    run_check(&args, &mut out).await.unwrap();
    let report: Value = serde_json::from_slice(&out).unwrap();
    let rows = report.as_array().unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["status"], 200);
    assert_eq!(rows[0]["source"], "archive");
    assert_eq!(rows[1]["status"], 200);
    assert_eq!(rows[1]["source"], "derived");
    assert_eq!(rows[2]["status"], 200);
    assert_eq!(rows[3]["status"], 400);
    assert_eq!(rows[3]["error"], "bad_request");
    assert_eq!(rows[4]["status"], 200);
    assert_eq!(rows[4]["source"], "candles");
    assert!(rows[0]["millis"].as_f64().unwrap() >= 0.0);
}
