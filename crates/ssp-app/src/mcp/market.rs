use crate::mcp::cut::{between, between_keys, columns, list};
use crate::mcp::tools::{
    Answer, Ask, Tool, ToolError, arguments, checked_date, checked_range, limited, plain, schema,
};
use axum::http::Method;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const MOST_DAYS: i64 = 366;
const MOST_NAMES: usize = 10;
const MOST_INSTRUMENTS: u32 = 200;
const MOST_STRIKES: u32 = 15;

fn route(path: &str, query: Vec<(&'static str, String)>) -> Ask {
    Ask::Route {
        method: Method::GET,
        path: path.to_string(),
        query,
        body: None,
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnderlyingsArguments {
    pub names: Option<Vec<String>>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub include_untrusted_days: Option<bool>,
}

fn underlyings_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: UnderlyingsArguments = arguments(value)?;
    if let Some(names) = &asked.names
        && !(1..=MOST_NAMES).contains(&names.len())
    {
        return Err(ToolError::BadArguments(format!(
            "names takes 1 to {MOST_NAMES} names"
        )));
    }
    let mut query = Vec::new();
    if let Some(from) = &asked.from {
        query.push(("from", checked_date("from", from)?.to_string()));
    }
    if let Some(to) = &asked.to {
        query.push(("to", checked_date("to", to)?.to_string()));
    }
    if let Some(untrusted) = asked.include_untrusted_days {
        query.push(("include_untrusted_days", untrusted.to_string()));
    }
    Ok(route("/api/v1/market/underlyings", query))
}

const SUMMARY: [&str; 6] = [
    "name",
    "kind",
    "exchange",
    "backtestable",
    "sources",
    "minute_instruments",
];

fn underlyings_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    let all = list(&body, "underlyings").to_vec();
    let names: Vec<&str> = asked["names"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if names.is_empty() {
        let rows: Vec<Value> = all
            .iter()
            .map(|entry| {
                Value::Object(
                    SUMMARY
                        .iter()
                        .map(|key| (key.to_string(), entry[*key].clone()))
                        .collect(),
                )
            })
            .collect();
        body["underlyings"] = columns(&rows);
        body["left_out"] =
            json!("each underlying's instruments, days and reasons: name it in names");
        return Ok(body);
    }
    let found: Vec<Value> = all
        .iter()
        .filter(|entry| {
            entry["name"]
                .as_str()
                .is_some_and(|name| names.contains(&name))
        })
        .cloned()
        .collect();
    let missing: Vec<&str> = names
        .iter()
        .filter(|name| !found.iter().any(|entry| entry["name"] == **name))
        .copied()
        .collect();
    body["underlyings"] = Value::Array(found);
    body["not_found"] = json!(missing);
    Ok(body)
}

pub const LIST_UNDERLYINGS: Tool = Tool {
    name: "list_underlyings",
    title: "What can be backtested",
    description: "The underlyings the saved data holds and whether each can be backtested. \
                  Without names, one row each; with up to 10 names, those entries whole, with \
                  their instruments, days and the reasons one is not backtestable. Dates are IST.",
    less: "pass names, up to 10, to read those underlyings whole",
    route: Some(("GET", "/api/v1/market/underlyings")),
    example: r#"{"names":["NIFTY"],"from":"2026-10-01","to":"2026-10-31"}"#,
    input: schema::<UnderlyingsArguments>,
    ask: underlyings_ask,
    cut: underlyings_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DaysArguments {
    pub source: String,
    pub from: String,
    pub to: String,
}

fn days_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: DaysArguments = arguments(value)?;
    checked_range(&asked.from, &asked.to, MOST_DAYS)?;
    Ok(route("/api/v1/market/days", vec![("source", asked.source)]))
}

fn days_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    let (from, to) = (
        asked["from"].as_str().unwrap_or(""),
        asked["to"].as_str().unwrap_or(""),
    );
    let (days, count) = between(list(&body, "days"), from, to);
    body["days"] = columns(&days);
    body["days_kept"] = count;
    let (minute_days, count) = between(list(&body, "minute_days"), from, to);
    body["minute_days"] = Value::Array(minute_days);
    body["minute_days_kept"] = count;
    if let Some(expiries) = body
        .get("minute_expiries")
        .and_then(Value::as_object)
        .cloned()
    {
        let (kept, count) = between_keys(&expiries, from, to);
        body["minute_expiries"] = kept;
        body["minute_expiries_kept"] = count;
    }
    Ok(body)
}

pub const LIST_MARKET_DAYS: Tool = Tool {
    name: "list_market_days",
    title: "Days the archive holds",
    description: "The days the per-second archive holds for a source (index:<NAME>, stocks or \
                  index_fno) from one date to another, at most 366 days, and the days only the \
                  minute candles hold. Dates are IST.",
    less: "ask for a shorter range between from and to",
    route: Some(("GET", "/api/v1/market/days")),
    example: r#"{"source":"index:NIFTY","from":"2026-10-01","to":"2026-10-31"}"#,
    input: schema::<DaysArguments>,
    ask: days_ask,
    cut: days_cut,
};

fn candle_days_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: DaysArguments = arguments(value)?;
    checked_range(&asked.from, &asked.to, MOST_DAYS)?;
    Ok(route(
        "/api/v1/market/candle-days",
        vec![("source", asked.source)],
    ))
}

