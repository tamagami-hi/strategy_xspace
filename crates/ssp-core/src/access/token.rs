use crate::access::keys::KeySet;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, Validation, decode, decode_header};
use serde::Deserialize;

pub const LEEWAY_SECONDS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub audience: String,
    pub issuer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceIdentity {
    pub common_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    #[error("the token is not a JWT")]
    Malformed,
    #[error("no key of the team's key set has the token's kid")]
    UnknownKey,
    #[error("the token's signature does not verify")]
    BadSignature,
    #[error("the token's audience is not this application's")]
    WrongAudience,
    #[error("the token's issuer is not the team's")]
    WrongIssuer,
    #[error("the token has expired")]
    Expired,
    #[error("the token is not valid yet")]
    NotYetValid,
    #[error("the token carries no email")]
    MissingEmail,
    #[error("the token carries no common_name")]
    MissingCommonName,
}

impl AccessError {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnknownKey => "unknown_key",
            Self::BadSignature => "bad_signature",
            Self::WrongAudience => "wrong_audience",
            Self::WrongIssuer => "wrong_issuer",
            Self::Expired => "expired",
            Self::NotYetValid => "not_yet_valid",
            Self::MissingEmail => "missing_email",
            Self::MissingCommonName => "missing_common_name",
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    fn names(&self, audience: &str) -> bool {
        match self {
            Self::One(one) => one == audience,
            Self::Many(many) => many.iter().any(|one| one == audience),
        }
    }
}

#[derive(Deserialize)]
struct Claims {
    aud: Option<Audience>,
    iss: Option<String>,
    exp: Option<i64>,
    nbf: Option<i64>,
    iat: Option<i64>,
    email: Option<String>,
    common_name: Option<String>,
}

pub fn key_id(token: &str) -> Result<String, AccessError> {
    let header = decode_header(token).map_err(|_| AccessError::Malformed)?;
    header.kid.ok_or(AccessError::UnknownKey)
}

pub fn verify(
    token: &str,
    keys: &KeySet,
    expected: &Expected,
    now_unix_seconds: i64,
) -> Result<Identity, AccessError> {
    let claims = checked_claims(token, keys, expected, now_unix_seconds)?;
    let email = claims.email.unwrap_or_default().trim().to_lowercase();
    if email.is_empty() {
        return Err(AccessError::MissingEmail);
    }
    Ok(Identity { email })
}

pub fn verify_service(
    token: &str,
    keys: &KeySet,
    expected: &Expected,
    now_unix_seconds: i64,
) -> Result<ServiceIdentity, AccessError> {
    let claims = checked_claims(token, keys, expected, now_unix_seconds)?;
    let common_name = claims.common_name.unwrap_or_default().trim().to_string();
    if common_name.is_empty() {
        return Err(AccessError::MissingCommonName);
    }
    Ok(ServiceIdentity { common_name })
}

fn checked_claims(
    token: &str,
    keys: &KeySet,
    expected: &Expected,
    now_unix_seconds: i64,
) -> Result<Claims, AccessError> {
    let kid = key_id(token)?;
    let key = keys.get(&kid).ok_or(AccessError::UnknownKey)?;
    let claims = decode::<Claims>(token, key, &signature_only())
        .map_err(|error| refusal(error.kind()))?
        .claims;
    if !claims
        .aud
        .as_ref()
        .is_some_and(|aud| aud.names(&expected.audience))
    {
        return Err(AccessError::WrongAudience);
    }
    if claims.iss.as_deref() != Some(expected.issuer.as_str()) {
        return Err(AccessError::WrongIssuer);
    }
    if !claims
        .exp
        .is_some_and(|exp| now_unix_seconds < exp + LEEWAY_SECONDS)
    {
        return Err(AccessError::Expired);
    }
    let latest_start = now_unix_seconds + LEEWAY_SECONDS;
    if [claims.nbf, claims.iat]
        .into_iter()
        .flatten()
        .any(|start| start > latest_start)
    {
        return Err(AccessError::NotYetValid);
    }
    Ok(claims)
}

fn signature_only() -> Validation {
    let mut validation = Validation::new(Algorithm::RS256);
    validation.validate_exp = false;
    validation.validate_aud = false;
    validation.required_spec_claims.clear();
    validation
}

fn refusal(kind: &ErrorKind) -> AccessError {
    match kind {
        ErrorKind::InvalidSignature | ErrorKind::InvalidAlgorithm => AccessError::BadSignature,
        _ => AccessError::Malformed,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/access/token.rs"]
mod tests;
