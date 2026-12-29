use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::events::Entered;
use ssp_core::whatif::lock::sha256_hex;
use ssp_core::whatif::planned::Planned;
use std::path::Path;
use time::Date;
use time::macros::format_description;

#[derive(Deserialize)]
struct Row {
    date: String,
    kind: String,
    underlying: Option<String>,
    description: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Rows {
    Alone(Vec<Row>),
    InATable { market_events: Vec<Row> },
}

#[derive(Debug)]
pub(crate) struct GivenEvents {
    pub planned: Planned,
    pub told: Value,
}

pub(crate) fn read_events(path: &Path, index: Index) -> Result<GivenEvents, String> {
    let refused = |why: String| format!("{} is no file of events: {why}", path.display());
    let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
    let rows = serde_json::from_slice(&bytes).map_err(|error| refused(error.to_string()))?;
    let (Rows::Alone(rows)
    | Rows::InATable {
        market_events: rows,
    }) = rows;
    let form = format_description!("[year]-[month]-[day]");
    let mut entered = Vec::new();
    let is_its = |row: &&Row| {
        let underlying = row.underlying.as_deref();
        underlying.is_none_or(|name| name == index.name())
    };
    for row in rows.iter().filter(is_its) {
        let date = Date::parse(&row.date, form);
        let date = date.map_err(|error| refused(format!("{}: {error}", row.date)))?;
        entered.extend(Entered::of(date, &row.kind, &row.description));
    }
    let with_an_hour = entered.iter().filter(|event| event.minute().is_some());
    let told = json!({
        "sha256": sha256_hex(&bytes),
        "rows": rows.len(),
        "known_kinds": entered.len(),
        "with_an_hour": with_an_hour.count(),
    });
    Ok(GivenEvents {
        planned: Planned::of(&entered),
        told,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_events.rs"]
mod tests;
