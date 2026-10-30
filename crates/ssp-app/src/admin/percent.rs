pub const PPB_PER_PERCENT: i64 = 10_000_000;
pub const PLACES: usize = 7;
pub const MOST: i64 = 100 * PPB_PER_PERCENT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PercentError {
    #[error("not a decimal number of percent, such as 5.50")]
    NotDecimal,
    #[error("more than 7 decimal places")]
    TooPrecise,
    #[error("above 100%")]
    AboveHundred,
}

pub fn ppb(text: &str) -> Result<i64, PercentError> {
    let text = text.trim();
    let (whole, places) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || !digits(whole)
        || !digits(places)
        || (text.contains('.') && places.is_empty())
    {
        return Err(PercentError::NotDecimal);
    }
    if places.len() > PLACES {
        return Err(PercentError::TooPrecise);
    }
    let fraction = format!("{places:0<PLACES$}");
    let whole: i64 = whole.parse().map_err(|_| PercentError::AboveHundred)?;
    let fraction: i64 = fraction.parse().map_err(|_| PercentError::NotDecimal)?;
    let value = whole
        .checked_mul(PPB_PER_PERCENT)
        .and_then(|value| value.checked_add(fraction))
        .ok_or(PercentError::AboveHundred)?;
    if value > MOST {
        return Err(PercentError::AboveHundred);
    }
    Ok(value)
}

pub fn text(ppb: i64) -> String {
    let fraction = format!("{:07}", ppb % PPB_PER_PERCENT);
    let trimmed = fraction.trim_end_matches('0');
    let places = if trimmed.len() < 2 {
        &fraction[..2]
    } else {
        trimmed
    };
    format!("{}.{places}", ppb / PPB_PER_PERCENT)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/percent.rs"]
mod tests;
