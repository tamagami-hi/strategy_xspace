use super::Error;
use super::grid::{Axis, Capture, GridError, Identity, MatrixRowIds, SourceGrid};
use super::layout::check_buffers;
use crate::archive::chain::axes::DayAxes;
use crate::archive::chain::columns::Side;
use crate::archive::chain::header::ist_date;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::scan::MatrixDayScan;
use crate::archive::order::FrameRef;
use crate::registry::key::{Index, Key};
use crate::registry::register::source_of;
use crate::registry::table::Registry;
use std::mem::size_of;

impl SourceGrid {
    pub fn chain(day: &DayAxes, registry: &Registry, limit: usize) -> Result<Self, GridError> {
        let scan = day.scan();
        if let Some(error) = &scan.error {
            return Err(error.clone().into());
        }
        let identity = Identity {
            qualifier: source_of(scan.underlying),
            date: scan.date,
            axis_untrusted: scan.axis_untrusted(),
            duplicates: scan.duplicates,
            refused_frames: scan.refused_frames(),
        };
        let mut payload_bytes = 0usize;
        for strikes in day.kept_axes() {
            payload_bytes = add(payload_bytes, add(mul(strikes.len(), 16)?, 8)?)?;
        }
        let ids = preflight(
            &identity,
            &scan.kept,
            scan.kept.len(),
            payload_bytes,
            registry,
            limit,
        )?;
        let header = scan.header().ok_or(GridError::Grid)?;
        let index = Index::classified(scan.underlying)
            .ok_or_else(|| GridError::Identity(scan.underlying.name().to_string()))?;
        let mut grid = Self {
            identity,
            captures: Vec::with_capacity(scan.kept.len()),
            axes: Vec::with_capacity(scan.kept.len()),
            ids: ids.to_vec(),
            presence: Vec::new(),
        };
        for (frame, strikes) in scan.kept.iter().zip(day.kept_axes()) {
            if grid.axes.last().and_then(Axis::strikes) != Some(strikes) {
                let mut ids = Vec::with_capacity(2 + strikes.len() * 2);
                ids.push(lookup(registry, Key::IndexSpot(index))?);
                ids.push(lookup(registry, Key::IndiaVix)?);
                for &strike_paise in strikes {
                    for side in [Side::Call, Side::Put] {
                        ids.push(lookup(
                            registry,
                            Key::IndexOption {
                                index,
                                expiry: header.expiry_date,
                                strike_paise,
                                side,
                            },
                        )?);
                    }
                }
                grid.axes.push(Axis::Chain {
                    expiry: header.expiry_date,
                    strikes: strikes.to_vec(),
                    ids,
                });
            }
            grid.captures.push(Capture {
                timestamp_ms: frame.timestamp_ms,
                second: second_of(frame.timestamp_ms),
                axis: (grid.axes.len() - 1) as u32,
            });
        }
        grid.complete(limit)
    }

    pub fn matrix(
        scan: &MatrixDayScan,
        registry: &Registry,
        limit: usize,
    ) -> Result<Self, GridError> {
        if let Some(error) = &scan.error {
            return Err(error.clone().into());
        }
        let identity = Identity {
            qualifier: scan.kind.folder().to_string(),
            date: scan.date,
            axis_untrusted: false,
            duplicates: scan.duplicates,
            refused_frames: scan.refused_frames(),
        };
        let mut payload_bytes = mul(scan.segments.len(), size_of::<Option<u32>>())?;
        for segment in &scan.segments {
            let header = segment.header.as_ref().ok_or(GridError::Grid)?;
            payload_bytes = add(
                payload_bytes,
                mul(header.rows.len(), size_of::<MatrixRowIds>())?,
            )?;
            for row in &header.rows {
                payload_bytes = add(
                    payload_bytes,
                    add(
                        row.symbol.len(),
                        mul(row.futures.len(), size_of::<(time::Date, u32)>())?,
                    )?,
                )?;
            }
        }
        let ids = preflight(
            &identity,
            &scan.kept,
            scan.segments.len(),
            payload_bytes,
            registry,
            limit,
        )?;
        let mut grid = Self {
            identity,
            captures: Vec::with_capacity(scan.kept.len()),
            axes: Vec::with_capacity(scan.segments.len()),
            ids: ids.to_vec(),
            presence: Vec::new(),
        };
        let mut of_segment = vec![None; scan.segments.len()];
        for frame in &scan.kept {
            let axis = match *of_segment.get(frame.segment).ok_or(GridError::Grid)? {
                Some(axis) => axis,
                None => {
                    let header = scan.segments[frame.segment]
                        .header
                        .as_ref()
                        .ok_or(GridError::Grid)?;
                    let mut rows = Vec::with_capacity(header.rows.len());
                    for row in &header.rows {
                        let spot = matrix_key(scan.kind, &row.symbol, None)?;
                        let mut futures = Vec::with_capacity(row.futures.len());
                        for future in &row.futures {
                            let key = matrix_key(scan.kind, &row.symbol, Some(future.expiry))?;
                            futures.push((future.expiry, lookup(registry, key)?));
                        }
                        rows.push(MatrixRowIds {
                            symbol: row.symbol.clone(),
                            spot: lookup(registry, spot)?,
                            futures,
                        });
                    }
                    let axis = grid.axes.len() as u32;
                    grid.axes.push(Axis::Matrix(rows));
                    of_segment[frame.segment] = Some(axis);
                    axis
                }
            };
            grid.captures.push(Capture {
                timestamp_ms: frame.timestamp_ms,
                second: second_of(frame.timestamp_ms),
                axis,
            });
        }
        grid.complete(limit)
    }
}