fn candle_days_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    let (from, to) = (
        asked["from"].as_str().unwrap_or(""),
        asked["to"].as_str().unwrap_or(""),
    );
    let (days, count) = between(list(&body, "days"), from, to);
    body["days"] = columns(&days);
    body["days_kept"] = count;
    Ok(body)
}

pub const LIST_CANDLE_DAYS: Tool = Tool {
    name: "list_candle_days",
    title: "Days the minute candles hold",
    description: "The days the FYERS one-minute candle files hold for index:<NAME> or \
                  stock:<SYMBOL>, from one date to another, at most 366 days, with which of \
                  spot, chain, VIX and futures each day has. Dates are IST.",
    less: "ask for a shorter range between from and to",
    route: Some(("GET", "/api/v1/market/candle-days")),
    example: r#"{"source":"index:NIFTY","from":"2026-10-01","to":"2026-10-31"}"#,
    input: schema::<DaysArguments>,
    ask: candle_days_ask,
    cut: candle_days_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstrumentsArguments {
    pub key: Option<String>,
    pub underlying: Option<String>,
    pub date: Option<String>,
    pub expiry: Option<String>,
    pub kind: Option<String>,
    pub q: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

fn instruments_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: InstrumentsArguments = arguments(value)?;
    if let Some(key) = asked.key {
        return Ok(route("/api/v1/market/instruments", vec![("key", key)]));
    }
    let mut query = vec![("limit", limited(asked.limit, MOST_INSTRUMENTS)?.to_string())];
    for (name, given) in [
        ("underlying", asked.underlying),
        ("kind", asked.kind),
        ("q", asked.q),
        ("cursor", asked.cursor),
    ] {
        if let Some(given) = given {
            query.push((name, given));
        }
    }
    for (name, given) in [("date", asked.date), ("expiry", asked.expiry)] {
        if let Some(given) = given {
            query.push((name, checked_date(name, &given)?.to_string()));
        }
    }
    Ok(route("/api/v1/market/instruments", query))
}

fn items_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    if body.get("items").is_some() {
        body["items"] = columns(list(&body, "items"));
    }
    Ok(body)
}

