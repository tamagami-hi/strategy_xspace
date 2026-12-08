use crate::archive::layout::parse_date;
use crate::rates::refusal::{Place, Refusal};
use crate::results::settings::iso_date;
use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

pub const CHANGES: &str = "changes.json";
pub const OBSERVATIONS: &str = "observations.jsonl";
pub const PPB_PER_PERCENT: i64 = 10_000_000;
const PLACES: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    MpcDecision,
    UnknownDate,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub rate_ppb: i64,
    #[serde(with = "iso_date::option")]
    pub effective_from: Option<Date>,
    pub basis: Basis,
    pub previous_ppb: i64,
    #[serde(with = "iso_date")]
    pub last_week_before: Date,
    #[serde(with = "iso_date")]
    pub first_week_at_rate: Date,
    pub evidence: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observation {
    #[serde(with = "iso_date")]
    pub observed_on: Date,
    #[serde(with = "iso_date")]
    pub week_ended: Date,
    pub rate_ppb: i64,
    pub source_url: String,
    #[serde(with = "time::serde::rfc3339")]
    pub fetched_at: OffsetDateTime,
    pub sha256: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RateFiles {
    pub changes: Vec<Change>,
    pub observations: Vec<Observation>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digests {
    pub changes: Option<String>,
    pub observations: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    pub files: RateFiles,
    pub changes_text: String,
    pub observations_text: Option<String>,
    pub digests: Digests,
}

fn sha256_hex(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read_text(dir: &Path, file: &'static str) -> Result<Option<String>, Refusal> {
    match std::fs::read(dir.join(file)) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| Refusal::whole(file, "not UTF-8 text")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Refusal::whole(file, &error.to_string())),
    }
}

pub fn digests(dir: &Path) -> Digests {
    let of = |file: &str| {
        std::fs::read(dir.join(file))
            .ok()
            .map(|bytes| sha256_hex(&bytes))
    };
    Digests {
        changes: of(CHANGES),
        observations: of(OBSERVATIONS),
    }
}

pub fn read(dir: &Path) -> Result<Folder, Refusal> {
    let changes_text = read_text(dir, CHANGES)?
        .ok_or_else(|| Refusal::whole(CHANGES, "no such file in the rates folder"))?;
    let observations_text = read_text(dir, OBSERVATIONS)?;
    let files = parse(&changes_text, observations_text.as_deref())?;
    let digests = Digests {
        changes: Some(sha256_hex(changes_text.as_bytes())),
        observations: observations_text
            .as_deref()
            .map(|text| sha256_hex(text.as_bytes())),
    };
    Ok(Folder {
        files,
        changes_text,
        observations_text,
        digests,
    })
}

pub fn parse(changes: &str, observations: Option<&str>) -> Result<RateFiles, Refusal> {
    Ok(RateFiles {
        changes: parse_changes(changes)?,
        observations: observations.map_or(Ok(Vec::new()), parse_observations)?,
    })
}

struct Fields<'a> {
    object: &'a Map<String, Value>,
    file: &'static str,
    place: Place,
}

impl<'a> Fields<'a> {
    fn of(value: &'a Value, file: &'static str, place: Place) -> Result<Self, Refusal> {
        value
            .as_object()
            .map(|object| Self {
                object,
                file,
                place,
            })
            .ok_or_else(|| Refusal::at(file, place, None, "not a JSON object"))
    }

    fn refused(&self, field: &'static str, problem: &str) -> Refusal {
        Refusal::at(self.file, self.place, Some(field), problem)
    }

