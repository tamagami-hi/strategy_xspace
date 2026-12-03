pub const NANO: i128 = 1_000_000_000;
pub const E18: i128 = NANO * NANO;
pub const E27: i128 = E18 * NANO;

pub fn ceil_div(value: i128, unit: i128) -> i128 {
    value.div_euclid(unit) + i128::from(value.rem_euclid(unit) != 0)
}

pub fn pnl_paise(nano: i128) -> i128 {
    -ceil_div(-nano, NANO)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/units.rs"]
mod tests;
