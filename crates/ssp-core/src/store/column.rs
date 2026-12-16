use super::Error;
use super::block::{Block, Kind};
use super::codec::Codec;
use super::grid::SourceGrid;
use super::layout::{Layout, Orientation, check_buffers};
use super::manifest::{Artifact, ManifestError};
use super::publication::{ArtifactFile, Build};
use crate::archive::halt::{self, HALTED};
use crate::archive::wire::array;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;

const FOOTER_LEN: usize = 40;
const CHECKED_FOOTER: usize = FOOTER_LEN - 4;
const MAGIC: &[u8; 8] = b"SSPCOLF\0";
const VERSION: u16 = 1;
const CODEC_AT: usize = 10;
const SECONDS_IN_DAY: u32 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoding {
    pub capacity: u32,
    pub orientation: Orientation,
    pub codec: Codec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub securities: u32,
    pub first: u32,
    pub span: u32,
}

impl Shape {
    pub fn of(grid: &SourceGrid) -> Option<Self> {
        let (first, last) = grid.bounds()?;
        Some(Self {
            securities: grid.keys().len() as u32,
            first,
            span: last - first + 1,
        })
    }

    pub fn blocks(self, capacity: u32) -> u32 {
        self.span.div_ceil(capacity)
    }

    pub fn layout(self, encoding: Encoding, block: u32, limit: usize) -> Result<Layout, Error> {
        let start = block.checked_mul(encoding.capacity).ok_or(Error::Index)?;
        if start >= self.span {
            return Err(Error::Index);
        }
        Layout::new(
            encoding.capacity,
            (self.span - start).min(encoding.capacity),
            self.securities,
            encoding.orientation,
            limit,
        )
    }
}

pub(super) struct ColumnWriter {
    file: ArtifactFile,
    encoding: Encoding,
    shape: Shape,
    kind: Kind,
    offsets: Vec<u64>,
}

impl ColumnWriter {
    pub(super) fn create(
        build: &Build,
        source: &str,
        field: &str,
        encoding: Encoding,
        shape: Shape,
        kind: Kind,
    ) -> Result<Self, ManifestError> {
        Ok(Self {
            file: build.create(source, &format!("{field}.col"))?,
            encoding,
            shape,
            kind,
            offsets: vec![0],
        })
    }

    pub(super) fn kind(&self) -> Kind {
        self.kind
    }

    pub(super) fn push(&mut self, block: &Block, limit: usize) -> Result<(), ManifestError> {
        let index = (self.offsets.len() - 1) as u32;
        if block.kind() != self.kind
            || block.layout() != self.shape.layout(self.encoding, index, limit)?
        {
            return Err(Error::Dimensions.into());
        }
        self.file
            .write(&block.encode(self.encoding.codec, limit)?)?;
        self.offsets.push(self.file.bytes());
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<Artifact, ManifestError> {
        let blocks = (self.offsets.len() - 1) as u32;
        if blocks != self.shape.blocks(self.encoding.capacity) {
            return Err(Error::Dimensions.into());
        }
        let table: Vec<u8> = self
            .offsets
            .iter()
            .flat_map(|at| at.to_le_bytes())
            .collect();
        let mut footer = MAGIC.to_vec();
        footer.extend(VERSION.to_le_bytes());
        footer.extend([
            self.encoding.codec.code(),
            self.encoding.orientation.code(),
            self.kind.code(),
            0,
            0,
            0,
        ]);
        for value in [
            self.encoding.capacity,
            self.shape.securities,
            self.shape.first,
            self.shape.span,
            blocks,
        ] {
            footer.extend(value.to_le_bytes());
        }
        let checksum = crc32c::crc32c_append(crc32c::crc32c(&table), &footer);
        footer.extend(checksum.to_le_bytes());
        self.file.write(&table)?;
        self.file.write(&footer)?;
        self.file.finish()
    }
}

pub trait Bytes {
    fn size(&self) -> io::Result<u64>;
    fn fill(&self, at: u64, buffer: &mut [u8]) -> io::Result<()>;
}

impl Bytes for &[u8] {
    fn size(&self) -> io::Result<u64> {
        Ok(self.len() as u64)
    }

