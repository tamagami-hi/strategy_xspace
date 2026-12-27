use super::*;
use std::collections::HashMap;

pub(crate) const MADE_UP: [(&str, &str); 7] = [
    (
        "SSP_LIVE_TOKEN_URL",
        "https://made-up.beonedge.in/api/v1/token",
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
    let settings = made_up("https://made-up.beonedge.in/api/v1/token");
    assert_eq!(settings.user_id.0, "MU0001");
    assert_eq!(settings.ticker_url, "wss://ws.kite.trade");
    assert_eq!(settings.lists_url, "https://api.kite.trade/instruments");
}

#[test]
fn the_token_address_is_the_operators_own_service_and_nothing_else() {
    let name = "SSP_LIVE_TOKEN_URL";
    let refused = |value| unusable(name, value)[0].why;
    let given = [
        ("made-up.beonedge.in", "it is not an address"),
        (
            "http://made-up.beonedge.in/api/v1/token",
            "it does not begin with https://",
        ),
        (
            "https://me:word@made-up.beonedge.in/api/v1/token",
            "it holds more than a host and a path",
        ),
        (
            "https://made-up.beonedge.in/api/v1/token?key=1",
            "it holds more than a host and a path",
        ),
        (
            "https://made-up.beonedge.in/api/v1/token#here",
            "it holds more than a host and a path",
        ),
        (
            "https://made-up.beonedge.com/api/v1/token",
            "its host does not end in .beonedge.in",
        ),
        (
            "https://beonedge.in.example.test/api/v1/token",
            "its host does not end in .beonedge.in",
        ),
        (
            "https://made-upbeonedge.in/api/v1/token",
            "its host does not end in .beonedge.in",
        ),
        (
            "https://made-up.beonedge.in:8443/api/v1/token",
            "it names a port of its own",
        ),
        (
            "https://made-up.beonedge.in/api/v1/tokens",
            "its path is not /api/v1/token",
        ),
        (
            "https://made-up.beonedge.in/",
            "its path is not /api/v1/token",
        ),
    ];
    for (address, why) in given {
        assert_eq!(refused(address), why, "{address}");
    }
    let set = read(&[(name, Some("https://Made-Up.beonedge.in:443/api/v1/token"))]);
    assert!(matches!(set, LiveSetup::On(_)), "{set:?}");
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
