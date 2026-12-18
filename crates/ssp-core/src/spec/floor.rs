use super::document::LegStrike;
use super::strike::Unresolved;
use serde_json::{Value, json};

pub const UNDER_MIN_PREMIUM: &str = "under_min_premium";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floor {
    pub strike_paise: i64,
    pub price_paise: i64,
    pub min_premium_paise: i64,
}

impl Floor {
    pub fn detail(self) -> Value {
        json!({
            "strike_paise": self.strike_paise,
            "price_paise": self.price_paise,
            "min_premium_paise": self.min_premium_paise,
        })
    }
}

pub fn above_floor(
    strike: &LegStrike,
    strike_paise: i64,
    price_paise: i64,
) -> Result<(), Unresolved> {
    let Some(floor) = &strike.min_premium_paise else {
        return Ok(());
    };
    let min_premium_paise = floor.literal().ok_or(Unresolved::NoStrike)?;
    if price_paise >= min_premium_paise {
        return Ok(());
    }
    Err(Unresolved::UnderMinPremium(Floor {
        strike_paise,
        price_paise,
        min_premium_paise,
    }))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/floor.rs"]
mod tests;
