use super::columns;
use super::table::SpanTable;
use crc32c::crc32c;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use time::PrimitiveDateTime;

pub const VERSION: &str = "v1";
const MAGIC: [u8; 8] = *b"SSPSPAN1";
const COMPRESSION_LEVEL: i32 = 3;
const WORD_BYTES: usize = 4;

#[derive(Debug, thiserror::Error)]
pub enum CompactError {
    #[error("it is not a compact table of {VERSION}")]
    NotATable,
    #[error("it was made from another file")]
    OtherSource,
    #[error("its bytes are damaged")]
    Damaged,
    #[error("it could not be compressed: {0}")]
    Compress(io::Error),
}

#[derive(Serialize, Deserialize)]
struct Index {
    source_sha256: String,
    created: PrimitiveDateTime,
    blocks: Vec<Block>,
}

#[derive(Serialize, Deserialize)]
struct Block {
    symbol: String,
    bytes: usize,
    raw_bytes: usize,
    crc32c: u32,
}

pub fn encode(table: &SpanTable, source_sha256: &str) -> Result<Vec<u8>, CompactError> {
    let mut blocks = Vec::new();
    let mut body = Vec::new();
    for (symbol, commodity) in &table.commodities {
        let raw = columns::encode(commodity);
        let packed =
            zstd::bulk::compress(&raw, COMPRESSION_LEVEL).map_err(CompactError::Compress)?;
        blocks.push(Block {
            symbol: symbol.clone(),
            bytes: packed.len(),
            raw_bytes: raw.len(),
            crc32c: crc32c(&packed),
        });
        body.extend(packed);
    }
    let index = Index {
        source_sha256: source_sha256.to_string(),
        created: table.created,
        blocks,
    };
    let index = serde_json::to_vec(&index).map_err(|error| CompactError::Compress(error.into()))?;
    let length = u32::try_from(index.len()).map_err(|_| CompactError::Damaged)?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend(length.to_le_bytes());
    bytes.extend(crc32c(&index).to_le_bytes());
    bytes.extend(index);
    bytes.extend(body);
    Ok(bytes)
}

fn word(bytes: &mut &[u8]) -> Result<u32, CompactError> {
    let (word, rest) = bytes
        .split_first_chunk::<WORD_BYTES>()
        .ok_or(CompactError::Damaged)?;
    *bytes = rest;
    Ok(u32::from_le_bytes(*word))
}

fn taken<'a>(bytes: &mut &'a [u8], count: usize) -> Result<&'a [u8], CompactError> {
    let (taken, rest) = bytes.split_at_checked(count).ok_or(CompactError::Damaged)?;
    *bytes = rest;
    Ok(taken)
}

pub fn decode(
    bytes: &[u8],
    source_sha256: &str,
    wanted: &BTreeSet<String>,
) -> Result<SpanTable, CompactError> {
    let mut rest = bytes.strip_prefix(&MAGIC).ok_or(CompactError::NotATable)?;
    let length = word(&mut rest)? as usize;
    let checksum = word(&mut rest)?;
    let index = taken(&mut rest, length)?;
    if crc32c(index) != checksum {
        return Err(CompactError::Damaged);
    }
    let index: Index = serde_json::from_slice(index).map_err(|_| CompactError::Damaged)?;
    if index.source_sha256 != source_sha256 {
        return Err(CompactError::OtherSource);
    }
    let mut commodities = BTreeMap::new();
    for block in index.blocks {
        let packed = taken(&mut rest, block.bytes)?;
        if !wanted.contains(&block.symbol) {
            continue;
        }
        if crc32c(packed) != block.crc32c {
            return Err(CompactError::Damaged);
        }
        let raw =
            zstd::bulk::decompress(packed, block.raw_bytes).map_err(|_| CompactError::Damaged)?;
        commodities.insert(block.symbol, columns::decode(&raw)?);
    }
    Ok(SpanTable {
        created: index.created,
        commodities,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/compact.rs"]
mod tests;
