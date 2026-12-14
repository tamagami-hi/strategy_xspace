use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ssp_core::backtest::matrix::kind;
use ssp_core::costs::freeze::FreezeRow;
use ssp_core::exchange::Exchange;
use ssp_core::metrics::positions::Books;
use ssp_core::results::settings::iso_date;
use ssp_core::spec::document::{Document, StrategyType};
use ssp_core::spec::validate::validate;
use ssp_core::tables::{
    BrokeragePlanRow, ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind,
    LotSizeRow,
};
use std::collections::BTreeSet;
use time::Date;

pub const CHARGE_ROWS: &str = "charge_rows";
pub const BROKERAGE_ROWS: &str = "brokerage_rows";
pub const LOT_SIZE_ROWS: &str = "lot_size_rows";
pub const FREEZE_ROWS: &str = "freeze_rows";

fn validated(document: &Value) -> Result<Document, String> {
    let validated = validate(&document.to_string());
    let no_longer = || "the run's document no longer validates".to_string();
    validated.document.ok_or_else(no_longer)
}

pub fn run_kind(document: &Value) -> Result<InstrumentKind, String> {
    kind(&validated(document)?).map_err(|error| error.to_string())
}

pub fn run_books(document: &Value) -> Result<Books, String> {
    Ok(Books::of(&validated(document)?))
}

pub fn is_intraday(document: &Value) -> Result<bool, String> {
    Ok(validated(document)?.strategy_type == StrategyType::Intraday)
}

#[derive(Debug, Serialize, Deserialize)]
struct Charge {
    id: i64,
    exchange: String,
    instrument_kind: String,
    component: String,
    side: String,
    basis: String,
    rate_ppb: i64,
    applies_to: Option<Vec<String>>,
    #[serde(with = "iso_date")]
    effective_from: Date,
    verified: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Brokerage {
    id: i64,
    name: String,
    instrument_kind: String,
    per_order_paise: Option<i64>,
    pct_ppb: Option<i64>,
    cap_paise: Option<i64>,
    #[serde(with = "iso_date")]
    effective_from: Date,
    verified: bool,
}

#[derive(Debug, Serialize)]
struct Lot {
    id: i64,
    underlying: String,
    instrument_kind: String,
    lot_size: i32,
    #[serde(with = "iso_date")]
    first_expiry: Date,
    verified: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Freeze {
    id: i64,
    underlying: String,
    instrument_kind: String,
    freeze_qty: i64,
    #[serde(with = "iso_date")]
    effective_from: Date,
    verified: bool,
}

impl Freeze {
    fn of(row: &FreezeRow) -> Self {
        Self {
            id: row.id,
            underlying: row.underlying.clone(),
            instrument_kind: row.instrument_kind.name().to_string(),
            freeze_qty: row.freeze_qty,
            effective_from: row.effective_from,
            verified: row.verified,
        }
    }

    fn row(self) -> Option<FreezeRow> {
        Some(FreezeRow {
            id: self.id,
            instrument_kind: InstrumentKind::from_name(&self.instrument_kind)?,
            underlying: self.underlying,
            freeze_qty: self.freeze_qty,
            effective_from: self.effective_from,
            verified: self.verified,
        })
    }
}

impl Lot {
    fn of(row: &LotSizeRow) -> Self {
        Self {
            id: row.id,
            underlying: row.underlying.clone(),
            instrument_kind: row.instrument_kind.name().to_string(),
            lot_size: row.lot_size,
            first_expiry: row.first_expiry,
            verified: row.verified,
        }
    }
}

impl Charge {
    fn of(row: &ChargeRow) -> Self {
        Self {
            id: row.id,
            exchange: row.exchange.name().to_string(),
            instrument_kind: row.instrument_kind.name().to_string(),
            component: row.component.name().to_string(),
            side: row.side.name().to_string(),
            basis: row.basis.name().to_string(),
            rate_ppb: row.rate_ppb,
            applies_to: row.applies_to.as_ref().map(|components| {
                let names = components.iter().map(|component| component.name());
                names.map(str::to_string).collect()
            }),
            effective_from: row.effective_from,
            verified: row.verified,
        }
    }

