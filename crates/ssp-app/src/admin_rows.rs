use crate::db::tables::GST_ON_BROKERAGE;
use serde::Deserialize;
use serde_json::Value;
use ssp_core::archive::layout::parse_date;
use ssp_core::exchange::Exchange;
use ssp_core::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, DayKind, HolidayRow, InstrumentKind,
    LotSizeRow, RiskFreeRateRow, Segment, SessionRow,
};
use ssp_core::whatif::lock::sha256_hex;
use std::path::Path;
use time::macros::format_description;
use time::{Date, Time};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminRows {
    pub sessions: Vec<SessionRow>,
    pub rates: Vec<RiskFreeRateRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub holidays: Vec<HolidayRow>,
    events: Value,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketEvent {
    pub date: Date,
    pub kind: String,
    pub underlying: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct File {
    market_sessions: Vec<Session>,
    risk_free_rates: Vec<Rate>,
    lot_sizes: Vec<Lot>,
    charge_rates: Vec<Charge>,
    exchange_holidays: Vec<Holiday>,
    full_weekend_sessions: Vec<Holiday>,
    market_events: Value,
}

#[derive(Deserialize)]
struct Session {
    id: i64,
    exchange: String,
    segment: String,
    open: String,
    close: String,
    expiring_index_close: Option<String>,
    effective_from: String,
    #[serde(default)]
    verified: bool,
}

#[derive(Deserialize)]
struct Holiday {
    id: i64,
    date: String,
    exchange: String,
}

#[derive(Deserialize)]
struct Event {
    id: i64,
    date: String,
    kind: String,
    underlying: Option<String>,
}

#[derive(Deserialize)]
struct Rate {
    id: i64,
    effective_from: String,
    rate_ppb: i64,
}

#[derive(Deserialize)]
struct Lot {
    id: i64,
    underlying: String,
    instrument_kind: String,
    lot_size: i32,
    first_expiry: String,
    #[serde(default)]
    verified: bool,
}

#[derive(Deserialize)]
struct Charge {
    id: i64,
    exchange: String,
    instrument_kind: String,
    component: String,
    side: String,
    basis: String,
    rate_ppb: i64,
    applies_to: Option<Vec<String>>,
    effective_from: String,
    #[serde(default)]
    verified: bool,
}

struct Row {
    table: &'static str,
    id: i64,
}

impl Row {
    fn named<T>(
        &self,
        what: &str,
        value: &str,
        from: impl Fn(&str) -> Option<T>,
    ) -> Result<T, String> {
        from(value).ok_or_else(|| {
            format!(
                "{} row {} names {value:?}, which is no {what}",
                self.table, self.id
            )
        })
    }

    fn date(&self, value: &str) -> Result<Date, String> {
        self.named("date written YYYY-MM-DD", value, parse_date)
    }

    fn time(&self, value: &str) -> Result<Time, String> {
        let format = format_description!("[hour]:[minute]:[second]");
        self.named("time written HH:MM:SS", value, |text| {
            Time::parse(text, format).ok()
        })
    }
}

impl AdminRows {
    pub fn market_events(&self) -> Result<Vec<MarketEvent>, String> {
        let refused = |error| format!("market_events of the admin rows file: {error}");
        let rows = Option::<Vec<Event>>::deserialize(&self.events).map_err(refused)?;
        rows.unwrap_or_default().iter().map(event).collect()
    }
}

pub fn read_admin_rows(path: &Path) -> Result<AdminRows, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let refused =
        |detail: String| format!("{} is not an admin rows file: {detail}", path.display());
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|error| refused(error.to_string()))?;
    if !value.is_object() {
        return Err(refused("it holds no object of tables".to_string()));
    }
    let file = File::deserialize(value).map_err(|error| refused(error.to_string()))?;
    Ok(AdminRows {
        sessions: file
            .market_sessions
            .iter()
            .map(session)
            .collect::<Result<_, _>>()?,
        rates: file
            .risk_free_rates
            .iter()
            .map(rate)
            .collect::<Result<_, _>>()?,
        lot_sizes: file.lot_sizes.iter().map(lot).collect::<Result<_, _>>()?,
        charges: file
            .charge_rates
            .iter()
            .map(charge)
            .collect::<Result<_, _>>()?,
        holidays: days(
            &file.exchange_holidays,
            "exchange_holidays",
            DayKind::Holiday,
        )
        .chain(days(
            &file.full_weekend_sessions,
            "full_weekend_sessions",
            DayKind::FullSession,
        ))
        .collect::<Result<_, _>>()?,
        events: file.market_events,
        sha256: sha256_hex(&bytes),
    })
}

