use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use std::sync::LazyLock;

pub const MEMORY_KIB: u32 = 19 * 1024;
pub const PASSES: u32 = 2;
pub const LANES: u32 = 1;
pub const SALT_BYTES: usize = 16;
pub const MIN_CHARS: usize = 12;
pub const MAX_CHARS: usize = 256;
const ONE_TIME_BYTES: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PasswordProblem {
    #[error("a password needs at least 12 characters")]
    TooShort,
    #[error("a password has at most 256 characters")]
    TooLong,
    #[error("a password may not be the username or the email's local part")]
    NamesTheAccount,
}

fn hasher() -> Argon2<'static> {
    let params =
        Params::new(MEMORY_KIB, PASSES, LANES, None).expect("the plan's Argon2 parameters");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn hash(password: &str) -> String {
    let salt = SaltString::encode_b64(&crate::auth::token::random_bytes::<SALT_BYTES>())
        .expect("16 bytes encode as a salt");
    hasher()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2id hashes any password of at most 256 characters")
        .to_string()
}

pub fn verify(password: &str, phc: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|parsed| {
        hasher()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

pub fn needs_rehash(phc: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc) else {
        return true;
    };
    let Ok(params) = Params::try_from(&parsed) else {
        return true;
    };
    parsed.algorithm.as_str() != "argon2id"
        || params.m_cost() < MEMORY_KIB
        || params.t_cost() < PASSES
        || params.p_cost() < LANES
}

pub fn dummy_hash() -> &'static str {
    static DUMMY: LazyLock<String> = LazyLock::new(|| hash(&crate::auth::token::random_token()));
    &DUMMY
}

pub fn check_rule(password: &str, username: &str, email: &str) -> Result<(), PasswordProblem> {
    let chars = password.chars().count();
    if chars < MIN_CHARS {
        return Err(PasswordProblem::TooShort);
    }
    if chars > MAX_CHARS {
        return Err(PasswordProblem::TooLong);
    }
    let local_part = email.split('@').next().unwrap_or_default();
    let lowered = password.to_lowercase();
    if lowered == username.to_lowercase() || lowered == local_part.to_lowercase() {
        return Err(PasswordProblem::NamesTheAccount);
    }
    Ok(())
}

pub fn one_time() -> String {
    crate::auth::token::encode(&crate::auth::token::random_bytes::<ONE_TIME_BYTES>())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/auth/password.rs"]
mod tests;