    fn value(&self, key: &str, field: &'static str) -> Result<&'a Value, Refusal> {
        self.object
            .get(key)
            .ok_or_else(|| self.refused(field, "missing"))
    }

    fn nested(&self, key: &str, field: &'static str) -> Result<Fields<'a>, Refusal> {
        let value = self.value(key, field)?;
        value
            .as_object()
            .map(|object| Fields {
                object,
                file: self.file,
                place: self.place,
            })
            .ok_or_else(|| self.refused(field, "not a JSON object"))
    }

    fn text(&self, key: &str, field: &'static str) -> Result<&'a str, Refusal> {
        self.value(key, field)?
            .as_str()
            .ok_or_else(|| self.refused(field, "not a string"))
    }

    fn date(&self, key: &str, field: &'static str) -> Result<Date, Refusal> {
        let text = self.text(key, field)?;
        parse_date(text).ok_or_else(|| self.refused(field, &format!("{text:?} is not a date")))
    }

    fn rate(&self, key: &str, field: &'static str) -> Result<i64, Refusal> {
        let value = self.value(key, field)?;
        value
            .as_number()
            .and_then(|number| ppb_of(&number.to_string()))
            .ok_or_else(|| {
                let problem = format!("{value} is not a percentage from 0 to 100, to 7 places");
                self.refused(field, &problem)
            })
    }
}

pub fn ppb_of(text: &str) -> Option<i64> {
    let (whole, places) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || (!places.is_empty() && !digits(places)) || places.len() > PLACES {
        return None;
    }
    let fraction: i64 = format!("{places:0<PLACES$}").parse().ok()?;
    let value = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(PPB_PER_PERCENT)?
        .checked_add(fraction)?;
    (value <= 100 * PPB_PER_PERCENT).then_some(value)
}

fn json_place(error: &serde_json::Error) -> Place {
    Place::Line(error.line().max(1))
}

fn parse_changes(text: &str) -> Result<Vec<Change>, Refusal> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| Refusal::at(CHANGES, json_place(&error), None, &error.to_string()))?;
    let entries = value
        .as_array()
        .ok_or_else(|| Refusal::whole(CHANGES, "not a JSON array"))?;
    let mut dated: BTreeMap<Date, i64> = BTreeMap::new();
    let mut changes = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let fields = Fields::of(entry, CHANGES, Place::Entry(index + 1))?;
        let change = change_of(&fields)?;
        if let Some(date) = change.effective_from
            && let Some(rate) = dated.insert(date, change.rate_ppb)
            && rate != change.rate_ppb
        {
            let problem = format!("{date} is given two rates");
            return Err(fields.refused("effective_from", &problem));
        }
        changes.push(change);
    }
    Ok(changes)
}

fn change_of(fields: &Fields<'_>) -> Result<Change, Refusal> {
    let rate_ppb = fields.rate("rate_pct", "rate_pct")?;
    let basis = match fields.text("basis", "basis")? {
        "mpc_decision" => Basis::MpcDecision,
        "unknown_date" => Basis::UnknownDate,
        other => return Err(fields.refused("basis", &format!("{other:?} is no basis"))),
    };
    let effective_from = match (basis, fields.value("effective_from", "effective_from")?) {
        (Basis::UnknownDate, Value::Null) => None,
        (Basis::UnknownDate, _) => {
            return Err(fields.refused("effective_from", "an unknown_date change has a date"));
        }
        (Basis::MpcDecision, Value::Null) => {
            return Err(fields.refused("effective_from", "an mpc_decision change has no date"));
        }
        (Basis::MpcDecision, _) => Some(fields.date("effective_from", "effective_from")?),
    };
    let evidence = fields.nested("evidence", "evidence")?;
    let previous_ppb = evidence.rate("previous_pct", "evidence.previous_pct")?;
    let before = evidence.nested("last_week_before", "evidence.last_week_before")?;
    let last_week_before = before.date("week_ended", "evidence.last_week_before.week_ended")?;
    let after = evidence.nested("first_week_at_rate", "evidence.first_week_at_rate")?;
    let first_week_at_rate = after.date("week_ended", "evidence.first_week_at_rate.week_ended")?;
    Ok(Change {
        rate_ppb,
        effective_from,
        basis,
        previous_ppb,
        last_week_before,
        first_week_at_rate,
        evidence: Value::Object(evidence.object.clone()),
    })
}

fn parse_observations(text: &str) -> Result<Vec<Observation>, Refusal> {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len();
    let mut observations = Vec::new();
    for (index, line) in lines.into_iter().enumerate() {
        let place = Place::Line(index + 1);
        if index + 1 == last {
            if !line.is_empty() {
                return Err(Refusal::at(OBSERVATIONS, place, None, "torn: no newline"));
            }
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|error| Refusal::at(OBSERVATIONS, place, None, &error.to_string()))?;
        observations.push(observation_of(&Fields::of(&value, OBSERVATIONS, place)?)?);
    }
    Ok(observations)
}

fn observation_of(fields: &Fields<'_>) -> Result<Observation, Refusal> {
    let fetched = fields.text("fetched_at", "fetched_at")?;
    let fetched_at = OffsetDateTime::parse(fetched, &Rfc3339)
        .map_err(|_| fields.refused("fetched_at", &format!("{fetched:?} is not an instant")))?;
    Ok(Observation {
        observed_on: fields.date("observed_on", "observed_on")?,
        week_ended: fields.date("week_ended", "week_ended")?,
        rate_ppb: fields.rate("policy_repo_pct", "policy_repo_pct")?,
        source_url: fields.text("source_url", "source_url")?.to_string(),
        fetched_at,
        sha256: fields.text("sha256", "sha256")?.to_string(),
    })
}
