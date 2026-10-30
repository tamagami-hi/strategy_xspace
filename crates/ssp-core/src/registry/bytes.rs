use crate::archive::framing::LENGTH_PREFIX;
use crate::archive::wire::{Wire, array};
use crate::registry::error::BadRecord;

pub const MAGIC: &[u8; 6] = b"SSPREG";
pub const FORMAT_VERSION: u16 = 1;
pub const HEADER_LEN: usize = 16;
pub const MAX_PAYLOAD_LEN: u32 = 1 << 20;
const CRC_LEN: usize = 4;
const VERSION_END: usize = MAGIC.len() + 2;

pub struct Encoder<'a> {
    out: &'a mut Vec<u8>,
}

impl Encoder<'_> {
    pub fn u8(&mut self, value: u8) -> &mut Self {
        self.out.push(value);
        self
    }

    pub fn u32(&mut self, value: u32) -> &mut Self {
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn u64(&mut self, value: u64) -> &mut Self {
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn i64(&mut self, value: i64) -> &mut Self {
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn f64(&mut self, value: f64) -> &mut Self {
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn string(&mut self, value: &str) -> &mut Self {
        self.u64(value.len() as u64);
        self.out.extend_from_slice(value.as_bytes());
        self
    }

    pub fn u32s(&mut self, values: &[u32]) -> &mut Self {
        self.u64(values.len() as u64);
        for value in values {
            self.u32(*value);
        }
        self
    }
}

pub fn push_record(out: &mut Vec<u8>, kind: u8, payload: impl FnOnce(&mut Encoder<'_>)) {
    let start = out.len();
    let body = start + LENGTH_PREFIX;
    out.extend_from_slice(&[0; LENGTH_PREFIX]);
    out.push(kind);
    payload(&mut Encoder { out: &mut *out });
    let length = (out.len() - body) as u32;
    out[start..body].copy_from_slice(&length.to_le_bytes());
    let crc = crc32c::crc32c(&out[body..]);
    out.extend_from_slice(&crc.to_le_bytes());
}

pub fn header(created_unix_ms: u64) -> [u8; HEADER_LEN] {
    let mut bytes = [0u8; HEADER_LEN];
    bytes[..MAGIC.len()].copy_from_slice(MAGIC);
    bytes[MAGIC.len()..VERSION_END].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes[VERSION_END..].copy_from_slice(&created_unix_ms.to_le_bytes());
    bytes
}

pub fn read_header(bytes: &[u8]) -> Result<u64, BadRecord> {
    let mut wire = Wire::new(bytes);
    if wire.take(MAGIC.len()).ok() != Some(MAGIC.as_slice()) {
        return Err(BadRecord::Magic);
    }
    let version = wire.u16().map_err(|_| BadRecord::Field("format_version"))?;
    if version != FORMAT_VERSION {
        return Err(BadRecord::FormatVersion(version));
    }
    wire.u64().map_err(|_| BadRecord::Field("created_unix_ms"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Framed<'a> {
    End,
    Torn,
    Bad(BadRecord),
    Record {
        kind: u8,
        payload: &'a [u8],
        next: usize,
    },
}

pub fn frame_at(bytes: &[u8], offset: usize) -> Framed<'_> {
    let rest = &bytes[offset..];
    if rest.is_empty() {
        return Framed::End;
    }
    if rest.len() < LENGTH_PREFIX {
        return Framed::Torn;
    }
    let length = u32::from_le_bytes(array(&rest[..LENGTH_PREFIX]));
    if length == 0 || length > MAX_PAYLOAD_LEN {
        return Framed::Bad(BadRecord::Length(length));
    }
    let body_end = LENGTH_PREFIX + length as usize;
    if rest.len() < body_end + CRC_LEN {
        return Framed::Torn;
    }
    let body = &rest[LENGTH_PREFIX..body_end];
    let stored = u32::from_le_bytes(array(&rest[body_end..body_end + CRC_LEN]));
    let computed = crc32c::crc32c(body);
    if stored != computed {
        return Framed::Bad(BadRecord::Crc { stored, computed });
    }
    Framed::Record {
        kind: body[0],
        payload: &body[1..],
        next: offset + body_end + CRC_LEN,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/bytes.rs"]
mod tests;
