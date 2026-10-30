use super::days::SeriesDay;
use super::value::{Episode, Metric, Unit, Value};
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub struct Drawdown {
    pub depth: Metric,
    pub trading_days: Metric,
    pub calendar_days: Metric,
}

struct Deepest {
    depth: i64,
    start: Option<usize>,
    trough: usize,
}

pub fn max_drawdown(series: &[SeriesDay]) -> Drawdown {
    let n = series.len();
    let unknown = || Drawdown {
        depth: Metric::paise(None, n),
        trading_days: Metric::new(None, n, Unit::Count),
        calendar_days: Metric::new(None, n, Unit::Count),
    };
    let Some(equity) = equity(series) else {
        return unknown();
    };
    let Some(deepest) = deepest(&equity) else {
        return Drawdown {
            depth: Metric::paise(Some(0), n),
            trading_days: lasting(0, n, None),
            calendar_days: lasting(0, n, None),
        };
    };
    let peak = deepest.start.map_or(0, |start| equity[start]);
    let recovery = (deepest.trough + 1..n).find(|&day| equity[day] >= peak);
    let end = recovery.unwrap_or(n - 1);
    let position = |day: Option<usize>| day.map_or(0, |day| day + 1);
    let start_date = deepest.start.map(|start| series[start].date);
    let calendar = match start_date {
        Some(start) => days_between(start, series[end].date),
        None => days_between(series[0].date, series[end].date) + 1,
    };
    let censored = Some(recovery.is_none());
    let mut depth = Metric::paise(Some(-deepest.depth), n);
    depth.episode = Some(Episode {
        start: start_date,
        trough: series[deepest.trough].date,
        recovery: recovery.map(|day| series[day].date),
    });
    Drawdown {
        depth,
        trading_days: lasting(position(Some(end)) - position(deepest.start), n, censored),
        calendar_days: lasting(calendar, n, censored),
    }
}

fn equity(series: &[SeriesDay]) -> Option<Vec<i64>> {
    let mut running = 0i64;
    series
        .iter()
        .map(|day| {
            running = running.checked_add(day.net_pnl?)?;
            Some(running)
        })
        .collect()
}

fn deepest(equity: &[i64]) -> Option<Deepest> {
    let (mut peak, mut peak_day) = (0i64, None);
    let mut deepest: Option<Deepest> = None;
    for (day, &value) in equity.iter().enumerate() {
        if value >= peak {
            peak = value;
            peak_day = Some(day);
            continue;
        }
        let depth = value - peak;
        if deepest.as_ref().is_none_or(|kept| depth < kept.depth) {
            deepest = Some(Deepest {
                depth,
                start: peak_day,
                trough: day,
            });
        }
    }
    deepest
}

fn days_between(from: Date, to: Date) -> usize {
    usize::try_from((to - from).whole_days()).unwrap_or(0)
}

fn lasting(days: usize, n: usize, censored: Option<bool>) -> Metric {
    let mut metric = Metric::new(Some(Value::Whole(days as i64)), n, Unit::Count);
    metric.censored = censored;
    metric
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/drawdown.rs"]
mod tests;
