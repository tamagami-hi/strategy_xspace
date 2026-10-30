use super::*;

#[test]
fn a_hash_is_argon2id_with_the_plans_parameters_and_a_16_byte_salt() {
    let phc = hash("correct horse battery");
    let parsed = PasswordHash::new(&phc).unwrap();
    assert_eq!(parsed.algorithm.as_str(), "argon2id");
    let params = Params::try_from(&parsed).unwrap();
    assert_eq!(
        (params.m_cost(), params.t_cost(), params.p_cost()),
        (19 * 1024, 2, 1)
    );
    let mut salt = [0; 64];
    assert_eq!(
        parsed.salt.unwrap().decode_b64(&mut salt).unwrap().len(),
        16
    );
    assert!(!phc.contains("correct horse battery"));
}

#[test]
fn a_password_verifies_against_its_own_hash_only() {
    let phc = hash("correct horse battery");
    assert!(verify("correct horse battery", &phc));
    assert!(!verify("correct horse batterY", &phc));
    assert!(!verify("correct horse battery", "not a phc string"));
}

#[test]
fn two_hashes_of_one_password_differ_by_their_salt() {
    assert_ne!(hash("correct horse battery"), hash("correct horse battery"));
}

#[test]
fn a_hash_at_the_plans_parameters_needs_no_rehash_and_a_weaker_one_does() {
    assert!(!needs_rehash(&hash("correct horse battery")));
    let weak = Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(8 * 1024, 1, 1, None).unwrap(),
    );
    let salt = SaltString::encode_b64(&[7; 16]).unwrap();
    let phc = weak
        .hash_password(b"correct horse battery", &salt)
        .unwrap()
        .to_string();
    assert!(needs_rehash(&phc));
    assert!(needs_rehash("garbage"));
}

#[test]
fn the_dummy_hash_is_a_real_hash_that_nothing_matches() {
    assert!(!needs_rehash(dummy_hash()));
    assert!(!verify("", dummy_hash()));
    assert_eq!(dummy_hash(), dummy_hash());
}

#[test]
fn the_rule_takes_12_to_256_characters() {
    let rule = |password: &str| check_rule(password, "operator", "ops@example.com");
    assert_eq!(
        rule("eleven chars"[..11].as_ref()),
        Err(PasswordProblem::TooShort)
    );
    assert_eq!(rule("twelve chars"), Ok(()));
    assert_eq!(rule(&"é".repeat(12)), Ok(()));
    assert_eq!(rule(&"x".repeat(256)), Ok(()));
    assert_eq!(rule(&"x".repeat(257)), Err(PasswordProblem::TooLong));
}

#[test]
fn the_rule_refuses_the_username_or_the_emails_local_part() {
    assert_eq!(
        check_rule("operatoruser", "OperatorUser", "x@example.com"),
        Err(PasswordProblem::NamesTheAccount)
    );
    assert_eq!(
        check_rule("BeOnEdgeLLP1", "operator", "beonedgellp1@gmail.com"),
        Err(PasswordProblem::NamesTheAccount)
    );
    assert_eq!(
        check_rule("operatoruser2", "operatoruser", "x@example.com"),
        Ok(())
    );
}

#[test]
fn a_one_time_password_passes_the_rule_and_is_new_each_time() {
    let first = one_time();
    assert_eq!(first.len(), 24);
    assert_eq!(check_rule(&first, "someone", "someone@example.com"), Ok(()));
    assert_ne!(first, one_time());
}
