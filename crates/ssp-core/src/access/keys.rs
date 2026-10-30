use jsonwebtoken::DecodingKey;
use jsonwebtoken::jwk::{AlgorithmParameters, Jwk, JwkSet};
use std::collections::BTreeMap;

pub const REFETCH_SECONDS: i64 = 60;

#[derive(Clone, Default)]
pub struct KeySet {
    keys: BTreeMap<String, DecodingKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeysError {
    #[error("the body is not a JSON Web Key Set")]
    NotAKeySet,
    #[error("the key set holds no RSA key with a kid")]
    NoRsaKey,
}

impl KeySet {
    pub fn from_jwks(body: &[u8]) -> Result<Self, KeysError> {
        let set: JwkSet = serde_json::from_slice(body).map_err(|_| KeysError::NotAKeySet)?;
        let keys: BTreeMap<String, DecodingKey> = set.keys.iter().filter_map(rsa_key).collect();
        if keys.is_empty() {
            return Err(KeysError::NoRsaKey);
        }
        Ok(Self { keys })
    }

    pub fn get(&self, kid: &str) -> Option<&DecodingKey> {
        self.keys.get(kid)
    }

    pub fn contains(&self, kid: &str) -> bool {
        self.keys.contains_key(kid)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

fn rsa_key(jwk: &Jwk) -> Option<(String, DecodingKey)> {
    let kid = jwk.common.key_id.clone()?;
    if !matches!(jwk.algorithm, AlgorithmParameters::RSA(_)) {
        return None;
    }
    let key = DecodingKey::from_jwk(jwk).ok()?;
    Some((kid, key))
}

#[derive(Clone, Default)]
pub struct KeyCache {
    keys: KeySet,
    last_fetch: Option<i64>,
}

impl KeyCache {
    pub fn keys(&self) -> &KeySet {
        &self.keys
    }

    pub fn should_fetch(&self, kid: &str, now: i64) -> bool {
        if self.keys.contains(kid) {
            return false;
        }
        self.last_fetch
            .is_none_or(|last| now - last >= REFETCH_SECONDS)
    }

    pub fn store(&mut self, keys: KeySet, now: i64) {
        self.keys = keys;
        self.last_fetch = Some(now);
    }

    pub fn fetch_failed(&mut self, now: i64) {
        self.last_fetch = Some(now);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/access/keys.rs"]
mod tests;
