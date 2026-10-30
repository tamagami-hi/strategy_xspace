use super::*;

const PASSWORD: &str = "the feed's password";

const VERIFIER: &str = "SCRAM-SHA-256$4096:AAECAwQFBgcICQoLDA0ODw==\
    $VNUhrv9vXNTiKzsvPj9f8QXfl4DyT8grR+pErOJCpoo=\
    :2fLsBYxd47n4rpqeuvCEDdQe8ORsqQ7RHUkLYlUCOKU=";

fn salt() -> [u8; SALT_BYTES] {
    std::array::from_fn(|index| index as u8)
}

#[test]
fn the_verifier_is_postgres_scram_sha_256_of_the_password() {
    assert_eq!(scram_verifier(PASSWORD, &salt()), VERIFIER);
    assert_ne!(scram_verifier("another password", &salt()), VERIFIER);
}

#[test]
fn a_url_gives_its_role_and_password_percent_decoded() {
    let login =
        parse_login("postgres://ssp_feed:p%40ss%2Fw0rd@ssp-postgres/strategy_space").unwrap();
    assert_eq!(login.role, "ssp_feed");
    assert_eq!(login.password, Secret("p@ss/w0rd".to_string()));
    let long = parse_login("postgresql://feed_1:pw@127.0.0.1:54329/db?sslmode=disable").unwrap();
    assert_eq!(
        (long.role.as_str(), long.password.0.as_str()),
        ("feed_1", "pw")
    );
    assert!(!format!("{login:?}").contains("p@ss"));
}

#[test]
fn a_url_without_a_user_or_a_password_or_of_another_scheme_is_refused() {
    let cases: [(&str, FeedUrlError); 10] = [
        ("mysql://u:p@h/db", FeedUrlError::Scheme),
        ("postgres://h/db", FeedUrlError::NoUser),
        ("postgres://:p@h/db", FeedUrlError::NoUser),
        ("postgres://u@h/db", FeedUrlError::NoPassword),
        ("postgres://u:@h/db", FeedUrlError::NoPassword),
        ("postgres://u:%FF@h/db", FeedUrlError::Encoding("password")),
        ("postgres://%FF:p@h/db", FeedUrlError::Encoding("user")),
        ("postgres://u:caf%C3%A9@h/db", FeedUrlError::NotAscii),
        ("postgres://u:%+1@h/db", FeedUrlError::Encoding("password")),
        (
            &format!("postgres://{}:p@h/db", "r".repeat(64)),
            FeedUrlError::LongUser,
        ),
    ];
    for (url, refusal) in cases {
        assert_eq!(parse_login(url), Err(refusal), "{url}");
    }
    assert!(parse_login(&format!("postgres://{}:p@h/db", "r".repeat(63))).is_ok());
    assert_eq!(
        FeedUrlError::NoPassword.to_string(),
        "SSP_FEED_DATABASE_URL names no password"
    );
}
