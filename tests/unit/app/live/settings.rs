use super::*;
use std::collections::HashMap;

pub(crate) const MADE_UP: [(&str, &str); 7] = [
    (
        "SSP_LIVE_TOKEN_URL",
        "https://token.example.test/api/v1/token",
    ),
    ("SSP_LIVE_TOKEN_CF_CLIENT_ID", "made-up-id.access"),
    ("SSP_LIVE_TOKEN_CF_CLIENT_SECRET", "made-up-access-word"),
    (
        "SSP_LIVE_TOKEN_TOTP_SEED",
        "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
    ),
    ("SSP_LIVE_KITE_API_KEY", "madeupapikey"),
    ("SSP_LIVE_KITE_USER_ID", "mu0001"),
    ("SSP_INSTRUMENTS_DIR", "/data/instruments"),
];

fn read(changes: &[(&'static str, Option<&'static str>)]) -> LiveSetup {
    let mut held: HashMap<_, _> = MADE_UP.into_iter().collect();
    for (name, value) in changes {
        match value {
            Some(value) => held.insert(name, value),
            None => held.remove(name),
        };
    }
    LiveSetup::from_lookup(|name| held.get(name).map(|value| value.to_string()))
}

pub(crate) fn made_up(token_url: &str) -> LiveSettings {
    let LiveSetup::On(settings) = read(&[]) else {
        panic!("the made-up settings are whole");
    };
    LiveSettings {
        token_url: Secret(token_url.to_string()),
        ..*settings
    }
}

fn unusable(name: &'static str, value: &'static str) -> Vec<Unusable> {
    match read(&[(name, Some(value))]) {
        LiveSetup::Off { missing, unusable } if missing.is_empty() => unusable,
        other => panic!("{name}={value} gave {other:?}"),
    }
}

#[test]
fn with_nothing_set_every_name_is_missing_and_nothing_is_on() {
    let setup = LiveSetup::from_lookup(|_| None);
    let expected = LiveSetup::Off {
        missing: NAMES.to_vec(),
        unusable: Vec::new(),
    };
    assert_eq!(setup, expected);
}

#[test]
fn one_name_unset_leaves_everything_off_and_is_the_only_one_named() {
    let setup = read(&[("SSP_LIVE_KITE_API_KEY", None)]);
    let expected = LiveSetup::Off {
        missing: vec!["SSP_LIVE_KITE_API_KEY"],
        unusable: Vec::new(),
    };
    assert_eq!(setup, expected);
}

#[test]
fn the_whole_set_is_read_and_goes_to_zerodha_only() {
    let settings = made_up("https://token.example.test/api/v1/token");
    assert_eq!(settings.user_id.0, "MU0001");
    assert_eq!(settings.ticker_url, "wss://ws.kite.trade");
    assert_eq!(settings.lists_url, "https://api.kite.trade/instruments");
}

#[test]
fn a_token_address_is_https_and_nothing_but_a_host_and_a_path() {
    let name = "SSP_LIVE_TOKEN_URL";
    let refused = |value| unusable(name, value)[0].why;
    assert_eq!(
        refused("http://token.example.test/api"),
        "it does not begin with https://"
    );
    assert_eq!(refused("token.example.test"), "it is not an address");
    for held in [
        "https://me:word@token.example.test/api",
        "https://token.example.test/api?key=1",
        "https://token.example.test/api#here",
    ] {
        assert_eq!(refused(held), "it holds more than a host and a path");
    }
}

#[test]
fn a_seed_and_an_access_header_that_cannot_be_used_are_named_with_the_reason() {
    let seed = unusable("SSP_LIVE_TOKEN_TOTP_SEED", "not base32!");
    assert_eq!(seed[0].name, "SSP_LIVE_TOKEN_TOTP_SEED");
    assert_eq!(seed[0].why, "it is not base32");
    let id = unusable("SSP_LIVE_TOKEN_CF_CLIENT_ID", "two words");
    assert_eq!(id[0].why, "it holds a character that no header may hold");
}

#[test]
fn no_value_shows_when_the_settings_are_printed() {
    let shown = format!("{:?}", read(&[]));
    for (name, value) in MADE_UP {
        let is_shown = shown.to_lowercase().contains(&value.to_lowercase());
        assert_eq!(is_shown, name == "SSP_INSTRUMENTS_DIR", "{name}");
    }
}
