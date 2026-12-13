use crate::admin::lots::valid_underlying;
use csv::{ByteRecord, ReaderBuilder};
use ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of};
use ssp_core::tables::InstrumentKind;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::io::Read;
use std::str::from_utf8;
use time::Date;
use time::macros::format_description;

const COLUMNS: [&str; 7] = [
    "EXCH_ID",
    "SEGMENT",
    "INSTRUMENT",
    "UNDERLYING_SYMBOL",
    "SERIES",
    "LOT_SIZE",
    "SM_EXPIRY_DATE",
];
const DERIVATIVES: &str = "D";
const CASH: &str = "E";
const NSE_EQUITY_SERIES: &str = "EQ";
const HELD_KINDS: [InstrumentKind; 5] = [
    InstrumentKind::IndexOption,
    InstrumentKind::IndexFuture,
    InstrumentKind::StockFuture,
    InstrumentKind::StockOption,
    InstrumentKind::Equity,
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Contract {
    pub kind: InstrumentKind,
    pub underlying: String,
    pub expiry: Date,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Master {
    pub contracts: BTreeMap<Contract, i32>,
    pub equities: BTreeMap<String, i32>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MasterError {
    #[error("the instrument master cannot be read: {0}")]
    Unread(String),
    #[error("the instrument master has no {0} column")]
    NoColumn(&'static str),
    #[error("the instrument master has no {0} row")]
    NoRows(&'static str),
    #[error("line {line}: a {column} that is not text")]
    NotText { line: u64, column: &'static str },
    #[error("line {line}: the underlying {text:?} needs 1 to 64 characters and no space")]
    BadUnderlying { line: u64, text: String },
    #[error("line {line}: {underlying}'s lot {text:?} is not a whole number from 1")]
    BadLot {
        line: u64,
        underlying: String,
        text: String,
    },
    #[error("line {line}: {underlying}'s expiry {text:?} is not a date")]
    BadExpiry {
        line: u64,
        underlying: String,
        text: String,
    },
    #[error("line {line}: two lots for {underlying}'s {} expiring on {expiry}", kind.name())]
    TwoLots {
        line: u64,
        kind: InstrumentKind,
        underlying: String,
        expiry: Date,
    },
    #[error("line {line}: {underlying} is listed twice")]
    ListedTwice { line: u64, underlying: String },
}

struct Columns([usize; COLUMNS.len()]);

struct Kept<'a> {
    line: u64,
    kind: InstrumentKind,
    underlying: &'a str,
    lot: &'a str,
    expiry: &'a str,
}

fn unread(error: csv::Error) -> MasterError {
    MasterError::Unread(error.to_string())
}

fn kind_of(instrument: &str, segment: &str) -> Option<InstrumentKind> {
    match (instrument, segment) {
        ("OPTIDX", DERIVATIVES) => Some(InstrumentKind::IndexOption),
        ("FUTIDX", DERIVATIVES) => Some(InstrumentKind::IndexFuture),
        ("FUTSTK", DERIVATIVES) => Some(InstrumentKind::StockFuture),
        ("OPTSTK", DERIVATIVES) => Some(InstrumentKind::StockOption),
        ("EQUITY", CASH) => Some(InstrumentKind::Equity),
        _ => None,
    }
}

fn on_its_own_exchange(kind: InstrumentKind, listed: Exchange, name: &str, series: &str) -> bool {
    let class = match kind {
        InstrumentKind::IndexOption | InstrumentKind::IndexFuture => UnderlyingKind::Index,
        _ => UnderlyingKind::Stock,
    };
    let is_other_series =
        kind == InstrumentKind::Equity && listed == Exchange::Nse && series != NSE_EQUITY_SERIES;
    exchange_of(class, name).unwrap_or(listed) == listed && !is_other_series
}

pub fn whole_lot(text: &str) -> Option<i32> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if fraction.bytes().any(|digit| digit != b'0') {
        return None;
    }
    whole.parse().ok().filter(|lot| *lot >= 1)
}

impl Columns {
    fn of(header: &ByteRecord) -> Result<Self, MasterError> {
        let mut found = [0; COLUMNS.len()];
        for (place, name) in found.iter_mut().zip(COLUMNS) {
            *place = header
                .iter()
                .position(|cell| cell.trim_ascii() == name.as_bytes())
                .ok_or(MasterError::NoColumn(name))?;
        }
        Ok(Self(found))
    }

    fn text<'a>(
        &self,
        record: &'a ByteRecord,
        column: usize,
        line: u64,
    ) -> Result<&'a str, MasterError> {
        let cell = record.get(self.0[column]).unwrap_or_default();
        from_utf8(cell)
            .map(str::trim)
            .map_err(|_| MasterError::NotText {
                line,
                column: COLUMNS[column],
            })
    }

    fn kept<'a>(&self, record: &'a ByteRecord, line: u64) -> Result<Option<Kept<'a>>, MasterError> {
        let [
            exchange,
            segment,
            instrument,
            underlying,
            series,
            lot,
            expiry,
        ] = [0, 1, 2, 3, 4, 5, 6].map(|column| self.text(record, column, line));
        let Some(listed) = Exchange::from_name(exchange?) else {
            return Ok(None);
        };
        let Some(kind) = kind_of(instrument?, segment?) else {
            return Ok(None);
        };
        let underlying = underlying?;
        if !on_its_own_exchange(kind, listed, underlying, series?) {
            return Ok(None);
        }
        if !valid_underlying(underlying) {
            let text = underlying.to_string();
            return Err(MasterError::BadUnderlying { line, text });
        }
        Ok(Some(Kept {
            line,
            kind,
            underlying,
            lot: lot?,
            expiry: expiry?,
        }))
    }
}