fn session(found: &Session) -> Result<SessionRow, String> {
    let row = Row {
        table: "market_sessions",
        id: found.id,
    };
    Ok(SessionRow {
        id: found.id,
        exchange: row.named("exchange", &found.exchange, Exchange::from_name)?,
        segment: row.named("segment", &found.segment, Segment::from_name)?,
        open: row.time(&found.open)?,
        close: row.time(&found.close)?,
        expiring_index_close: found
            .expiring_index_close
            .as_deref()
            .map(|close| row.time(close))
            .transpose()?,
        effective_from: row.date(&found.effective_from)?,
        verified: found.verified,
        on_date: None,
    })
}

fn days<'a>(
    found: &'a [Holiday],
    table: &'static str,
    kind: DayKind,
) -> impl Iterator<Item = Result<HolidayRow, String>> + 'a {
    found.iter().map(move |found| {
        let row = Row {
            table,
            id: found.id,
        };
        Ok(HolidayRow {
            date: row.date(&found.date)?,
            exchange: row.named("exchange", &found.exchange, Exchange::from_name)?,
            kind,
        })
    })
}

fn event(found: &Event) -> Result<MarketEvent, String> {
    let row = Row {
        table: "market_events",
        id: found.id,
    };
    Ok(MarketEvent {
        date: row.date(&found.date)?,
        kind: found.kind.clone(),
        underlying: found.underlying.clone(),
    })
}

fn rate(found: &Rate) -> Result<RiskFreeRateRow, String> {
    let row = Row {
        table: "risk_free_rates",
        id: found.id,
    };
    Ok(RiskFreeRateRow {
        id: found.id,
        effective_from: row.date(&found.effective_from)?,
        rate_ppb: found.rate_ppb,
    })
}

fn lot(found: &Lot) -> Result<LotSizeRow, String> {
    let row = Row {
        table: "lot_sizes",
        id: found.id,
    };
    Ok(LotSizeRow {
        id: found.id,
        underlying: found.underlying.clone(),
        instrument_kind: row.named(
            "instrument kind",
            &found.instrument_kind,
            InstrumentKind::from_name,
        )?,
        lot_size: found.lot_size,
        first_expiry: row.date(&found.first_expiry)?,
        verified: found.verified,
    })
}

fn charge(found: &Charge) -> Result<ChargeRow, String> {
    let row = Row {
        table: "charge_rates",
        id: found.id,
    };
    let applies_to = found.applies_to.as_ref().map(|names| {
        names
            .iter()
            .filter(|name| name.as_str() != GST_ON_BROKERAGE)
            .map(|name| row.named("charge component", name, ChargeComponent::from_name))
            .collect::<Result<Vec<_>, _>>()
    });
    Ok(ChargeRow {
        id: found.id,
        exchange: row.named("exchange", &found.exchange, Exchange::from_name)?,
        instrument_kind: row.named(
            "instrument kind",
            &found.instrument_kind,
            InstrumentKind::from_name,
        )?,
        component: row.named(
            "charge component",
            &found.component,
            ChargeComponent::from_name,
        )?,
        side: row.named("side", &found.side, ChargeSide::from_name)?,
        basis: row.named("basis", &found.basis, ChargeBasis::from_name)?,
        rate_ppb: found.rate_ppb,
        applies_to: applies_to.transpose()?,
        effective_from: row.date(&found.effective_from)?,
        verified: found.verified,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/admin_rows.rs"]
mod tests;
