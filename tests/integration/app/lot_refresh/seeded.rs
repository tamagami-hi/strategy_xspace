use super::*;
use ssp_app::admin::stock_seed::seed;

async fn stock_option_lots(app: &TestApp) -> Vec<(String, i32, Date)> {
    sqlx::query_as(
        "select underlying, lot_size, first_expiry from lot_sizes \
         where instrument_kind = 'stock_option' order by underlying, first_expiry",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn recorded_stock_options(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from lot_days where instrument_kind = 'stock_option'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

fn reliance_option() -> Vec<(String, i32, Date)> {
    vec![("RELIANCE".to_string(), 500, date!(2026 - 11 - 24))]
}

async fn held_reliance_at(at: OffsetDateTime, url: &str) -> (TestApp, TempDir) {
    let archive = lot_archive();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_LOT_MASTER_URL", Some(url)),
    ];
    (TestApp::start_at(at, &changes).await, archive)
}

async fn until_reliance_option(app: &TestApp) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    while stock_option_lots(app).await != reliance_option() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no stock option lot was planned"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

#[tokio::test]
async fn before_the_seed_step_a_refresh_writes_no_stock_option_lot() {
    let url = served(StatusCode::OK, FILE).await;
    let (app, _archive) = held_reliance_at(FRIDAY_NINE, &url).await;
    let (_, status, _) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    assert_eq!(stock_option_lots(&app).await, []);
    assert_eq!(recorded_stock_options(&app).await, 1);
    app.stop().await;
}

#[tokio::test]
async fn after_the_seed_step_a_refresh_writes_the_stock_option_lot() {
    let url = served(StatusCode::OK, FILE).await;
    let (app, _archive) = held_reliance_at(FRIDAY_NINE - Duration::hours(1), &url).await;
    seed(&app.pool, app.clock.now()).await.unwrap();
    app.clock.advance(Duration::hours(1));
    let (_, status, _) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    assert_eq!(stock_option_lots(&app).await, reliance_option());
    let source = "dhan api-scrip-master-detailed.csv 2026-10-30".to_string();
    let rows = refreshed_rows(&app).await;
    let option = row("RELIANCE", "stock_option", 500, date!(2026 - 11 - 24));
    assert!(rows.contains(&option), "{rows:?}");
    assert_eq!(option.4, source);
    app.stop().await;
}

#[tokio::test]
async fn a_seed_after_the_refresh_plans_the_recorded_stock_option_lot_at_the_next_look() {
    let url = served(StatusCode::OK, FILE).await;
    let (app, _archive) = held_reliance_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    while queue::has_pending(&app.pool, Kind::RegistryCheck)
        .await
        .unwrap()
    {
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    app.clock.advance(Duration::minutes(1));
    tokio::time::sleep(Wait::from_millis(500)).await;
    assert_eq!(stock_option_lots(&app).await, []);
    seed(&app.pool, app.clock.now()).await.unwrap();
    app.clock.advance(Duration::minutes(1));
    until_reliance_option(&app).await;
    app.stop().await;
}
