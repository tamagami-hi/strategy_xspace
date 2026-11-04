use super::Error;
use super::block::{Block, Kind};
use super::column::{ColumnWriter, Encoding, Shape};
use super::grid::{GridError, SourceGrid};
use super::layout::check_buffers;
use super::manifest::{Artifact, ManifestError, Provenance, SourceManifest};
use super::publication::Build;
use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::{Column, PriceField, Side, WIRE_ORDER};
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::plan::files_of_day;
use crate::archive::chain::scan::ChainFormat;
use crate::archive::cursor::Cursor;
use crate::archive::error::DayError;
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying};
use crate::archive::order::FrameRef;
use crate::archive::segment::SegmentScan;
use crate::registry::table::Registry;
use std::collections::BTreeMap;

const ENVELOPE_BYTES: usize = 44;
const CHAIN_LEADING_IDS: usize = 2;

#[derive(Debug, thiserror::Error)]
pub enum TranscodeError {
    #[error(transparent)]
    Day(#[from] DayError),
    #[error(transparent)]
    Grid(#[from] GridError),
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error(transparent)]
    Block(#[from] Error),
    #[error("the frame's width disagrees with its axis")]
    Axis,
    #[error("the transcode was stopped before it finished")]
    Stopped,
}

impl TranscodeError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Day(_) => "day",
            Self::Grid(_) => "grid",
            Self::Manifest(_) => "manifest",
            Self::Block(_) => "block",
            Self::Axis => "axis",
            Self::Stopped => "stopped",
        }
    }
}

pub struct Job<'a> {
    pub build: &'a Build,
    pub encoding: Encoding,
    pub limit: usize,
    pub stop: &'a (dyn Fn() -> bool + Sync),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    pub segment: usize,
    pub entry: usize,
    pub capture: usize,
    pub second: u32,
}

pub(super) trait Frames {
    type Field: Copy;

    fn describe(field: Self::Field) -> (String, Kind);
    fn rewind(&mut self);
    fn project(
        &mut self,
        place: Place,
        fields: &[Self::Field],
        blocks: &mut [Block],
    ) -> Result<(), TranscodeError>;
}

pub fn transcode_chain(
    job: &Job<'_>,
    underlying: Underlying,
    registry: &Registry,
) -> Result<(String, SourceManifest), TranscodeError> {
    let files = files_of_day(job.build.archive(), underlying, job.build.date())?;
    let axes = scan_day_axes(&files);
    let grid = SourceGrid::chain(&axes, registry, job.limit)?;
    let provenance = captured(job, &files.segments, &axes.scan().segments)?;
    let mut frames = ChainFrames::new(&files, &axes, &grid)?;
    let (artifacts, emitted) =
        write_source(job, &grid, &axes.scan().kept, &WIRE_ORDER, &mut frames)?;
    let manifest = SourceManifest::new(&grid, provenance, artifacts, emitted)?;
    Ok((grid.source().to_string(), manifest))
}

pub(super) fn captured<H>(
    job: &Job<'_>,
    files: &[SegmentFile],
    scans: &[SegmentScan<H>],
) -> Result<Vec<Provenance>, ManifestError> {
    files
        .iter()
        .zip(scans)
        .map(|(file, scan)| Provenance::capture(job.build.archive(), file, scan))
        .collect()
}

pub(super) fn write_source<S: Frames>(
    job: &Job<'_>,
    grid: &SourceGrid,
    kept: &[FrameRef],
    fields: &[S::Field],
    frames: &mut S,
) -> Result<(BTreeMap<String, Artifact>, u64), TranscodeError> {
    let mut artifacts = BTreeMap::new();
    for (name, bytes) in [
        ("grid.bin", grid.grid_bytes()?),
        ("ts_ms.col", grid.time_bytes()?),
        ("securities.bin", grid.security_bytes()?),
    ] {
        let artifact = job.build.write_file(grid.source(), name, &bytes[..])?;
        artifacts.insert(name.to_string(), artifact);
    }
    let Some(shape) = Shape::of(grid) else {
        return Ok((artifacts, 0));
    };
    let mut emitted = 0;
    for group in fields.chunks(fields_per_pass(job, grid, shape)?) {
        emitted = pass(job, grid, kept, shape, group, frames, &mut artifacts)?;
    }
    Ok((artifacts, emitted))
}

fn fields_per_pass(job: &Job<'_>, grid: &SourceGrid, shape: Shape) -> Result<usize, Error> {
    let raw = shape.layout(job.encoding, 0, job.limit)?.raw_len();
    let encoded = ENVELOPE_BYTES + job.encoding.codec.bound(raw);
    let held = grid.heap_bytes() + encoded;
    check_buffers(held + raw, job.limit)?;
    Ok((job.limit - held) / raw)
}

