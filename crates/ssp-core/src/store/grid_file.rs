use super::Error;
use super::grid::{Axis, Capture, GridError, Identity, MatrixRowIds, SourceGrid};
use super::layout::check_buffers;
use super::manifest::SourceManifest;
use super::source_grid::second_of;
use crate::archive::wire::{Wire, WireError};
use crate::registry::register::underlying_of;
use time::{Date, Month};

const GRID_MAGIC: &[u8; 8] = b"SSPGRID\0";
const TIME_MAGIC: &[u8; 8] = b"SSPTIME\0";
const SECURITY_MAGIC: &[u8; 8] = b"SSPSECS\0";
const VERSION: u16 = 1;
const TAG_CHAIN: u8 = 1;
const TAG_MATRIX: u8 = 2;

type GridRows = (Vec<(u32, u32)>, Vec<Axis>);

impl SourceGrid {
    pub(super) fn grid_bytes(&self) -> Result<Vec<u8>, GridError> {
        let tag = if underlying_of(self.source()).is_some() {
            TAG_CHAIN
        } else {
            TAG_MATRIX
        };
        let mut bytes = prefix(GRID_MAGIC);
        bytes.extend([tag, 0]);
        put_count(&mut bytes, self.captures.len())?;
        put_count(&mut bytes, self.axes.len())?;
        for capture in &self.captures {
            bytes.extend(capture.second.to_le_bytes());
            bytes.extend(capture.axis.to_le_bytes());
        }
        for axis in &self.axes {
            put_axis(&mut bytes, axis)?;
        }
        Ok(bytes)
    }

    pub(super) fn time_bytes(&self) -> Result<Vec<u8>, GridError> {
        let mut bytes = prefix(TIME_MAGIC);
        bytes.extend([0, 0]);
        put_count(&mut bytes, self.captures.len())?;
        for capture in &self.captures {
            bytes.extend(capture.timestamp_ms.to_le_bytes());
        }
        Ok(bytes)
    }

    pub(super) fn security_bytes(&self) -> Result<Vec<u8>, GridError> {
        let mut bytes = prefix(SECURITY_MAGIC);
        bytes.extend([0, 0]);
        put_count(&mut bytes, self.ids.len())?;
        put_count(&mut bytes, self.stride())?;
        for id in &self.ids {
            bytes.extend(id.to_le_bytes());
        }
        bytes.extend(&self.presence);
        Ok(bytes)
    }

    pub fn read(
        source: &str,
        date: Date,
        manifest: &SourceManifest,
        files: [&[u8]; 3],
        limit: usize,
    ) -> Result<Self, GridError> {
        let [grid, times, securities] = files;
        let (seconds, axes) = read_grid(grid, underlying_of(source).is_some())?;
        let stamps = read_times(times, seconds.len())?;
        let captures = seconds
            .into_iter()
            .zip(stamps)
            .map(|((second, axis), timestamp_ms)| Capture {
                timestamp_ms,
                second,
                axis,
            })
            .collect();
        let (ids, presence) = read_securities(securities)?;
        let read = Self {
            identity: Identity {
                qualifier: source.to_string(),
                date,
                axis_untrusted: manifest.axis_untrusted,
                duplicates: manifest.duplicates,
                refused_frames: manifest.refused,
            },
            captures,
            axes,
            ids,
            presence,
        };
        read.check_shape()?;
        check_buffers(read.heap_bytes(), limit)?;
        manifest
            .validate_grid(&read)
            .map_err(|error| GridError::Identity(error.to_string()))?;
        Ok(read)
    }

    fn check_shape(&self) -> Result<(), GridError> {
        let ordered = self
            .captures
            .windows(2)
            .all(|pair| pair[0].second < pair[1].second);
        let placed = self.captures.iter().all(|capture| {
            capture.second == second_of(capture.timestamp_ms)
                && (capture.axis as usize) < self.axes.len()
        });
        if !ordered || !placed {
            return Err(GridError::Grid);
        }
        if self.presence.len() != self.ids.len() * self.stride() {
            return Err(Error::Length.into());
        }
        Ok(())
    }
}

fn prefix(magic: &[u8; 8]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes
}

fn put_count(bytes: &mut Vec<u8>, count: usize) -> Result<(), GridError> {
    let count = u32::try_from(count).map_err(|_| Error::Length)?;
    bytes.extend(count.to_le_bytes());
    Ok(())
}

fn put_date(bytes: &mut Vec<u8>, date: Date) -> Result<(), GridError> {
    let year = u32::try_from(date.year()).map_err(|_| Error::Length)?;
    let packed = year * 10_000 + u32::from(u8::from(date.month())) * 100 + u32::from(date.day());
    bytes.extend(packed.to_le_bytes());
    Ok(())
}

fn put_axis(bytes: &mut Vec<u8>, axis: &Axis) -> Result<(), GridError> {
    match axis {
        Axis::Chain {
            expiry,
            strikes,
            ids,
        } => {
            put_date(bytes, *expiry)?;
            put_count(bytes, strikes.len())?;
            for strike in strikes {
                bytes.extend(strike.to_le_bytes());
            }
            put_count(bytes, ids.len())?;
            for id in ids {
                bytes.extend(id.to_le_bytes());
            }
        }
        Axis::Matrix(rows) => {
            put_count(bytes, rows.len())?;
            for row in rows {
                let length = u16::try_from(row.symbol.len()).map_err(|_| Error::Length)?;
                bytes.extend(length.to_le_bytes());
                bytes.extend(row.symbol.as_bytes());
                bytes.extend(row.spot.to_le_bytes());
                bytes.push(u8::try_from(row.futures.len()).map_err(|_| Error::Length)?);
                for (expiry, id) in &row.futures {
                    put_date(bytes, *expiry)?;
                    bytes.extend(id.to_le_bytes());
                }
            }
        }
    }
    Ok(())
}

