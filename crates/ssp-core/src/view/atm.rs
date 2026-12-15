#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoAtm {
    NoSpot,
    NoStrikes,
    OffAxis,
}

impl NoAtm {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoSpot | Self::NoStrikes => "no_atm",
            Self::OffAxis => "atm_off_axis",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::NoSpot => "the spot is unknown, so no strike is ATM",
            Self::NoStrikes => "no strike is listed, so no strike is ATM",
            Self::OffAxis => {
                "the spot lies more than half a strike gap beyond the listed strikes, so no strike is ATM"
            }
        }
    }
}

pub fn atm_of(strikes: &[i64], spot: i64) -> Result<usize, NoAtm> {
    let above = strikes.partition_point(|strike| *strike < spot);
    let nearest = match (above.checked_sub(1), strikes.get(above)) {
        (Some(below), Some(upper)) if upper - spot < spot - strikes[below] => above,
        (Some(below), _) => below,
        (None, Some(_)) => above,
        (None, None) => return Err(NoAtm::NoStrikes),
    };
    match beyond_half_a_gap(strikes, spot) {
        true => Err(NoAtm::OffAxis),
        false => Ok(nearest),
    }
}

fn beyond_half_a_gap(strikes: &[i64], spot: i64) -> bool {
    let (Some(lowest), Some(highest)) = (strikes.first(), strikes.last()) else {
        return false;
    };
    let past = |by: i64, gap: Option<i64>| by > 0 && gap.is_none_or(|gap| 2 * by > gap);
    let low_gap = strikes.get(1).map(|next| next - lowest);
    let high_gap = strikes
        .len()
        .checked_sub(2)
        .map(|inner| highest - strikes[inner]);
    past(lowest - spot, low_gap) || past(spot - highest, high_gap)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/atm.rs"]
mod tests;
