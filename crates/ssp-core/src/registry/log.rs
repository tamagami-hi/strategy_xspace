use crate::registry::bytes::{Framed, HEADER_LEN, frame_at, read_header};
use crate::registry::error::BadRecord;
use crate::registry::record::{AttributeRecord, Batch, KeyRecord, Record};
use crate::registry::table::Registry;
use std::mem;

pub const LOG_FILE: &str = "registry.v1.log";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tail {
    Clean,
    Unfinished { offset: u64, records: u64 },
    Torn { offset: u64 },
    Refused { offset: u64, error: BadRecord },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecordCounts {
    pub key: u64,
    pub day: u64,
    pub attribute: u64,
}

#[derive(Debug, Clone)]
pub struct LogRead {
    pub created_unix_ms: Option<u64>,
    pub length: u64,
    pub committed: u64,
    pub batches: Vec<Batch>,
    pub records: RecordCounts,
    pub registry: Registry,
    pub tail: Tail,
}

#[derive(Default)]
struct Pending {
    keys: Vec<KeyRecord>,
    attributes: Vec<AttributeRecord>,
}

impl Pending {
    fn take(&mut self, record: Record) -> Option<Batch> {
        match record {
            Record::Key(key) => self.keys.push(key),
            Record::Attribute(attribute) => self.attributes.push(attribute),
            Record::Day(day) => {
                return Some(Batch {
                    keys: mem::take(&mut self.keys),
                    attributes: mem::take(&mut self.attributes),
                    day,
                });
            }
        }
        None
    }

    fn tail(&self, committed: u64) -> Tail {
        match (self.keys.len() + self.attributes.len()) as u64 {
            0 => Tail::Clean,
            records => Tail::Unfinished {
                offset: committed,
                records,
            },
        }
    }
}

pub fn read_log(bytes: &[u8]) -> LogRead {
    let mut read = LogRead {
        created_unix_ms: None,
        length: bytes.len() as u64,
        committed: 0,
        batches: Vec::new(),
        records: RecordCounts::default(),
        registry: Registry::default(),
        tail: Tail::Torn { offset: 0 },
    };
    if bytes.len() < HEADER_LEN {
        return read;
    }
    match read_header(&bytes[..HEADER_LEN]) {
        Ok(created) => read.created_unix_ms = Some(created),
        Err(error) => {
            read.tail = Tail::Refused { offset: 0, error };
            return read;
        }
    }
    read.committed = HEADER_LEN as u64;
    let mut pending = Pending::default();
    let mut offset = HEADER_LEN;
    let tail = loop {
        let at = offset as u64;
        let (kind, payload, next) = match frame_at(bytes, offset) {
            Framed::End => break pending.tail(read.committed),
            Framed::Torn => break Tail::Torn { offset: at },
            Framed::Bad(error) => break Tail::Refused { offset: at, error },
            Framed::Record {
                kind,
                payload,
                next,
            } => (kind, payload, next),
        };
        let checked = Record::decode(kind, payload)
            .and_then(|record| read.registry.apply(&record).map(|()| record));
        match checked {
            Ok(record) => {
                if let Some(batch) = pending.take(record) {
                    read.records.key += batch.keys.len() as u64;
                    read.records.attribute += batch.attributes.len() as u64;
                    read.records.day += 1;
                    read.batches.push(batch);
                    read.committed = next as u64;
                }
            }
            Err(error) => break Tail::Refused { offset: at, error },
        }
        offset = next;
    };
    read.registry.discard_unfinished();
    read.tail = tail;
    read
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/log.rs"]
mod tests;
