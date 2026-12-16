use super::Error;
use super::grid::{GridError, SourceGrid};
use super::grid_file::{closing, opening, prefix, put_count, short};
use crate::instrument::{DayKeys, InstrumentKey};

const KEYS_MAGIC: &[u8; 8] = b"SSPKEYS\0";

pub(super) type ReadKeys = (DayKeys, Vec<Option<u32>>, Vec<u8>);

impl SourceGrid {
    pub(super) fn key_bytes(&self) -> Result<Vec<u8>, GridError> {
        let mut bytes = prefix(KEYS_MAGIC);
        bytes.extend([0, 0]);
        put_count(&mut bytes, self.keys.len())?;
        put_count(&mut bytes, self.stride())?;
        for (key, lot) in self.keys.keys().iter().zip(&self.lots) {
            let text = key.to_string();
            let length = u16::try_from(text.len()).map_err(|_| Error::Length)?;
            bytes.extend(length.to_le_bytes());
            bytes.extend(text.as_bytes());
            bytes.push(u8::from(lot.is_some()));
            bytes.extend(lot.unwrap_or(0).to_le_bytes());
        }
        bytes.extend(&self.presence);
        Ok(bytes)
    }
}

pub(super) fn read_keys(bytes: &[u8]) -> Result<ReadKeys, GridError> {
    let mut wire = opening(bytes, KEYS_MAGIC)?;
    if wire.take(2).map_err(short)? != [0, 0] {
        return Err(Error::Header.into());
    }
    let count = wire.u32().map_err(short)? as usize;
    let stride = wire.u32().map_err(short)? as usize;
    let mut keys = Vec::with_capacity(count.min(wire.remaining() / 7));
    let mut lots = Vec::with_capacity(keys.capacity());
    for _ in 0..count {
        let length = wire.u16().map_err(short)?;
        let text = wire.take(usize::from(length)).map_err(short)?;
        let text = std::str::from_utf8(text).map_err(|_| Error::Header)?;
        keys.push(InstrumentKey::parse(text)?);
        let flag = wire.u8().map_err(short)?;
        let lot = wire.u32().map_err(short)?;
        lots.push(match (flag, lot) {
            (0, 0) => None,
            (1, lot) => Some(lot),
            _ => return Err(Error::Header.into()),
        });
    }
    let keys = DayKeys::from_keys(keys)?;
    let length = count.checked_mul(stride).ok_or(Error::Length)?;
    let presence = wire.take(length).map_err(short)?.to_vec();
    closing(&wire)?;
    Ok((keys, lots, presence))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/keys_file.rs"]
mod tests;
