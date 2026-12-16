use super::Error;
use super::grid::{Axis, Capture, GridError, Identity, MatrixRowSlots, SourceGrid};
use super::layout::check_buffers;
use crate::archive::chain::axes::DayAxes;
use crate::archive::chain::columns::Side;
use crate::archive::chain::header::ist_date;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::header::MatrixHeader;
use crate::archive::matrix::scan::MatrixDayScan;
use crate::archive::order::FrameRef;
use crate::exchange::{INDIA_VIX, UnderlyingKind, exchange_of};
use crate::instrument::of_day::{future_key, spot_key};
use crate::instrument::{DayKeys, DayKeysBuilder, Exchange, InstrumentKey, Kind, OptionSide};
use crate::registry::register::source_of;
use std::mem::size_of;
use time::Date;

type ChainSlots<'a> = (DayKeys, Vec<(&'a [i64], Vec<u32>)>, usize);

pub fn chain_day_keys(day: &DayAxes) -> Result<DayKeys, GridError> {
    if let Some(error) = &day.scan().error {
        return Err(error.clone().into());
    }
    Ok(chain_slots(day)?.0)
}

fn chain_slots(day: &DayAxes) -> Result<ChainSlots<'_>, GridError> {
    let scan = day.scan();
    let header = scan.header().ok_or(GridError::Grid)?;
    let name = scan.underlying.name();
    let venue = exchange_of(UnderlyingKind::Index, name)
        .ok_or_else(|| GridError::Unclassified(name.to_string()))?;
    let leading = [
        InstrumentKey::new(
            Kind::Idx,
            Exchange::cash(venue),
            name,
            None,
            0,
            OptionSide::None,
        )?,
        InstrumentKey::new(
            Kind::Idx,
            Exchange::Nse,
            INDIA_VIX,
            None,
            0,
            OptionSide::None,
        )?,
    ];
    let mut builder = DayKeysBuilder::default();
    let mut axes: Vec<(&[i64], Vec<u32>)> = Vec::new();
    let mut payload_bytes = 0usize;
    for strikes in day.kept_axes() {
        payload_bytes = add(payload_bytes, add(mul(strikes.len(), 16)?, 8)?)?;
        if axes.last().map(|(last, _)| *last) == Some(strikes) {
            continue;
        }
        let mut slots = Vec::with_capacity(leading.len() + strikes.len() * 2);
        for key in leading {
            slots.push(builder.slot(key)?);
        }
        for &strike_paise in strikes {
            for side in [Side::Call, Side::Put] {
                let key = InstrumentKey::new(
                    Kind::Opt,
                    Exchange::derivatives(venue),
                    name,
                    Some(header.expiry_date),
                    strike_paise,
                    OptionSide::from(side),
                )?;
                slots.push(builder.slot(key)?);
            }
        }
        axes.push((strikes, slots));
    }
    Ok((builder.finish(), axes, payload_bytes))
}

impl SourceGrid {
    pub fn chain(day: &DayAxes, limit: usize) -> Result<Self, GridError> {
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
        let header = scan.header().ok_or(GridError::Grid)?;
        let (keys, axes, payload_bytes) = chain_slots(day)?;
        preflight(
            &identity,
            &scan.kept,
            scan.kept.len(),
            payload_bytes,
            &keys,
            limit,
        )?;
        let mut grid = Self::empty(identity, keys, scan.kept.len(), axes.len());
        let mut axes = axes.into_iter();
        for (frame, strikes) in scan.kept.iter().zip(day.kept_axes()) {
            if grid.axes.last().and_then(Axis::strikes) != Some(strikes) {
                let (_, slots) = axes.next().ok_or(GridError::Grid)?;
                grid.axes.push(Axis::Chain {
                    expiry: header.expiry_date,
                    strikes: strikes.to_vec(),
                    slots,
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

    pub fn matrix(scan: &MatrixDayScan, limit: usize) -> Result<Self, GridError> {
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
                mul(header.rows.len(), size_of::<MatrixRowSlots>())?,
            )?;
            for row in &header.rows {
                payload_bytes = add(
                    payload_bytes,
                    add(
                        row.symbol.len(),
                        mul(row.futures.len(), size_of::<(Date, u32)>())?,
                    )?,
                )?;
            }
        }
        let mut builder = DayKeysBuilder::default();
        let mut of_segment = vec![None; scan.segments.len()];
        let mut axes = Vec::with_capacity(scan.segments.len());
        for frame in &scan.kept {
            let held = of_segment.get_mut(frame.segment).ok_or(GridError::Grid)?;
            if held.is_none() {
                let header = scan.segments[frame.segment]
                    .header
                    .as_ref()
                    .ok_or(GridError::Grid)?;
                *held = Some(axes.len() as u32);
                axes.push(matrix_rows(scan.kind, header, &mut builder)?);
            }
        }
        let keys = builder.finish();
        preflight(
            &identity,
            &scan.kept,
            scan.segments.len(),
            payload_bytes,
            &keys,
            limit,
        )?;
        let mut grid = Self::empty(identity, keys, scan.kept.len(), axes.len());
        grid.axes.extend(axes.into_iter().map(Axis::Matrix));
        for frame in &scan.kept {
            let axis = of_segment[frame.segment].ok_or(GridError::Grid)?;
            grid.captures.push(Capture {
                timestamp_ms: frame.timestamp_ms,
                second: second_of(frame.timestamp_ms),
                axis,
            });
        }
        grid.complete(limit)
    }

    fn empty(identity: Identity, keys: DayKeys, captures: usize, axes: usize) -> Self {
        Self {
            identity,
            captures: Vec::with_capacity(captures),
            axes: Vec::with_capacity(axes),
            lots: vec![None; keys.len()],
            keys,
            presence: Vec::new(),
        }
    }
}

fn matrix_rows(
    kind: MatrixKind,
    header: &MatrixHeader,
    builder: &mut DayKeysBuilder,
) -> Result<Vec<MatrixRowSlots>, GridError> {
    let mut rows = Vec::with_capacity(header.rows.len());
    for row in &header.rows {
        if kind == MatrixKind::IndexFno && exchange_of(UnderlyingKind::Index, &row.symbol).is_none()
        {
            return Err(GridError::Unclassified(row.symbol.clone()));
        }
        let spot = builder.slot(spot_key(&row.symbol, kind)?)?;
        let mut futures = Vec::with_capacity(row.futures.len());
        for future in &row.futures {
            let key = future_key(&row.symbol, future.expiry, kind, None)?;
            futures.push((future.expiry, builder.slot(key)?));
        }
        rows.push(MatrixRowSlots {
            symbol: row.symbol.clone(),
            spot,
            futures,
        });
    }
    Ok(rows)
}

fn preflight(
    identity: &Identity,
    frames: &[FrameRef],
    axis_slots: usize,
    payload_bytes: usize,
    keys: &DayKeys,
    limit: usize,
) -> Result<(), GridError> {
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
        keys.heap_bytes(),
        mul(keys.len(), size_of::<Option<u32>>())?,
        mul(keys.len(), span.div_ceil(8))?,
        payload_bytes,
    ] {
        bytes = add(bytes, amount)?;
    }
    check_buffers(bytes, limit)?;
    Ok(())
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
