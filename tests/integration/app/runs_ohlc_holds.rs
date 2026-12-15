use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of};
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::fills::{FILLS_FILE, Fill, FillReason};
use ssp_core::results::table::read_table;
use time::macros::date;
use uuid::Uuid;

#[tokio::test]
async fn a_btst_ohlc_run_is_accepted_and_exits_on_the_next_candle_day() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let mut spec = put_credit();
    spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    spec["timing"]["exit_time"] = Value::Null;
    spec["timing"]["no_reentry_after"] = Value::Null;
    spec["overall_risk"] = Value::Null;
    spec["filters"]["weekdays"] = json!(["wed"]);
    let strategy = strategy_of(&app, &ann, spec).await;
    let posted = post_run(&app, &ann, ohlc_body(strategy, adverse())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    let seen: Vec<_> = fills.iter().map(|fill| (fill.date, fill.reason)).collect();
    let (wednesday, thursday) = (date!(2026 - 07 - 29), date!(2026 - 07 - 30));
    assert_eq!(
        seen,
        [
            (wednesday, FillReason::Entry),
            (wednesday, FillReason::Entry),
            (thursday, FillReason::TimeExit),
            (thursday, FillReason::TimeExit),
        ]
    );
    app.stop().await;
}
