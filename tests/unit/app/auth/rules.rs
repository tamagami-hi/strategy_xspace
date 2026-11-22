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
