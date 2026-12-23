use crate::archive::chain::header::ist_date;
use crate::archive::framing::{Framer, Step};
use crate::archive::source;
use crate::candles::error::{CandleFileError, CandleRefusal};
use crate::candles::frame::{CandleFrame, decode_candles};
use crate::candles::header::{
    FIRST_WITH_GREEKS, Instrument, Schema, check, field, finished, instrument, open_header, text,
};
use crate::candles::names::{DAY_FILE_SUFFIX, Segment, folder_name};
use crate::candles::read::{Reading, Rows};
use crate::exchange::Exchange;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use time::Date;

pub const DAY_FOLDER: &str = "1DAY";
const DAY_MS: u64 = 86_400_000;
const IST_OFFSET_MS: u64 = 19_800_000;
const YEAR_DIGITS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearPlace {
    pub segment: Segment,
    pub exchange: Exchange,
    pub folder: Option<String>,
    pub year: i32,
}

impl YearPlace {
    pub fn index(exchange: Exchange, name: &str, year: i32) -> Self {
        Self {
            segment: Segment::Index,
            exchange,
            folder: Some(folder_name(name)),
            year,
        }
    }

    pub fn equity(exchange: Exchange, year: i32) -> Self {
        Self {
            segment: Segment::Equity,
            exchange,
            folder: None,
            year,
        }
    }

    pub fn relative(&self) -> PathBuf {
        let mut path = PathBuf::from(DAY_FOLDER);
        path.push(self.segment.folder());
        path.push(self.exchange.name());
        if let Some(folder) = &self.folder {
            path.push(folder);
        }
        path.push(format!("{}{DAY_FILE_SUFFIX}", self.year));
        path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearHeader {
    pub schema_version: u32,
    pub timeframe: String,
    pub year: i32,
    pub segment: String,
    pub exchange: String,
    pub name: String,
    pub source: String,
    pub instruments: Vec<Instrument>,
}

impl YearHeader {
    pub fn has_greeks(&self) -> bool {
        self.schema_version >= FIRST_WITH_GREEKS
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearCandles {
    pub place: YearPlace,
    pub header: YearHeader,
    pub rows: Vec<usize>,
    pub reading: Reading<CandleFrame>,
}

impl YearCandles {
    pub fn cell_of(&self, symbol: &str) -> Option<usize> {
        let row = self
            .header
            .instruments
            .iter()
            .position(|item| item.symbol == symbol)?;
        self.rows.iter().position(|held| *held == row)
    }

    pub fn frame_on(&self, date: Date) -> Option<&CandleFrame> {
        let frames = &self.reading.frames;
        let at = frames.partition_point(|frame| ist_date(frame.timestamp_ms) < Some(date));
        frames
            .get(at)
            .filter(|frame| ist_date(frame.timestamp_ms) == Some(date))
    }
}

pub fn read_year(
    root: &Path,
    place: &YearPlace,
    rows: Rows<'_>,
) -> Result<YearCandles, CandleFileError> {
    let opened = source::open(&root.join(place.relative()))
        .map_err(|error| CandleFileError::Read(error.to_string()))?;
    let compressed_bytes = opened.compressed_bytes;
    let mut framer = Framer::new(opened.reader);
    let header = match next(&mut framer)? {
        None => return Err(CandleFileError::Empty),
        Some(payload) => parse_year_header(payload, place)?,
    };
    let held: Vec<usize> = (0..header.instruments.len())
        .filter(|row| match rows {
            Rows::All => true,
            Rows::Symbols(symbols) => symbols.contains(&header.instruments[*row].symbol),
        })
        .collect();
    let width = header.instruments.len();
    let mut reading = Reading {
        frames: Vec::new(),
        refused: BTreeMap::new(),
        compressed_bytes,
        body_bytes: 0,
    };
    let mut last: Option<u64> = None;
    while let Some(payload) = next(&mut framer)? {
        let kept = decode_candles(payload, width, header.has_greeks(), &held)
            .and_then(|frame| in_year(frame, place.year, last));
        match kept {
            Ok(frame) => {
                last = Some(frame.timestamp_ms);
                reading.frames.push(frame);
            }
            Err(refusal) => *reading.refused.entry(refusal).or_default() += 1,
        }
    }
    reading.body_bytes = framer.consumed();
    reading.frames.shrink_to_fit();
    Ok(YearCandles {
        place: place.clone(),
        header,
        rows: held,
        reading,
    })
}

fn next(framer: &mut Framer<source::Reader>) -> Result<Option<&[u8]>, CandleFileError> {
    match framer
        .next_step()
        .map_err(|e| CandleFileError::streaming(&e))?
    {
        Step::End => Ok(None),
        Step::Torn(torn) => Err(CandleFileError::TornTail {
            offset: torn.offset,
        }),
        Step::Record(record) => Ok(Some(record.payload)),
    }
}

fn parse_year_header(payload: &[u8], place: &YearPlace) -> Result<YearHeader, CandleFileError> {
    let (schema_version, mut wire) = open_header(payload, Schema::Candles)?;
    let timeframe = text(&mut wire, "timeframe")?;
    let year = year_of(&text(&mut wire, "period")?)?;
    let segment = text(&mut wire, "segment")?;
    let exchange = text(&mut wire, "exchange")?;
    let name = text(&mut wire, "name")?;
    let source = text(&mut wire, "source")?;
    let count = field(wire.u64(), "instruments")?;
    let mut instruments = Vec::new();
    for _ in 0..count {
        instruments.push(instrument(&mut wire)?);
    }
    finished(&wire)?;
    check("timeframe", &timeframe.as_str(), &DAY_FOLDER)?;
    check("period", &year, &place.year)?;
    check("segment", &segment.as_str(), &place.segment.folder())?;
    check("exchange", &exchange.as_str(), &place.exchange.name())?;
    let folder = place.folder.clone().unwrap_or_default();
    check("name", &folder_name(&name), &folder)?;
    Ok(YearHeader {
        schema_version,
        timeframe,
        year,
        segment,
        exchange,
        name,
        source,
        instruments,
    })
}

fn year_of(period: &str) -> Result<i32, CandleFileError> {
    let digits = period.len() == YEAR_DIGITS && period.bytes().all(|b| b.is_ascii_digit());
    match digits {
        true => period
            .parse()
            .map_err(|_| CandleFileError::BadHeader("period")),
        false => Err(CandleFileError::BadHeader("period")),
    }
}

fn in_year(frame: CandleFrame, year: i32, last: Option<u64>) -> Result<CandleFrame, CandleRefusal> {
    let stamp = frame.timestamp_ms;
    if !(stamp + IST_OFFSET_MS).is_multiple_of(DAY_MS) {
        return Err(CandleRefusal::OffMinute);
    }
    if ist_date(stamp).map(Date::year) != Some(year) {
        return Err(CandleRefusal::OffDate);
    }
    match last {
        Some(before) if stamp == before => Err(CandleRefusal::StampRepeated),
        Some(before) if stamp < before => Err(CandleRefusal::StampDescending),
        _ => Ok(frame),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/year.rs"]
mod tests;
