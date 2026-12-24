use crate::mcp::cut::{between, columns, first, first_few_that_fit, list};
use crate::mcp::tools::{Answer, ToolError, listed_by_columns};
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use time::OffsetDateTime;

const DAILY_LEFT_OUT: &str = "of not_run's dates and left_out_cycles, all but the first few in \
                              the range, and all outside it, as each kept says: this tool with \
                              narrower or other dates";
const TRADES_LEFT_OUT: &str = "the left_out_trades but the first few in the dates asked: this \
                               tool with a narrower date_from and date_to";
const DATED: [&str; 2] = ["crosses_after_gaps", "held_decisions"];
const CYCLES: &str = "left_out_cycles";
const MILLIS: i64 = 1_000;

fn is_cut(count: &Value) -> bool {
    count["kept"] != count["of"]
}

fn last_day(cycle: &Value) -> Option<String> {
    let until = OffsetDateTime::from_unix_timestamp(cycle["until_ts"].as_i64()? / MILLIS).ok()?;
    Some(until.to_offset(IST).date().to_string())
}

fn held_within(cycle: &Value, from: &str, to: &str) -> bool {
    let entered = cycle["entered"].as_str().is_some_and(|date| date <= to);
    entered && last_day(cycle).is_none_or(|last| last.as_str() >= from)
}

fn dated(mut body: Value, (from, to): (&str, &str)) -> Value {
    for name in DATED {
        if body[name].is_array() {
            let (kept, count) = between(list(&body, name), from, to);
            body[name] = json!(kept);
            body[format!("{name}_kept")] = count;
        }
    }
    body
}

fn with_first(mut body: Value, (from, to): (&str, &str), few: usize) -> Value {
    let counted = DATED.map(|name| body[format!("{name}_kept").as_str()].clone());
    let mut is_short = counted.iter().any(is_cut);
    if body[CYCLES].is_array() {
        let every = list(&body, CYCLES);
        let held = every.iter().filter(|cycle| held_within(cycle, from, to));
        let held: Vec<Value> = held.cloned().collect();
        let (kept, count) = first(few, &held, every.len());
        is_short |= is_cut(&count);
        body[CYCLES] = json!(kept);
        body[format!("{CYCLES}_kept")] = count;
    }
    let reasons = body.get_mut("not_run").and_then(Value::as_array_mut);
    for each in reasons.into_iter().flatten() {
        let dates = list(each, "dates");
        let (kept, count) = first(few, &between(dates, from, to).0, dates.len());
        is_short |= is_cut(&count);
        each["dates"] = json!(kept);
        each["dates_kept"] = count;
    }
    if is_short {
        body["left_out"] = json!(DAILY_LEFT_OUT);
    }
    body
}

pub fn daily_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let date = |name: &str| asked[name].as_str().unwrap_or_default();
    let range = (date("date_from"), date("date_to"));
    let body = dated(listed_by_columns(answer, "days")?, range);
    Ok(first_few_that_fit(|few| {
        with_first(body.clone(), range, few)
    }))
}

fn entered_within(trade: &Value, asked: &Value) -> bool {
    let date = trade["entry_date"].as_str().unwrap_or_default();
    let after = asked["date_from"].as_str().is_none_or(|from| from <= date);
    after && asked["date_to"].as_str().is_none_or(|to| date <= to)
}

pub fn trades_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = listed_by_columns(answer, "items")?;
    let gone = body
        .as_object_mut()
        .and_then(|body| body.remove("left_out"));
    let gone = gone.as_ref().and_then(Value::as_array);
    let Some(gone) = gone.filter(|gone| !gone.is_empty()) else {
        return Ok(body);
    };
    let within = gone.iter().filter(|trade| entered_within(trade, asked));
    let within: Vec<Value> = within.cloned().collect();
    Ok(first_few_that_fit(|few| {
        let (kept, count) = first(few, &within, gone.len());
        let mut shown = body.clone();
        if is_cut(&count) {
            shown["left_out"] = json!(TRADES_LEFT_OUT);
        }
        shown["left_out_trades"] = columns(&kept);
        shown["left_out_trades_kept"] = count;
        shown
    }))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/left_out.rs"]
mod tests;
