use crate::archive::chain::columns::{COLUMNS_PER_SIDE, PriceField, QuantityField, Side};
use crate::archive::chain::header::{
    ChainHeader, SCHEMA_FRAME_AXIS, TAG_DATA, TAG_HEADER, check_axis, ist_date,
};
use crate::archive::error::FrameRefusal;
use crate::archive::wire::{WORD, Wire, array};

const TIMESTAMP_AT: usize = 4;
const SEQUENCE_AT: usize = 12;
const SPOT_AT: usize = 20;
const VIX_AT: usize = 28;
const VECTORS_AT: usize = 36;
const STRIKE_VECTOR: usize = COLUMNS_PER_SIDE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameEntry {
    pub offset: u64,
    pub length: usize,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub width: usize,
}

pub fn validate_record(
    offset: u64,
    payload: &[u8],
    header: &ChainHeader,
) -> Result<FrameEntry, FrameRefusal> {
    match Wire::new(payload).u32() {
        Err(_) => Err(FrameRefusal::ShortPayload),
        Ok(TAG_DATA) => validate_frame(offset, payload, header),
        Ok(TAG_HEADER) => Err(FrameRefusal::UnexpectedHeader),
        Ok(_) => Err(FrameRefusal::UnknownTag),
    }
}

fn validate_frame(
    offset: u64,
    payload: &[u8],
    header: &ChainHeader,
) -> Result<FrameEntry, FrameRefusal> {
    let short = |_| FrameRefusal::ShortPayload;
    let mut wire = Wire::new(payload);
    wire.take(TIMESTAMP_AT).map_err(short)?;
    let timestamp_ms = wire.u64().map_err(short)?;
    let sequence = wire.u64().map_err(short)?;
    wire.take(VECTORS_AT - SPOT_AT).map_err(short)?;
    let frame_axis = header.schema_version == SCHEMA_FRAME_AXIS;
    let vectors = vector_count(frame_axis);
    let mut widths = Vec::with_capacity(vectors);
    let mut strikes = None;
    for index in 0..vectors {
        let vector = wire.vector().map_err(short)?;
        if frame_axis && index == STRIKE_VECTOR {
            strikes = Some(vector);
        }
        widths.push(vector.len());
    }
    let width = widths[0];
    if widths.iter().any(|w| *w != width) {
        return Err(FrameRefusal::VectorLengthMismatch);
    }
    if wire.remaining() > 0 {
        return Err(FrameRefusal::TrailingBytes);
    }
    match (strikes, &header.header_axis) {
        (Some(strikes), _) => check_axis(width, |i| strikes.i64(i))?,
        (None, Some(axis)) if axis.len() == width => {}
        (None, _) => return Err(FrameRefusal::HeaderAxisMismatch),
    }
    if ist_date(timestamp_ms) != Some(header.trading_date) {
        return Err(FrameRefusal::OffDate);
    }
    Ok(FrameEntry {
        offset,
        length: payload.len(),
        timestamp_ms,
        sequence,
        width,
    })
}

fn vector_count(frame_axis: bool) -> usize {
    if frame_axis {
        2 * COLUMNS_PER_SIDE + 1
    } else {
        2 * COLUMNS_PER_SIDE
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ChainFrame<'a> {
    payload: &'a [u8],
    width: usize,
    header_axis: Option<&'a [i64]>,
}

impl<'a> ChainFrame<'a> {
    pub fn parse(payload: &'a [u8], header: &'a ChainHeader) -> Result<Self, FrameRefusal> {
        let entry = validate_record(0, payload, header)?;
        Ok(Self::validated(payload, header, entry.width))
    }

    pub(crate) fn validated(payload: &'a [u8], header: &'a ChainHeader, width: usize) -> Self {
        Self {
            payload,
            width,
            header_axis: header.header_axis.as_deref(),
        }
    }

    pub fn timestamp_ms(&self) -> u64 {
        u64::from_le_bytes(self.word(TIMESTAMP_AT))
    }

    pub fn second(&self) -> u64 {
        self.timestamp_ms() / 1000
    }

    pub fn sequence(&self) -> u64 {
        u64::from_le_bytes(self.word(SEQUENCE_AT))
    }

    pub fn spot(&self) -> Option<i64> {
        known(i64::from_le_bytes(self.word(SPOT_AT)))
    }

    pub fn vix(&self) -> Option<i64> {
        known(i64::from_le_bytes(self.word(VIX_AT)))
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn strike(&self, position: usize) -> i64 {
        match self.header_axis {
            Some(axis) => axis[self.inside(position)],
            None => i64::from_le_bytes(self.element(STRIKE_VECTOR, position)),
        }
    }

    pub fn strikes(&self) -> impl Iterator<Item = i64> + '_ {
        (0..self.width).map(|position| self.strike(position))
    }

    pub fn price(&self, side: Side, field: PriceField, position: usize) -> Option<i64> {
        let vector = self.column_vector(side, field.wire_index());
        known(i64::from_le_bytes(self.element(vector, position)))
    }

    pub fn quantity(&self, side: Side, field: QuantityField, position: usize) -> u64 {
        let vector = self.column_vector(side, field.wire_index());
        u64::from_le_bytes(self.element(vector, position))
    }

    fn column_vector(&self, side: Side, column: usize) -> usize {
        match (side, self.header_axis) {
            (Side::Call, _) => column,
            (Side::Put, Some(_)) => COLUMNS_PER_SIDE + column,
            (Side::Put, None) => COLUMNS_PER_SIDE + 1 + column,
        }
    }

    fn inside(&self, position: usize) -> usize {
        assert!(
            position < self.width,
            "position {position} is outside a frame of width {}",
            self.width
        );
        position
    }

    fn element(&self, vector: usize, position: usize) -> [u8; WORD] {
        let start = VECTORS_AT + vector * WORD * (1 + self.width) + WORD;
        self.word(start + WORD * self.inside(position))
    }

    fn word(&self, at: usize) -> [u8; WORD] {
        array(&self.payload[at..at + WORD])
    }
}

fn known(price: i64) -> Option<i64> {
    (price != 0).then_some(price)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/frame.rs"]
mod tests;
