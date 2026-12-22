use super::address::Origin;
use super::field::Field;
use super::series::{Asked, Facts, Level, Range, Row, Selector, Sink, Value, Walk, gaps_of};
use super::{Feed, FeedError};
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::{Column, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::{ChainFormat, DayScan};
use crate::archive::cursor::Cursor;
use crate::archive::error::DayError;
use crate::archive::layout::{
    ChainDayFiles, MatrixDayFiles, MatrixKind, Underlying, chain_day_files, matrix_day_files,
};
use crate::archive::matrix::columns::{BookSide, DEPTH_LEVELS, Leg};
use crate::archive::matrix::frame::MatrixFrame;
use crate::archive::matrix::header::MatrixHeader;
use crate::archive::matrix::plan::{price_of, quantity_of};
use crate::archive::matrix::scan::{MatrixDayScan, MatrixFormat, scan_matrix_day};
use crate::archive::order::FrameRef;
use std::ops::ControlFlow;
use time::Date;

fn no_data(origin: Origin, date: Date) -> FeedError {
    FeedError::NoData(format!("{} has no archived {date}", origin.name()))
}

fn refused(error: impl std::fmt::Display) -> FeedError {
    FeedError::Internal(error.to_string())
}

fn day_refused(error: &DayError) -> FeedError {
    refused(error)
}

fn within<'a>(kept: &'a [FrameRef], range: &Range) -> &'a [FrameRef] {
    let first = kept.partition_point(|frame| frame.timestamp_ms < range.from_ms);
    let last = kept.partition_point(|frame| frame.timestamp_ms <= range.to_ms);
    &kept[first..last]
}

fn resumed(kept: &[FrameRef], resume_ms: u64) -> &[FrameRef] {
    &kept[kept.partition_point(|frame| frame.timestamp_ms < resume_ms)..]
}

pub(super) fn read_archive(walk: &Walk<'_>, sink: &mut Sink<'_>) -> Result<Facts, FeedError> {
    match walk.origin {
        Origin::Chain(underlying) => read_chain(walk, underlying, sink),
        Origin::Matrix(kind) => read_matrix(walk, kind, sink),
    }
}

fn read_chain(
    walk: &Walk<'_>,
    underlying: Underlying,
    sink: &mut Sink<'_>,
) -> Result<Facts, FeedError> {
    let (files, axes) = open_chain(walk.feed, underlying, walk.date)?;
    let scan = axes.scan();
    let mut cursors = chain_cursors(&files, scan, (underlying, walk.date));
    let selectors = selectors_of(walk.group, walk.origin);
    chain_page(
        walk,
        (scan, cursors.as_mut_slice(), selectors.as_slice()),
        sink,
    )
}

pub(super) fn open_chain(
    feed: &Feed,
    underlying: Underlying,
    date: Date,
) -> Result<(ChainDayFiles, DayAxes), FeedError> {
    let origin = Origin::Chain(underlying);
    let files = chain_day_files(&feed.archive, underlying, date)
        .map_err(refused)?
        .ok_or_else(|| no_data(origin, date))?;
    let axes = scan_day_axes(&files);
    if let Some(error) = &axes.scan().error {
        return Err(day_refused(error));
    }
    Ok((files, axes))
}

pub(super) fn selectors_of(group: &[&Asked], origin: Origin) -> Vec<Selector> {
    group
        .iter()
        .map(|one| Selector::of(&one.key, origin))
        .collect()
}

pub(super) fn chain_cursors<'f>(
    files: &'f ChainDayFiles,
    scan: &'f DayScan,
    (underlying, date): (Underlying, Date),
) -> Vec<Cursor<'f, ChainFormat>> {
    files
        .segments
        .iter()
        .zip(&scan.segments)
        .map(|(file, planned)| Cursor::new(file, planned, ChainFormat { underlying, date }))
        .collect()
}

