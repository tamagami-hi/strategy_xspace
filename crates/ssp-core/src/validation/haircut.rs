use super::adjusted::{benjamini_yekutieli, bonferroni, holm};
use crate::metrics::stats::distribution::{beta_quantile, regularised_beta};
use serde::Serialize;

pub const T_HURDLE: f64 = 3.0;
const HALF: f64 = 0.5;
const NO_EVIDENCE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Haircut {
    pub p_value: f64,
    pub sharpe: f64,
    pub haircut: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Haircuts {
    pub t: f64,
    pub p_value: f64,
    pub bonferroni: Haircut,
    pub holm: Haircut,
    pub bhy: Haircut,
}

fn freedom(sessions: usize) -> Option<f64> {
    (sessions > 1).then(|| (sessions - 1) as f64)
}

pub fn two_sided_p(t: f64, sessions: usize) -> Option<f64> {
    let freedom = freedom(sessions)?;
    regularised_beta(freedom / (freedom + t * t), freedom * HALF, HALF)
}

pub fn capped_p(t: f64, sessions: usize) -> Option<f64> {
    let two_sided = two_sided_p(t, sessions)?;
    Some(if t > 0.0 { two_sided } else { NO_EVIDENCE })
}

fn t_of(p_value: f64, sessions: usize) -> Option<f64> {
    let freedom = freedom(sessions)?;
    if p_value == 1.0 {
        return Some(0.0);
    }
    let share = beta_quantile(p_value, freedom * HALF, HALF)?;
    Some((freedom * (1.0 - share) / share).sqrt())
}

pub fn haircut(sharpe: f64, sessions: usize, p_value: f64) -> Option<Haircut> {
    if sharpe.is_nan() || sharpe <= 0.0 {
        return None;
    }
    let held = t_of(p_value, sessions)? / (sessions as f64).sqrt();
    Some(Haircut {
        p_value,
        sharpe: held,
        haircut: 1.0 - held / sharpe,
    })
}

pub fn haircuts(sharpes: &[f64], sessions: usize, at: usize) -> Option<Haircuts> {
    let sharpe = *sharpes.get(at)?;
    let root = (sessions as f64).sqrt();
    let single = |one: &f64| capped_p(one * root, sessions);
    let p_values: Option<Vec<f64>> = sharpes.iter().map(single).collect();
    let p_values = p_values?;
    let held = |adjusted: Vec<f64>| haircut(sharpe, sessions, adjusted[at]);
    Some(Haircuts {
        t: sharpe * root,
        p_value: p_values[at],
        bonferroni: held(bonferroni(&p_values)?)?,
        holm: held(holm(&p_values)?)?,
        bhy: held(benjamini_yekutieli(&p_values)?)?,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/haircut.rs"]
mod tests;
