use crate::archive::chain::plan::refused;
use crate::archive::error::DayError;
use crate::archive::framing::{Framer, Step};
use crate::archive::layout::SegmentFile;
use crate::archive::segment::{Format, FrameEntry, SegmentScan};
use crate::archive::source;
use std::fs::File;
use std::io::BufReader;
use zstd::stream::read::Decoder;

type Reader = Decoder<'static, BufReader<File>>;

pub struct Cursor<'a, F: Format> {
    file: &'a SegmentFile,
    planned: &'a SegmentScan<F::Header>,
    format: F,
    framer: Option<Framer<Reader>>,
    passed: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Located<'a, H> {
    pub entry: &'a FrameEntry,
    pub payload: &'a [u8],
    pub header: &'a H,
}

impl<'a, F: Format> Cursor<'a, F> {
    pub fn new(file: &'a SegmentFile, planned: &'a SegmentScan<F::Header>, format: F) -> Self {
        Self {
            file,
            planned,
            format,
            framer: None,
            passed: 0,
        }
    }

    pub fn frame(&mut self, entry: usize) -> Result<Located<'_, F::Header>, DayError> {
        if self.framer.is_none() || entry < self.passed {
            self.reopen()?;
        }
        let (Some(header), Some(framer), Some(wanted)) = (
            self.planned.header.as_ref(),
            self.framer.as_mut(),
            self.planned.entries.get(entry),
        ) else {
            return Err(changed(self.file));
        };
        while self.passed <= entry {
            let found = match framer
                .next_step()
                .map_err(|error| refused(self.file, error.to_string()))?
            {
                Step::Record(record) => self.format.validate(record.offset, record.payload, header),
                Step::Torn(_) | Step::End => return Err(changed(self.file)),
            };
            let Ok(found) = found else {
                continue;
            };
            if self.planned.entries.get(self.passed) != Some(&found) {
                return Err(changed(self.file));
            }
            self.passed += 1;
        }
        Ok(Located {
            entry: wanted,
            payload: framer.payload(),
            header,
        })
    }

    fn reopen(&mut self) -> Result<(), DayError> {
        let opened =
            source::open(&self.file.path).map_err(|error| refused(self.file, error.to_string()))?;
        let mut framer = Framer::new(opened.reader);
        match framer.next_step() {
            Ok(Step::Record(_)) => {
                self.framer = Some(framer);
                self.passed = 0;
                Ok(())
            }
            Ok(_) => Err(changed(self.file)),
            Err(error) => Err(refused(self.file, error.to_string())),
        }
    }
}

fn changed(file: &SegmentFile) -> DayError {
    refused(file, "it changed between its reads".to_string())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/cursor.rs"]
mod tests;