fn matrix_key(
    kind: MatrixKind,
    symbol: &str,
    expiry: Option<time::Date>,
) -> Result<Key, GridError> {
    match kind {
        MatrixKind::Stocks => Ok(match expiry {
            Some(expiry) => Key::StockFuture {
                symbol: symbol.to_string(),
                expiry,
            },
            None => Key::Stock {
                symbol: symbol.to_string(),
            },
        }),
        MatrixKind::IndexFno => {
            let index = Underlying::from_name(symbol)
                .and_then(Index::classified)
                .ok_or_else(|| GridError::Identity(symbol.to_string()))?;
            Ok(match expiry {
                Some(expiry) => Key::IndexFuture { index, expiry },
                None => Key::IndexSpot(index),
            })
        }
    }
}

fn lookup(registry: &Registry, key: Key) -> Result<u32, GridError> {
    registry
        .id(&key)
        .ok_or_else(|| GridError::Identity(key.spelling()))
}

fn preflight<'a>(
    identity: &Identity,
    frames: &[FrameRef],
    axis_slots: usize,
    payload_bytes: usize,
    registry: &'a Registry,
    limit: usize,
) -> Result<&'a [u32], GridError> {
    let ids = registry
        .source_days(&identity.qualifier)
        .find(|(date, _)| *date == identity.date)
        .map(|(_, ids)| ids)
        .ok_or_else(|| GridError::Unregistered {
            qualifier: identity.qualifier.clone(),
            date: identity.date,
        })?;
    if ids.first() == Some(&0) || ids.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(GridError::Identity(identity.qualifier.clone()));
    }
    let mut previous = None;
    for frame in frames {
        let second = second_of(frame.timestamp_ms);
        if ist_date(frame.timestamp_ms) != Some(identity.date)
            || previous.is_some_and(|previous| previous >= second)
        {
            return Err(GridError::Grid);
        }
        previous = Some(second);
    }
    let span = frames
        .first()
        .zip(frames.last())
        .map_or(0, |(first, last)| {
            (second_of(last.timestamp_ms) - second_of(first.timestamp_ms) + 1) as usize
        });
    let mut bytes = add(size_of::<SourceGrid>(), identity.qualifier.capacity())?;
    for amount in [
        mul(frames.len(), size_of::<Capture>())?,
        mul(axis_slots, size_of::<Axis>())?,
        mul(ids.len(), size_of::<u32>())?,
        mul(ids.len(), span.div_ceil(8))?,
        payload_bytes,
    ] {
        bytes = add(bytes, amount)?;
    }
    check_buffers(bytes, limit)?;
    Ok(ids)
}

pub(super) fn second_of(timestamp_ms: u64) -> u32 {
    ((timestamp_ms / 1000 % 86_400 + 19_800) % 86_400) as u32
}

fn add(left: usize, right: usize) -> Result<usize, GridError> {
    left.checked_add(right).ok_or_else(|| Error::Length.into())
}

fn mul(left: usize, right: usize) -> Result<usize, GridError> {
    left.checked_mul(right).ok_or_else(|| Error::Length.into())
}