pub const FIND_INSTRUMENTS: Tool = Tool {
    name: "find_instruments",
    title: "Find instruments",
    description: "One instrument by its key, with its attributes; or a page of an underlying's \
                  instruments on a date or an expiry, narrowed by kind (IDX, EQ, FUT, OPT, \
                  SFUT, SOPT) or a search. Strikes are in paise.",
    less: "pass a smaller limit, a kind or q",
    route: Some(("GET", "/api/v1/market/instruments")),
    example: r#"{"underlying":"NIFTY","date":"2026-10-29","kind":"FUT"}"#,
    input: schema::<InstrumentsArguments>,
    ask: instruments_ask,
    cut: items_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChainArguments {
    pub underlying: String,
    pub date: String,
    pub time: String,
    pub strikes_each_side: u32,
}

fn chain_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: ChainArguments = arguments(value)?;
    if !(1..=MOST_STRIKES).contains(&asked.strikes_each_side) {
        return Err(ToolError::BadArguments(format!(
            "strikes_each_side is from 1 to {MOST_STRIKES}"
        )));
    }
    time::Time::parse(
        &asked.time,
        time::macros::format_description!("[hour]:[minute]:[second]"),
    )
    .map_err(|_| ToolError::BadArguments("time is HH:MM:SS, IST".to_string()))?;
    Ok(route(
        "/api/v1/market/chain",
        vec![
            ("underlying", asked.underlying),
            ("date", checked_date("date", &asked.date)?.to_string()),
            ("time", asked.time),
        ],
    ))
}

fn chain_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    let each = asked["strikes_each_side"].as_u64().unwrap_or(1) as usize;
    let Some(spot) = body["spot_paise"].as_i64() else {
        return Err(ToolError::Refused {
            code: "spot_unknown",
            message: "the spot is unknown at that second, so no strike is nearest it: ask for \
                      another time, or list the instruments with find_instruments"
                .to_string(),
        });
    };
    let strikes = list(&body, "strikes").to_vec();
    let above = strikes
        .iter()
        .position(|strike| {
            strike["strike_paise"]
                .as_i64()
                .is_some_and(|paise| paise >= spot)
        })
        .unwrap_or(strikes.len());
    let first = above.saturating_sub(each);
    let last = (above + each).min(strikes.len());
    let kept = strikes[first..last].to_vec();
    body["strikes_left_out"] = json!(strikes.len() - kept.len());
    body["strikes"] = Value::Array(kept);
    Ok(body)
}

pub const GET_CHAIN: Tool = Tool {
    name: "get_chain",
    title: "Option chain at a second",
    description: "An underlying's option chain at one IST second: the spot, VIX, expiry, and \
                  the strikes nearest the spot, that many on each side, each call and put with \
                  prices in paise, OI, volume, IV and delta. Unknown values are null with a cause.",
    less: "ask for fewer strikes_each_side",
    route: Some(("GET", "/api/v1/market/chain")),
    example: r#"{"underlying":"NIFTY","date":"2026-10-29","time":"09:20:00","strikes_each_side":5}"#,
    input: schema::<ChainArguments>,
    ask: chain_ask,
    cut: chain_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BarsArguments {
    pub key: String,
    pub date: String,
    pub timeframe: String,
}

fn bars_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: BarsArguments = arguments(value)?;
    Ok(route(
        "/api/v1/market/bars",
        vec![
            ("key", asked.key),
            ("date", checked_date("date", &asked.date)?.to_string()),
            ("timeframe", asked.timeframe),
        ],
    ))
}

fn bars_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    body["bars"] = columns(list(&body, "bars"));
    Ok(body)
}

pub const GET_BARS: Tool = Tool {
    name: "get_bars",
    title: "One day's bars",
    description: "One instrument's bars for one IST day at a timeframe (1m, 3m, 5m, 15m and \
                  longer), derived from the per-second archive. Prices in paise; ts is Unix ms.",
    less: "ask for a longer timeframe, such as 15m",
    route: Some(("GET", "/api/v1/market/bars")),
    example: r#"{"key":"IDX:NSE:NIFTY","date":"2026-10-29","timeframe":"5m"}"#,
    input: schema::<BarsArguments>,
    ask: bars_ask,
    cut: bars_cut,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/market.rs"]
mod tests;