    fn fill(&self, at: u64, buffer: &mut [u8]) -> io::Result<()> {
        let from = at as usize;
        let found = self
            .get(from..from + buffer.len())
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        buffer.copy_from_slice(found);
        Ok(())
    }
}

impl Bytes for File {
    fn size(&self) -> io::Result<u64> {
        Ok(self.metadata()?.len())
    }

    fn fill(&self, at: u64, buffer: &mut [u8]) -> io::Result<()> {
        self.read_exact_at(buffer, at)
    }
}

#[derive(Debug)]
pub struct ColumnFile<B> {
    bytes: B,
    encoding: Encoding,
    shape: Shape,
    kind: Kind,
    offsets: Vec<u64>,
}

impl<B: Bytes> ColumnFile<B> {
    pub fn parse(bytes: B) -> Result<Self, Error> {
        let size = bytes.size().map_err(read)?;
        let footer_at = size.checked_sub(FOOTER_LEN as u64).ok_or(Error::Length)?;
        let mut footer = [0; FOOTER_LEN];
        bytes.fill(footer_at, &mut footer).map_err(read)?;
        let number = |at: usize| u32::from_le_bytes(array(&footer[at..at + 4]));
        if &footer[..8] != MAGIC
            || u16::from_le_bytes(array(&footer[8..10])) != VERSION
            || footer[13..16] != [0, 0, 0]
        {
            return Err(Error::Header);
        }
        let encoding = Encoding {
            capacity: number(16),
            orientation: Orientation::parse(footer[11])?,
            codec: Codec::parse(footer[10])?,
        };
        let kind = Kind::parse(footer[12])?;
        let shape = Shape {
            securities: number(20),
            first: number(24),
            span: number(28),
        };
        if !matches!(encoding.capacity, 1024 | 3600)
            || shape.securities == 0
            || shape.span == 0
            || shape.span > SECONDS_IN_DAY
            || number(32) != shape.blocks(encoding.capacity)
        {
            return Err(Error::Dimensions);
        }
        let table_len = (number(32) as u64 + 1) * 8;
        let table_at = footer_at.checked_sub(table_len).ok_or(Error::Length)?;
        let mut table = vec![0; table_len as usize];
        bytes.fill(table_at, &mut table).map_err(read)?;
        let checked = crc32c::crc32c_append(crc32c::crc32c(&table), &footer[..CHECKED_FOOTER]);
        if checked != number(CHECKED_FOOTER) {
            return Err(Error::Checksum);
        }
        let offsets: Vec<u64> = table
            .as_chunks::<8>()
            .0
            .iter()
            .map(|word| u64::from_le_bytes(*word))
            .collect();
        if offsets.first() != Some(&0)
            || offsets.last() != Some(&table_at)
            || offsets.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(Error::Length);
        }
        Ok(Self {
            bytes,
            encoding,
            shape,
            kind,
            offsets,
        })
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    pub(super) fn kind(&self) -> Kind {
        self.kind
    }

    pub fn place(&self, second: u32) -> Option<(u32, u32)> {
        let row = second.checked_sub(self.shape.first)?;
        (row < self.shape.span)
            .then(|| (row / self.encoding.capacity, row % self.encoding.capacity))
    }

    pub fn block(&self, index: u32, limit: usize) -> Result<Block, Error> {
        if halt::halted() {
            return Err(Error::Read(HALTED.to_string()));
        }
        let layout = self.shape.layout(self.encoding, index, limit)?;
        let from = self.offsets[index as usize];
        let length = (self.offsets[index as usize + 1] - from) as usize;
        check_buffers(length, limit)?;
        let mut bytes = vec![0; length];
        self.bytes.fill(from, &mut bytes).map_err(read)?;
        if bytes.get(CODEC_AT) != Some(&self.encoding.codec.code()) {
            return Err(Error::Header);
        }
        let block = Block::decode(&bytes, limit)?;
        if block.layout() != layout || block.kind() != self.kind {
            return Err(Error::Dimensions);
        }
        Ok(block)
    }
}

fn read(error: io::Error) -> Error {
    Error::Read(error.to_string())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/column.rs"]
mod tests;
