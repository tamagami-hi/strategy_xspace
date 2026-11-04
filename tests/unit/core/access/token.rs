use super::*;
use crate::access::keys::KeySet;
use crate::access::support::{
    AUDIENCE, FEED_AUDIENCE, NOW, TEAM, claims, jwks, other_key, team_key, with, without,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::json;

fn expected() -> Expected {
    Expected {
        audience: AUDIENCE.to_string(),
        issuer: TEAM.to_string(),
    }
}

fn team_keys() -> KeySet {
    KeySet::from_jwks(&jwks(&[&team_key()])).unwrap()
}

fn check(token: &str) -> Result<Identity, AccessError> {
    verify(token, &team_keys(), &expected(), NOW)
}

#[test]
fn a_valid_token_passes_with_its_email_lower_cased() {
    let token = team_key().sign(&claims());
    assert_eq!(
        check(&token),
        Ok(Identity {
            email: "operator@example.com".to_string()
        })
    );
}

#[test]
fn a_single_audience_string_passes() {
    let token = team_key().sign(&with(claims(), "aud", json!(AUDIENCE)));
    assert!(check(&token).is_ok(), "{:?}", check(&token));
}

#[test]
fn a_token_signed_by_another_key_under_the_teams_kid_is_refused() {
    let forged = other_key().with_kid(&team_key().kid).sign(&claims());
    assert_eq!(check(&forged), Err(AccessError::BadSignature));
}

#[test]
fn a_token_whose_kid_the_keys_lack_is_refused() {
    let token = other_key().sign(&claims());
    assert_eq!(check(&token), Err(AccessError::UnknownKey));
}

#[test]
fn a_wrong_audience_is_refused() {
    let token = team_key().sign(&with(claims(), "aud", json!(["someone-else"])));
    assert_eq!(check(&token), Err(AccessError::WrongAudience));
}

#[test]
fn the_feeds_token_is_refused_by_the_apps_audience() {
    let feed = with(claims(), "aud", json!([FEED_AUDIENCE]));
    let token = team_key().sign(&without(feed, "email"));
    assert_eq!(check(&token), Err(AccessError::WrongAudience));
}

#[test]
fn a_missing_audience_is_refused() {
    let token = team_key().sign(&without(claims(), "aud"));
    assert_eq!(check(&token), Err(AccessError::WrongAudience));
}

#[test]
fn a_wrong_issuer_is_refused() {
    let token = team_key().sign(&with(
        claims(),
        "iss",
        json!("https://other.cloudflareaccess.com"),
    ));
    assert_eq!(check(&token), Err(AccessError::WrongIssuer));
}

#[test]
fn an_expired_token_is_refused_past_the_leeway() {
    let token = team_key().sign(&with(claims(), "exp", json!(NOW - LEEWAY_SECONDS - 1)));
    assert_eq!(check(&token), Err(AccessError::Expired));
}

#[test]
fn a_token_expired_within_the_leeway_passes() {
    let token = team_key().sign(&with(claims(), "exp", json!(NOW - LEEWAY_SECONDS + 1)));
    assert!(check(&token).is_ok(), "{:?}", check(&token));
}

#[test]
fn a_token_without_exp_is_refused() {
    let token = team_key().sign(&without(claims(), "exp"));
    assert_eq!(check(&token), Err(AccessError::Expired));
}

#[test]
fn a_future_nbf_is_refused_past_the_leeway() {
    let token = team_key().sign(&with(claims(), "nbf", json!(NOW + LEEWAY_SECONDS + 1)));
    assert_eq!(check(&token), Err(AccessError::NotYetValid));
    let close = team_key().sign(&with(claims(), "nbf", json!(NOW + LEEWAY_SECONDS)));
    assert!(check(&close).is_ok(), "{:?}", check(&close));
}

#[test]
fn a_future_iat_is_refused_past_the_leeway() {
    let token = team_key().sign(&with(claims(), "iat", json!(NOW + LEEWAY_SECONDS + 1)));
    assert_eq!(check(&token), Err(AccessError::NotYetValid));
}

#[test]
fn a_missing_or_empty_email_is_refused() {
    let token = team_key().sign(&without(claims(), "email"));
    assert_eq!(check(&token), Err(AccessError::MissingEmail));
    let empty = team_key().sign(&with(claims(), "email", json!("  ")));
    assert_eq!(check(&empty), Err(AccessError::MissingEmail));
}

#[test]
fn a_token_that_is_not_a_jwt_is_refused() {
    assert_eq!(check("not-a-token"), Err(AccessError::Malformed));
    assert_eq!(check(""), Err(AccessError::Malformed));
}

#[test]
fn an_unsigned_or_symmetric_token_is_refused() {
    let signed = team_key().sign(&claims());
    let (_, rest) = signed.split_once('.').unwrap();
    for (alg, refusal) in [
        ("none", AccessError::Malformed),
        ("HS256", AccessError::BadSignature),
    ] {
        let header = json!({"alg": alg, "kid": team_key().kid, "typ": "JWT"});
        let token = format!("{}.{rest}", URL_SAFE_NO_PAD.encode(header.to_string()));
        assert_eq!(check(&token), Err(refusal), "{alg}");
    }
}

#[test]
fn the_key_id_is_read_from_the_header() {
    let token = team_key().sign(&claims());
    assert_eq!(key_id(&token), Ok("team-key-1".to_string()));
    assert_eq!(key_id("garbage"), Err(AccessError::Malformed));
}

#[test]
fn a_service_token_answers_its_common_name_and_is_held_to_the_same_checks() {
    let key = team_key();
    let keys = KeySet::from_jwks(&jwks(&[&key])).unwrap();
    let feed = Expected {
        audience: FEED_AUDIENCE.to_string(),
        issuer: TEAM.to_string(),
    };
    let service = with(
        with(claims(), "aud", json!(FEED_AUDIENCE)),
        "common_name",
        json!("abc.access"),
    );
    let identity = verify_service(&key.sign(&service), &keys, &feed, NOW).unwrap();
    assert_eq!(identity.common_name, "abc.access");
    let no_name = without(service.clone(), "common_name");
    assert_eq!(
        verify_service(&key.sign(&no_name), &keys, &feed, NOW),
        Err(AccessError::MissingCommonName)
    );
    let blank = with(service.clone(), "common_name", json!("  "));
    assert_eq!(
        verify_service(&key.sign(&blank), &keys, &feed, NOW),
        Err(AccessError::MissingCommonName)
    );
    let app_token = with(claims(), "common_name", json!("abc.access"));
    assert_eq!(
        verify_service(&key.sign(&app_token), &keys, &feed, NOW),
        Err(AccessError::WrongAudience)
    );
    let app = Expected {
        audience: AUDIENCE.to_string(),
        issuer: TEAM.to_string(),
    };
    assert_eq!(
        verify(&key.sign(&service), &keys, &app, NOW),
        Err(AccessError::WrongAudience)
    );
}
