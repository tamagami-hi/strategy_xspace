use crate::archive::layout::parse_date;
use crate::archive::wire::{Wire, WireError};
use crate::registry::bytes::push_record;
use crate::registry::error::BadRecord;
use crate::registry::key::{Key, KeyParts, SecurityKind, side_code};
use time::Date;

pub const KEY: u8 = 1;
pub const DAY: u8 = 2;
pub const ATTRIBUTE: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRecord {
    pub id: u32,
    pub key: Key,
}

#[derive(Debug, Clone)]
pub struct SegmentRecord {
    pub name: String,
    pub schema_version: u32,
    pub frames: u64,
    pub tickvault_rate: f64,
}

impl PartialEq for SegmentRecord {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.schema_version == other.schema_version
            && self.frames == other.frames
            && self.tickvault_rate.to_bits() == other.tickvault_rate.to_bits()
    }
}

impl Eq for SegmentRecord {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayRecord {
    pub date: Date,
    pub source: String,
    pub segments: Vec<SegmentRecord>,
    pub expiry_date: Option<Date>,
    pub frames: u64,
    pub duplicates: u64,
    pub refused: u64,
    pub axis_untrusted: bool,
    pub ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeRecord {
    pub id: u32,
    pub name: String,
    pub value: String,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Key(KeyRecord),
    Day(DayRecord),
    Attribute(AttributeRecord),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub keys: Vec<KeyRecord>,
    pub attributes: Vec<AttributeRecord>,
    pub day: DayRecord,
}

impl Record {
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        match self {
            Self::Key(record) => record.encode_into(out),
            Self::Day(record) => record.encode_into(out),
            Self::Attribute(record) => record.encode_into(out),
        }
    }

    pub fn decode(kind: u8, payload: &[u8]) -> Result<Self, BadRecord> {
        let mut wire = Wire::new(payload);
        match kind {
            KEY => KeyRecord::decode(&mut wire).map(Self::Key),
            DAY => DayRecord::decode(&mut wire).map(Self::Day),
            ATTRIBUTE => AttributeRecord::decode(&mut wire).map(Self::Attribute),
            other => Err(BadRecord::UnknownKind(other)),
        }
    }
}

impl Batch {
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        for key in &self.keys {
            key.encode_into(out);
        }
        for attribute in &self.attributes {
            attribute.encode_into(out);
        }
        self.day.encode_into(out);
    }
}

impl KeyRecord {
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let key = &self.key;
        let expiry = date_text(key.expiry());
        push_record(out, KEY, |payload| {
            payload
                .u32(self.id)
                .string(&key.spelling())
                .string(key.exchange_code())
                .string(key.symbol())
                .string(&expiry)
                .i64(key.strike_paise())
                .u8(side_code(key.side()))
                .u8(key.stored_code());
            if key.kind() == SecurityKind::StockOption {
                payload.u8(SecurityKind::StockOption.code());
            }
            if key.off_its_stocks_exchange() {
                payload.u8(SecurityKind::StockFuture.code());
            }
        });
    }

    fn decode(wire: &mut Wire<'_>) -> Result<Self, BadRecord> {
        let id = field(wire.u32(), "id")?;
        let stored = field(wire.string(), "key")?;
        let parts = KeyParts {
            exchange: field(wire.string(), "exchange")?,
            symbol: field(wire.string(), "symbol")?,
            expiry: field(wire.string(), "expiry")?,
            strike_paise: field(wire.i64(), "strike_paise")?,
            side: field(wire.u8(), "side")?,
            kind: field(wire.u8(), "kind_of_security")?,
        };
        if parts.kind == SecurityKind::StockOption.code() {
            return Err(BadRecord::KeyParts(
                "a stock option is stored as an index option's kind and a trailing 7",
            ));
        }
        let stored_kind = parts.kind;
        let refined = (wire.remaining() > 0).then(|| wire.u8().ok()).flatten();
        let refines = |stored: SecurityKind, into: SecurityKind| {
            parts.kind == stored.code() && refined == Some(into.code())
        };
        let kind = if refines(SecurityKind::IndexOption, SecurityKind::StockOption) {
            SecurityKind::StockOption.code()
        } else if refines(SecurityKind::IndexFuture, SecurityKind::StockFuture) {
            SecurityKind::StockFuture.code()
        } else {
            parts.kind
        };
        let parts = KeyParts { kind, ..parts };
        let key = Key::from_parts(&parts)?;
        if key.off_its_stocks_exchange() && stored_kind != SecurityKind::IndexFuture.code() {
            return Err(BadRecord::KeyParts(
                "a stock future off its stock's exchange is stored as an index future's kind and a trailing 6",
            ));
        }
        let spelled = key.spelling();
        if spelled != stored {
            return Err(BadRecord::Spelling {
                stored: stored.to_string(),
                spelled,
            });
        }
        Ok(Self { id, key })
    }
}

