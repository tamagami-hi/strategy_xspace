use crate::whatif::judge::Judged;

const AN_HOUR: u64 = 3_600;
const LEAST_MINUTES: usize = 50;
const USUAL_FROM: f64 = 0.75;
const LIVELY_FROM: f64 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HourBefore {
    Calm,
    Usual,
    Lively,
}

impl HourBefore {
    pub const ALL: [Self; 3] = [Self::Calm, Self::Usual, Self::Lively];

    pub fn name(self) -> &'static str {
        match self {
            Self::Calm => "behind_a_calm_hour",
            Self::Usual => "behind_a_usual_hour",
            Self::Lively => "behind_a_lively_hour",
        }
    }

    fn of_the_share(share: f64) -> Option<Self> {
        let is_known = share.is_finite();
        is_known.then_some(match share {
            low if low < USUAL_FROM => Self::Calm,
            high if high >= LIVELY_FROM => Self::Lively,
            _ => Self::Usual,
        })
    }

    pub fn of(day: &Judged, start: u64) -> Option<Self> {
        let from = start
            .checked_sub(AN_HOUR)
            .filter(|from| *from >= day.hours.open)?;
        let closes = day.minutes.within(from.checked_sub(1)?, start);
        let closes: Vec<f64> = closes.map(|(_, close)| close).collect();
        let moves = closes.windows(2).map(|two| (two[1] / two[0]).ln());
        let went = moves.map(|step| step * step).sum::<f64>();
        let expected = day.cut(start).ok()?.height.powi(2) * day.clock().between(from, start);
        let is_whole = closes.len() > LEAST_MINUTES && expected > 0.0;
        is_whole.then(|| Self::of_the_share((went / expected).sqrt()))?
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/hour_before.rs"]
mod tests;
