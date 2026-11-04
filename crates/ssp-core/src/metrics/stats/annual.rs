use time::Date;

const DAYS_PER_YEAR: f64 = 365.25;

#[derive(Debug, Clone, PartialEq)]
pub struct ExcessReturns {
    pub values: Vec<f64>,
    pub deducted: bool,
}

pub fn sessions_per_year(sessions: usize, first: Date, last: Date) -> Option<f64> {
    let calendar_days = (last - first).whole_days() + 1;
    (sessions > 0 && calendar_days > 0)
        .then(|| sessions as f64 * DAYS_PER_YEAR / calendar_days as f64)
}

pub fn excess_returns(
    pnl: &[i64],
    capital: i64,
    rates: &[Option<f64>],
    sessions_per_year: f64,
) -> Option<ExcessReturns> {
    if capital <= 0 || sessions_per_year <= 0.0 || rates.len() != pnl.len() {
        return None;
    }
    let returns = pnl.iter().map(|net| *net as f64 / capital as f64);
    let in_force: Option<Vec<f64>> = rates.iter().copied().collect();
    Some(match in_force {
        Some(rates) => ExcessReturns {
            values: returns
                .zip(rates)
                .map(|(earned, rate)| earned - rate / sessions_per_year)
                .collect(),
            deducted: true,
        },
        None => ExcessReturns {
            values: returns.collect(),
            deducted: false,
        },
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/annual.rs"]
mod tests;