fn pass<S: Frames>(
    job: &Job<'_>,
    grid: &SourceGrid,
    kept: &[FrameRef],
    shape: Shape,
    fields: &[S::Field],
    frames: &mut S,
    artifacts: &mut BTreeMap<String, Artifact>,
) -> Result<u64, TranscodeError> {
    frames.rewind();
    let mut names = Vec::with_capacity(fields.len());
    let mut writers = Vec::with_capacity(fields.len());
    for field in fields {
        let (name, kind) = S::describe(*field);
        writers.push(ColumnWriter::create(
            job.build,
            grid.source(),
            &name,
            job.encoding,
            shape,
            kind,
        )?);
        names.push(format!("{name}.col"));
    }
    let mut emitted = 0;
    for index in 0..shape.blocks(job.encoding.capacity) {
        if (job.stop)() {
            return Err(TranscodeError::Stopped);
        }
        let layout = shape.layout(job.encoding, index, job.limit)?;
        let mut blocks: Vec<Block> = writers
            .iter()
            .map(|writer| Block::blank(layout, writer.kind()))
            .collect();
        let start = shape.first + index * job.encoding.capacity;
        for place in places(grid, kept, start, layout.seconds()) {
            frames.project(place, fields, &mut blocks)?;
            emitted += 1;
        }
        for (writer, block) in writers.iter_mut().zip(&blocks) {
            writer.push(block, job.limit)?;
        }
    }
    for (name, writer) in names.into_iter().zip(writers) {
        artifacts.insert(name, writer.finish()?);
    }
    Ok(emitted)
}

fn places(grid: &SourceGrid, kept: &[FrameRef], start: u32, seconds: u32) -> Vec<Place> {
    let first = grid.captures.partition_point(|at| at.second < start);
    let last = grid
        .captures
        .partition_point(|at| at.second < start + seconds);
    let mut places: Vec<Place> = (first..last)
        .map(|capture| Place {
            segment: kept[capture].segment,
            entry: kept[capture].entry,
            capture,
            second: grid.captures[capture].second - start,
        })
        .collect();
    places.sort_unstable_by_key(|place| (place.segment, place.entry));
    places
}

pub(super) fn securities_of(
    grid: &SourceGrid,
    ids: impl Iterator<Item = u32>,
) -> Result<Vec<u32>, GridError> {
    ids.map(|id| {
        grid.ids()
            .binary_search(&id)
            .map(|position| position as u32)
            .map_err(|_| GridError::Identity(format!("{} SID {id}", grid.source())))
    })
    .collect()
}

struct ChainFrames<'a> {
    files: &'a ChainDayFiles,
    axes: &'a DayAxes,
    grid: &'a SourceGrid,
    securities: Vec<Vec<u32>>,
    cursors: Vec<Cursor<'a, ChainFormat>>,
}

impl<'a> ChainFrames<'a> {
    fn new(
        files: &'a ChainDayFiles,
        axes: &'a DayAxes,
        grid: &'a SourceGrid,
    ) -> Result<Self, TranscodeError> {
        let securities = grid
            .axes
            .iter()
            .map(|axis| securities_of(grid, axis.ids()))
            .collect::<Result<_, _>>()?;
        let mut frames = Self {
            files,
            axes,
            grid,
            securities,
            cursors: Vec::new(),
        };
        frames.rewind();
        Ok(frames)
    }
}

impl Frames for ChainFrames<'_> {
    type Field = Column;

    fn describe(field: Column) -> (String, Kind) {
        let kind = if field.is_price() {
            Kind::Price
        } else {
            Kind::Quantity
        };
        (field.name().to_string(), kind)
    }

    fn rewind(&mut self) {
        let (underlying, date) = (self.files.underlying, self.files.date);
        self.cursors = self
            .files
            .segments
            .iter()
            .zip(&self.axes.scan().segments)
            .map(|(file, scan)| Cursor::new(file, scan, ChainFormat { underlying, date }))
            .collect();
    }

    fn project(
        &mut self,
        place: Place,
        fields: &[Column],
        blocks: &mut [Block],
    ) -> Result<(), TranscodeError> {
        let located = self.cursors[place.segment].frame(place.entry)?;
        let frame = ChainFrame::validated(located.payload, located.header, located.entry.width);
        let axis = self.grid.captures[place.capture].axis as usize;
        let securities = &self.securities[axis];
        if securities.len() != CHAIN_LEADING_IDS + 2 * frame.width() {
            return Err(TranscodeError::Axis);
        }
        for (field, block) in fields.iter().zip(blocks.iter_mut()) {
            project_chain(&frame, securities, place.second, *field, block)?;
        }
        Ok(())
    }
}

fn project_chain(
    frame: &ChainFrame<'_>,
    securities: &[u32],
    second: u32,
    field: Column,
    block: &mut Block,
) -> Result<(), Error> {
    if field == Column::Price(PriceField::Ltp) {
        block.set_price(securities[0], second, frame.spot())?;
        block.set_price(securities[1], second, frame.vix())?;
    }
    for strike in 0..frame.width() {
        for (slot, side) in [Side::Call, Side::Put].into_iter().enumerate() {
            let security = securities[CHAIN_LEADING_IDS + 2 * strike + slot];
            match field {
                Column::Price(price) => {
                    block.set_price(security, second, frame.price(side, price, strike))?
                }
                Column::Quantity(quantity) => {
                    block.set_quantity(security, second, frame.quantity(side, quantity, strike))?
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/transcode.rs"]
pub(crate) mod tests;
