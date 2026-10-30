use super::*;
use axum::http::HeaderValue;

fn headers(cookies: &[&str]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for cookie in cookies {
        headers.append(COOKIE, HeaderValue::from_str(cookie).unwrap());
    }
    headers
}

#[test]
fn the_session_cookie_is_found_among_others() {
    let found = session_value(&headers(&["theme=dark; ssp_session=abc_123; other=1"]));
    assert_eq!(found.as_deref(), Some("abc_123"));
    let second_header = session_value(&headers(&["theme=dark", "ssp_session=xyz"]));
    assert_eq!(second_header.as_deref(), Some("xyz"));
}

#[test]
fn no_cookie_an_empty_one_or_a_lookalike_is_none() {
    assert_eq!(session_value(&headers(&[])), None);
    assert_eq!(session_value(&headers(&["ssp_session="])), None);
    assert_eq!(
        session_value(&headers(&["ssp_sessionx=1; xssp_session=2"])),
        None
    );
}

#[test]
fn the_cookie_is_http_only_secure_strict_on_the_root_with_its_remaining_life() {
    assert_eq!(
        set_session("v", 604_800),
        "ssp_session=v; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=604800"
    );
    assert_eq!(
        clear_session(),
        "ssp_session=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0"
    );
    assert!(set_session("v", -5).ends_with("Max-Age=0"));
}
