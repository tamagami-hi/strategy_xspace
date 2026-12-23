use crate::archive::layout::parse_date;
use crate::archive::wire::{Wire, WireError};
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, folder_name};
use time::Date;

pub const TAG_HEADER: u32 = 0;
pub const TAG_DATA: u32 = 1;
pub const FIRST_WITH_GREEKS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schema {
    Candles,
    Chain,
}

impl Schema {
    pub fn name(self) -> &'static str {
        match self {
            Self::Candles => "candles",
            Self::Chain => "candle-chain",
        }
    }

    pub fn of(segment: Segment) -> Self {
        match segment {
            Segment::Chain => Self::Chain,
            _ => Self::Candles,
        }
    }

    fn knows(self, version: u32) -> bool {
        match self {
            Self::Candles => matches!(version, 1 | 2),
            Self::Chain => version == 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub symbol: String,
    pub kind: String,
    pub expiry: Option<Date>,
    pub strike_paise: i64,
    pub side: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandleHeader {
    pub schema_version: u32,
    pub timeframe: String,
    pub period: Date,
    pub segment: String,
    pub exchange: String,
    pub name: String,
    pub source: String,
    pub instruments: Vec<Instrument>,
}

impl CandleHeader {
    pub fn has_greeks(&self) -> bool {
        self.schema_version >= FIRST_WITH_GREEKS
    }

    pub fn row_of(&self, symbol: &str) -> Option<usize> {
        self.instruments
            .iter()
            .position(|item| item.symbol == symbol)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainHeader {
    pub schema_version: u32,
    pub timeframe: String,
    pub trading_date: Date,
    pub exchange: String,
    pub underlying: String,
    pub expiry_date: Date,
    pub source: String,
    pub spot_symbol: String,
    pub vix_symbol: String,
    pub atm_strike_paise: i64,
}

pub(super) fn open_header<'a>(
    payload: &'a [u8],
    schema: Schema,
) -> Result<(u32, Wire<'a>), CandleFileError> {
    let mut wire = Wire::new(payload);
    let tag = field(wire.u32(), "tag")?;
    if tag != TAG_HEADER {
        return Err(CandleFileError::FirstTag(tag));
    }
    let version = field(wire.u32(), "schema_version")?;
    let name = field(wire.string(), "schema")?;
    if name != schema.name() {
        return Err(CandleFileError::OtherSchema {
            found: name.to_string(),
            expected: schema.name(),
        });
    }
    if !schema.knows(version) {
        return Err(CandleFileError::UnknownVersion {
            schema: schema.name(),
            version,
        });
    }
    Ok((version, wire))
}

pub(super) fn parse_candle_header(
    payload: &[u8],
    place: &Place,
) -> Result<CandleHeader, CandleFileError> {
    let (schema_version, mut wire) = open_header(payload, Schema::Candles)?;
    let timeframe = text(&mut wire, "timeframe")?;
    let period = date(&mut wire, "period")?;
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
    let header = CandleHeader {
        schema_version,
        timeframe,
        period,
        segment,
        exchange,
        name,
        source,
        instruments,
    };
    check("timeframe", &header.timeframe, &place.timeframe.folder())?;
    check("period", &header.period, &place.date)?;
    check("segment", &header.segment.as_str(), &place.segment.folder())?;
    check(
        "exchange",
        &header.exchange.as_str(),
        &place.exchange.name(),
    )?;
    let folder = place.folder.clone().unwrap_or_default();
    check("name", &folder_name(&header.name), &folder)?;
    Ok(header)
}

pub(super) fn parse_chain_header(
    payload: &[u8],
    place: &Place,
) -> Result<ChainHeader, CandleFileError> {
    let (schema_version, mut wire) = open_header(payload, Schema::Chain)?;
    let header = ChainHeader {
        schema_version,
        timeframe: text(&mut wire, "timeframe")?,
        trading_date: date(&mut wire, "trading_date")?,
        exchange: text(&mut wire, "exchange")?,
        underlying: text(&mut wire, "underlying")?,
        expiry_date: date(&mut wire, "expiry_date")?,
        source: text(&mut wire, "source")?,
        spot_symbol: text(&mut wire, "spot_symbol")?,
        vix_symbol: text(&mut wire, "vix_symbol")?,
        atm_strike_paise: field(wire.i64(), "atm_strike")?,
    };
    finished(&wire)?;
    check("timeframe", &header.timeframe, &place.timeframe.folder())?;
    check("trading_date", &header.trading_date, &place.date)?;
    check(
        "exchange",
        &header.exchange.as_str(),
        &place.exchange.name(),
    )?;
    let folder = place.folder.clone().unwrap_or_default();
    check("underlying", &folder_name(&header.underlying), &folder)?;
    Ok(header)
}

pub(super) fn instrument(wire: &mut Wire<'_>) -> Result<Instrument, CandleFileError> {
    let symbol = text(wire, "instrument symbol")?;
    let kind = text(wire, "instrument kind")?;
    let expiry = match field(wire.string(), "instrument expiry")? {
        "" => None,
        given => Some(parse_date(given).ok_or(CandleFileError::BadHeader("instrument expiry"))?),
    };
    Ok(Instrument {
        symbol,
        kind,
        expiry,
        strike_paise: field(wire.i64(), "instrument strike")?,
        side: text(wire, "instrument side")?,
    })
}

pub(super) fn check<T: PartialEq + ToString>(
    name: &'static str,
    found: &T,
    expected: &T,
) -> Result<(), CandleFileError> {
    if found == expected {
        return Ok(());
    }
    Err(CandleFileError::HeaderMismatch {
        field: name,
        found: found.to_string(),
        expected: expected.to_string(),
    })
}

pub(super) fn finished(wire: &Wire<'_>) -> Result<(), CandleFileError> {
    match wire.remaining() {
        0 => Ok(()),
        _ => Err(CandleFileError::BadHeader("trailing bytes")),
    }
}

pub(super) fn text(wire: &mut Wire<'_>, name: &'static str) -> Result<String, CandleFileError> {
    field(wire.string(), name).map(str::to_string)
}

pub(super) fn date(wire: &mut Wire<'_>, name: &'static str) -> Result<Date, CandleFileError> {
    parse_date(field(wire.string(), name)?).ok_or(CandleFileError::BadHeader(name))
}

pub(super) fn field<T>(
    value: Result<T, WireError>,
    name: &'static str,
) -> Result<T, CandleFileError> {
    value.map_err(|_| CandleFileError::BadHeader(name))
}
