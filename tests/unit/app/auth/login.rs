use super::*;
use std::cell::RefCell;

fn user(active: bool) -> UserRow {
    UserRow {
        id: Uuid::nil(),
        username: "operator".to_string(),
        email: "ops@example.com".to_string(),
        role: "user".to_string(),
        password_hash: "the-users-hash".to_string(),
        must_change_password: false,
        active,
        storage_quota_bytes: None,
        created_at: OffsetDateTime::UNIX_EPOCH,
        last_login_at: None,
    }
}

fn run(candidate: Option<&UserRow>, matches: bool, email: &str) -> (bool, Vec<String>) {
    let calls = RefCell::new(Vec::new());
    let accepted = accepts(candidate, "pw", email, |_, hash| {
        calls.borrow_mut().push(hash.to_string());
        matches
    });
    (accepted, calls.into_inner())
}

#[test]
fn an_unknown_username_verifies_the_dummy_hash_once_and_fails() {
    let (accepted, calls) = run(None, true, "ops@example.com");
    assert!(!accepted);
    assert_eq!(calls, [password::dummy_hash().to_string()]);
}

#[test]
fn the_right_password_and_bound_email_of_an_active_account_pass() {
    let (accepted, calls) = run(Some(&user(true)), true, "ops@example.com");
    assert!(accepted);
    assert_eq!(calls, ["the-users-hash"]);
}

#[test]
fn a_wrong_password_a_disabled_account_or_another_email_each_verify_once_and_fail() {
    for (candidate, matches, email) in [
        (user(true), false, "ops@example.com"),
        (user(false), true, "ops@example.com"),
        (user(true), true, "other@example.com"),
    ] {
        let (accepted, calls) = run(Some(&candidate), matches, email);
        assert!(!accepted, "{candidate:?} {matches} {email}");
        assert_eq!(calls, ["the-users-hash"]);
    }
}
