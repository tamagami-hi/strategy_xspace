use crate::results::daily::{DailyRow, DayStatus};
use crate::results::settings::{Settings, VixAt, VixFilter, VixOp};

pub const EXCLUDED_DATES: &str = "excluded_dates";
pub const DTE: &str = "dte";
pub const WEEKDAYS: &str = "weekdays";
pub const VIX: &str = "vix";
pub const REGIMES: &str = "regimes";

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
    let listed = |dates: &Option<Vec<time::Date>>| {
        dates
            .as_ref()
            .is_some_and(|dates| dates.contains(&day.date))
    };
    if listed(&settings.excluded_dates) {
        return Some(EXCLUDED_DATES);
    }
    let dte_kept = |list: &Vec<i16>| day.dte_nearest.is_some_and(|dte| list.contains(&dte));
    if settings.dte.as_ref().is_some_and(|list| !dte_kept(list)) {
        return Some(DTE);
    }
    if let Some(weekdays) = &settings.weekdays
        && !weekdays.contains(&day.weekday)
    {
        return Some(WEEKDAYS);
    }
    let entered = day.first_entry_ts.is_some();
    if let Some(vix) = &settings.vix {
        let removed = match vix.at {
            VixAt::DayOpen => !vix_keeps(vix, day.vix_open),
            VixAt::Entry => entered && !vix_keeps(vix, day.vix_entry),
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
        if entered && !kept {
            return Some(REGIMES);
        }
    }
    None
}

pub fn kept(status: DayStatus, removed: Option<&str>) -> bool {
    removed.is_none() && matches!(status, DayStatus::Traded | DayStatus::NoTrade)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/filters.rs"]
mod tests;
