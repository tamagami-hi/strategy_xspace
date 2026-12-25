use super::by_name;
use crate::results::settings::iso_date;
use crate::splits::StockSplit;
use crate::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LotStandIn {
    pub row: i64,
    pub underlying: String,
    #[serde(with = "by_name")]
    pub instrument_kind: InstrumentKind,
    pub lot_size: i32,
    pub row_lot_size: i32,
    #[serde(with = "iso_date")]
    pub first_expiry: Date,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proposed: Vec<String>,
    #[serde(with = "iso_date")]
    pub from: Date,
    #[serde(with = "iso_date")]
    pub to: Date,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoLot {
    pub underlying: String,
    #[serde(with = "by_name")]
    pub instrument_kind: InstrumentKind,
    #[serde(with = "iso_date")]
    pub first_expiry: Date,
    pub before: String,
    #[serde(with = "iso_date")]
    pub first_day: Date,
    #[serde(with = "iso_date")]
    pub from: Date,
    #[serde(with = "iso_date")]
    pub to: Date,
}

pub type Listed = (Date, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareLots {
    row: LotSizeRow,
    listed: BTreeSet<Listed>,
}

fn first_row<'a>(
    rows: &'a [LotSizeRow],
    underlying: &str,
    kind: InstrumentKind,
) -> Option<&'a LotSizeRow> {
    let held = |row: &&LotSizeRow| row.underlying == underlying && row.instrument_kind == kind;
    let first = rows
        .iter()
        .filter(held)
        .min_by_key(|row| row.first_expiry)?;
    lot_size_in_force(rows, underlying, kind, first.first_expiry)
}

pub fn lots_from(rows: &[LotSizeRow], underlying: &str, kind: InstrumentKind) -> Option<Date> {
    first_row(rows, underlying, kind).map(|row| row.first_expiry)
}

pub fn bare_lots(
    rows: &[LotSizeRow],
    underlying: &str,
    kind: InstrumentKind,
    listed: impl Iterator<Item = Listed>,
) -> Result<Option<BareLots>, Date> {
    let bare: BTreeSet<Listed> = listed
        .filter(|(expiry, _)| lot_size_in_force(rows, underlying, kind, *expiry).is_none())
        .collect();
    let Some((earliest, _)) = bare.first().copied() else {
        return Ok(None);
    };
    let row = first_row(rows, underlying, kind).ok_or(earliest)?;
    match bare.range((row.first_expiry, 0)..).next() {
        Some((tied, _)) => Err(*tied),
        None => Ok(Some(BareLots {
            row: row.clone(),
            listed: bare,
        })),
    }
}

impl NoLot {
    fn is_over(&self, split: &StockSplit) -> bool {
        (self.first_day, &self.before) == (split.first_day, &split.words())
    }
}

struct Scaled {
    lot_size: i32,
    before: Vec<String>,
    proposed: Vec<String>,
}

impl Scaled {
    fn is_that_of(&self, lot: &LotStandIn) -> bool {
        (&self.before, &self.proposed) == (&lot.before, &lot.proposed)
    }
}

fn taken_off(lot_size: i32, split: &StockSplit) -> Option<i32> {
    let shares = lot_size.checked_mul(split.old_shares)?;
    let whole = split.event.is_none() && shares.checked_rem(split.new_shares)? == 0;
    whole.then(|| shares / split.new_shares)
}

impl BareLots {
    pub fn in_slots(&self, slots: &[usize]) -> Self {
        let own = self.listed.iter().filter(|(_, slot)| slots.contains(slot));
        Self {
            row: self.row.clone(),
            listed: own.copied().collect(),
        }
    }

    pub fn join(&mut self, other: Self) {
        self.listed.extend(other.listed);
    }

    fn scaled<'s>(&self, expiry: Date, splits: &'s [StockSplit]) -> Result<Scaled, &'s StockSplit> {
        let between = |split: &&StockSplit| {
            expiry < split.first_day && split.first_day <= self.row.first_expiry
        };
        let mut events: Vec<&StockSplit> = splits.iter().filter(between).collect();
        events.sort_by_key(|split| split.first_day);
        let words = |confirmed: bool| {
            let own = events.iter().filter(|split| split.confirmed == confirmed);
            own.map(|split| split.words()).collect()
        };
        let mut latest_first = events.iter().rev().filter(|split| split.confirmed);
        let lot_size = latest_first.try_fold(self.row.lot_size, |lot_size, split| {
            taken_off(lot_size, split).ok_or(*split)
        })?;
        Ok(Scaled {
            lot_size,
            before: words(true),
            proposed: words(false),
        })
    }

    pub fn stood_in(&self, splits: &[StockSplit]) -> (Vec<LotStandIn>, Vec<NoLot>) {
        let mut stood: Vec<LotStandIn> = Vec::new();
        let mut none: Vec<NoLot> = Vec::new();
        for (expiry, _) in &self.listed {
            match self.scaled(*expiry, splits) {
                Ok(scaled) => match stood.last_mut().filter(|lot| scaled.is_that_of(lot)) {
                    Some(lot) => lot.to = *expiry,
                    None => stood.push(self.lot(*expiry, scaled)),
                },
                Err(split) => match none.last_mut().filter(|gap| gap.is_over(split)) {
                    Some(gap) => gap.to = *expiry,
                    None => none.push(self.gap(*expiry, split)),
                },
            }
        }
        (stood, none)
    }

    fn lot(&self, expiry: Date, scaled: Scaled) -> LotStandIn {
        LotStandIn {
            row: self.row.id,
            underlying: self.row.underlying.clone(),
            instrument_kind: self.row.instrument_kind,
            lot_size: scaled.lot_size,
            row_lot_size: self.row.lot_size,
            first_expiry: self.row.first_expiry,
            before: scaled.before,
            proposed: scaled.proposed,
            from: expiry,
            to: expiry,
        }
    }

    fn gap(&self, expiry: Date, split: &StockSplit) -> NoLot {
        NoLot {
            underlying: self.row.underlying.clone(),
            instrument_kind: self.row.instrument_kind,
            first_expiry: self.row.first_expiry,
            before: split.words(),
            first_day: split.first_day,
            from: expiry,
            to: expiry,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/stand_ins/lots.rs"]
mod tests;
