use crate::exchange::{Exchange, UnderlyingKind};
use time::{Date, Time};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Segment {
    Fo,
    Cm,
}

impl Segment {
    pub const ALL: [Self; 2] = [Self::Fo, Self::Cm];

    pub fn name(self) -> &'static str {
        match self {
            Self::Fo => "fo",
            Self::Cm => "cm",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|segment| segment.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentKind {
    IndexOption,
    IndexFuture,
    StockFuture,
    StockOption,
    Equity,
    EquityIntraday,
    EquityDelivery,
}

impl InstrumentKind {
    pub const ALL: [Self; 7] = [
        Self::IndexOption,
        Self::IndexFuture,
        Self::StockFuture,
        Self::StockOption,
        Self::Equity,
        Self::EquityIntraday,
        Self::EquityDelivery,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::IndexOption => "index_option",
            Self::IndexFuture => "index_future",
            Self::StockFuture => "stock_future",
            Self::StockOption => "stock_option",
            Self::Equity => "equity",
            Self::EquityIntraday => "equity_intraday",
            Self::EquityDelivery => "equity_delivery",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn segment(self) -> Segment {
        match self {
            Self::IndexOption | Self::IndexFuture | Self::StockFuture | Self::StockOption => {
                Segment::Fo
            }
            Self::Equity | Self::EquityIntraday | Self::EquityDelivery => Segment::Cm,
        }
    }

    pub fn is_option(self) -> bool {
        matches!(self, Self::IndexOption | Self::StockOption)
    }

    pub fn option_on(underlying: UnderlyingKind) -> Self {
        match underlying {
            UnderlyingKind::Index => Self::IndexOption,
            UnderlyingKind::Stock => Self::StockOption,
        }
    }

    pub fn future_on(underlying: UnderlyingKind) -> Self {
        match underlying {
            UnderlyingKind::Index => Self::IndexFuture,
            UnderlyingKind::Stock => Self::StockFuture,
        }
    }

    fn is_index_derivative(self) -> bool {
        matches!(self, Self::IndexOption | Self::IndexFuture)
    }

    pub fn of_day(kinds: impl IntoIterator<Item = Self>) -> Option<Self> {
        let kinds: std::collections::BTreeSet<Self> = kinds.into_iter().collect();
        match kinds.contains(&Self::IndexOption) {
            true => Some(Self::IndexOption),
            false => kinds.last().copied(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChargeComponent {
    Stt,
    SttOnExercise,
    ExchangeTxn,
    SebiFee,
    StampDuty,
    Ipft,
    Clearing,
    Gst,
}

impl ChargeComponent {
    pub const ALL: [Self; 8] = [
        Self::Stt,
        Self::SttOnExercise,
        Self::ExchangeTxn,
        Self::SebiFee,
        Self::StampDuty,
        Self::Ipft,
        Self::Clearing,
        Self::Gst,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Stt => "stt",
            Self::SttOnExercise => "stt_on_exercise",
            Self::ExchangeTxn => "exchange_txn",
            Self::SebiFee => "sebi_fee",
            Self::StampDuty => "stamp_duty",
            Self::Ipft => "ipft",
            Self::Clearing => "clearing",
            Self::Gst => "gst",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|component| component.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChargeSide {
    Buy,
    Sell,
    Both,
}

impl ChargeSide {
    pub const ALL: [Self; 3] = [Self::Buy, Self::Sell, Self::Both];

    pub fn name(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Both => "both",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|side| side.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChargeBasis {
    PremiumTurnover,
    Turnover,
    SettlementValue,
    Charges,
}

impl ChargeBasis {
    pub const ALL: [Self; 4] = [
        Self::PremiumTurnover,
        Self::Turnover,
        Self::SettlementValue,
        Self::Charges,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::PremiumTurnover => "premium_turnover",
            Self::Turnover => "turnover",
            Self::SettlementValue => "settlement_value",
            Self::Charges => "charges",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|basis| basis.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRow {
    pub id: i64,
    pub exchange: Exchange,
    pub segment: Segment,
    pub open: Time,
    pub close: Time,
    pub expiring_index_close: Option<Time>,
    pub effective_from: Date,
    pub verified: bool,
    pub on_date: Option<Date>,
}

impl SessionRow {
    pub fn is_special(&self) -> bool {
        self.on_date.is_some()
    }

    pub fn close_for(&self, kind: InstrumentKind, expiry: Option<Date>, date: Date) -> Time {
        match self.expiring_index_close {
            Some(expiring) if kind.is_index_derivative() && expiry == Some(date) => expiring,
            _ => self.close,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayKind {
    Holiday,
    FullSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolidayRow {
    pub date: Date,
    pub exchange: Exchange,
    pub kind: DayKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotSizeRow {
    pub id: i64,
    pub underlying: String,
    pub instrument_kind: InstrumentKind,
    pub lot_size: i32,
    pub first_expiry: Date,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeRow {
    pub id: i64,
    pub exchange: Exchange,
    pub instrument_kind: InstrumentKind,
    pub component: ChargeComponent,
    pub side: ChargeSide,
    pub basis: ChargeBasis,
    pub rate_ppb: i64,
    pub applies_to: Option<Vec<ChargeComponent>>,
    pub effective_from: Date,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskFreeRateRow {
    pub id: i64,
    pub effective_from: Date,
    pub rate_ppb: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokeragePlanRow {
    pub id: i64,
    pub name: String,
    pub instrument_kind: InstrumentKind,
    pub per_order_paise: Option<i64>,
    pub pct_ppb: Option<i64>,
    pub cap_paise: Option<i64>,
    pub effective_from: Date,
    pub verified: bool,
}

pub fn in_force<T>(
    rows: &[T],
    applies: impl Fn(&T) -> bool,
    from: impl Fn(&T) -> Date,
    on: Date,
) -> Option<&T> {
    let mut held = rows.iter().filter(|row| applies(row) && from(row) <= on);
    let first = held.next()?;
    let (newest, tied) = held.fold((first, false), |(newest, tied), row| {
        match from(row).cmp(&from(newest)) {
            std::cmp::Ordering::Greater => (row, false),
            std::cmp::Ordering::Equal => (newest, true),
            std::cmp::Ordering::Less => (newest, tied),
        }
    });
    (!tied).then_some(newest)
}

pub fn session_in_force(
    rows: &[SessionRow],
    exchange: Exchange,
    segment: Segment,
    date: Date,
) -> Option<&SessionRow> {
    let applies = |row: &SessionRow| row.exchange == exchange && row.segment == segment;
    let special = rows
        .iter()
        .find(|row| applies(row) && row.on_date == Some(date));
    special.or_else(|| {
        in_force(
            rows,
            |row| applies(row) && !row.is_special(),
            |row| row.effective_from,
            date,
        )
    })
}

pub fn session_for(
    rows: &[SessionRow],
    exchange: Exchange,
    kind: InstrumentKind,
    date: Date,
) -> Option<&SessionRow> {
    session_in_force(rows, exchange, kind.segment(), date)
}

pub fn holiday_on(rows: &[HolidayRow], exchange: Exchange, date: Date) -> Option<&HolidayRow> {
    rows.iter()
        .find(|row| row.date == date && row.exchange == exchange && row.kind == DayKind::Holiday)
}

pub fn rate_in_force(rows: &[RiskFreeRateRow], date: Date) -> Option<&RiskFreeRateRow> {
    in_force(rows, |_| true, |row| row.effective_from, date)
}

pub fn charge_in_force(
    rows: &[ChargeRow],
    exchange: Exchange,
    instrument_kind: InstrumentKind,
    component: ChargeComponent,
    side: ChargeSide,
    fill_date: Date,
) -> Option<&ChargeRow> {
    in_force(
        rows,
        |row| {
            row.exchange == exchange
                && row.instrument_kind == instrument_kind
                && row.component == component
                && row.side == side
        },
        |row| row.effective_from,
        fill_date,
    )
}

pub fn lot_size_in_force<'a>(
    rows: &'a [LotSizeRow],
    underlying: &str,
    instrument_kind: InstrumentKind,
    expiry_or_equity_day: Date,
) -> Option<&'a LotSizeRow> {
    let held =
        |row: &LotSizeRow| row.underlying == underlying && row.instrument_kind == instrument_kind;
    let found = in_force(rows, held, |row| row.first_expiry, expiry_or_equity_day);
    if found.is_some() || instrument_kind != InstrumentKind::Equity {
        return found;
    }
    rows.iter()
        .filter(|row| held(row))
        .min_by_key(|row| row.first_expiry)
}

pub fn brokerage_in_force<'a>(
    rows: &'a [BrokeragePlanRow],
    name: &str,
    instrument_kind: InstrumentKind,
    date: Date,
) -> Option<&'a BrokeragePlanRow> {
    in_force(
        rows,
        |row| row.name == name && row.instrument_kind == instrument_kind,
        |row| row.effective_from,
        date,
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/core/tables.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/core/tables_special.rs"]
mod special_tests;
