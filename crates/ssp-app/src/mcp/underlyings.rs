use crate::mcp::cut::{columns, list, only, step};
use crate::mcp::tools::{
    Answer, Ask, Query, Tool, ToolError, arguments, asked, checked_date, limited_or, plain, put,
    schema,
};
use crate::mcp::words::{SOURCES, UNDERLYING_KINDS, one_of};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const MOST_NAMES: usize = 10;
const MOST_ROWS: u32 = 500;
const ROWS: u32 = 200;
const ALL: &str = "all";
const SUMMARY: [&str; 6] = [
    "name",
    "kind",
    "exchange",
    "backtestable",
    "sources",
    "minute_instruments",
];
const LEFT_OUT: &str = "each underlying's instruments, days and the reasons it cannot be \
                        backtested: name it in names";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnderlyingsArguments {
    #[schemars(
        length(min = 1, max = MOST_NAMES),
        description = "1 to 10 names to read whole, such as NIFTY; not with kind, source, limit \
                       or offset."
    )]
    pub names: Option<Vec<String>>,
    #[schemars(description = "Only this kind.", extend("enum" = UNDERLYING_KINDS))]
    pub kind: Option<String>,
    #[schemars(
        description = "Only those with data of this kind: the per-second archive or the minute \
                       candles.",
        extend("enum" = SOURCES)
    )]
    pub source: Option<String>,
    #[schemars(description = "Only data from this day, YYYY-MM-DD, IST.")]
    pub from: Option<String>,
    #[schemars(description = "Only data to this day, YYYY-MM-DD, IST.")]
    pub to: Option<String>,
    #[schemars(
        description = "true to count the per-second days whose strikes are untrusted; false when \
                       left out."
    )]
    pub include_untrusted_days: Option<bool>,
    #[schemars(
        range(min = 1, max = MOST_ROWS),
        description = "Rows to give, 1 to 500; 200 when left out."
    )]
    pub limit: Option<u32>,
    #[schemars(
        range(min = 0),
        description = "Rows to skip: next_offset of the page before."
    )]
    pub offset: Option<u32>,
}

impl UnderlyingsArguments {
    fn paged(&self) -> bool {
        self.kind.is_some()
            || self.source.is_some()
            || self.limit.is_some()
            || self.offset.is_some()
    }
}

fn underlyings_ask(value: Value) -> Result<Ask, ToolError> {
    let given: UnderlyingsArguments = arguments(value)?;
    if let Some(names) = &given.names {
        if !(1..=MOST_NAMES).contains(&names.len()) {
            let message = format!("names takes 1 to {MOST_NAMES} names");
            return Err(ToolError::BadArguments(message));
        }
        if given.paged() {
            let message = "names are read whole: leave out kind, source, limit and offset";
            return Err(ToolError::BadArguments(message.to_string()));
        }
    }
    one_of("kind", given.kind.as_deref(), &UNDERLYING_KINDS)?;
    one_of("source", given.source.as_deref(), &SOURCES)?;
    limited_or(given.limit, ROWS, MOST_ROWS)?;
    let mut query: Query = Vec::new();
    for (name, day) in [("from", given.from), ("to", given.to)] {
        if let Some(day) = day {
            query.push((name, checked_date(name, &day)?.to_string()));
        }
    }
    let untrusted = given.include_untrusted_days.map(|given| given.to_string());
    put(&mut query, "include_untrusted_days", untrusted);
    Ok(asked("/api/v1/market/underlyings".to_string(), query))
}

fn holds_source(entry: &Value, source: &str) -> bool {
    list(entry, "sources").iter().any(|each| each == source)
}

fn counts(all: &[Value]) -> Value {
    let counted = UNDERLYING_KINDS.into_iter().map(|kind| {
        let of_kind: Vec<&Value> = all.iter().filter(|entry| entry["kind"] == kind).collect();
        let mut held = Map::from_iter([(ALL.to_string(), json!(of_kind.len()))]);
        for source in SOURCES {
            let with = of_kind.iter().filter(|entry| holds_source(entry, source));
            held.insert(source.to_string(), json!(with.count()));
        }
        (kind.to_string(), Value::Object(held))
    });
    Value::Object(counted.collect())
}

fn named(mut body: Value, all: &[Value], names: &[String]) -> Value {
    let found: Vec<&Value> = all
        .iter()
        .filter(|entry| names.iter().any(|name| entry["name"] == **name))
        .collect();
    let missing: Vec<&String> = names
        .iter()
        .filter(|name| !found.iter().any(|entry| entry["name"] == ***name))
        .collect();
    let (found, missing) = (json!(found), json!(missing));
    body["underlyings"] = found;
    body["not_found"] = missing;
    body
}

fn underlyings_cut(answer: Answer, given: &Value) -> Result<Value, ToolError> {
    let mut body = plain(answer, given)?;
    let given: UnderlyingsArguments = arguments(given.clone())?;
    let all = list(&body, "underlyings").to_vec();
    if let Some(names) = &given.names {
        return Ok(named(body, &all, names));
    }
    let kind = given.kind.as_deref();
    let source = given.source.as_deref();
    let rows: Vec<Value> = all
        .iter()
        .filter(|entry| kind.is_none_or(|kind| entry["kind"] == kind))
        .filter(|entry| source.is_none_or(|source| holds_source(entry, source)))
        .map(|entry| only(entry, &SUMMARY))
        .collect();
    let page = step(
        &rows,
        given.offset,
        limited_or(given.limit, ROWS, MOST_ROWS)?,
    );
    body["counts"] = counts(&all);
    body["underlyings"] = columns(&page.kept);
    body["total"] = json!(page.total);
    body["next_offset"] = json!(page.next_offset);
    body["left_out"] = json!(LEFT_OUT);
    Ok(body)
}

pub const LIST_UNDERLYINGS: Tool = Tool {
    name: "list_underlyings",
    title: "What can be backtested",
    description: "The underlyings the saved data holds and whether each can be backtested. \
                  counts gives how many of each kind hold per-second and minute data; \
                  underlyings one short row each, by kind or source, limit rows from offset, \
                  with total and next_offset. With up to 10 names, those whole instead: their \
                  instruments, days and the reasons one is not backtestable.",
    less: "pass a smaller limit, a kind or a source, or fewer names",
    route: Some(("GET", "/api/v1/market/underlyings")),
    example: r#"{"kind":"index","source":"minutes"}"#,
    input: schema::<UnderlyingsArguments>,
    ask: underlyings_ask,
    cut: underlyings_cut,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/underlyings.rs"]
mod tests;
