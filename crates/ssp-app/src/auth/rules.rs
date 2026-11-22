pub const USERNAME_CHARS: std::ops::RangeInclusive<usize> = 3..=32;

pub fn valid_username(username: &str) -> bool {
    let mut chars = username.chars();
    USERNAME_CHARS.contains(&username.len())
        && chars
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/auth/rules.rs"]
mod tests;