pub(super) fn chain_page(
    walk: &Walk<'_>,
    (scan, cursors, selectors): (&DayScan, &mut [Cursor<'_, ChainFormat>], &[Selector]),
    sink: &mut Sink<'_>,
) -> Result<Facts, FeedError> {
    let group = walk.group;
    let kept = within(&scan.kept, &walk.range);
    let facts = Facts {
        gaps: gaps_of(kept.iter().map(FrameRef::second)),
        stored: false,
        axis_untrusted: scan.axis_untrusted(),
    };
    let expiry = scan.expiry_date();
    for frame in resumed(kept, walk.resume_ms) {
        let located = cursors[frame.segment]
            .frame(frame.entry)
            .map_err(|error| day_refused(&error))?;
        let chain = ChainFrame::validated(located.payload, located.header, located.entry.width);
        for (at, (one, selector)) in group.iter().zip(selectors).enumerate() {
            let values = match selector {
                Selector::Spot => Some(vec![chain.spot().map(Value::Price)]),
                Selector::Vix => Some(vec![chain.vix().map(Value::Price)]),
                Selector::Option {
                    expiry: wanted,
                    strike_paise,
                    side,
                } if wanted.is_some() && *wanted == expiry => chain
                    .strikes()
                    .position(|strike| strike == *strike_paise)
                    .map(|position| chain_cells(&chain, &one.fields, *side, position)),
                _ => None,
            };
            if let Some(values) = values {
                let row = Row {
                    timestamp_ms: frame.timestamp_ms,
                    instrument: at,
                    values,
                };
                if sink(row).is_break() {
                    return Ok(facts);
                }
            }
        }
    }
    Ok(facts)
}

pub(super) fn walk_chain_frames(
    feed: &Feed,
    underlying: Underlying,
    date: Date,
    wanted: impl FnOnce(&[FrameRef]) -> std::ops::Range<usize>,
    columns: &[Column],
    visit: &mut dyn FnMut(DayColumns) -> ControlFlow<()>,
) -> Result<(), FeedError> {
    let origin = Origin::Chain(underlying);
    let files = chain_day_files(&feed.archive, underlying, date)
        .map_err(refused)?
        .ok_or_else(|| no_data(origin, date))?;
    let axes = scan_day_axes(&files);
    let scan = axes.scan();
    if let Some(error) = &scan.error {
        return Err(day_refused(error));
    }
    let header = scan.header().ok_or_else(|| no_data(origin, date))?;
    let identity = ChainIdentity {
        underlying,
        date,
        expiry_date: header.expiry_date,
        axis_untrusted: scan.axis_untrusted(),
        duplicates: scan.duplicates,
        refused_frames: scan.refused_frames(),
    };
    let mut cursors: Vec<Cursor<'_, ChainFormat>> = files
        .segments
        .iter()
        .zip(&scan.segments)
        .map(|(file, planned)| Cursor::new(file, planned, ChainFormat { underlying, date }))
        .collect();
    let range = wanted(&scan.kept);
    let axes_of = axes.kept_axes().skip(range.start);
    for (kept, axis) in scan.kept[range].iter().zip(axes_of) {
        let frames = std::iter::once((kept.timestamp_ms, 0));
        let mut assembly = DayAssembly::new(identity, columns, frames, &[axis]);
        assembly.allocate();
        let located = cursors[kept.segment]
            .frame(kept.entry)
            .map_err(|error| day_refused(&error))?;
        let frame = ChainFrame::validated(located.payload, located.header, located.entry.width);
        assembly.set_spot(0, frame.spot());
        assembly.set_vix(0, frame.vix());
        for column in columns {
            for side in [Side::Call, Side::Put] {
                for position in 0..frame.width() {
                    match *column {
                        Column::Price(field) => {
                            let price = frame.price(side, field, position);
                            assembly.set_price(0, side, field, position, price);
                        }
                        Column::Quantity(field) => {
                            let quantity = frame.quantity(side, field, position);
                            assembly.set_quantity(0, side, field, position, quantity);
                        }
                    }
                }
            }
        }
        if visit(assembly.finish()).is_break() {
            break;
        }
    }
    Ok(())
}

fn chain_cells(
    frame: &ChainFrame<'_>,
    fields: &[Field],
    side: Side,
    position: usize,
) -> Vec<Option<Value>> {
    fields
        .iter()
        .map(|field| match field {
            Field::Column(Column::Price(price)) => {
                frame.price(side, *price, position).map(Value::Price)
            }
            Field::Column(Column::Quantity(quantity)) => {
                Some(Value::Quantity(frame.quantity(side, *quantity, position)))
            }
            Field::SpotPrice | Field::Vix | Field::Depth => None,
        })
        .collect()
}

fn read_matrix(walk: &Walk<'_>, kind: MatrixKind, sink: &mut Sink<'_>) -> Result<Facts, FeedError> {
    let (files, scan) = open_matrix(walk.feed, kind, walk.date)?;
    let mut cursors = matrix_cursors(&files, &scan, (kind, walk.date));
    let selectors = selectors_of(walk.group, walk.origin);
    matrix_page(
        walk,
        (&scan, cursors.as_mut_slice(), selectors.as_slice()),
        sink,
    )
}

pub(super) fn open_matrix(
    feed: &Feed,
    kind: MatrixKind,
    date: Date,
) -> Result<(MatrixDayFiles, MatrixDayScan), FeedError> {
    let origin = Origin::Matrix(kind);
    let files = matrix_day_files(&feed.archive, kind, date)
        .map_err(refused)?
        .ok_or_else(|| no_data(origin, date))?;
    let scan = scan_matrix_day(&files);
    if let Some(error) = &scan.error {
        return Err(day_refused(error));
    }
    Ok((files, scan))
}

pub(super) fn matrix_cursors<'f>(
    files: &'f MatrixDayFiles,
    scan: &'f MatrixDayScan,
    (kind, date): (MatrixKind, Date),
) -> Vec<Cursor<'f, MatrixFormat>> {
    files
        .segments
        .iter()
        .zip(&scan.segments)
        .map(|(file, planned)| Cursor::new(file, planned, MatrixFormat { kind, date }))
        .collect()
}

