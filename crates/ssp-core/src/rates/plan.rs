use crate::rates::files::{Basis, Change, RateFiles};
use crate::results::settings::iso_date;
use crate::tables::{RiskFreeRateRow, in_force};
use serde::Serialize;
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub enter: Vec<Change>,
    pub agree: Vec<Agreement>,
    pub disagreements: Vec<Disagreement>,
    pub undated: Vec<Undated>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Agreement {
    #[serde(with = "iso_date")]
    pub effective_from: Date,
    pub row_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    Observation,
    Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RowInForce {
    pub id: Option<i64>,
    #[serde(with = "iso_date")]
    pub effective_from: Date,
    pub rate_ppb: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Disagreement {
    SameDate {
        #[serde(with = "iso_date")]
        effective_from: Date,
        row_id: i64,
        row_ppb: i64,
        rbi_ppb: i64,
    },
    NotEntered {
        #[serde(with = "iso_date")]
        effective_from: Date,
        rbi_ppb: i64,
    },
    Observed {
        #[serde(with = "iso_date")]
        week_ended: Date,
        rbi_ppb: i64,
        row: Option<RowInForce>,
        seen: Seen,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Undated {
    pub change: Change,
    pub resolved_by: Option<i64>,
}

pub fn plan(rows: &[RiskFreeRateRow], files: &RateFiles) -> Plan {
    let latest = rows.iter().map(|row| row.effective_from).max();
    let mut planned = Plan {
        enter: Vec::new(),
        agree: Vec::new(),
        disagreements: Vec::new(),
        undated: Vec::new(),
    };
    for change in &files.changes {
        let Some(date) = change
            .effective_from
            .filter(|_| change.basis == Basis::MpcDecision)
        else {
            planned.undated.push(Undated {
                change: change.clone(),
                resolved_by: resolved_by(rows, change),
            });
            continue;
        };
        match rows.iter().find(|row| row.effective_from == date) {
            Some(row) if row.rate_ppb == change.rate_ppb => planned.agree.push(Agreement {
                effective_from: date,
                row_id: row.id,
            }),
            Some(row) => planned.disagreements.push(Disagreement::SameDate {
                effective_from: date,
                row_id: row.id,
                row_ppb: row.rate_ppb,
                rbi_ppb: change.rate_ppb,
            }),
            None if latest.is_none_or(|latest| date > latest) => {
                planned.enter.push(change.clone());
            }
            None => planned.disagreements.push(Disagreement::NotEntered {
                effective_from: date,
                rbi_ppb: change.rate_ppb,
            }),
        }
    }
    let table = table_after(rows, &planned.enter);
    for (week_ended, (rbi_ppb, seen)) in weeks(files) {
        let row = in_force(&table, |_| true, |row| row.effective_from, week_ended).copied();
        if row.is_none_or(|row| row.rate_ppb != rbi_ppb) {
            planned.disagreements.push(Disagreement::Observed {
                week_ended,
                rbi_ppb,
                row,
                seen,
            });
        }
    }
    planned
}

fn resolved_by(rows: &[RiskFreeRateRow], change: &Change) -> Option<i64> {
    rows.iter()
        .find(|row| {
            row.rate_ppb == change.rate_ppb
                && row.effective_from > change.last_week_before
                && row.effective_from <= change.first_week_at_rate
        })
        .map(|row| row.id)
}

fn table_after(rows: &[RiskFreeRateRow], enter: &[Change]) -> Vec<RowInForce> {
    let held = rows.iter().map(|row| RowInForce {
        id: Some(row.id),
        effective_from: row.effective_from,
        rate_ppb: row.rate_ppb,
    });
    let entered = enter.iter().filter_map(|change| {
        change.effective_from.map(|effective_from| RowInForce {
            id: None,
            effective_from,
            rate_ppb: change.rate_ppb,
        })
    });
    held.chain(entered).collect()
}

fn weeks(files: &RateFiles) -> BTreeMap<Date, (i64, Seen)> {
    let mut weeks = BTreeMap::new();
    for seen in &files.observations {
        weeks
            .entry(seen.week_ended)
            .or_insert((seen.rate_ppb, Seen::Observation));
    }
    for change in &files.changes {
        weeks
            .entry(change.last_week_before)
            .or_insert((change.previous_ppb, Seen::Evidence));
        weeks
            .entry(change.first_week_at_rate)
            .or_insert((change.rate_ppb, Seen::Evidence));
    }
    weeks
}
