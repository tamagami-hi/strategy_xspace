use super::support::*;
use crate::results::fills::FillReason;
use serde_json::json;
use time::macros::time;

#[test]
fn a_held_leg_s_session_bar_is_decided_at_the_next_session_s_first_second() {
    let held = document(
        json!({ "type": "btst", "exit_next_day_at": "09:20:00" }),
        |doc| {
            doc["filters"]["weekdays"] = json!(["fri"]);
            doc["legs"][0]["risk"]["target"] = json!({ "type": "points", "value_paise": 900 });
            doc["legs"][0]["risk"]["check_on"] =
                json!({ "type": "candle_close", "timeframe": "1d" });
        },
    );
    let out = simulate("steady", &held, FIRST, NEXT);
    assert_eq!(
        fills(&out),
        [
            (
                ms(FIRST, time!(09:20:01)),
                ms(FIRST, time!(09:20)),
                10_000,
                FillReason::Entry
            ),
            (
                ms(NEXT, time!(09:16)),
                ms(NEXT, time!(09:15)),
                8_110,
                FillReason::Target
            ),
        ]
    );
}
