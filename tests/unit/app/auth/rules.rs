use super::*;

#[test]
fn a_username_is_3_to_32_lower_case_letters_digits_dots_underscores_or_dashes() {
    for good in ["ops", "operator.2", "a_b-c", "0perator", &"x".repeat(32)] {
        assert!(valid_username(good), "{good}");
    }
    for bad in [
        "op",
        &"x".repeat(33),
        "Operator",
        "op erator",
        ".ops",
        "-ops",
        "op@s",
        "",
    ] {
        assert!(!valid_username(bad), "{bad}");
    }
}

#[test]
fn an_email_has_a_local_part_and_a_dotted_domain_in_lower_case() {
    for good in ["beonedgellp@gmail.com", "a.b+c@team.example.in"] {
        assert!(valid_email(good), "{good}");
    }
    for bad in [
        "no-at-sign",
        "@gmail.com",
        "a@localhost",
        "a@.com",
        "a@com.",
        "a@b@c.com",
        "a b@c.com",
        "A@c.com",
    ] {
        assert!(!valid_email(bad), "{bad}");
    }
    assert!(!valid_email(&format!("{}@x.com", "a".repeat(250))));
}
