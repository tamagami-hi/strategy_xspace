use serde::Serialize;
use serde_json::{Value, json};
use ssp_core::registry::register::SourceDay;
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
    listing: &CandleListing,
    decisions: &CandleDecisions,
    refused: Vec<Value>,
) -> Value {
    let left_out: Vec<Value> = decisions
        .left_out
        .iter()
        .map(|(source, left)| {
            json!({
                "source": source,
                "reason": left.reason,
                "days": left.days,
                "first_date": left.first.to_string(),
                "last_date": left.last.to_string(),
            })
        })
        .collect();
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
    json!({
        "root": root.display().to_string(),
        "root_found": root.is_dir(),
        "dates": listing.by_date.len(),
        "listed": listing.listed(),
        "refused": refused,
        "left_out": left_out,
        "skipped": skipped,
        "unreadable": unreadable,
    })
}

pub fn refused_candle(source: &str, date: Date, reason: &str) -> Value {
    json!({ "source": source, "date": date.to_string(), "reason": reason })
}
