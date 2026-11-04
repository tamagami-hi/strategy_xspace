use super::{Spanned, Token, tokenize};
use crate::expr::E_EXPR_PARSE;

fn kinds(text: &str) -> Vec<Token> {
    tokenize(text)
        .unwrap()
        .into_iter()
        .map(|spanned: Spanned| spanned.token)
        .collect()
}

fn failure(text: &str) -> (usize, String) {
    let error = tokenize(text).unwrap_err();
    assert_eq!(error.code, E_EXPR_PARSE);
    (error.offset, error.message)
}

#[test]
fn a_time_is_matched_before_a_number() {
    assert_eq!(kinds("09:20:05"), vec![Token::Time(33_605), Token::End]);
}

#[test]
fn a_time_out_of_range_is_refused_where_it_starts() {
    assert_eq!(failure("  24:00:00").0, 2);
    assert_eq!(failure("09:60:00").0, 0);
    assert_eq!(failure("09:20:61").0, 0);
}

#[test]
fn a_duration_needs_its_unit_directly_after_the_digits() {
    assert_eq!(
        kinds("90s 5m 2h"),
        vec![
            Token::Duration(90),
            Token::Duration(300),
            Token::Duration(7_200),
            Token::End
        ]
    );
    assert_eq!(
        kinds("5 m"),
        vec![
            Token::Number("5".into()),
            Token::Ident("m".into()),
            Token::End
        ]
    );
}

#[test]
fn a_duration_too_long_to_hold_is_refused() {
    assert_eq!(failure("9999999999h").0, 0);
}

#[test]
fn a_number_keeps_its_decimal_text() {
    assert_eq!(
        kinds("24987.35 25 0.50"),
        vec![
            Token::Number("24987.35".into()),
            Token::Number("25".into()),
            Token::Number("0.50".into()),
            Token::End
        ]
    );
}

#[test]
fn a_dot_after_digits_without_a_digit_is_the_field_symbol() {
    assert_eq!(
        kinds("1.x"),
        vec![
            Token::Number("1".into()),
            Token::Dot,
            Token::Ident("x".into()),
            Token::End
        ]
    );
}

#[test]
fn strings_read_their_two_escapes() {
    assert_eq!(
        kinds(r#""a\"b\\c""#),
        vec![Token::Text(r#"a"b\c"#.into()), Token::End]
    );
}

#[test]
fn a_string_refuses_any_other_escape_and_an_open_end() {
    assert_eq!(failure(r#""a\n""#).0, 2);
    let (offset, message) = failure("x \"open");
    assert_eq!(offset, 2);
    assert!(message.contains("closing"), "{message}");
}

#[test]
fn keywords_are_not_identifiers() {
    assert_eq!(
        kinds("and or not true false crosses_above crosses_below android"),
        vec![
            Token::And,
            Token::Or,
            Token::Not,
            Token::Bool(true),
            Token::Bool(false),
            Token::CrossesAbove,
            Token::CrossesBelow,
            Token::Ident("android".into()),
            Token::End
        ]
    );
}

#[test]
fn every_symbol_reads() {
    assert_eq!(
        kinds("( ) [ ] . , + - * / < <= > >= == !="),
        vec![
            Token::LeftParen,
            Token::RightParen,
            Token::LeftBracket,
            Token::RightBracket,
            Token::Dot,
            Token::Comma,
            Token::Plus,
            Token::Minus,
            Token::Star,
            Token::Slash,
            Token::Less,
            Token::LessEqual,
            Token::Greater,
            Token::GreaterEqual,
            Token::Equal,
            Token::NotEqual,
            Token::End
        ]
    );
}

#[test]
fn offsets_count_characters_not_bytes() {
    let spanned = tokenize("\"₹₹\" x").unwrap();
    assert_eq!(spanned[1].offset, 5);
}

#[test]
fn a_character_of_no_token_is_refused_with_its_offset() {
    assert_eq!(failure("spot > A").0, 7);
    assert_eq!(failure("a = b").0, 2);
    assert_eq!(failure("a ! b").0, 2);
    assert_eq!(failure("09:20").0, 2);
}
