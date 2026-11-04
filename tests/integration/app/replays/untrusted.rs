use super::REPLAYS;
use crate::market_data::signed_in;
use crate::runs::strategy_of;
use reqwest::Method;
use serde_json::json;

const SCHEMA_ONE_DAY: &str = "2026-08-27";

#[tokio::test]
async fn a_strategy_is_refused_a_day_whose_axis_is_untrusted_and_a_bare_replay_may_watch_it() {
    let (app, ann) = signed_in().await;
    let strategy = strategy_of(&app, &ann, "watched", "NIFTY").await;
    let attached = json!({
        "date": SCHEMA_ONE_DAY, "underlying": "NIFTY",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1,
            "fill_model": "next_touch", "capital_paise": null,
        },
    });
    let reply = app.call(Method::POST, REPLAYS, &ann, Some(attached)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "not_backtestable",
        "{}",
        reply.text
    );
    assert_eq!(reply.body["error"]["details"][0]["code"], "untrusted_day");
    let bare = json!({"date": SCHEMA_ONE_DAY, "underlying": "NIFTY"});
    let watched = app.call(Method::POST, REPLAYS, &ann, Some(bare)).await;
    assert_eq!(watched.status, 201, "{}", watched.text);
    app.stop().await;
}
