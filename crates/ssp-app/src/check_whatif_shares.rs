use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{begin, head, unwritten};
use crate::check_whatif_exam::past_sha256;
use crate::cli_whatif_drawn::SharesArgs;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::mover::Mover;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::share_days::{Names, share_days};
use ssp_core::whatif::shares::{MoverMinute, WeightLists};
use std::path::Path;
use time::Date;
use time::macros::format_description;

pub(crate) const TOLD: &str = "shares.json";
pub(crate) const WEIGHTS_FILE: &str = "weights.csv";
const MEMBERS_FILE: &str = "members.csv";
const PERCENT: f64 = 100.0;

#[derive(Deserialize)]
struct Listed {
    date: String,
    symbol: String,
    weight_percent: f64,
}

#[derive(Deserialize)]
struct Member {
    symbol: String,
    server_symbol: String,
}

#[derive(Deserialize)]
struct Told {
    movers: Vec<String>,
}

fn rows<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, String> {
    let refused = |error: csv::Error| format!("{}: {error}", path.display());
    let mut reader = csv::Reader::from_path(path).map_err(refused)?;
    let rows = reader.deserialize().map(|row| row.map_err(refused));
    rows.collect()
}

pub(crate) fn lists(path: &Path) -> Result<WeightLists, String> {
    let form = format_description!("[year]-[month]-[day]");
    let of = |row: Listed| {
        let date = Date::parse(&row.date, form);
        let date = date.map_err(|error| format!("{}: {}: {error}", path.display(), row.date))?;
        Ok((date, row.symbol, row.weight_percent / PERCENT))
    };
    let rows: Vec<(Date, String, f64)> = rows::<Listed>(path)?
        .into_iter()
        .map(of)
        .collect::<Result<_, String>>()?;
    Ok(WeightLists::of(rows))
}

fn names(lists: &WeightLists, members: Vec<Member>) -> Names {
    let held: Names = members
        .into_iter()
        .filter(|member| !member.server_symbol.is_empty())
        .map(|member| (member.symbol, member.server_symbol))
        .collect();
    let asked = lists.asked().into_iter();
    let named = asked.map(|name| (name.clone(), held.get(&name).cloned().unwrap_or(name)));
    named.collect()
}

pub(crate) fn given_in(folder: &Path) -> Result<(WeightLists, Names), String> {
    let lists = lists(&folder.join(WEIGHTS_FILE))?;
    let names = names(&lists, rows(&folder.join(MEMBERS_FILE))?);
    Ok((lists, names))
}

pub(crate) fn shares(args: &SharesArgs) -> Result<(u8, Value), String> {
    let (folders, index) = (&args.folders, Index::Nifty);
    let admin = read_admin_rows(&folders.admin)?;
    let lists = lists(&args.weights)?;
    let names = names(&lists, rows(&args.members)?);
    let folder = begin(folders, None)?;
    let tables = Tables {
        sessions: &admin.sessions,
        rates: &admin.rates,
        holidays: &admin.holidays,
        admin_sha256: &admin.sha256,
    };
    let place = (folders.candles.as_path(), index);
    let found = share_days(place, tables, (&lists, &names), folders.threads);
    let found = found.map_err(|error| error.to_string())?;
    let mut each = Map::new();
    for (mover, rows) in &found.movers {
        let file = folder.path().join(format!("{mover}.parquet"));
        write_table(&file, rows).map_err(unwritten)?;
        let days = rows.chunk_by(|a, b| a.date == b.date);
        let count = |is: fn(&&[MoverMinute]) -> bool| days.clone().filter(is).count();
        let told = json!({
            "sha256": past_sha256(&file)?,
            "days_with_a_weight": count(|day| day[0].weight.is_some()),
            "days_with_every_price": count(|day| day.iter().all(|row| row.level.is_some())),
            "days_without_a_price": count(|day| day.iter().all(|row| row.level.is_none())),
        });
        each.insert(mover.clone(), told);
    }
    let day = |date: Option<&Date>| date.map(Date::to_string);
    let listed: Vec<String> = lists.dates().map(|date| date.to_string()).collect();
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("admin_sha256".to_string(), json!(admin.sha256));
    report.insert(
        "weights_sha256".to_string(),
        json!(past_sha256(&args.weights)?),
    );
    report.insert(
        "members_sha256".to_string(),
        json!(past_sha256(&args.members)?),
    );
    report.insert("lists".to_string(), json!(listed));
    report.insert("days".to_string(), json!(found.days.len()));
    report.insert("first_day".to_string(), json!(day(found.days.first())));
    report.insert("last_day".to_string(), json!(day(found.days.last())));
    report.insert("left_out".to_string(), json!(reasons(&found.left_out)));
    report.insert(
        "movers".to_string(),
        json!(found.movers.keys().collect::<Vec<_>>()),
    );
    report.insert("each".to_string(), Value::Object(each));
    write_json(&folder.path().join(TOLD), &report).map_err(unwritten)?;
    let done = folder.finish().map_err(unwritten)?;
    report.insert("out".to_string(), json!(done.display().to_string()));
    Ok((COMPLETE, Value::Object(report)))
}

pub(crate) fn read_movers(
    folder: &Path,
    table: &PastTable,
) -> Result<(Vec<Mover>, String), String> {
    let told = folder.join(TOLD);
    let refused = |error: String| format!("{}: {error}", told.display());
    let bytes = std::fs::read(&told).map_err(|error| refused(error.to_string()))?;
    let held: Told = serde_json::from_slice(&bytes).map_err(|error| refused(error.to_string()))?;
    let mover = |name: &String| {
        let file = folder.join(format!("{name}.parquet"));
        let rows = read_table::<MoverMinute>(&file);
        let rows = rows.map_err(|error| format!("{}: {error}", file.display()))?;
        Ok(Mover::of(name, &rows, table))
    };
    let movers = held.movers.iter().map(mover);
    let movers = movers.collect::<Result<Vec<Mover>, String>>()?;
    Ok((movers, past_sha256(&told)?))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_shares.rs"]
pub(crate) mod tests;