impl DayRecord {
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        push_record(out, DAY, |payload| {
            payload
                .string(&self.date.to_string())
                .string(&self.source)
                .u64(self.segments.len() as u64);
            for segment in &self.segments {
                payload
                    .string(&segment.name)
                    .u32(segment.schema_version)
                    .u64(segment.frames)
                    .f64(segment.tickvault_rate);
            }
            payload
                .string(&date_text(self.expiry_date))
                .u64(self.frames)
                .u64(self.duplicates)
                .u64(self.refused)
                .u8(u8::from(self.axis_untrusted))
                .u32s(&self.ids);
        });
    }

    fn decode(wire: &mut Wire<'_>) -> Result<Self, BadRecord> {
        let date = date_field(wire, "date")?;
        let source = field(wire.string(), "source")?.to_string();
        let count = field(wire.u64(), "segments")?;
        let mut segments = Vec::new();
        for _ in 0..count {
            segments.push(SegmentRecord {
                name: field(wire.string(), "segment_name")?.to_string(),
                schema_version: field(wire.u32(), "schema_version")?,
                frames: field(wire.u64(), "segment_frames")?,
                tickvault_rate: field(wire.f64(), "tickvault_rate")?,
            });
        }
        let expiry_date = optional_date(wire, "expiry_date")?;
        let frames = field(wire.u64(), "frames")?;
        let duplicates = field(wire.u64(), "duplicates")?;
        let refused = field(wire.u64(), "refused")?;
        let axis_untrusted = match field(wire.u8(), "axis_untrusted")? {
            0 => false,
            1 => true,
            _ => return Err(BadRecord::Field("axis_untrusted")),
        };
        let ids = field(wire.u32s(), "ids")?;
        if ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(BadRecord::IdsNotAscending);
        }
        Ok(Self {
            date,
            source,
            segments,
            expiry_date,
            frames,
            duplicates,
            refused,
            axis_untrusted,
            ids,
        })
    }
}

impl AttributeRecord {
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        push_record(out, ATTRIBUTE, |payload| {
            payload
                .u32(self.id)
                .string(&self.name)
                .string(&self.value)
                .string(&date_text(self.first_date))
                .string(&date_text(self.last_date));
        });
    }

    fn decode(wire: &mut Wire<'_>) -> Result<Self, BadRecord> {
        Ok(Self {
            id: field(wire.u32(), "id")?,
            name: field(wire.string(), "name")?.to_string(),
            value: field(wire.string(), "value")?.to_string(),
            first_date: optional_date(wire, "first_date")?,
            last_date: optional_date(wire, "last_date")?,
        })
    }
}

fn field<T>(value: Result<T, WireError>, name: &'static str) -> Result<T, BadRecord> {
    value.map_err(|_| BadRecord::Field(name))
}

fn date_field(wire: &mut Wire<'_>, name: &'static str) -> Result<Date, BadRecord> {
    parse_date(field(wire.string(), name)?).ok_or(BadRecord::Field(name))
}

fn optional_date(wire: &mut Wire<'_>, name: &'static str) -> Result<Option<Date>, BadRecord> {
    match field(wire.string(), name)? {
        "" => Ok(None),
        text => parse_date(text).map(Some).ok_or(BadRecord::Field(name)),
    }
}

fn date_text(date: Option<Date>) -> String {
    date.map(|date| date.to_string()).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/record.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/stock_option_record.rs"]
mod stock_option_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/bse_stock_future_record.rs"]
mod bse_stock_future_tests;
