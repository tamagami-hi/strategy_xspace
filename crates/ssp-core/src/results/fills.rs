use super::ResultsError;
use super::table::{
    Columns, Table, at, bools, dates, days_date, field, key_at, keys, nano_type, nanos, optional,
    reason_type, values,
};
use crate::instrument::InstrumentKey;
use arrow::array::{ArrayRef, DictionaryArray};
use arrow::datatypes::{DataType, Field, Int8Type, Int32Type, Int64Type, UInt16Type, UInt32Type};
use std::sync::Arc;
use time::Date;

pub const FILLS_FILE: &str = "fills.parquet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn sign(self) -> i8 {
        match self {
            Self::Buy => 1,
            Self::Sell => -1,
        }
    }

    pub fn from_sign(sign: i8) -> Option<Self> {
        match sign {
            1 => Some(Self::Buy),
            -1 => Some(Self::Sell),
            _ => None,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FillReason {
    Entry,
    StopLoss,
    Target,
    Trail,
    TimeExit,
    OverallSl,
    ReEntry,
    Expiry,
    Signal,
    EntryCancelled,
}

impl FillReason {
    pub const ALL: [Self; 10] = [
        Self::Entry,
        Self::StopLoss,
        Self::Target,
        Self::Trail,
        Self::TimeExit,
        Self::OverallSl,
        Self::ReEntry,
        Self::Expiry,
        Self::Signal,
        Self::EntryCancelled,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::StopLoss => "stop_loss",
            Self::Target => "target",
            Self::Trail => "trail",
            Self::TimeExit => "time_exit",
            Self::OverallSl => "overall_sl",
            Self::ReEntry => "re_entry",
            Self::Expiry => "expiry",
            Self::Signal => "signal",
            Self::EntryCancelled => "entry_cancelled",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChargeComponents {
    pub stt: Option<i128>,
    pub stt_on_exercise: Option<i128>,
    pub exchange_txn: Option<i128>,
    pub sebi_fee: Option<i128>,
    pub stamp_duty: Option<i128>,
    pub ipft: Option<i128>,
    pub clearing: Option<i128>,
    pub brokerage: Option<i128>,
    pub gst: Option<i128>,
}

impl ChargeComponents {
    pub fn each(&self) -> [Option<i128>; 9] {
        [
            self.stt,
            self.stt_on_exercise,
            self.exchange_txn,
            self.sebi_fee,
            self.stamp_duty,
            self.ipft,
            self.clearing,
            self.brokerage,
            self.gst,
        ]
    }

    pub fn total(&self) -> Option<i128> {
        self.each()
            .into_iter()
            .try_fold(0i128, |sum, part| sum.checked_add(part?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionPrices {
    pub ltp: Option<i64>,
    pub bid: Option<i64>,
    pub ask: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fill {
    pub fill_id: u32,
    pub ts: i64,
    pub date: Date,
    pub decision_ts: i64,
    pub key: InstrumentKey,
    pub leg: u16,
    pub side: Side,
    pub opens: bool,
    pub quantity: i64,
    pub lots: i32,
    pub lot_size: i32,
    pub lot_size_verified: bool,
    pub fill_price: i64,
    pub decision: DecisionPrices,
    pub spread_slippage: Option<i64>,
    pub charges: ChargeComponents,
    pub fill_delay_seconds: i32,
    pub filled_at_decision_touch: bool,
    pub unfilled_at_close: bool,
    pub displayed_qty: Option<i64>,
    pub exceeded_displayed_qty: bool,
    pub settlement_approximate: bool,
    pub reason: FillReason,
}

impl Fill {
    pub fn is_settlement(&self) -> bool {
        !self.opens && self.reason == FillReason::Expiry
    }

    pub fn is_charged(&self) -> bool {
        !self.unfilled_at_close || self.charges.each().iter().any(Option::is_some)
    }

    pub fn at_last_trade(&self) -> bool {
        self.unfilled_at_close && self.is_charged()
    }
}

pub const COMPONENTS: [&str; 9] = [
    "stt",
    "stt_on_exercise",
    "exchange_txn",
    "sebi_fee",
    "stamp_duty",
    "ipft",
    "clearing",
    "brokerage",
    "gst",
];

impl Table for Fill {
    fn fields() -> Vec<Field> {
        let mut fields = vec![
            field("fill_id", DataType::UInt32, false),
            field("ts", DataType::Int64, false),
            field("date", DataType::Date32, false),
            field("decision_ts", DataType::Int64, false),
            field("key", DataType::Utf8, false),
            field("leg", DataType::UInt16, false),
            field("side", DataType::Int8, false),
            field("opens", DataType::Boolean, false),
            field("quantity", DataType::Int64, false),
            field("lots", DataType::Int32, false),
            field("lot_size", DataType::Int32, false),
            field("lot_size_verified", DataType::Boolean, false),
            field("fill_price", DataType::Int64, false),
            field("decision_ltp", DataType::Int64, true),
            field("decision_bid", DataType::Int64, true),
            field("decision_ask", DataType::Int64, true),
            field("spread_slippage", DataType::Int64, true),
            field("charges", nano_type(), true),
        ];
        fields.extend(COMPONENTS.map(|name| field(name, nano_type(), true)));
        fields.extend([
            field("fill_delay_seconds", DataType::Int32, false),
            field("filled_at_decision_touch", DataType::Boolean, false),
            field("unfilled_at_close", DataType::Boolean, false),
            field("displayed_qty", DataType::Int64, true),
            field("exceeded_displayed_qty", DataType::Boolean, false),
            field("settlement_approximate", DataType::Boolean, false),
            field("reason", reason_type(), false),
        ]);
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let mut columns = vec![
            values::<UInt32Type, _>(rows.iter().map(|r| r.fill_id)),
            values::<Int64Type, _>(rows.iter().map(|r| r.ts)),
            dates(rows.iter().map(|r| r.date)),
            values::<Int64Type, _>(rows.iter().map(|r| r.decision_ts)),
            keys(rows.iter().map(|r| &r.key)),
            values::<UInt16Type, _>(rows.iter().map(|r| r.leg)),
            values::<Int8Type, _>(rows.iter().map(|r| r.side.sign())),
            bools(rows.iter().map(|r| r.opens)),
            values::<Int64Type, _>(rows.iter().map(|r| r.quantity)),
            values::<Int32Type, _>(rows.iter().map(|r| r.lots)),
            values::<Int32Type, _>(rows.iter().map(|r| r.lot_size)),
            bools(rows.iter().map(|r| r.lot_size_verified)),
            values::<Int64Type, _>(rows.iter().map(|r| r.fill_price)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.decision.ltp)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.decision.bid)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.decision.ask)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.spread_slippage)),
            nanos(rows.iter().map(|r| r.charges.total()))?,
        ];
        for component in 0..COMPONENTS.len() {
            columns.push(nanos(rows.iter().map(|r| r.charges.each()[component]))?);
        }
        columns.extend([
            values::<Int32Type, _>(rows.iter().map(|r| r.fill_delay_seconds)),
            bools(rows.iter().map(|r| r.filled_at_decision_touch)),
            bools(rows.iter().map(|r| r.unfilled_at_close)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.displayed_qty)),
            bools(rows.iter().map(|r| r.exceeded_displayed_qty)),
            bools(rows.iter().map(|r| r.settlement_approximate)),
            Arc::new(
                rows.iter()
                    .map(|r| r.reason.name())
                    .collect::<DictionaryArray<Int32Type>>(),
            ),
        ]);
        Ok(columns)
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (fill_id, ts, date, decision_ts) =
            (columns.u32(), columns.i64(), columns.dates(), columns.i64());
        let (key, leg, side, opens) = (
            columns.strings(),
            columns.u16(),
            columns.i8(),
            columns.bools(),
        );
        let (quantity, lots, lot_size, verified) =
            (columns.i64(), columns.i32(), columns.i32(), columns.bools());
        let (fill_price, ltp, bid, ask, slippage) = (
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
        );
        columns.nanos();
        let parts: Vec<_> = COMPONENTS.iter().map(|_| columns.nanos()).collect();
        let (delay, at_decision, unfilled, displayed) = (
            columns.i32(),
            columns.bools(),
            columns.bools(),
            columns.i64(),
        );
        let (exceeded, approximate, reasons) =
            (columns.bools(), columns.bools(), columns.reasons());
        (0..columns.rows())
            .map(|row| {
                let part = |index: usize| at(parts[index], row);
                Ok(Fill {
                    fill_id: fill_id.value(row),
                    ts: ts.value(row),
                    date: days_date("date", date.value(row))?,
                    decision_ts: decision_ts.value(row),
                    key: key_at(key, row)?,
                    leg: leg.value(row),
                    side: Side::from_sign(side.value(row)).ok_or(ResultsError::Value {
                        column: "side",
                        value: side.value(row).to_string(),
                    })?,
                    opens: opens.value(row),
                    quantity: quantity.value(row),
                    lots: lots.value(row),
                    lot_size: lot_size.value(row),
                    lot_size_verified: verified.value(row),
                    fill_price: fill_price.value(row),
                    decision: DecisionPrices {
                        ltp: at(ltp, row),
                        bid: at(bid, row),
                        ask: at(ask, row),
                    },
                    spread_slippage: at(slippage, row),
                    charges: ChargeComponents {
                        stt: part(0),
                        stt_on_exercise: part(1),
                        exchange_txn: part(2),
                        sebi_fee: part(3),
                        stamp_duty: part(4),
                        ipft: part(5),
                        clearing: part(6),
                        brokerage: part(7),
                        gst: part(8),
                    },
                    fill_delay_seconds: delay.value(row),
                    filled_at_decision_touch: at_decision.value(row),
                    unfilled_at_close: unfilled.value(row),
                    displayed_qty: at(displayed, row),
                    exceeded_displayed_qty: exceeded.value(row),
                    settlement_approximate: approximate.value(row),
                    reason: FillReason::from_name(reasons[row]).ok_or(ResultsError::Value {
                        column: "reason",
                        value: reasons[row].to_string(),
                    })?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/fills.rs"]
mod tests;
