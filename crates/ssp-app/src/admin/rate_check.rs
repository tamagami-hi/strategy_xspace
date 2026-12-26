use crate::auth::login::unix_ms;
use crate::jobs::rate_import::newest_observation;
use serde::Serialize;
use ssp_core::archive::chain::header::IST;
use ssp_core::rates::files::RateFiles;
use ssp_core::rates::plan::RowInForce;
use ssp_core::results::settings::iso_date;
use ssp_core::tables::{RiskFreeRateRow, rate_in_force};
use time::{Date, OffsetDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Same,
    Different,
    NotChecked,
    NoRate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeekRead {
    #[serde(with = "iso_date")]
    pub week_ended: Date,
    pub rbi_ppb: i64,
    pub row: Option<RowInForce>,
    pub read_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RateCheck {
    pub answer: Answer,
    pub in_force: Option<RowInForce>,
    pub week: Option<WeekRead>,
}

pub fn in_force_on(rows: &[RiskFreeRateRow], date: Date) -> Option<RowInForce> {
    rate_in_force(rows, date).map(|row| RowInForce {
        id: Some(row.id),
        effective_from: row.effective_from,
        rate_ppb: row.rate_ppb,
    })
}

pub fn in_force_at(rows: &[RiskFreeRateRow], now: OffsetDateTime) -> Option<RowInForce> {
    in_force_on(rows, now.to_offset(IST).date())
}

pub fn rate_check(
    rows: &[RiskFreeRateRow],
    read: Option<(&RateFiles, OffsetDateTime)>,
    now: OffsetDateTime,
) -> RateCheck {
    let in_force = in_force_at(rows, now);
    let week = read.and_then(|(files, read_at)| {
        newest_observation(files).map(|seen| WeekRead {
            week_ended: seen.week_ended,
            rbi_ppb: seen.rate_ppb,
            row: in_force_on(rows, seen.week_ended),
            read_ts: unix_ms(read_at),
        })
    });
    let answer = match (&in_force, &week) {
        (None, _) => Answer::NoRate,
        (Some(_), None) => Answer::NotChecked,
        (Some(_), Some(week)) if week.row.is_some_and(|row| row.rate_ppb == week.rbi_ppb) => {
            Answer::Same
        }
        (Some(_), Some(_)) => Answer::Different,
    };
    RateCheck {
        answer,
        in_force,
        week,
    }
}
