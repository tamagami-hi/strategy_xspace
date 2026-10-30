pub const USERNAME_CHARS: std::ops::RangeInclusive<usize> = 3..=32;
pub const EMAIL_CHARS: usize = 254;

pub fn valid_username(username: &str) -> bool {
    let mut chars = username.chars();
    USERNAME_CHARS.contains(&username.len())
        && chars
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

pub fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.len() <= EMAIL_CHARS
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !email.chars().any(|c| c.is_whitespace() || c.is_uppercase())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/auth/rules.rs"]
mod tests;
