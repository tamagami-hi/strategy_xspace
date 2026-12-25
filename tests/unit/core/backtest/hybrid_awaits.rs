use super::{HybridBench, days_of, fills_of, hybrid_fields};
use crate::backtest::ohlc_support::{
    LOWEST_STRIKE, OhlcBench, candles, hybrid_seam, leg, nifty_without_lowest_strike, ohlc_fields,
    put_credit,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::results::daily::DataSource;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{Fill, FillReason};
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::path::Path;
use time::Date;
use time::macros::{date, time};

const CANDLE_DAY: Date = date!(2026 - 10 - 16);
const TUESDAY: Date = date!(2026 - 10 - 20);

fn waits(folder: &Path) -> Vec<(i64, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    let waits = events.iter().filter(|e| e.kind == "exit_awaits_price");
    waits.map(|e| (e.ts, e.detail.clone())).collect()
}

fn on_the_candle_day(fills: &[Fill]) -> Vec<Fill> {
    let own = fills.iter().filter(|fill| fill.date == CANDLE_DAY);
    own.cloned().collect()
}

#[test]
fn a_hybrid_run_s_candle_day_waits_for_the_leg_s_price_as_a_candle_run_does() {
    let root = copied(&hybrid_seam());
    nifty_without_lowest_strike(root.path(), CANDLE_DAY, 6..8);
    let mut json = put_credit();
    let strike = json!({ "type": "exact_strike", "strike_paise": LOWEST_STRIKE });
    let call = json!({ "type": "option", "side": "CE" });
    json["legs"] = json!([leg("ce", call, "buy", strike)]);
    json["legs"][0]["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 100 });
    json["legs"][0]["risk"]["trailing"] = json!({
        "x": { "type": "underlying", "value_paise": 150 },
        "y": { "type": "underlying", "value_paise": 100 }
    });
    json["overall_risk"] = Value::Null;
    let document = read_only(&json);
    let bench = HybridBench::over(root.path().to_path_buf());
    let (hybrid, result) = bench.run(&document, hybrid_fields(CANDLE_DAY, TUESDAY));
    result.unwrap();
    let days = days_of(hybrid.path());
    assert_eq!(days[0].data_source, Some(DataSource::Candles));
    assert_eq!(days[1].data_source, Some(DataSource::Archive));
    let on = candles(root.path(), PathOrder::Adverse);
    let (minutes, result) =
        OhlcBench::new().run(&document, ohlc_fields(CANDLE_DAY, CANDLE_DAY), &on);
    result.unwrap();
    let fills = on_the_candle_day(&fills_of(hybrid.path()));
    assert_eq!(fills, fills_of(minutes.path()));
    let at = |clock| (unix_second(CANDLE_DAY, clock) * 1_000) as i64;
    let exit = &fills[1];
    assert_eq!(
        (exit.decision_ts, exit.ts, exit.reason),
        (at(time!(09:21:30)), at(time!(09:23:15)), FillReason::Trail)
    );
    let said = r#"{"reason":"trail","spot_paise":2499950}"#;
    assert_eq!(waits(hybrid.path()), [(exit.decision_ts, said.to_string())]);
    assert_eq!(waits(hybrid.path()), waits(minutes.path()));
}
