use crate::backtest::days::Simulated;
use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::fills::FillReason;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::date;
use time::{Date, Time};

pub const FIRST: Date = date!(2026 - 10 - 23);
pub const NEXT: Date = date!(2026 - 10 - 26);
pub const LAST: Date = date!(2026 - 10 - 27);

pub fn ms(date: Date, at: Time) -> i64 {
    (unix_second(date, at) * 1000) as i64
}

pub fn document(kind: Value, change: impl FnOnce(&mut Value)) -> Document {
    edited(|doc| {
        doc["strategy_type"] = kind;
        doc["parameters"] = json!({});
        doc["timing"]["exit_time"] = Value::Null;
        doc["timing"]["no_reentry_after"] = Value::Null;
        doc["filters"] = json!({
            "dte": null, "weekdays": null, "vix": null, "regimes": null,
            "excluded_dates": null
        });
        let mut leg = doc["legs"][0].clone();
        leg["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000 });
        leg["risk"]["stop_loss"] = Value::Null;
        leg["reentry"] = Value::Null;
        doc["legs"] = json!([leg]);
        doc["overall_risk"] = Value::Null;
        doc["slippage"]["pct_of_premium"] = json!(0);
        change(doc);
    })
}

pub fn btst() -> Document {
    document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |doc| doc["filters"]["weekdays"] = json!(["fri"]),
    )
}

pub fn positional(entry: i16, exit: i16, at: &str) -> Document {
    document(
        json!({ "type": "positional", "entry_dte": entry, "exit_dte": exit, "exit_at": at }),
        |_| {},
    )
}

pub fn simulate(case: &str, doc: &Document, from: Date, to: Date) -> Simulated {
    Bench::holds(case).simulate(doc, fields(from, to), None)
}

pub fn fills(out: &Simulated) -> Vec<(i64, i64, i64, FillReason)> {
    out.fills
        .iter()
        .map(|fill| (fill.ts, fill.decision_ts, fill.fill_price, fill.reason))
        .collect()
}

pub fn gross(out: &Simulated) -> Vec<Option<i64>> {
    out.days.iter().map(|day| day.gross_pnl).collect()
}
