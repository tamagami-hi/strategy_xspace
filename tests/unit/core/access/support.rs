use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize, PublicKeyComponents};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use std::sync::OnceLock;

pub const TEAM: &str = "https://team.cloudflareaccess.com";
pub const AUDIENCE: &str = "app-audience-tag";
pub const FEED_AUDIENCE: &str = "feed-audience-tag";
pub const NOW: i64 = 1_793_257_200;

pub struct TestKey {
    pub kid: String,
    pair: &'static KeyPair,
}

fn generated(slot: &'static OnceLock<KeyPair>) -> &'static KeyPair {
    slot.get_or_init(|| KeyPair::generate(KeySize::Rsa2048).unwrap())
}

pub fn team_key() -> TestKey {
    static PAIR: OnceLock<KeyPair> = OnceLock::new();
    TestKey {
        kid: "team-key-1".to_string(),
        pair: generated(&PAIR),
    }
}

pub fn other_key() -> TestKey {
    static PAIR: OnceLock<KeyPair> = OnceLock::new();
    TestKey {
        kid: "team-key-2".to_string(),
        pair: generated(&PAIR),
    }
}

impl TestKey {
    pub fn with_kid(mut self, kid: &str) -> Self {
        self.kid = kid.to_string();
        self
    }

    pub fn jwk(&self) -> Value {
        let components = PublicKeyComponents::<Vec<u8>>::from(self.pair.public_key());
        json!({
            "kid": self.kid,
            "kty": "RSA",
            "alg": "RS256",
            "use": "sig",
            "n": URL_SAFE_NO_PAD.encode(components.n),
            "e": URL_SAFE_NO_PAD.encode(components.e),
        })
    }

    pub fn sign(&self, claims: &Value) -> String {
        let header = json!({"alg": "RS256", "kid": self.kid, "typ": "JWT"});
        let message = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let mut signature = vec![0; self.pair.public_modulus_len()];
        self.pair
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                message.as_bytes(),
                &mut signature,
            )
            .unwrap();
        format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature))
    }
}

pub fn jwks(keys: &[&TestKey]) -> Vec<u8> {
    let keys: Vec<Value> = keys.iter().map(|key| key.jwk()).collect();
    json!({"keys": keys, "public_cert": {"kid": "x", "cert": "y"}})
        .to_string()
        .into_bytes()
}

pub fn claims() -> Value {
    json!({
        "aud": [AUDIENCE],
        "iss": TEAM,
        "email": "Operator@Example.COM",
        "exp": NOW + 3600,
        "iat": NOW - 10,
        "nbf": NOW - 10,
        "type": "app",
    })
}

pub fn with(mut claims: Value, field: &str, value: Value) -> Value {
    claims[field] = value;
    claims
}

pub fn without(mut claims: Value, field: &str) -> Value {
    claims.as_object_mut().unwrap().remove(field);
    claims
}
