use super::*;
use std::cell::RefCell;

fn user(active: bool) -> UserRow {
    UserRow {
        id: Uuid::nil(),
        username: "operator".to_string(),
        role: "user".to_string(),
        password_hash: "the-users-hash".to_string(),
        must_change_password: false,
        active,
        storage_quota_bytes: None,
        created_at: OffsetDateTime::UNIX_EPOCH,
        last_login_at: None,
    }
}

fn run(candidate: Option<&UserRow>, matches: bool) -> (bool, Vec<String>) {
    let calls = RefCell::new(Vec::new());
    let accepted = accepts(candidate, "pw", |_, hash| {
        calls.borrow_mut().push(hash.to_string());
        matches
    });
    (accepted, calls.into_inner())
}

#[test]
fn an_unknown_username_verifies_the_dummy_hash_once_and_fails() {
    let (accepted, calls) = run(None, true);
    assert!(!accepted);
    assert_eq!(calls, [password::dummy_hash().to_string()]);
}

#[test]
fn the_right_password_of_an_active_account_passes() {
    let (accepted, calls) = run(Some(&user(true)), true);
    assert!(accepted);
    assert_eq!(calls, ["the-users-hash"]);
}

#[test]
fn a_wrong_password_or_a_disabled_account_each_verify_once_and_fail() {
    for (candidate, matches) in [(user(true), false), (user(false), true)] {
        let (accepted, calls) = run(Some(&candidate), matches);
        assert!(!accepted, "{candidate:?} {matches}");
        assert_eq!(calls, ["the-users-hash"]);
    }
}
