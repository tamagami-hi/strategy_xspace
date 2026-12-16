use crate::app::START;
use crate::builder::{examples, start};
use crate::check_run::{DUMP, Files, check_run_with, done_run};
use crate::strategy::example_a;
use serde_json::Value;
use ssp_app::jobs::market_scan;

const RANGE: (&str, &str) = ("2026-10-26", "2026-10-28");

#[tokio::test]
async fn check_run_reports_each_step_s_residual_by_dte_from_the_rows_it_is_given() {
    let app = start(START, &examples()).await;
    done_run(&app).await;
    sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
         select '2026-01-01', 52500000, id, now() from users where role = 'admin' limit 1",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let registry = market_scan::registry_folder(app.data_path());
    let out = files.out();
    let paths = [
        registry.as_path(),
        admin.as_path(),
        strategy.as_path(),
        &out,
    ];
    let (code, report, stderr) = check_run_with(paths, RANGE, None, &["--attribution"]);
    app.stop().await;
    assert_eq!(code, Some(0), "{stderr}");
    let check = &report["attribution"];
    assert_eq!(check["days_opened"], 2, "{report}");
    assert!(check["read_ms"].as_f64().unwrap() > 0.0);
    let steps = check["steps"].as_array().unwrap();
    let seconds: Vec<i64> = steps
        .iter()
        .map(|step| step["step_seconds"].as_i64().unwrap())
        .collect();
    assert_eq!(seconds, [60, 300, 900]);
    for step in steps {
        assert_eq!(step["days_read"], 2, "{step}");
        let by_dte = step["by_dte"].as_array().unwrap();
        let days: i64 = by_dte.iter().map(|row| row["days"].as_i64().unwrap()).sum();
        assert_eq!(days, 2, "{step}");
        assert!(
            by_dte.iter().all(|row| row["residual_share"].is_f64()),
            "{step}"
        );
    }
}

#[tokio::test]
async fn check_run_with_no_rate_row_says_each_day_is_unknown_and_why() {
    let app = start(START, &examples()).await;
    done_run(&app).await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let registry = market_scan::registry_folder(app.data_path());
    let out = files.out();
    let paths = [
        registry.as_path(),
        admin.as_path(),
        strategy.as_path(),
        &out,
    ];
    let (code, report, stderr) = check_run_with(paths, RANGE, None, &["--attribution"]);
    app.stop().await;
    assert_eq!(code, Some(0), "{stderr}");
    let check = &report["attribution"];
    assert_eq!(check["days_opened"], 0, "{report}");
    assert_eq!(check["steps"][0]["unknown"]["no_risk_free_rate"], 2);
}
