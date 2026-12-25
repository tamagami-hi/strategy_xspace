use crate::archive::chain::header::ist_date;
use crate::archive::framing::{Framer, Step};
use crate::archive::source;
use crate::candles::built::Built;
use crate::candles::chain::{ChainFrame, decode_chain};
use crate::candles::error::{CandleFileError, CandleRefusal};
use crate::candles::frame::{CandleFrame, decode_candles};
use crate::candles::header::{CandleHeader, ChainHeader, parse_candle_header, parse_chain_header};
use crate::candles::names::Place;
use crate::candles::share_scale::DayScale;
use std::collections::BTreeMap;
use std::path::Path;

const MINUTE_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows<'a> {
    All,
    Symbols(&'a [String]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading<F> {
    pub frames: Vec<F>,
    pub refused: BTreeMap<CandleRefusal, u64>,
    pub compressed_bytes: u64,
    pub body_bytes: u64,
}

impl<F> Reading<F> {
    pub fn refused_frames(&self) -> u64 {
        self.refused.values().sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandleDay {
    pub place: Place,
    pub header: CandleHeader,
    pub rows: Vec<usize>,
    pub reading: Reading<CandleFrame>,
}

impl CandleDay {
    pub fn cell_of(&self, symbol: &str) -> Option<usize> {
        let row = self.header.row_of(symbol)?;
        self.rows.iter().position(|held| *held == row)
    }

    pub fn close_second(&self, frame: usize) -> u64 {
        let start = self.reading.frames[frame].timestamp_ms;
        self.place.timeframe.close_second(start)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainDay {
    pub place: Place,
    pub header: ChainHeader,
    pub reading: Reading<ChainFrame>,
    pub built: Option<Built>,
    pub scale: Option<DayScale>,
}

impl ChainDay {
    pub fn close_second(&self, frame: usize) -> u64 {
        let start = self.reading.frames[frame].timestamp_ms;
        self.place.timeframe.close_second(start)
    }
}

pub fn read_candles(
    root: &Path,
    place: &Place,
    rows: Rows<'_>,
) -> Result<CandleDay, CandleFileError> {
    let ((header, held), reading) = walk(
        root,
        place,
        |payload| {
            let header = parse_candle_header(payload, place)?;
            let held = (0..header.instruments.len())
                .filter(|row| match rows {
                    Rows::All => true,
                    Rows::Symbols(symbols) => symbols.contains(&header.instruments[*row].symbol),
                })
                .collect::<Vec<usize>>();
            Ok((header, held))
        },
        |(header, held), payload| {
            let width = header.instruments.len();
            decode_candles(payload, width, header.has_greeks(), held)
        },
        |_| Ok(()),
    )?;
    Ok(CandleDay {
        place: place.clone(),
        header,
        rows: held,
        reading,
    })
}

pub fn read_chain(root: &Path, place: &Place) -> Result<ChainDay, CandleFileError> {
    let mut axis: Option<Vec<i64>> = None;
    let (header, reading) = walk(
        root,
        place,
        |payload| parse_chain_header(payload, place),
        |_, payload| decode_chain(payload),
        |frame: &ChainFrame| match &axis {
            Some(first) if *first != frame.strikes => Err(CandleRefusal::AxisChanged),
            Some(_) => Ok(()),
            None => {
                axis = Some(frame.strikes.clone());
                Ok(())
            }
        },
    )?;
    Ok(ChainDay {
        place: place.clone(),
        header,
        reading,
        built: None,
        scale: None,
    })
}

pub fn candle_header(root: &Path, place: &Place) -> Result<CandleHeader, CandleFileError> {
    #[cfg(test)]
    crate::archive::source::opens::note_header(&root.join(place.relative()));
    let (_, header) = first_record(root, place, |payload| parse_candle_header(payload, place))?;
    Ok(header)
}

pub fn chain_header(root: &Path, place: &Place) -> Result<ChainHeader, CandleFileError> {
    #[cfg(test)]
    crate::archive::source::opens::note_header(&root.join(place.relative()));
    let (_, header) = first_record(root, place, |payload| parse_chain_header(payload, place))?;
    Ok(header)
}

fn first_record<H>(
    root: &Path,
    place: &Place,
    header_of: impl FnOnce(&[u8]) -> Result<H, CandleFileError>,
) -> Result<(Opened, H), CandleFileError> {
    let opened = source::open(&root.join(place.relative()))
        .map_err(|error| CandleFileError::Read(error.to_string()))?;
    let compressed_bytes = opened.compressed_bytes;
    let mut framer = Framer::new(opened.reader);
    let header = match framer
        .next_step()
        .map_err(|e| CandleFileError::streaming(&e))?
    {
        Step::End => return Err(CandleFileError::Empty),
        Step::Torn(torn) => {
            return Err(CandleFileError::TornTail {
                offset: torn.offset,
            });
        }
        Step::Record(record) => header_of(record.payload)?,
    };
    Ok((
        Opened {
            framer,
            compressed_bytes,
        },
        header,
    ))
}

struct Opened {
    framer: Framer<source::Reader>,
    compressed_bytes: u64,
}

pub(super) trait Stamped {
    fn timestamp_ms(&self) -> u64;
}

impl Stamped for CandleFrame {
    fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }
}

impl Stamped for ChainFrame {
    fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }
}

fn walk<H, F: Stamped>(
    root: &Path,
    place: &Place,
    header_of: impl FnOnce(&[u8]) -> Result<H, CandleFileError>,
    mut decode: impl FnMut(&H, &[u8]) -> Result<F, CandleRefusal>,
    mut keep: impl FnMut(&F) -> Result<(), CandleRefusal>,
) -> Result<(H, Reading<F>), CandleFileError> {
    let (
        Opened {
            mut framer,
            compressed_bytes,
        },
        header,
    ) = first_record(root, place, header_of)?;
    let mut reading = Reading {
        frames: Vec::new(),
        refused: BTreeMap::new(),
        compressed_bytes,
        body_bytes: 0,
    };
    let mut last: Option<u64> = None;
    loop {
        let payload = match framer
            .next_step()
            .map_err(|e| CandleFileError::streaming(&e))?
        {
            Step::End => break,
            Step::Torn(torn) => {
                return Err(CandleFileError::TornTail {
                    offset: torn.offset,
                });
            }
            Step::Record(record) => record.payload,
        };
        let kept = decode(&header, payload)
            .and_then(|frame| stamp_in_order(frame, place, last))
            .and_then(|frame| keep(&frame).map(|()| frame));
        match kept {
            Ok(frame) => {
                last = Some(frame.timestamp_ms());
                reading.frames.push(frame);
            }
            Err(refusal) => *reading.refused.entry(refusal).or_default() += 1,
        }
    }
    reading.body_bytes = framer.consumed();
    reading.frames.shrink_to_fit();
    Ok((header, reading))
}

fn stamp_in_order<F: Stamped>(
    frame: F,
    place: &Place,
    last: Option<u64>,
) -> Result<F, CandleRefusal> {
    let stamp = frame.timestamp_ms();
    if ist_date(stamp) != Some(place.date) {
        return Err(CandleRefusal::OffDate);
    }
    if !stamp.is_multiple_of(MINUTE_MS) {
        return Err(CandleRefusal::OffMinute);
    }
    match last {
        Some(before) if stamp == before => Err(CandleRefusal::StampRepeated),
        Some(before) if stamp < before => Err(CandleRefusal::StampDescending),
        _ => Ok(frame),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/read.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/refusals.rs"]
mod refusals;
