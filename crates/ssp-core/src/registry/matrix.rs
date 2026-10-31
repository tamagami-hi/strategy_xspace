use crate::archive::error::DayError;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::header::{MatrixHeader, MatrixRow, SCHEMA_MATRIX};
use crate::archive::matrix::scan::{MatrixDayScan, MatrixSegmentScan};
use crate::registry::key::{Index, Key, is_tradingsymbol};
use crate::registry::record::{Batch, DayRecord, SegmentRecord};
use crate::registry::register::{Assigner, file_name};
use crate::registry::table::Registry;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixSourceDay {
    pub kind: MatrixKind,
    pub date: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedMatrixDay {
    pub kind: MatrixKind,
    pub date: Date,
    pub error: MatrixRefusal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnclassifiedMatrixDay {
    pub kind: MatrixKind,
    pub date: Date,
    pub underlyings: Vec<Underlying>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MatrixRefusal {
    #[error(transparent)]
    Day(DayError),
    #[error(
        "{file} lists the index {name:?}, which is not an underlying's name of capital letters \
         and digits"
    )]
    NotAnIndexName { file: String, name: String },
    #[error(
        "{file} lists the tradingsymbol {name:?}, which is empty or holds a colon, so no key \
         can hold it"
    )]
    NotATradingsymbol { file: String, name: String },
}

impl MatrixRefusal {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Day(error) => error.kind(),
            Self::NotAnIndexName { .. } => "not_an_index_name",
            Self::NotATradingsymbol { .. } => "not_a_tradingsymbol",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatrixDerived {
    Batch(Batch),
    Unclassified(Vec<Underlying>),
}

enum RowKeys {
    Keys(Vec<Key>),
    Unclassified(Underlying),
}

pub fn derive_matrix(
    scan: &MatrixDayScan,
    registry: &Registry,
) -> Result<MatrixDerived, MatrixRefusal> {
    if let Some(error) = &scan.error {
        return Err(MatrixRefusal::Day(error.clone()));
    }
    let mut keyed: BTreeMap<usize, Vec<Key>> = BTreeMap::new();
    let mut unclassified = BTreeSet::new();
    for frame in &scan.kept {
        if keyed.contains_key(&frame.segment) {
            continue;
        }
        let segment = &scan.segments[frame.segment];
        let mut keys = Vec::new();
        for row in &segment_header(segment).rows {
            match row_keys(scan.kind, row, &segment.relative)? {
                RowKeys::Keys(found) => keys.extend(found),
                RowKeys::Unclassified(underlying) => {
                    unclassified.insert(underlying);
                }
            }
        }
        keyed.insert(frame.segment, keys);
    }
    if !unclassified.is_empty() {
        return Ok(MatrixDerived::Unclassified(
            unclassified.into_iter().collect(),
        ));
    }
    let mut assigner = Assigner::new(registry);
    let mut ids = BTreeSet::new();
    let mut previous = None;
    for frame in &scan.kept {
        if previous.replace(frame.segment) == Some(frame.segment) {
            continue;
        }
        for key in &keyed[&frame.segment] {
            ids.insert(assigner.id_of(key.clone()));
        }
    }
    Ok(MatrixDerived::Batch(Batch {
        keys: assigner.added(),
        attributes: Vec::new(),
        day: day_record(scan, ids),
    }))
}

fn row_keys(kind: MatrixKind, row: &MatrixRow, file: &str) -> Result<RowKeys, MatrixRefusal> {
    let expiries = row.futures.iter().map(|future| future.expiry);
    match kind {
        MatrixKind::IndexFno => {
            let underlying = Underlying::from_name(&row.symbol).ok_or_else(|| {
                MatrixRefusal::NotAnIndexName {
                    file: file.to_string(),
                    name: row.symbol.clone(),
                }
            })?;
            let Some(index) = Index::classified(underlying) else {
                return Ok(RowKeys::Unclassified(underlying));
            };
            let mut keys = vec![Key::IndexSpot(index)];
            keys.extend(expiries.map(|expiry| Key::IndexFuture { index, expiry }));
            Ok(RowKeys::Keys(keys))
        }
        MatrixKind::Stocks => {
            if !is_tradingsymbol(&row.symbol) {
                return Err(MatrixRefusal::NotATradingsymbol {
                    file: file.to_string(),
                    name: row.symbol.clone(),
                });
            }
            let symbol = &row.symbol;
            let mut keys = vec![Key::Stock {
                symbol: symbol.clone(),
            }];
            keys.extend(expiries.map(|expiry| Key::StockFuture {
                symbol: symbol.clone(),
                expiry,
            }));
            Ok(RowKeys::Keys(keys))
        }
    }
}

fn segment_header(segment: &MatrixSegmentScan) -> &MatrixHeader {
    segment
        .header
        .as_ref()
        .expect("a segment of a day the scan does not refuse has its header")
}

fn day_record(scan: &MatrixDayScan, ids: BTreeSet<u32>) -> DayRecord {
    DayRecord {
        date: scan.date,
        source: scan.kind.folder().to_string(),
        segments: scan.segments.iter().map(segment_record).collect(),
        expiry_date: None,
        frames: scan.kept.len() as u64,
        duplicates: scan.duplicates,
        refused: scan.refused_frames(),
        axis_untrusted: false,
        ids: ids.into_iter().collect(),
    }
}

fn segment_record(segment: &MatrixSegmentScan) -> SegmentRecord {
    SegmentRecord {
        name: file_name(&segment.relative).to_string(),
        schema_version: SCHEMA_MATRIX,
        frames: segment.valid_frames(),
        tickvault_rate: segment_header(segment).tickvault_rate,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/matrix.rs"]
mod tests;
