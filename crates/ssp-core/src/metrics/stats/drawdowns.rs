use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayPnl {
    pub date: Date,
    pub net: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawdownEpisode {
    pub start: Option<Date>,
    pub trough: Date,
    pub recovery: Option<Date>,
    pub depth: i128,
    pub trading_days: usize,
    pub calendar_days: i64,
}

struct Open {
    peak_day: Option<usize>,
    trough_day: usize,
    depth: i128,
}

pub fn episodes(days: &[DayPnl]) -> Vec<DrawdownEpisode> {
    let mut found = Vec::new();
    let (mut equity, mut peak, mut peak_day) = (0i128, 0i128, None);
    let mut open: Option<Open> = None;
    for (day, record) in days.iter().enumerate() {
        equity += i128::from(record.net);
        if equity >= peak {
            if let Some(closing) = open.take() {
                found.push(closed(days, &closing, day, true));
            }
            peak = equity;
            peak_day = Some(day);
            continue;
        }
        let depth = peak - equity;
        match &mut open {
            Some(current) if depth > current.depth => {
                current.depth = depth;
                current.trough_day = day;
            }
            Some(_) => {}
            None => {
                open = Some(Open {
                    peak_day,
                    trough_day: day,
                    depth,
                });
            }
        }
    }
    if let Some(last) = open {
        found.push(closed(days, &last, days.len() - 1, false));
    }
    found
}

pub fn deepest(episodes: &[DrawdownEpisode], count: usize) -> Vec<DrawdownEpisode> {
    let mut ranked = episodes.to_vec();
    ranked.sort_by_key(|episode| std::cmp::Reverse(episode.depth));
    ranked.truncate(count);
    ranked
}

pub fn max_drawdown(pnl: &[i64]) -> Option<i128> {
    under_water(pnl).into_iter().max()
}

pub fn time_under_water(pnl: &[i64]) -> Option<f64> {
    let depths = under_water(pnl);
    let below = depths.iter().filter(|depth| **depth > 0).count();
    (!depths.is_empty()).then(|| below as f64 / depths.len() as f64)
}

fn under_water(pnl: &[i64]) -> Vec<i128> {
    let (mut equity, mut peak) = (0i128, 0i128);
    pnl.iter()
        .map(|net| {
            equity += i128::from(*net);
            peak = peak.max(equity);
            peak - equity
        })
        .collect()
}

fn closed(days: &[DayPnl], open: &Open, end: usize, recovered: bool) -> DrawdownEpisode {
    let last = days[end].date;
    let (trading_days, calendar_days) = match open.peak_day {
        Some(peak) => (end - peak, (last - days[peak].date).whole_days()),
        None => (end + 1, (last - days[0].date).whole_days() + 1),
    };
    DrawdownEpisode {
        start: open.peak_day.map(|peak| days[peak].date),
        trough: days[open.trough_day].date,
        recovery: recovered.then_some(last),
        depth: open.depth,
        trading_days,
        calendar_days,
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/drawdowns.rs"]
mod tests;