impl Master {
    fn hold(&mut self, row: &Kept<'_>) -> Result<(), MasterError> {
        let (line, underlying) = (row.line, row.underlying.to_string());
        let Some(lot) = whole_lot(row.lot) else {
            let text = row.lot.to_string();
            return Err(MasterError::BadLot {
                line,
                underlying,
                text,
            });
        };
        if row.kind == InstrumentKind::Equity {
            return match self.equities.insert(underlying.clone(), lot) {
                Some(_) => Err(MasterError::ListedTwice { line, underlying }),
                None => Ok(()),
            };
        }
        let format = format_description!("[year]-[month]-[day]");
        let Ok(expiry) = Date::parse(row.expiry, format) else {
            let text = row.expiry.to_string();
            return Err(MasterError::BadExpiry {
                line,
                underlying,
                text,
            });
        };
        let kind = row.kind;
        let contract = Contract {
            kind,
            underlying: underlying.clone(),
            expiry,
        };
        match self.contracts.entry(contract) {
            Entry::Vacant(place) => {
                place.insert(lot);
                Ok(())
            }
            Entry::Occupied(held) if *held.get() == lot => Ok(()),
            Entry::Occupied(_) => Err(MasterError::TwoLots {
                line,
                kind,
                underlying,
                expiry,
            }),
        }
    }

    fn holds(&self, kind: InstrumentKind) -> bool {
        match kind {
            InstrumentKind::Equity => !self.equities.is_empty(),
            _ => self.contracts.keys().any(|contract| contract.kind == kind),
        }
    }
}

pub fn read_master(source: impl Read) -> Result<Master, MasterError> {
    let mut reader = ReaderBuilder::new().from_reader(source);
    let columns = Columns::of(reader.byte_headers().map_err(unread)?)?;
    let mut master = Master::default();
    let mut record = ByteRecord::new();
    while reader.read_byte_record(&mut record).map_err(unread)? {
        let line = record.position().map_or(0, |position| position.line());
        if let Some(row) = columns.kept(&record, line)? {
            master.hold(&row)?;
        }
    }
    match HELD_KINDS.into_iter().find(|kind| !master.holds(*kind)) {
        Some(kind) => Err(MasterError::NoRows(kind.name())),
        None => Ok(master),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/lot_master.rs"]
mod tests;
