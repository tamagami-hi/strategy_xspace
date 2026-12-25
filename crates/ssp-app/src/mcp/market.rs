use crate::mcp::cut::{between, between_keys, columns, list};
use crate::mcp::tools::{
    Answer, Ask, Tool, ToolError, arguments, checked_date, checked_range, limited, plain, schema,
};
use crate::mcp::words::{BAR_SOURCES, CURSOR, TIMEFRAMES, instrument_kinds, one_of};
use axum::http::Method;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

const MOST_DAYS: i64 = 366;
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
pub struct DaysArguments {
    #[schemars(description = "index:<NAME>, such as index:NIFTY, stocks or index_fno.")]
    pub source: String,
    #[schemars(description = "The first day, YYYY-MM-DD, IST.")]
    pub from: String,
    #[schemars(description = "The last day, YYYY-MM-DD, IST, at most 366 days after from.")]
    pub to: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CandleDaysArguments {
    #[schemars(description = "index:<NAME> or stock:<SYMBOL>, such as stock:RELIANCE.")]
    pub source: String,
    #[schemars(description = "The first day, YYYY-MM-DD, IST.")]
    pub from: String,
    #[schemars(description = "The last day, YYYY-MM-DD, IST, at most 366 days after from.")]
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
    let asked: CandleDaysArguments = arguments(value)?;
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
                  spot, chain, VIX and futures each day has. runs_from names the first day an \
                  ohlc run of its options, futures or equity is accepted from, by the lot sizes \
                  and charges entered, null for none. Dates are IST.",
    less: "ask for a shorter range between from and to",
    route: Some(("GET", "/api/v1/market/candle-days")),
    example: r#"{"source":"index:NIFTY","from":"2026-10-01","to":"2026-10-31"}"#,
    input: schema::<CandleDaysArguments>,
    ask: candle_days_ask,
    cut: candle_days_cut,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstrumentsArguments {
    #[schemars(
        description = "One instrument's key, such as OPT:NFO:NIFTY:2026-11-03:2420000:CE; the \
                       other arguments are then ignored."
    )]
    pub key: Option<String>,
    #[schemars(description = "The underlying's name, such as NIFTY; needed without key.")]
    pub underlying: Option<String>,
    #[schemars(
        description = "The day held on, YYYY-MM-DD, IST; date or expiry is needed without key."
    )]
    pub date: Option<String>,
    #[schemars(description = "Only this expiry, YYYY-MM-DD.")]
    pub expiry: Option<String>,
    #[schemars(
        description = "Only this kind: index, share, index future or option, stock future or \
                       option.",
        extend("enum" = instrument_kinds())
    )]
    pub kind: Option<String>,
    #[schemars(description = "Words each instrument must match, such as 24200 CE.")]
    pub q: Option<String>,
    #[schemars(
        range(min = 1, max = MOST_INSTRUMENTS),
        description = "Instruments in the page, 1 to 200; 20 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(description = CURSOR)]
    pub cursor: Option<String>,
}

fn instruments_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: InstrumentsArguments = arguments(value)?;
    if let Some(key) = asked.key {
        return Ok(route("/api/v1/market/instruments", vec![("key", key)]));
    }
    one_of("kind", asked.kind.as_deref(), &instrument_kinds())?;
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
    #[schemars(description = "The underlying's name, such as NIFTY.")]
    pub underlying: String,
    #[schemars(description = "The day, YYYY-MM-DD, IST.")]
    pub date: String,
    #[schemars(description = "The second, HH:MM:SS, IST, in the session.")]
    pub time: String,
    #[schemars(
        range(min = 1, max = MOST_STRIKES),
        description = "Strikes to give on each side of the spot, 1 to 15."
    )]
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
    #[schemars(
        description = "The instrument's key, from find_instruments, or spelled: IDX:NSE:NIFTY, \
                       EQ:NSE:RELIANCE, FUT:NFO:NIFTY:<expiry>, \
                       OPT:NFO:NIFTY:<expiry>:<strike in paise>:CE; a stock's are SFUT and \
                       SOPT, SENSEX's exchanges BSE and BFO."
    )]
    pub key: String,
    #[schemars(description = "The day, YYYY-MM-DD, IST.")]
    pub date: String,
    #[schemars(description = "Each bar's length.", extend("enum" = TIMEFRAMES))]
    pub timeframe: String,
    #[schemars(
        description = "derived: from the per-second archive, also when left out. candles: from \
                       the one-minute candle files, which hold many more past days."
    )]
    pub source: Option<String>,
}

fn bars_ask(value: Value) -> Result<Ask, ToolError> {
    let asked: BarsArguments = arguments(value)?;
    one_of("timeframe", Some(&asked.timeframe), &TIMEFRAMES)?;
    one_of("source", asked.source.as_deref(), &BAR_SOURCES)?;
    let mut query = vec![
        ("key", asked.key),
        ("date", checked_date("date", &asked.date)?.to_string()),
        ("timeframe", asked.timeframe),
    ];
    query.extend(asked.source.map(|source| ("source", source)));
    Ok(route("/api/v1/market/bars", query))
}

fn bars_cut(answer: Answer, asked: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, asked)?;
    body["bars"] = columns(list(&body, "bars"));
    Ok(body)
}

pub const GET_BARS: Tool = Tool {
    name: "get_bars",
    title: "One day's bars",
    description: "One instrument's bars for one IST day at a timeframe from 1m to 1d, from the \
                  per-second archive or, with source candles, the one-minute candle files; \
                  list_market_days and list_candle_days name the days each holds. A minute \
                  with no candle has no bar, gapped is the seconds a bar lacks, and reason \
                  says why there is none. later_splits names a share's splits after that day: \
                  its candles are as held, on the new scale or the old, where a run puts them \
                  back as traded. Prices in paise; ts is Unix ms.",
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
