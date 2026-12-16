use super::Error;
use super::block::Block;
use crate::archive::error::DayError;
use crate::instrument::{DayKeys, DayKeysError, KeyError};
use std::mem::size_of;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GridError {
    #[error(transparent)]
    Day(#[from] DayError),
    #[error("{0} has no classifier row, so it has no key")]
    Unclassified(String),
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error(transparent)]
    DayKeys(#[from] DayKeysError),
    #[error("the stored source disagrees with its day.json: {0}")]
    Manifest(String),
    #[error("the captured grid is not strictly increasing within its IST date")]
    Grid,
    #[error(transparent)]
    Block(#[from] Error),
}

impl GridError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Day(_) => "day",
            Self::Unclassified(_) => "unclassified",
            Self::Key(_) => "key",
            Self::DayKeys(_) => "day_keys",
            Self::Manifest(_) => "manifest",
            Self::Grid => "grid",
            Self::Block(_) => "block",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixRowSlots {
    pub symbol: String,
    pub spot: u32,
    pub futures: Vec<(Date, u32)>,
}

impl MatrixRowSlots {
    pub fn future(&self, position: usize) -> Option<(Date, u32)> {
        self.futures.get(position).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Axis {
    Chain {
        expiry: Date,
        strikes: Vec<i64>,
        slots: Vec<u32>,
    },
    Matrix(Vec<MatrixRowSlots>),
}

impl Axis {
    pub fn strikes(&self) -> Option<&[i64]> {
        match self {
            Self::Chain { strikes, .. } => Some(strikes),
            Self::Matrix(_) => None,
        }
    }
    pub fn expiry(&self) -> Option<Date> {
        match self {
            Self::Chain { expiry, .. } => Some(*expiry),
            Self::Matrix(_) => None,
        }
    }
    pub fn rows(&self) -> Option<&[MatrixRowSlots]> {
        match self {
            Self::Matrix(rows) => Some(rows),
            Self::Chain { .. } => None,
        }
    }
    pub fn slots(&self) -> impl Iterator<Item = u32> + '_ {
        let (slots, rows): (&[u32], &[MatrixRowSlots]) = match self {
            Self::Chain { slots, .. } => (slots, &[]),
            Self::Matrix(rows) => (&[], rows),
        };
        slots.iter().copied().chain(rows.iter().flat_map(|row| {
            std::iter::once(row.spot).chain(row.futures.iter().map(|(_, slot)| *slot))
        }))
    }

    pub(super) fn heap_bytes(&self) -> usize {
        match self {
            Self::Chain { strikes, slots, .. } => {
                strikes.capacity() * size_of::<i64>() + slots.capacity() * size_of::<u32>()
            }
            Self::Matrix(rows) => {
                rows.capacity() * size_of::<MatrixRowSlots>()
                    + rows
                        .iter()
                        .map(|row| {
                            row.symbol.capacity()
                                + row.futures.capacity() * size_of::<(Date, u32)>()
                        })
                        .sum::<usize>()
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Identity {
    pub qualifier: String,
    pub date: Date,
    pub axis_untrusted: bool,
    pub duplicates: u64,
    pub refused_frames: u64,
}

#[derive(Debug)]
pub(super) struct Capture {
    pub timestamp_ms: u64,
    pub second: u32,
    pub axis: u32,
}

#[derive(Debug)]
pub struct SourceGrid {
    pub(super) identity: Identity,
    pub(super) captures: Vec<Capture>,
    pub(super) axes: Vec<Axis>,
    pub(super) keys: DayKeys,
    pub(super) lots: Vec<Option<u32>>,
    pub(super) presence: Vec<u8>,
}

impl SourceGrid {
    pub fn source(&self) -> &str {
        &self.identity.qualifier
    }
    pub fn date(&self) -> Date {
        self.identity.date
    }
    pub fn axis_untrusted(&self) -> bool {
        self.identity.axis_untrusted
    }
    pub fn duplicates(&self) -> u64 {
        self.identity.duplicates
    }
    pub fn refused_frames(&self) -> u64 {
        self.identity.refused_frames
    }
    pub fn len(&self) -> usize {
        self.captures.len()
    }
    pub fn is_empty(&self) -> bool {
        self.captures.is_empty()
    }
    pub fn keys(&self) -> &DayKeys {
        &self.keys
    }
    pub fn lot(&self, slot: u32) -> Option<u32> {
        self.lots.get(slot as usize).copied().flatten()
    }

    pub fn captured(&self) -> Vec<(u32, u64)> {
        self.captures
            .iter()
            .map(|capture| (capture.second, capture.timestamp_ms))
            .collect()
    }

    pub fn bounds(&self) -> Option<(u32, u32)> {
        Some((self.captures.first()?.second, self.captures.last()?.second))
    }

    pub fn timestamp_ms(&self, second: u32) -> Option<u64> {
        self.capture(second).map(|capture| capture.timestamp_ms)
    }

    pub fn axis(&self, second: u32) -> Option<&Axis> {
        self.axes.get(self.capture(second)?.axis as usize)
    }

    pub fn present(&self, slot: u32, second: u32) -> bool {
        let Some((first, last)) = self.bounds() else {
            return false;
        };
        if !(first..=last).contains(&second) {
            return false;
        }
        let bit = (second - first) as usize;
        self.presence_bitmap(slot)
            .is_some_and(|mask| mask[bit / 8] & (1 << (bit % 8)) != 0)
    }

    pub fn presence_bitmap(&self, slot: u32) -> Option<&[u8]> {
        let slot = slot as usize;
        if slot >= self.keys.len() {
            return None;
        }
        let stride = self.stride();
        self.presence.get(slot * stride..(slot + 1) * stride)
    }

    pub fn mask_block(&self, first: u32, mut block: Block) -> Result<Block, GridError> {
        let layout = block.layout();
        if layout.securities() as usize != self.keys.len() {
            return Err(Error::Dimensions.into());
        }
        let (start, last) = self.bounds().ok_or(Error::Index)?;
        let end = first.checked_add(layout.seconds()).ok_or(Error::Index)?;
        if first < start || end > last + 1 {
            return Err(Error::Index.into());
        }
        for security in 0..layout.securities() {
            for second in 0..layout.seconds() {
                if !self.present(security, first + second) {
                    let offset = layout.value_offset(security, second)?;
                    let physical = (offset - layout.mask_len()) / 8;
                    block.raw[physical / 8] &= !(1 << (physical % 8));
                    block.raw[offset..offset + 8].fill(0);
                }
            }
        }
        Ok(block)
    }

    pub fn heap_bytes(&self) -> usize {
        size_of::<Self>()
            + self.identity.qualifier.capacity()
            + self.captures.capacity() * size_of::<Capture>()
            + self.axes.capacity() * size_of::<Axis>()
            + self.axes.iter().map(Axis::heap_bytes).sum::<usize>()
            + self.keys.heap_bytes()
            + self.lots.capacity() * size_of::<Option<u32>>()
            + self.presence.capacity()
    }

    pub(super) fn complete(mut self, limit: usize) -> Result<Self, GridError> {
        let stride = self.stride();
        let bytes = self.keys.len().checked_mul(stride).ok_or(Error::Length)?;
        super::layout::check_buffers(
            self.heap_bytes().checked_add(bytes).ok_or(Error::Length)?,
            limit,
        )?;
        let mut presence = vec![0; bytes];
        if let Some((first, _)) = self.bounds() {
            for capture in &self.captures {
                for slot in self.axes[capture.axis as usize].slots() {
                    let bit = (capture.second - first) as usize;
                    presence[slot as usize * stride + bit / 8] |= 1 << (bit % 8);
                }
            }
        }
        self.presence = presence;
        Ok(self)
    }

    fn capture(&self, second: u32) -> Option<&Capture> {
        let position = self
            .captures
            .binary_search_by_key(&second, |capture| capture.second)
            .ok()?;
        self.captures.get(position)
    }

    pub(super) fn stride(&self) -> usize {
        self.bounds()
            .map_or(0, |(first, last)| ((last - first + 1) as usize).div_ceil(8))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/grid.rs"]
mod tests;
