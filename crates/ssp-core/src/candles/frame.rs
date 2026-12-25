use crate::archive::wire::{Vector, Wire, WireError};
use crate::candles::error::CandleRefusal;
use crate::candles::header::{TAG_DATA, TAG_HEADER};

pub const PRESENT: u8 = 1;
pub const VOLUME: u8 = 2;
pub const OI: u8 = 4;
pub const IV: u8 = 8;
pub const DELTA: u8 = 16;
pub const GAMMA: u8 = 32;
pub const THETA: u8 = 64;
pub const VEGA: u8 = 128;
pub const GREEK_FLAGS: [u8; 5] = [IV, DELTA, GAMMA, THETA, VEGA];
pub const WITHOUT_GREEKS: u8 = PRESENT | VOLUME | OI;
pub const EVERY_FLAG: u8 = u8::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cell {
    pub flags: u8,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: u64,
    pub oi: u64,
    pub greeks: [f64; 5],
}

impl Cell {
    pub fn exists(&self) -> bool {
        self.flags & PRESENT != 0
    }

    pub fn has_every_price(&self) -> bool {
        self.exists() && ![self.open, self.high, self.low, self.close].contains(&0)
    }

    pub fn open(&self) -> Option<i64> {
        self.exists().then_some(self.open)
    }

    pub fn high(&self) -> Option<i64> {
        self.exists().then_some(self.high)
    }

    pub fn low(&self) -> Option<i64> {
        self.exists().then_some(self.low)
    }

    pub fn close(&self) -> Option<i64> {
        self.exists().then_some(self.close)
    }

    pub fn volume(&self) -> Option<u64> {
        (self.flags & VOLUME != 0).then_some(self.volume)
    }

    pub fn oi(&self) -> Option<u64> {
        (self.flags & OI != 0).then_some(self.oi)
    }

    pub fn iv(&self) -> Option<f64> {
        self.greek(0)
    }

    pub fn delta(&self) -> Option<f64> {
        self.greek(1)
    }

    pub fn gamma(&self) -> Option<f64> {
        self.greek(2)
    }

    pub fn theta(&self) -> Option<f64> {
        self.greek(3)
    }

    pub fn vega(&self) -> Option<f64> {
        self.greek(4)
    }

    fn greek(&self, at: usize) -> Option<f64> {
        (self.flags & GREEK_FLAGS[at] != 0).then_some(self.greeks[at])
    }

    pub(super) fn check(&self, allowed: u8) -> Result<(), CandleRefusal> {
        if self.flags & !allowed != 0 {
            return Err(CandleRefusal::UnknownFlag);
        }
        let prices = [self.open, self.high, self.low, self.close];
        let carried = (!self.exists() && prices.iter().any(|price| *price != 0))
            || (self.flags & VOLUME == 0 && self.volume != 0)
            || (self.flags & OI == 0 && self.oi != 0)
            || GREEK_FLAGS
                .iter()
                .zip(self.greeks)
                .any(|(flag, value)| self.flags & flag == 0 && value != 0.0);
        match carried {
            true => Err(CandleRefusal::FlagOffValue),
            false => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandleFrame {
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub cells: Vec<Cell>,
}

const PLAIN_VECTORS: usize = 6;
const GREEK_VECTORS: usize = 5;

#[derive(Debug, Clone)]
pub(super) struct Columns<'a> {
    flags: &'a [u8],
    values: Vec<Vector<'a>>,
}

impl<'a> Columns<'a> {
    pub(super) fn read(wire: &mut Wire<'a>, greeks: bool) -> Result<Self, WireError> {
        let flags = byte_vector(wire)?;
        let held = PLAIN_VECTORS + if greeks { GREEK_VECTORS } else { 0 };
        let mut values = Vec::with_capacity(held);
        for _ in 0..held {
            values.push(wire.vector()?);
        }
        Ok(Self { flags, values })
    }

    pub(super) fn width_is(&self, width: usize) -> bool {
        self.flags.len() == width && self.values.iter().all(|v| v.len() == width)
    }

    pub(super) fn cell(&self, at: usize) -> Cell {
        let v = &self.values;
        let greek = |i: usize| {
            v.get(PLAIN_VECTORS + i)
                .map_or(0.0, |column| f64::from_bits(column.u64(at)))
        };
        Cell {
            flags: self.flags[at],
            open: v[0].i64(at),
            high: v[1].i64(at),
            low: v[2].i64(at),
            close: v[3].i64(at),
            volume: v[4].u64(at),
            oi: v[5].u64(at),
            greeks: [greek(0), greek(1), greek(2), greek(3), greek(4)],
        }
    }
}

pub(super) fn byte_vector<'a>(wire: &mut Wire<'a>) -> Result<&'a [u8], WireError> {
    let mut ahead = wire.clone();
    let count = usize::try_from(ahead.u64()?).map_err(|_| WireError::Short)?;
    let bytes = ahead.take(count)?;
    *wire = ahead;
    Ok(bytes)
}

pub(super) fn data_tag(wire: &mut Wire<'_>) -> Result<(), CandleRefusal> {
    match wire.u32().map_err(|_| CandleRefusal::ShortPayload)? {
        TAG_DATA => Ok(()),
        TAG_HEADER => Err(CandleRefusal::SecondHeader),
        _ => Err(CandleRefusal::UnknownTag),
    }
}

pub(super) fn short(_: WireError) -> CandleRefusal {
    CandleRefusal::ShortPayload
}

pub(super) fn decode_candles(
    payload: &[u8],
    width: usize,
    greeks: bool,
    rows: &[usize],
) -> Result<CandleFrame, CandleRefusal> {
    let mut wire = Wire::new(payload);
    data_tag(&mut wire)?;
    let timestamp_ms = wire.u64().map_err(short)?;
    let sequence = wire.u64().map_err(short)?;
    let columns = Columns::read(&mut wire, greeks).map_err(short)?;
    if wire.remaining() > 0 {
        return Err(CandleRefusal::TrailingBytes);
    }
    if !columns.width_is(width) {
        return Err(CandleRefusal::VectorLength);
    }
    let allowed = if greeks { EVERY_FLAG } else { WITHOUT_GREEKS };
    for at in 0..width {
        columns.cell(at).check(allowed)?;
    }
    Ok(CandleFrame {
        timestamp_ms,
        sequence,
        cells: rows.iter().map(|row| columns.cell(*row)).collect(),
    })
}
