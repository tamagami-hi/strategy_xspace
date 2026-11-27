use crate::results::daily::{DailyRow, DayStatus};
use crate::results::settings::{DayOfWeek, Settings, VixAt, VixFilter, VixOp};
use std::collections::BTreeMap;
use time::Date;

pub const EXCLUDED_DATES: &str = "excluded_dates";
pub const DTE: &str = "dte";
pub const WEEKDAYS: &str = "weekdays";
pub const VIX: &str = "vix";
pub const REGIMES: &str = "regimes";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayKeys<'a> {
    pub date: Date,
    pub dte: Option<i16>,
    pub weekday: DayOfWeek,
    pub entered: bool,
    pub vix_open: Option<i64>,
    pub vix_entry: Option<i64>,
    pub regime_labels: &'a BTreeMap<String, String>,
}

impl<'a> DayKeys<'a> {
    pub fn of(day: &'a DailyRow) -> Self {
        Self {
            date: day.date,
            dte: day.dte_nearest,
            weekday: day.weekday,
            entered: day.first_entry_ts.is_some(),
            vix_open: day.vix_open,
            vix_entry: day.vix_entry,
            regime_labels: &day.regime_labels,
        }
    }
}

fn vix_keeps(filter: &VixFilter, vix: Option<i64>) -> bool {
    match (filter.op, vix) {
        (VixOp::Above, Some(vix)) => vix > filter.value_x100,
        (VixOp::Below, Some(vix)) => vix < filter.value_x100,
        (_, None) => false,
    }
}

pub fn removed_by(settings: &Settings, day: &DailyRow) -> Option<&'static str> {
    if day.status.is_gap() {
        return None;
    }
    filtered_by(settings, &DayKeys::of(day))
}

pub fn filtered_by(settings: &Settings, day: &DayKeys<'_>) -> Option<&'static str> {
    let listed = |dates: &Option<Vec<Date>>| {
        dates
            .as_ref()
            .is_some_and(|dates| dates.contains(&day.date))
    };
    if listed(&settings.excluded_dates) {
        return Some(EXCLUDED_DATES);
    }
    let dte_kept = |list: &Vec<i16>| day.dte.is_some_and(|dte| list.contains(&dte));
    if settings.dte.as_ref().is_some_and(|list| !dte_kept(list)) {
        return Some(DTE);
    }
    if let Some(weekdays) = &settings.weekdays
        && !weekdays.contains(&day.weekday)
    {
        return Some(WEEKDAYS);
    }
    if let Some(vix) = &settings.vix {
        let removed = match vix.at {
            VixAt::DayOpen => !vix_keeps(vix, day.vix_open),
            VixAt::Entry => day.entered && !vix_keeps(vix, day.vix_entry),
        };
        if removed {
            return Some(VIX);
        }
    }
    if let Some(regimes) = &settings.regimes {
        let kept = regimes.iter().all(|(kind, labels)| {
            day.regime_labels
                .get(kind)
                .is_some_and(|label| labels.contains(label))
        });
        if day.entered && !kept {
            return Some(REGIMES);
        }
    }
    None
}

pub fn without_day_filters(settings: &Settings) -> Settings {
    Settings {
        vix: None,
        dte: None,
        weekdays: None,
        excluded_dates: None,
        regimes: None,
        ..settings.clone()
    }
}

pub fn kept(status: DayStatus, removed: Option<&str>) -> bool {
    removed.is_none() && matches!(status, DayStatus::Traded | DayStatus::NoTrade)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/filters.rs"]
mod tests;
