use super::*;
use crate::access::support::{NOW, jwks, other_key, team_key};
use serde_json::json;

#[test]
fn a_jwks_gives_every_rsa_key_by_its_kid() {
    let keys = KeySet::from_jwks(&jwks(&[&team_key(), &other_key()])).unwrap();
    assert!(keys.contains("team-key-1"));
    assert!(keys.contains("team-key-2"));
    assert!(!keys.contains("team-key-3"));
    assert_eq!(keys.len(), 2);
}

#[test]
fn keys_without_a_kid_or_of_another_type_are_left_out() {
    let mut no_kid = team_key().jwk();
    no_kid.as_object_mut().unwrap().remove("kid");
    let ec = json!({"kid": "ec-1", "kty": "EC", "crv": "P-256", "x": "AA", "y": "AA"});
    let body = json!({"keys": [no_kid, ec, other_key().jwk()]}).to_string();
    let keys = KeySet::from_jwks(body.as_bytes()).unwrap();
    assert_eq!(keys.len(), 1);
    assert!(keys.contains("team-key-2"));
}

#[test]
fn a_body_that_is_not_a_key_set_is_refused() {
    let refusal = |body: &[u8]| KeySet::from_jwks(body).err();
    assert_eq!(refusal(b"<html>"), Some(KeysError::NotAKeySet));
    assert_eq!(
        refusal(br#"{"public_cert":{}}"#),
        Some(KeysError::NotAKeySet)
    );
    assert_eq!(refusal(br#"{"keys":[]}"#), Some(KeysError::NoRsaKey));
}

#[test]
fn an_empty_cache_fetches_for_any_kid() {
    let cache = KeyCache::default();
    assert!(cache.should_fetch("team-key-1", NOW));
    assert!(cache.keys().is_empty());
}

#[test]
fn a_known_kid_never_fetches() {
    let mut cache = KeyCache::default();
    cache.store(KeySet::from_jwks(&jwks(&[&team_key()])).unwrap(), NOW);
    assert!(!cache.should_fetch("team-key-1", NOW));
    assert!(!cache.should_fetch("team-key-1", NOW + 86_400));
    assert!(cache.keys().contains("team-key-1"));
}

#[test]
fn an_unknown_kid_fetches_at_most_once_a_minute() {
    let mut cache = KeyCache::default();
    cache.store(KeySet::from_jwks(&jwks(&[&team_key()])).unwrap(), NOW);
    assert!(!cache.should_fetch("team-key-2", NOW));
    assert!(!cache.should_fetch("team-key-2", NOW + REFETCH_SECONDS - 1));
    assert!(cache.should_fetch("team-key-2", NOW + REFETCH_SECONDS));
}

#[test]
fn a_failed_fetch_also_waits_a_minute() {
    let mut cache = KeyCache::default();
    cache.fetch_failed(NOW);
    assert!(!cache.should_fetch("team-key-1", NOW + 30));
    assert!(cache.should_fetch("team-key-1", NOW + REFETCH_SECONDS));
    assert!(cache.keys().is_empty());
}

#[test]
fn a_stored_set_replaces_the_old_one() {
    let mut cache = KeyCache::default();
    cache.store(KeySet::from_jwks(&jwks(&[&team_key()])).unwrap(), NOW);
    cache.store(
        KeySet::from_jwks(&jwks(&[&other_key()])).unwrap(),
        NOW + REFETCH_SECONDS,
    );
    assert!(!cache.keys().contains("team-key-1"));
    assert!(cache.keys().contains("team-key-2"));
}
