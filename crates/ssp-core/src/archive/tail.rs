use crate::archive::error::{FileError, FrameRefusal};
use crate::archive::framing::{Framer, LENGTH_PREFIX, Step};
use crate::archive::layout::SegmentFile;
use crate::archive::segment::{Format, FrameEntry};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;

const READ_AT_ONCE: usize = 1 << 18;
const LONGEST_RECORD: u32 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TailError {
    #[error("{0} is not there")]
    Vanished(String),
    #[error("{0} is no longer the file that was read before")]
    Replaced(String),
    #[error("{file} holds no record at byte {offset}")]
    NotARecord { file: String, offset: u64 },
    #[error("{file} is refused: {error}")]
    Refused { file: String, error: FileError },
}

pub struct Tail<F: Format> {
    file: SegmentFile,
    format: F,
    header: Option<F::Header>,
    opened: Option<File>,
    offset: u64,
    is_given_up: bool,
    refusals: BTreeMap<FrameRefusal, u64>,
}

impl<F: Format> Tail<F> {
    pub fn of(file: SegmentFile, format: F) -> Self {
        Self {
            file,
            format,
            header: None,
            opened: None,
            offset: 0,
            is_given_up: false,
            refusals: BTreeMap::new(),
        }
    }

    pub fn file(&self) -> &SegmentFile {
        &self.file
    }

    pub fn header(&self) -> Option<&F::Header> {
        self.header.as_ref()
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn refused_frames(&self) -> u64 {
        self.refusals.values().sum()
    }

    fn name(&self) -> String {
        self.file.relative.clone()
    }

    fn unread(&self, error: &io::Error) -> TailError {
        match error.kind() {
            ErrorKind::NotFound => TailError::Vanished(self.name()),
            _ => self.refused(FileError::Read(error.to_string())),
        }
    }

    fn refused(&self, error: FileError) -> TailError {
        TailError::Refused {
            file: self.name(),
            error,
        }
    }

    fn new_part(&mut self) -> Result<impl Read + use<F>, TailError> {
        let mut file = File::open(&self.file.path).map_err(|error| self.unread(&error))?;
        let told = |file: &File| file.metadata().map_err(|error| self.unread(&error));
        let held = told(&file)?;
        let before = self.opened.as_ref().map(told).transpose()?;
        let is_another = before.is_some_and(|before| before.ino() != held.ino());
        if is_another || held.len() < self.offset {
            return Err(TailError::Replaced(self.name()));
        }
        if self.opened.is_none() {
            self.opened = Some(file.try_clone().map_err(|error| self.unread(&error))?);
        }
        file.seek(SeekFrom::Start(self.offset))
            .map_err(|error| self.unread(&error))?;
        let new = file.take(held.len() - self.offset);
        Ok(BufReader::with_capacity(READ_AT_ONCE, new))
    }

    fn take(
        &mut self,
        payload: &[u8],
        visit: &mut impl FnMut(&FrameEntry, &[u8], &F::Header),
    ) -> Result<(), TailError> {
        let Some(header) = &self.header else {
            let header = self.format.parse_header(payload);
            let header = header.map_err(|error| self.refused(error))?;
            let checked = self.format.check_header(&header);
            checked.map_err(|error| self.refused(error))?;
            self.header = Some(header);
            return Ok(());
        };
        match self.format.validate(self.offset, payload, header) {
            Ok(entry) => visit(&entry, payload, header),
            Err(refusal) => *self.refusals.entry(refusal).or_insert(0) += 1,
        }
        Ok(())
    }

    pub fn read_on(
        &mut self,
        visit: &mut impl FnMut(&FrameEntry, &[u8], &F::Header),
    ) -> Result<(), TailError> {
        let new = self.new_part()?;
        if self.is_given_up {
            return Ok(());
        }
        let mut framer = Framer::of_records_up_to(LONGEST_RECORD, new);
        loop {
            match framer.next_step().map_err(|error| self.unread(&error))? {
                Step::Record(record) => {
                    self.take(record.payload, visit)?;
                    self.offset += (LENGTH_PREFIX + record.payload.len()) as u64;
                }
                Step::Torn(tail) if tail.declared_len > Some(LONGEST_RECORD) => {
                    self.is_given_up = true;
                    return Err(TailError::NotARecord {
                        file: self.name(),
                        offset: self.offset,
                    });
                }
                Step::Torn(_) | Step::End => return Ok(()),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/tail.rs"]
mod tests;
