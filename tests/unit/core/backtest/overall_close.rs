use super::*;

#[test]
fn an_overall_rule_on_a_candle_close_reads_the_closed_bars_never_the_crossing() {
    let target_on = |check_on: Value| {
        straddle(json!({
            "target": { "type": "mtm", "value_paise": 5_000 },
            "check_on": check_on
        }))
    };
    let closed = target_on(json!({ "type": "candle_close", "timeframe": "1m" }));
    assert_eq!(
        run(&closed)[2..],
        both_bought_back(
            time!(13:05:43),
            time!(12:30),
            10_150,
            9_410,
            FillReason::Target
        )
    );
    let crossed = target_on(json!({ "type": "ltp" }));
    assert_eq!(
        run(&crossed)[2..],
        both_bought_back(
            time!(09:24:13),
            time!(09:24:12),
            9_160,
            10_610,
            FillReason::Target
        )
    );
}
