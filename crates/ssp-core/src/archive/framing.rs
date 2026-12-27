use serde::Serialize;
use std::io::{self, ErrorKind, Read};

pub const LENGTH_PREFIX: usize = 4;
const CHUNK: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TornTail {
    pub offset: u64,
    pub declared_len: Option<u32>,
    pub available: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    pub offset: u64,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'a> {
    Record(Record<'a>),
    Torn(TornTail),
    End,
}

pub struct Framer<R> {
    reader: R,
    payload: Vec<u8>,
    consumed: u64,
    longest: u32,
}

impl<R: Read> Framer<R> {
    pub fn new(reader: R) -> Self {
        Self::of_records_up_to(u32::MAX, reader)
    }

    pub fn of_records_up_to(longest: u32, reader: R) -> Self {
        Self {
            reader,
            payload: Vec::new(),
            consumed: 0,
            longest,
        }
    }

    pub fn consumed(&self) -> u64 {
        self.consumed
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn next_step(&mut self) -> io::Result<Step<'_>> {
        let offset = self.consumed;
        let mut prefix = [0u8; LENGTH_PREFIX];
        let got = fill(&mut self.reader, &mut prefix)?;
        self.consumed += got as u64;
        if got == 0 {
            return Ok(Step::End);
        }
        if got < LENGTH_PREFIX {
            return Ok(Step::Torn(TornTail {
                offset,
                declared_len: None,
                available: got as u64,
            }));
        }
        let declared = u32::from_le_bytes(prefix);
        if declared > self.longest {
            return Ok(Step::Torn(TornTail {
                offset,
                declared_len: Some(declared),
                available: LENGTH_PREFIX as u64,
            }));
        }
        let got = self.fill_payload(declared as usize)?;
        self.consumed += got as u64;
        if got < declared as usize {
            return Ok(Step::Torn(TornTail {
                offset,
                declared_len: Some(declared),
                available: (LENGTH_PREFIX + got) as u64,
            }));
        }
        Ok(Step::Record(Record {
            offset,
            payload: &self.payload,
        }))
    }

    fn fill_payload(&mut self, len: usize) -> io::Result<usize> {
        self.payload.clear();
        let mut filled = 0;
        while filled < len {
            let end = filled + (len - filled).min(CHUNK);
            self.payload.resize(end, 0);
            filled += fill(&mut self.reader, &mut self.payload[filled..end])?;
            if filled < end {
                break;
            }
        }
        self.payload.truncate(filled);
        Ok(filled)
    }
}

fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/framing.rs"]
mod tests;
