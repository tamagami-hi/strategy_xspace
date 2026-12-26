use crate::whatif::errors::{DayErrors, SIMPLE};
use crate::whatif::form::{After, Form, Kind};
use crate::whatif::redraw::{SEED, share_above_zero};

pub const KEPT_FROM: f64 = 0.95;

#[derive(Debug, Clone, PartialEq)]
pub struct Tried {
    pub form: Form,
    pub total: f64,
    pub kept: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub form: Form,
    pub days: usize,
    pub tried: Vec<Tried>,
}

pub fn choose(days: &[DayErrors], redraws: usize) -> Option<Choice> {
    let judged: Vec<Vec<f64>> = days.iter().filter_map(day_total).collect();
    if judged.is_empty() {
        return None;
    }
    let error = |day: &[f64], form: Form| day[SIMPLE + form.at()];
    let total = |form| judged.iter().map(|day| error(day, form)).sum::<f64>();
    let least = |forms: &mut dyn Iterator<Item = Form>| {
        forms.min_by(|a, b| total(*a).total_cmp(&total(*b)))
    };
    let base = least(&mut Form::all().filter(|form| form.kind == Kind::One))?;
    let kept = |form: Form| {
        let gains: Vec<f64> = judged
            .iter()
            .map(|day| error(day, base) - error(day, form))
            .collect();
        share_above_zero(&gains, redraws, SEED ^ form.at() as u64)
    };
    let tried: Vec<Tried> = Form::all()
        .map(|form| Tried {
            form,
            total: total(form),
            kept: (form.kind != Kind::One).then(|| kept(form)).flatten(),
        })
        .collect();
    let steady = tried
        .iter()
        .filter(|tried| tried.kept.is_some_and(|kept| kept >= KEPT_FROM));
    let two = least(&mut steady.map(|tried| tried.form));
    Some(Choice {
        form: two.unwrap_or(base),
        days: judged.len(),
        tried,
    })
}

pub(super) fn day_total(day: &DayErrors) -> Option<Vec<f64>> {
    let at = |after: After| {
        day.means(|row| row.key.after == after && row.key.group.is_marked() && row.is_judged())
    };
    After::MARKED
        .into_iter()
        .filter_map(at)
        .reduce(|sum, errors| sum.iter().zip(&errors).map(|(a, b)| a + b).collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/choose.rs"]
mod tests;