    fn row(self) -> Option<ChargeRow> {
        let applies_to = match &self.applies_to {
            None => None,
            Some(names) => Some(
                names
                    .iter()
                    .map(|name| ChargeComponent::from_name(name))
                    .collect::<Option<Vec<_>>>()?,
            ),
        };
        Some(ChargeRow {
            id: self.id,
            exchange: Exchange::from_name(&self.exchange)?,
            instrument_kind: InstrumentKind::from_name(&self.instrument_kind)?,
            component: ChargeComponent::from_name(&self.component)?,
            side: ChargeSide::from_name(&self.side)?,
            basis: ChargeBasis::from_name(&self.basis)?,
            rate_ppb: self.rate_ppb,
            applies_to,
            effective_from: self.effective_from,
            verified: self.verified,
        })
    }
}

impl Brokerage {
    fn of(row: &BrokeragePlanRow) -> Self {
        Self {
            id: row.id,
            name: row.name.clone(),
            instrument_kind: row.instrument_kind.name().to_string(),
            per_order_paise: row.per_order_paise,
            pct_ppb: row.pct_ppb,
            cap_paise: row.cap_paise,
            effective_from: row.effective_from,
            verified: row.verified,
        }
    }

    fn row(self) -> Option<BrokeragePlanRow> {
        Some(BrokeragePlanRow {
            id: self.id,
            instrument_kind: InstrumentKind::from_name(&self.instrument_kind)?,
            name: self.name,
            per_order_paise: self.per_order_paise,
            pct_ppb: self.pct_ppb,
            cap_paise: self.cap_paise,
            effective_from: self.effective_from,
            verified: self.verified,
        })
    }
}

pub fn charges_used(rows: &[ChargeRow], used: &BTreeSet<i64>) -> Result<Value, String> {
    let kept: Vec<Charge> = rows
        .iter()
        .filter(|row| used.contains(&row.id))
        .map(Charge::of)
        .collect();
    serde_json::to_value(kept).map_err(|error| error.to_string())
}

pub fn brokerage_used(rows: &[BrokeragePlanRow], used: &BTreeSet<i64>) -> Result<Value, String> {
    let kept: Vec<Brokerage> = rows
        .iter()
        .filter(|row| used.contains(&row.id))
        .map(Brokerage::of)
        .collect();
    serde_json::to_value(kept).map_err(|error| error.to_string())
}

pub fn lots_used(rows: &[LotSizeRow], used: &BTreeSet<i64>) -> Result<Value, String> {
    let kept: Vec<Lot> = rows
        .iter()
        .filter(|row| used.contains(&row.id))
        .map(Lot::of)
        .collect();
    serde_json::to_value(kept).map_err(|error| error.to_string())
}

pub fn freezes_used(rows: &[FreezeRow], used: &BTreeSet<i64>) -> Result<Value, String> {
    let kept: Vec<Freeze> = rows
        .iter()
        .filter(|row| used.contains(&row.id))
        .map(Freeze::of)
        .collect();
    serde_json::to_value(kept).map_err(|error| error.to_string())
}

fn kept<T: DeserializeOwned>(summary: &Value, key: &str) -> Result<Vec<T>, String> {
    let rows = summary
        .get(key)
        .ok_or_else(|| format!("the run's summary keeps no {key}"))?;
    serde_json::from_value(rows.clone()).map_err(|error| format!("{key}: {error}"))
}

pub fn charges_of(summary: &Value) -> Result<Vec<ChargeRow>, String> {
    kept::<Charge>(summary, CHARGE_ROWS)?
        .into_iter()
        .map(|charge| {
            let id = charge.id;
            charge
                .row()
                .ok_or_else(|| format!("{CHARGE_ROWS}: row {id} names no known value"))
        })
        .collect()
}

pub fn brokerage_of(summary: &Value) -> Result<Vec<BrokeragePlanRow>, String> {
    kept::<Brokerage>(summary, BROKERAGE_ROWS)?
        .into_iter()
        .map(|brokerage| {
            let id = brokerage.id;
            brokerage
                .row()
                .ok_or_else(|| format!("{BROKERAGE_ROWS}: row {id} names no known value"))
        })
        .collect()
}

pub fn freezes_of(summary: &Value) -> Result<Vec<FreezeRow>, String> {
    if summary.get(FREEZE_ROWS).is_none() {
        return Ok(Vec::new());
    }
    kept::<Freeze>(summary, FREEZE_ROWS)?
        .into_iter()
        .map(|freeze| {
            let id = freeze.id;
            freeze
                .row()
                .ok_or_else(|| format!("{FREEZE_ROWS}: row {id} names no known value"))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/charged.rs"]
mod tests;
