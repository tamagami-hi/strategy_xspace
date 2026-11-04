use super::error::SplitError;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkForwardPlan {
    pub in_sample: usize,
    pub out_of_sample: usize,
    pub step: usize,
    pub anchored: bool,
    pub embargo: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub in_sample: Range<usize>,
    pub out_of_sample: Range<usize>,
}

pub fn windows(days: usize, plan: WalkForwardPlan) -> Result<Vec<Window>, SplitError> {
    if plan.in_sample == 0 || plan.out_of_sample == 0 || plan.step == 0 {
        return Err(SplitError::EmptyWindow);
    }
    if plan.step < plan.out_of_sample {
        return Err(SplitError::OverlappingWindows {
            step: plan.step,
            out_of_sample: plan.out_of_sample,
        });
    }
    let needed = plan.in_sample + plan.embargo + plan.out_of_sample;
    if needed > days {
        return Err(SplitError::NoWindow { days, needed });
    }
    Ok((plan.in_sample..)
        .step_by(plan.step)
        .map(|boundary| window(boundary, plan))
        .take_while(|window| window.out_of_sample.end <= days)
        .collect())
}

fn window(boundary: usize, plan: WalkForwardPlan) -> Window {
    let start = if plan.anchored {
        0
    } else {
        boundary - plan.in_sample
    };
    let tested = boundary + plan.embargo;
    Window {
        in_sample: start..boundary,
        out_of_sample: tested..tested + plan.out_of_sample,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/walk_forward.rs"]
mod tests;
