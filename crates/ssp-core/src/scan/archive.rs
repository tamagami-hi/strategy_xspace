use crate::archive::chain::scan::scan_day;
use crate::archive::layout::{
    ChainDayFiles, INDICES, Ignored, MatrixDayFiles, MatrixKind, Underlying, list_chain_days,
    list_matrix_days,
};
use crate::archive::matrix::header::MatrixRow;
use crate::archive::matrix::scan::{MatrixDayScan, scan_matrix_day};
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::instrument::KeyError;
use crate::instrument::of_day::{future_key, spot_key};
use crate::registry::register::source_of;
use crate::scan::{Holding, ScanKind, ScanRecord, ScanState, Scanned};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

pub const UNCLASSIFIED: &str = "unclassified";

#[derive(Debug, Clone)]
pub enum ArchiveSource {
    Chain(ChainDayFiles),
    Matrix(MatrixDayFiles),
}

impl ArchiveSource {
    pub fn date(&self) -> Date {
        match self {
            Self::Chain(files) => files.date,
            Self::Matrix(files) => files.date,
        }
    }

    pub fn source(&self) -> String {
        match self {
            Self::Chain(files) => source_of(files.underlying),
            Self::Matrix(files) => files.kind.folder().to_string(),
        }
    }

    pub fn kind(&self) -> ScanKind {
        match self {
            Self::Chain(_) => ScanKind::ArchiveChain,
            Self::Matrix(_) => ScanKind::ArchiveMatrix,
        }
    }

