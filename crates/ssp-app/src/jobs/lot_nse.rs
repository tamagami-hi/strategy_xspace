use crate::admin::lots::valid_underlying;
use crate::jobs::lot_master::{Contract, whole_lot};
use crate::jobs::nse_freeze::{
    BID_INTERVAL, FreezeKey, KindReading, MAX_TRADE_QTY, NseFreezes, NseTicks, freeze_of, tick_of,
};
use csv::{ByteRecord, ReaderBuilder};
use ssp_core::span::elm::stored::indian;
use ssp_core::tables::InstrumentKind;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::str::from_utf8;
use time::{Date, OffsetDateTime};

const COLUMNS: [&str; 5] = [
    "FinInstrmNm",
    "TckrSymb",
    "XpryDt",
    "MinLot",
    "NewBrdLotQty",
];
const KINDS: [(&str, InstrumentKind); 4] = [
    ("OPTIDX", InstrumentKind::IndexOption),
    ("FUTIDX", InstrumentKind::IndexFuture),
    ("FUTSTK", InstrumentKind::StockFuture),
    ("OPTSTK", InstrumentKind::StockOption),
];
const SECONDS_BEFORE_1980: i64 = 315_532_800;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct NseLots {
    pub contracts: BTreeMap<Contract, i32>,
    pub unequal: BTreeSet<Contract>,
    pub freezes: NseFreezes,
    pub ticks: NseTicks,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NseError {
    #[error("NSE's contract file cannot be read: {0}")]
    Unread(String),
    #[error("NSE's contract file has no {0} column")]
    NoColumn(&'static str),
    #[error("NSE's contract file has no {0} row")]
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
    #[error("line {line}: {underlying}'s expiry {text:?} is not a number of seconds")]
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
}

struct Columns {
    found: [usize; COLUMNS.len()],
    max_trade_qty: Option<usize>,
    bid_interval: Option<usize>,
}

struct Row<'a> {
    line: u64,
    contract: Contract,
    lot: &'a str,
    new_lot: &'a str,
    max_trade_qty: Option<&'a str>,
    bid_interval: Option<&'a str>,
}

pub fn contract_file(date: Date) -> String {
    format!("NSE_FO_contract_{}.csv.gz", indian(date))
}

fn expiry_of(text: &str) -> Option<Date> {
    let seconds = text.parse::<i64>().ok()?.checked_add(SECONDS_BEFORE_1980)?;
    OffsetDateTime::from_unix_timestamp(seconds)
        .ok()
        .map(OffsetDateTime::date)
}

fn optional(record: &ByteRecord, column: Option<usize>) -> Option<&str> {
    let cell = record.get(column?)?;
    from_utf8(cell).ok().map(str::trim)
}

impl Columns {
    fn of(header: &ByteRecord) -> Result<Self, NseError> {
        let position = |name: &str| {
            header
                .iter()
                .position(|cell| cell.trim_ascii() == name.as_bytes())
        };
        let mut found = [0; COLUMNS.len()];
        for (place, name) in found.iter_mut().zip(COLUMNS) {
            *place = position(name).ok_or(NseError::NoColumn(name))?;
        }
        Ok(Self {
            found,
            max_trade_qty: position(MAX_TRADE_QTY),
            bid_interval: position(BID_INTERVAL),
        })
    }

    fn text<'a>(
        &self,
        record: &'a ByteRecord,
        column: usize,
        line: u64,
    ) -> Result<&'a str, NseError> {
        let cell = record.get(self.found[column]).unwrap_or_default();
        from_utf8(cell)
            .map(str::trim)
            .map_err(|_| NseError::NotText {
                line,
                column: COLUMNS[column],
            })
    }

    fn row<'a>(
        &self,
        record: &'a ByteRecord,
        line: u64,
        seen: &mut BTreeSet<&'static str>,
    ) -> Result<Option<Row<'a>>, NseError> {
        let instrument = self.text(record, 0, line)?;
        let Some((name, kind)) = KINDS.into_iter().find(|(name, _)| *name == instrument) else {
            return Ok(None);
        };
        seen.insert(name);
        let underlying = self.text(record, 1, line)?;
        if !valid_underlying(underlying) {
            let text = underlying.to_string();
            return Err(NseError::BadUnderlying { line, text });
        }
        let expiry = self.text(record, 2, line)?;
        let Some(expiry) = expiry_of(expiry) else {
            let (underlying, text) = (underlying.to_string(), expiry.to_string());
            return Err(NseError::BadExpiry {
                line,
                underlying,
                text,
            });
        };
        let contract = Contract {
            kind,
            underlying: underlying.to_string(),
            expiry,
        };
        Ok(Some(Row {
            line,
            contract,
            lot: self.text(record, 3, line)?,
            new_lot: self.text(record, 4, line)?,
            max_trade_qty: optional(record, self.max_trade_qty),
            bid_interval: optional(record, self.bid_interval),
        }))
    }
}

impl NseLots {
    fn hold(&mut self, row: Row<'_>) -> Result<(), NseError> {
        let Some(lot) = whole_lot(row.lot) else {
            return Err(NseError::BadLot {
                line: row.line,
                underlying: row.contract.underlying,
                text: row.lot.to_string(),
            });
        };
        if whole_lot(row.new_lot) != Some(lot) {
            self.unequal.insert(row.contract);
            return Ok(());
        }
        match self.contracts.entry(row.contract) {
            Entry::Vacant(place) => {
                place.insert(lot);
                Ok(())
            }
            Entry::Occupied(held) if *held.get() == lot => Ok(()),
            Entry::Occupied(held) => {
                let contract = held.key().clone();
                Err(NseError::TwoLots {
                    line: row.line,
                    kind: contract.kind,
                    underlying: contract.underlying,
                    expiry: contract.expiry,
                })
            }
        }
    }
}

pub fn read_nse(source: impl Read) -> Result<NseLots, NseError> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(source);
    let header = reader
        .byte_headers()
        .map_err(|error| NseError::Unread(error.to_string()))?;
    let columns = Columns::of(header)?;
    let mut lots = NseLots::default();
    let mut freezes = KindReading::default();
    let mut ticks = KindReading::default();
    let mut seen = BTreeSet::new();
    let mut record = ByteRecord::new();
    while reader
        .read_byte_record(&mut record)
        .map_err(|error| NseError::Unread(error.to_string()))?
    {
        let line = record.position().map_or(0, |position| position.line());
        if let Some(row) = columns.row(&record, line, &mut seen)? {
            let key = FreezeKey {
                underlying: row.contract.underlying.clone(),
                kind: row.contract.kind,
            };
            freezes.hold(key.clone(), row.max_trade_qty.and_then(freeze_of));
            ticks.hold(key, row.bid_interval.and_then(tick_of));
            lots.hold(row)?;
        }
    }
    if let Some((name, _)) = KINDS.into_iter().find(|(name, _)| !seen.contains(name)) {
        return Err(NseError::NoRows(name));
    }
    for contract in &lots.unequal {
        lots.contracts.remove(contract);
    }
    lots.freezes = freezes.freezes();
    lots.ticks = ticks.ticks();
    Ok(lots)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/lot_nse.rs"]
mod tests;
