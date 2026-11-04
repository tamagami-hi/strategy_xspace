use super::error::SweepError;

const RADIX: i128 = 10;

struct Plain {
    digits: i128,
    places: u32,
}

impl Plain {
    fn scaled(&self, places: u32) -> Result<i128, SweepError> {
        RADIX
            .checked_pow(places - self.places)
            .and_then(|shift| self.digits.checked_mul(shift))
            .ok_or(SweepError::TooPrecise)
    }
}

pub fn expand_range(
    from: &str,
    to: &str,
    step: &str,
    most: usize,
) -> Result<Vec<String>, SweepError> {
    let (from, to, step) = (plain(from)?, plain(to)?, plain(step)?);
    let places = from.places.max(to.places).max(step.places);
    let scale = RADIX.checked_pow(places).ok_or(SweepError::TooPrecise)?;
    let (first, last, stride) = (
        from.scaled(places)?,
        to.scaled(places)?,
        step.scaled(places)?,
    );
    if first > last {
        return Err(SweepError::FromAboveTo);
    }
    if stride <= 0 {
        return Err(SweepError::StepNotPositive);
    }
    let span = last.checked_sub(first).ok_or(SweepError::TooPrecise)?;
    let steps = span / stride;
    let found = steps.unsigned_abs() + 1;
    if found > most as u128 {
        return Err(SweepError::TooMany { found, limit: most });
    }
    let value = |place: i128| text(first + place * stride, scale, places);
    Ok((0..=steps).map(value).collect())
}

fn plain(text: &str) -> Result<Plain, SweepError> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if integer.is_empty() || !digits(integer) || !digits(fraction) || unsigned.ends_with('.') {
        return Err(SweepError::NotDecimal(text.to_string()));
    }
    let fraction = fraction.trim_end_matches('0');
    let joined: i128 = format!("{integer}{fraction}")
        .parse()
        .map_err(|_| SweepError::TooPrecise)?;
    Ok(Plain {
        digits: if text.starts_with('-') {
            -joined
        } else {
            joined
        },
        places: fraction.len() as u32,
    })
}

fn text(value: i128, scale: i128, places: u32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let magnitude = value.unsigned_abs();
    let scale = scale.unsigned_abs();
    let (whole, part) = (magnitude / scale, magnitude % scale);
    let padded = format!("{part:0width$}", width = places as usize);
    match padded.trim_end_matches('0') {
        "" => format!("{sign}{whole}"),
        fraction => format!("{sign}{whole}.{fraction}"),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/values.rs"]
mod tests;