    pub fn scan(&self) -> ScanRecord {
        match self {
            Self::Chain(files) => scan_chain(files),
            Self::Matrix(files) => scan_matrix(files),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArchiveListing {
    pub indices_found: bool,
    pub by_date: BTreeMap<Date, Vec<ArchiveSource>>,
    pub ignored: Vec<Ignored>,
}

pub fn list_archive(archive: &Path) -> Result<ArchiveListing, String> {
    let mut listing = ArchiveListing::default();
    if !archive.join(INDICES).is_dir() {
        return Ok(listing);
    }
    listing.indices_found = true;
    let listed = |folder: &str, error: std::io::Error| {
        format!("could not list {}: {error}", archive.join(folder).display())
    };
    let chains = list_chain_days(archive, None).map_err(|error| listed(INDICES, error))?;
    let mut days = chains.days;
    days.sort_by_key(|day| (day.date, day.underlying));
    for files in days {
        let on = listing.by_date.entry(files.date).or_default();
        on.push(ArchiveSource::Chain(files));
    }
    listing.ignored = chains.ignored;
    for kind in MatrixKind::ALL {
        if !archive.join(kind.folder()).is_dir() {
            continue;
        }
        let matrices =
            list_matrix_days(archive, kind).map_err(|error| listed(kind.folder(), error))?;
        for files in matrices.days {
            let on = listing.by_date.entry(files.date).or_default();
            on.push(ArchiveSource::Matrix(files));
        }
        listing.ignored.extend(matrices.ignored);
    }
    listing.ignored.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(listing)
}

pub fn scan_where(listing: &ArchiveListing, keep: impl Fn(&ArchiveSource) -> bool) -> Scanned {
    let mut scanned = Scanned::default();
    for source in listing
        .by_date
        .values()
        .flatten()
        .filter(|source| keep(source))
    {
        scanned.insert(&source.scan());
    }
    scanned
}

pub fn scan_chain(files: &ChainDayFiles) -> ScanRecord {
    let (date, source) = (files.date, source_of(files.underlying));
    let kind = ScanKind::ArchiveChain;
    if exchange_of(UnderlyingKind::Index, files.underlying.name()).is_none() {
        let reason = UNCLASSIFIED.to_string();
        return ScanRecord::not_accepted(date, source, kind, ScanState::LeftOut, reason);
    }
    let scan = scan_day(files);
    if let Some(error) = &scan.error {
        return ScanRecord::not_accepted(date, source, kind, ScanState::Refused, error.to_string());
    }
    ScanRecord {
        date,
        source,
        kind,
        state: ScanState::Accepted,
        reason: None,
        schema_version: scan.schema_versions().first().copied(),
        frames: Some(scan.kept.len() as u64),
        refused_frames: Some(scan.refused_frames()),
        duplicates: Some(scan.duplicates),
        axis_untrusted: Some(scan.axis_untrusted()),
        holdings: None,
    }
}

enum Rows {
    Held(Vec<Holding>),
    Unclassified(Underlying),
}

pub fn scan_matrix(files: &MatrixDayFiles) -> ScanRecord {
    let (date, source) = (files.date, files.kind.folder().to_string());
    let kind = ScanKind::ArchiveMatrix;
    let scan = scan_matrix_day(files);
    let refused = |reason: String| {
        ScanRecord::not_accepted(date, source.clone(), kind, ScanState::Refused, reason)
    };
    if let Some(error) = &scan.error {
        return refused(error.to_string());
    }
    let mut held: BTreeMap<_, Holding> = BTreeMap::new();
    let mut unclassified = BTreeSet::new();
    for (relative, rows) in kept_segments(&scan) {
        for row in rows {
            match row_holdings(files.kind, row, relative) {
                Err(reason) => return refused(reason),
                Ok(Rows::Unclassified(underlying)) => {
                    unclassified.insert(underlying);
                }
                Ok(Rows::Held(holdings)) => {
                    for holding in holdings {
                        held.insert(holding.key, holding);
                    }
                }
            }
        }
    }
    if !unclassified.is_empty() {
        let names: Vec<&str> = unclassified.iter().map(Underlying::name).collect();
        let reason = format!("{UNCLASSIFIED}: {}", names.join(", "));
        return ScanRecord::not_accepted(date, source, kind, ScanState::LeftOut, reason);
    }
    ScanRecord {
        date,
        source,
        kind,
        state: ScanState::Accepted,
        reason: None,
        schema_version: scan.schema_versions().first().copied(),
        frames: Some(scan.kept.len() as u64),
        refused_frames: Some(scan.refused_frames()),
        duplicates: Some(scan.duplicates),
        axis_untrusted: Some(false),
        holdings: Some(held.into_values().collect()),
    }
}

fn kept_segments(scan: &MatrixDayScan) -> Vec<(&str, &[MatrixRow])> {
    let mut segments = Vec::new();
    let mut previous = None;
    for frame in &scan.kept {
        if previous.replace(frame.segment) == Some(frame.segment) {
            continue;
        }
        let segment = &scan.segments[frame.segment];
        if let Some(header) = &segment.header {
            segments.push((segment.relative.as_str(), header.rows.as_slice()));
        }
    }
    segments
}

fn row_holdings(kind: MatrixKind, row: &MatrixRow, file: &str) -> Result<Rows, String> {
    let symbol = row.symbol.as_str();
    if kind == MatrixKind::IndexFno {
        let underlying = Underlying::from_name(symbol).ok_or_else(|| {
            format!(
                "{file} lists the index {symbol:?}, which is not an underlying's name of capital \
                 letters and digits"
            )
        })?;
        if exchange_of(UnderlyingKind::Index, symbol).is_none() {
            return Ok(Rows::Unclassified(underlying));
        }
    }
    let unkeyed =
        |error: KeyError| format!("{file} lists {symbol:?}, which no key can hold: {error}");
    let mut holdings = vec![Holding {
        key: spot_key(symbol, kind).map_err(unkeyed)?,
        kite_token: Some(row.spot_token),
        lot: row.lot_size,
    }];
    for future in &row.futures {
        holdings.push(Holding {
            key: future_key(symbol, future.expiry, kind, None).map_err(unkeyed)?,
            kite_token: Some(future.token),
            lot: Some(future.lot_size),
        });
    }
    Ok(Rows::Held(holdings))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/scan/archive.rs"]
mod tests;