pub(super) fn matrix_page(
    walk: &Walk<'_>,
    (scan, cursors, selectors): (&MatrixDayScan, &mut [Cursor<'_, MatrixFormat>], &[Selector]),
    sink: &mut Sink<'_>,
) -> Result<Facts, FeedError> {
    let group = walk.group;
    let kept = within(&scan.kept, &walk.range);
    let facts = Facts {
        gaps: gaps_of(kept.iter().map(FrameRef::second)),
        stored: false,
        axis_untrusted: false,
    };
    for frame in resumed(kept, walk.resume_ms) {
        let located = cursors[frame.segment]
            .frame(frame.entry)
            .map_err(|error| day_refused(&error))?;
        let matrix = MatrixFrame::validated(located.payload, located.header);
        for (at, (one, selector)) in group.iter().zip(selectors).enumerate() {
            if let Some((row, leg)) = place(located.header, selector) {
                let found = Row {
                    timestamp_ms: frame.timestamp_ms,
                    instrument: at,
                    values: one
                        .fields
                        .iter()
                        .map(|field| matrix_cell(&matrix, *field, leg, row))
                        .collect(),
                };
                if sink(found).is_break() {
                    return Ok(facts);
                }
            }
        }
    }
    Ok(facts)
}

fn place(header: &MatrixHeader, selector: &Selector) -> Option<(usize, Leg)> {
    let Selector::Leg { symbol, expiry } = selector else {
        return None;
    };
    let row = header.rows.iter().position(|row| row.symbol == *symbol)?;
    let Some(expiry) = expiry else {
        return Some((row, Leg::Spot));
    };
    let slot = header.rows[row]
        .futures
        .iter()
        .position(|future| future.expiry == *expiry)?;
    Some((row, Leg::ALL[slot + 1]))
}

fn matrix_cell(frame: &MatrixFrame<'_>, field: Field, leg: Leg, row: usize) -> Option<Value> {
    match field {
        Field::Column(Column::Price(price)) => price_of(frame, leg, price, row).map(Value::Price),
        Field::Column(Column::Quantity(quantity)) => {
            quantity_of(frame, leg, quantity, row).map(Value::Quantity)
        }
        Field::Depth => Some(Value::Depth(
            (0..DEPTH_LEVELS)
                .map(|level| Level {
                    bid_price: frame.depth_price(leg, BookSide::Bid, level, row),
                    bid_qty: frame.depth_quantity(leg, BookSide::Bid, level, row),
                    bid_orders: frame
                        .depth_orders(leg, BookSide::Bid, level, row)
                        .map(u64::from),
                    ask_price: frame.depth_price(leg, BookSide::Ask, level, row),
                    ask_qty: frame.depth_quantity(leg, BookSide::Ask, level, row),
                    ask_orders: frame
                        .depth_orders(leg, BookSide::Ask, level, row)
                        .map(u64::from),
                })
                .collect(),
        )),
        Field::SpotPrice | Field::Vix => None,
    }
}
