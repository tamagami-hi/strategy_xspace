use crate::archive::chain::header::{TAG_DATA, TAG_HEADER, ist_date};
use crate::archive::error::FrameRefusal;
use crate::archive::matrix::columns::{
    BookSide, DEPTH_COLUMN_BYTES, DEPTH_LEVELS, DepthField, LEGS, Leg, MatrixPrice, MatrixQuantity,
    SCALAR_COLUMNS,
};
use crate::archive::matrix::header::{MatrixHeader, MatrixRow};
use crate::archive::segment::FrameEntry;
use crate::archive::wire::{WORD, Wire, WireError, array};

const TIMESTAMP_AT: usize = 4;
const LEGS_AT: usize = 20;

pub fn validate_record(
    offset: u64,
    payload: &[u8],
    header: &MatrixHeader,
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
    header: &MatrixHeader,
) -> Result<FrameEntry, FrameRefusal> {
    let short = |_: WireError| FrameRefusal::ShortPayload;
    let mut wire = Wire::new(payload);
    wire.take(TIMESTAMP_AT).map_err(short)?;
    let timestamp_ms = wire.u64().map_err(short)?;
    let sequence = wire.u64().map_err(short)?;
    let mut widths = Widths::default();
    for _ in 0..LEGS {
        for _ in 0..SCALAR_COLUMNS {
            widths.add(wire.skip_vector(WORD).map_err(short)?);
        }
        if wire.u64().map_err(short)? != DEPTH_LEVELS as u64 {
            return Err(FrameRefusal::DepthLevels);
        }
        for _ in 0..DEPTH_LEVELS {
            for bytes in DEPTH_COLUMN_BYTES {
                widths.add(wire.skip_vector(bytes).map_err(short)?);
            }
        }
    }
    let width = widths.agreed().ok_or(FrameRefusal::VectorLengthMismatch)?;
    if wire.remaining() > 0 {
        return Err(FrameRefusal::TrailingBytes);
    }
    if width != header.rows.len() {
        return Err(FrameRefusal::HeaderAxisMismatch);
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

#[derive(Default)]
struct Widths {
    first: Option<usize>,
    disagree: bool,
}

impl Widths {
    fn add(&mut self, width: usize) {
        self.disagree |= *self.first.get_or_insert(width) != width;
    }

    fn agreed(&self) -> Option<usize> {
        self.first.filter(|_| !self.disagree)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MatrixFrame<'a> {
    payload: &'a [u8],
    rows: &'a [MatrixRow],
}

impl<'a> MatrixFrame<'a> {
    pub fn parse(payload: &'a [u8], header: &'a MatrixHeader) -> Result<Self, FrameRefusal> {
        validate_record(0, payload, header)?;
        Ok(Self::validated(payload, header))
    }

    pub(crate) fn validated(payload: &'a [u8], header: &'a MatrixHeader) -> Self {
        Self {
            payload,
            rows: &header.rows,
        }
    }

    pub fn timestamp_ms(&self) -> u64 {
        u64::from_le_bytes(array(&self.payload[TIMESTAMP_AT..TIMESTAMP_AT + WORD]))
    }

    pub fn second(&self) -> u64 {
        self.timestamp_ms() / 1000
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    pub fn holds(&self, leg: Leg, row: usize) -> bool {
        let futures = self.rows[self.inside(row)].futures.len();
        leg.future_slot().is_none_or(|slot| slot < futures)
    }

    pub fn price(&self, leg: Leg, field: MatrixPrice, row: usize) -> Option<i64> {
        let at = self.scalar_at(leg, field.wire_index(), row);
        self.held(leg, row, || i64::from_le_bytes(self.word(at)))
            .filter(|price| *price != 0)
    }

    pub fn quantity(&self, leg: Leg, field: MatrixQuantity, row: usize) -> Option<u64> {
        let at = self.scalar_at(leg, field.wire_index(), row);
        self.held(leg, row, || u64::from_le_bytes(self.word(at)))
    }

    pub fn depth_price(&self, leg: Leg, side: BookSide, level: usize, row: usize) -> Option<i64> {
        let at = self.depth_at(leg, side, DepthField::Price, level, row);
        self.held(leg, row, || i64::from_le_bytes(self.word(at)))
            .filter(|price| *price != 0)
    }

    pub fn depth_quantity(
        &self,
        leg: Leg,
        side: BookSide,
        level: usize,
        row: usize,
    ) -> Option<u64> {
        let at = self.depth_at(leg, side, DepthField::Quantity, level, row);
        self.held(leg, row, || u64::from_le_bytes(self.word(at)))
    }

    pub fn depth_orders(&self, leg: Leg, side: BookSide, level: usize, row: usize) -> Option<u32> {
        let at = self.depth_at(leg, side, DepthField::Orders, level, row);
        self.held(leg, row, || {
            u32::from_le_bytes(array(&self.payload[at..at + 4]))
        })
    }

    fn held<T>(&self, leg: Leg, row: usize, read: impl FnOnce() -> T) -> Option<T> {
        self.holds(leg, row).then(read)
    }

    fn vector_bytes(&self, element: usize) -> usize {
        WORD + element * self.rows.len()
    }

    fn level_bytes(&self) -> usize {
        DEPTH_COLUMN_BYTES
            .iter()
            .map(|b| self.vector_bytes(*b))
            .sum()
    }

    fn leg_at(&self, leg: Leg) -> usize {
        let leg_bytes =
            SCALAR_COLUMNS * self.vector_bytes(WORD) + WORD + DEPTH_LEVELS * self.level_bytes();
        LEGS_AT + leg.wire_index() * leg_bytes
    }

    fn scalar_at(&self, leg: Leg, column: usize, row: usize) -> usize {
        self.leg_at(leg) + column * self.vector_bytes(WORD) + WORD + WORD * self.inside(row)
    }

    fn depth_at(
        &self,
        leg: Leg,
        side: BookSide,
        field: DepthField,
        level: usize,
        row: usize,
    ) -> usize {
        assert!(
            level < DEPTH_LEVELS,
            "level {level} is outside {DEPTH_LEVELS} depth levels"
        );
        let column = field.wire_index(side);
        let before: usize = DEPTH_COLUMN_BYTES[..column]
            .iter()
            .map(|b| self.vector_bytes(*b))
            .sum();
        let levels_at = self.leg_at(leg) + SCALAR_COLUMNS * self.vector_bytes(WORD) + WORD;
        levels_at
            + level * self.level_bytes()
            + before
            + WORD
            + DEPTH_COLUMN_BYTES[column] * self.inside(row)
    }

    fn inside(&self, row: usize) -> usize {
        assert!(
            row < self.rows.len(),
            "row {row} is outside a matrix of {} rows",
            self.rows.len()
        );
        row
    }

    fn word(&self, at: usize) -> [u8; WORD] {
        array(&self.payload[at..at + WORD])
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/frame.rs"]
mod tests;