fn short(_: WireError) -> GridError {
    Error::Length.into()
}

fn opening<'a>(bytes: &'a [u8], magic: &[u8; 8]) -> Result<Wire<'a>, GridError> {
    let mut wire = Wire::new(bytes);
    if wire.take(8).map_err(short)? != magic || wire.u16().map_err(short)? != VERSION {
        return Err(Error::Header.into());
    }
    Ok(wire)
}

fn closing(wire: &Wire<'_>) -> Result<(), GridError> {
    if wire.remaining() != 0 {
        return Err(Error::Length.into());
    }
    Ok(())
}

fn read_grid(bytes: &[u8], chain: bool) -> Result<GridRows, GridError> {
    let mut wire = opening(bytes, GRID_MAGIC)?;
    let expected = if chain { TAG_CHAIN } else { TAG_MATRIX };
    if wire.u8().map_err(short)? != expected || wire.u8().map_err(short)? != 0 {
        return Err(Error::Header.into());
    }
    let captures = wire.u32().map_err(short)?;
    let axes = wire.u32().map_err(short)?;
    let mut seconds = Vec::new();
    for _ in 0..captures {
        seconds.push((wire.u32().map_err(short)?, wire.u32().map_err(short)?));
    }
    let mut read = Vec::new();
    for _ in 0..axes {
        read.push(if chain {
            read_chain_axis(&mut wire)?
        } else {
            read_matrix_axis(&mut wire)?
        });
    }
    closing(&wire)?;
    Ok((seconds, read))
}

fn read_date(wire: &mut Wire<'_>) -> Result<Date, GridError> {
    let packed = wire.u32().map_err(short)?;
    let month = Month::try_from((packed / 100 % 100) as u8).map_err(|_| Error::Header)?;
    Date::from_calendar_date((packed / 10_000) as i32, month, (packed % 100) as u8)
        .map_err(|_| Error::Header.into())
}

fn read_chain_axis(wire: &mut Wire<'_>) -> Result<Axis, GridError> {
    let expiry = read_date(wire)?;
    let count = wire.u32().map_err(short)?;
    let mut strikes = Vec::new();
    for _ in 0..count {
        strikes.push(wire.i64().map_err(short)?);
    }
    let count = wire.u32().map_err(short)?;
    let mut ids = Vec::new();
    for _ in 0..count {
        ids.push(wire.u32().map_err(short)?);
    }
    Ok(Axis::Chain {
        expiry,
        strikes,
        ids,
    })
}

fn read_matrix_axis(wire: &mut Wire<'_>) -> Result<Axis, GridError> {
    let count = wire.u32().map_err(short)?;
    let mut rows = Vec::new();
    for _ in 0..count {
        let length = wire.u16().map_err(short)?;
        let symbol = wire.take(usize::from(length)).map_err(short)?;
        let symbol = std::str::from_utf8(symbol).map_err(|_| Error::Header)?;
        let spot = wire.u32().map_err(short)?;
        let mut futures = Vec::new();
        for _ in 0..wire.u8().map_err(short)? {
            let expiry = read_date(wire)?;
            futures.push((expiry, wire.u32().map_err(short)?));
        }
        rows.push(MatrixRowIds {
            symbol: symbol.to_string(),
            spot,
            futures,
        });
    }
    Ok(Axis::Matrix(rows))
}

fn read_times(bytes: &[u8], expected: usize) -> Result<Vec<u64>, GridError> {
    let mut wire = opening(bytes, TIME_MAGIC)?;
    if wire.take(2).map_err(short)? != [0, 0] {
        return Err(Error::Header.into());
    }
    if wire.u32().map_err(short)? as usize != expected {
        return Err(Error::Length.into());
    }
    let mut stamps = Vec::with_capacity(expected.min(wire.remaining() / 8));
    for _ in 0..expected {
        stamps.push(wire.u64().map_err(short)?);
    }
    closing(&wire)?;
    Ok(stamps)
}

fn read_securities(bytes: &[u8]) -> Result<(Vec<u32>, Vec<u8>), GridError> {
    let mut wire = opening(bytes, SECURITY_MAGIC)?;
    if wire.take(2).map_err(short)? != [0, 0] {
        return Err(Error::Header.into());
    }
    let count = wire.u32().map_err(short)? as usize;
    let stride = wire.u32().map_err(short)? as usize;
    let mut ids = Vec::with_capacity(count.min(wire.remaining() / 4));
    for _ in 0..count {
        ids.push(wire.u32().map_err(short)?);
    }
    let bytes = count.checked_mul(stride).ok_or(Error::Length)?;
    let presence = wire.take(bytes).map_err(short)?.to_vec();
    closing(&wire)?;
    Ok((ids, presence))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/grid_file.rs"]
mod tests;
