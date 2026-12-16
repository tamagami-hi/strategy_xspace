use serde::Serialize;
use serde_json::{Map, Value, json};
use ssp_core::scan::SourceDay;
use ssp_core::scan::archive::ArchiveSource;
use ssp_core::scan::candles::{CandleDecisions, CandleListing};
use ssp_core::scan::{ScanRecord, ScanState};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SourceFields {
    pub accepted: u64,
    pub refused: u64,
    pub left_out: u64,
    pub frames: u64,
    pub refused_frames: u64,
    pub duplicates: u64,
    pub axis_untrusted: u64,
    pub schema_version: Option<u32>,
}

impl SourceFields {
    fn note(&mut self, record: &ScanRecord) {
        match record.state {
            ScanState::Accepted => self.accepted += 1,
            ScanState::Refused => self.refused += 1,
            ScanState::LeftOut => self.left_out += 1,
        }
        self.frames += record.frames.unwrap_or(0);
        self.refused_frames += record.refused_frames.unwrap_or(0);
        self.duplicates += record.duplicates.unwrap_or(0);
        self.axis_untrusted += u64::from(record.axis_untrusted == Some(true));
        self.schema_version = match (self.schema_version, record.schema_version) {
            (Some(held), Some(read)) => Some(held.min(read)),
            (held, read) => held.or(read),
        };
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArchiveTally {
    pub new_dates: BTreeSet<Date>,
    pub scanned: u64,
    pub accepted: u64,
    pub already: u64,
    pub refused: Vec<Value>,
    pub left_out: Vec<Value>,
    pub chains: Vec<SourceDay>,
    pub sources: BTreeMap<String, SourceFields>,
}

impl ArchiveTally {
    pub fn note(&mut self, source: &ArchiveSource, record: &ScanRecord) {
        self.scanned += 1;
        let fields = self.sources.entry(record.source.clone()).or_default();
        fields.note(record);
        let listed = json!({
            "source": record.source,
            "date": record.date.to_string(),
            "reason": record.reason,
        });
        match record.state {
            ScanState::Accepted => {
                self.accepted += 1;
                self.new_dates.insert(record.date);
                if let ArchiveSource::Chain(files) = source {
                    self.chains.push(SourceDay {
                        underlying: files.underlying,
                        date: files.date,
                    });
                }
            }
            ScanState::Refused => self.refused.push(listed),
            ScanState::LeftOut => self.left_out.push(listed),
        }
    }

    pub fn summary(&self, indices_found: bool, market: Value, candles: Value) -> Value {
        json!({
            "new_dates": self.new_dates.iter().map(Date::to_string).collect::<Vec<_>>(),
            "indices_found": indices_found,
            "scanned": self.scanned,
            "accepted": self.accepted,
            "already": self.already,
            "refused": self.refused,
            "left_out": self.left_out,
            "market": market,
            "candles": candles,
        })
    }
}

pub fn candle_summary(
    root: &Path,
    listing: CandleListing,
    decisions: CandleDecisions,
    refused: Vec<Value>,
) -> Value {
    let skipped: BTreeMap<&str, u64> = listing
        .skipped
        .iter()
        .map(|(skip, count)| (skip.name(), *count))
        .collect();
    let unreadable: Vec<String> = listing
        .unreadable
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let mut summary = json!({
        "root": root.display().to_string(),
        "root_found": root.is_dir(),
        "dates": listing.by_date.len(),
        "listed": listing.listed(),
        "skipped": skipped,
        "unreadable": unreadable,
    });
    drop(listing);
    let left_out: Vec<Value> = decisions
        .left_out
        .into_iter()
        .map(|(source, left)| {
            let mut line = Map::new();
            line.insert("source".into(), Value::String(source));
            line.insert("reason".into(), Value::String(left.reason));
            line.insert("days".into(), Value::from(left.days));
            line.insert("first_date".into(), Value::String(left.first.to_string()));
            line.insert("last_date".into(), Value::String(left.last.to_string()));
            Value::Object(line)
        })
        .collect();
    summary["refused"] = Value::Array(refused);
    summary["left_out"] = Value::Array(left_out);
    summary
}

pub fn refused_candle(source: &str, date: Date, reason: &str) -> Value {
    json!({ "source": source, "date": date.to_string(), "reason": reason })
}
