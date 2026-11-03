use super::Error;
use super::block::{Block, Kind};
use super::codec::Codec;
use super::layout::{Layout, Orientation, check_buffers};
use crate::archive::wire::{Wire, array};

const HEADER_LEN: usize = 44;
const MAGIC: &[u8; 8] = b"SSPXBLK\0";
const VERSION: u16 = 1;

impl Block {
    pub fn encode(&self, codec: Codec, limit: usize) -> Result<Vec<u8>, Error> {
        let capacity = HEADER_LEN
            .checked_add(codec.bound(self.raw.len()))
            .ok_or(Error::Length)?;
        check_buffers(
            self.raw.len().checked_add(capacity).ok_or(Error::Length)?,
            limit,
        )?;
        let mut bytes = vec![0; capacity];
        let compressed_len = codec.encode_into(&self.raw, &mut bytes[HEADER_LEN..])?;
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..10].copy_from_slice(&VERSION.to_le_bytes());
        bytes[10] = codec.code();
        bytes[11] = self.layout.orientation().code();
        bytes[12] = self.kind.code();
        for (offset, value) in [
            (16, self.layout.capacity()),
            (20, self.layout.seconds()),
            (24, self.layout.securities()),
            (
                28,
                u32::try_from(self.raw.len()).map_err(|_| Error::Length)?,
            ),
            (
                32,
                u32::try_from(compressed_len).map_err(|_| Error::Length)?,
            ),
            (36, crc32c::crc32c(&self.raw)),
        ] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let checksum = crc32c::crc32c(&bytes[..40]);
        bytes[40..44].copy_from_slice(&checksum.to_le_bytes());
        bytes.truncate(HEADER_LEN + compressed_len);
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8], limit: usize) -> Result<Self, Error> {
        let header = bytes.get(..HEADER_LEN).ok_or(Error::Length)?;
        if crc32c::crc32c(&header[..40]) != u32::from_le_bytes(array(&header[40..44])) {
            return Err(Error::Checksum);
        }
        let mut wire = Wire::new(header);
        let short = |_| Error::Length;
        if wire.take(8).map_err(short)? != MAGIC || wire.u16().map_err(short)? != VERSION {
            return Err(Error::Header);
        }
        let codec = Codec::parse(wire.u8().map_err(short)?)?;
        let orientation = Orientation::parse(wire.u8().map_err(short)?)?;
        let kind = Kind::parse(wire.u8().map_err(short)?)?;
        if wire.take(3).map_err(short)? != [0, 0, 0] {
            return Err(Error::Header);
        }
        let layout = Layout::new(
            wire.u32().map_err(short)?,
            wire.u32().map_err(short)?,
            wire.u32().map_err(short)?,
            orientation,
            limit,
        )?;
        let raw_len = wire.u32().map_err(short)? as usize;
        let compressed_len = wire.u32().map_err(short)? as usize;
        let checksum = wire.u32().map_err(short)?;
        if raw_len != layout.raw_len()
            || compressed_len == 0
            || compressed_len > codec.bound(raw_len)
            || HEADER_LEN.checked_add(compressed_len) != Some(bytes.len())
        {
            return Err(Error::Length);
        }
        check_buffers(
            bytes.len().checked_add(raw_len).ok_or(Error::Length)?,
            limit,
        )?;
        let mut raw = vec![0; raw_len];
        codec.decode_into(&bytes[HEADER_LEN..], &mut raw)?;
        if crc32c::crc32c(&raw) != checksum {
            return Err(Error::Checksum);
        }
        Self::from_raw(layout, kind, raw)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/wire.rs"]
mod tests;
