use super::{MAX_NESTING, MAX_TOKENS, parse};
use crate::expr::E_EXPR_PARSE;
use crate::expr::ast::{Arith, Comparison, Direction, Expr, Kind, Logic};

fn shape(expr: &Expr) -> String {
    match &expr.kind {
        Kind::Number(text) | Kind::Name(text) => text.clone(),
        Kind::Time(seconds) => format!("t{seconds}"),
        Kind::Duration(seconds) => format!("d{seconds}"),
        Kind::Text(text) => format!("{text:?}"),
        Kind::Bool(known) => known.to_string(),
        Kind::Call(name, args) => {
            let args: Vec<String> = args.iter().map(shape).collect();
            format!("{name}({})", args.join(" "))
        }
        Kind::Index(base, samples) => format!("{}[{samples}]", shape(base)),
        Kind::Field(base, name) => format!("{}.{name}", shape(base)),
        Kind::Negate(inner) => format!("(- {})", shape(inner)),
        Kind::Not(inner) => format!("(not {})", shape(inner)),
        Kind::Logic(op, left, right) => {
            let name = match op {
                Logic::And => "and",
                Logic::Or => "or",
            };
            format!("({name} {} {})", shape(left), shape(right))
        }
        Kind::Arith(op, left, right) => {
            let name = match op {
                Arith::Add => "+",
                Arith::Subtract => "-",
                Arith::Multiply => "*",
                Arith::Divide => "/",
            };
            format!("({name} {} {})", shape(left), shape(right))
        }
        Kind::Compare(op, left, right) => {
            let name = match op {
                Comparison::Less => "<",
                Comparison::LessEqual => "<=",
                Comparison::Greater => ">",
                Comparison::GreaterEqual => ">=",
                Comparison::Equal => "==",
                Comparison::NotEqual => "!=",
            };
            format!("({name} {} {})", shape(left), shape(right))
        }
        Kind::Crosses(direction, left, right) => {
            let name = match direction {
                Direction::Above => "above",
                Direction::Below => "below",
            };
            format!("({name} {} {})", shape(left), shape(right))
        }
    }
}

fn parsed(text: &str) -> String {
    shape(&parse(text).unwrap())
}

fn failure(text: &str) -> (usize, String) {
    let error = parse(text).unwrap_err();
    assert_eq!(error.code, E_EXPR_PARSE);
    (error.offset, error.message)
}

#[test]
fn products_bind_tighter_than_sums_and_sums_than_comparisons() {
    assert_eq!(parsed("1 + 2 * 3 < 4"), "(< (+ 1 (* 2 3)) 4)");
    assert_eq!(parsed("1 - 2 - 3"), "(- (- 1 2) 3)");
    assert_eq!(parsed("8 / 4 * 2"), "(* (/ 8 4) 2)");
}

#[test]
fn and_binds_tighter_than_or_and_not_tighter_than_and() {
    assert_eq!(parsed("a or b and not c"), "(or a (and b (not c)))");
    assert_eq!(parsed("not not a"), "(not (not a))");
    assert_eq!(parsed("not a > b"), "(not (> a b))");
}

#[test]
fn parentheses_override_and_leave_no_node() {
    assert_eq!(parsed("(1 + 2) * 3"), "(* (+ 1 2) 3)");
}

#[test]
fn unary_minus_binds_tighter_than_a_product() {
    assert_eq!(parsed("- a * b"), "(* (- a) b)");
    assert_eq!(parsed("- - a"), "(- (- a))");
}

#[test]
fn every_comparison_and_crossing_reads() {
    assert_eq!(parsed("a <= b"), "(<= a b)");
    assert_eq!(parsed("a >= b"), "(>= a b)");
    assert_eq!(parsed("a == b"), "(== a b)");
    assert_eq!(parsed("a != b"), "(!= a b)");
    assert_eq!(parsed("a crosses_above b + 1"), "(above a (+ b 1))");
    assert_eq!(parsed("a crosses_below b"), "(below a b)");
}

#[test]
fn postfix_applies_left_to_right() {
    assert_eq!(parsed("a[1].b[2]"), "a[1].b[2]");
    assert_eq!(parsed("f(x, 1).y"), "f(x 1).y");
    assert_eq!(parsed("f()"), "f()");
    assert_eq!(parsed("(a + b)[3]"), "(+ a b)[3]");
}

#[test]
fn literals_read_as_atoms() {
    assert_eq!(
        parsed(r#"f(09:15:00, 5m, "x", true, 2.5)"#),
        r#"f(t33300 d300 "x" true 2.5)"#
    );
}

#[test]
fn a_comparison_does_not_chain() {
    let (offset, message) = failure("a < b < c");
    assert_eq!(offset, 6);
    assert!(message.contains("expected"), "{message}");
}

#[test]
fn a_missing_operand_names_what_was_expected() {
    let (offset, message) = failure("spot >");
    assert_eq!(offset, 6);
    assert!(
        message.contains("expected") && message.contains("end"),
        "{message}"
    );
}

#[test]
fn an_open_parenthesis_is_refused_at_the_end() {
    assert_eq!(failure("(a + b").0, 6);
    assert_eq!(failure("f(a, b").0, 6);
    assert_eq!(failure("f(a,)").0, 4);
}

#[test]
fn an_index_must_be_a_whole_count_of_samples() {
    assert_eq!(failure("a[1.5]").0, 2);
    assert_eq!(failure("a[b]").0, 2);
    assert_eq!(failure("a[1").0, 3);
    assert_eq!(failure("a[99999999999999999999999]").0, 2);
}

#[test]
fn a_field_must_be_an_identifier() {
    assert_eq!(failure("a.1").0, 2);
}

#[test]
fn nesting_past_its_limit_is_refused_not_overflowed() {
    let deep = format!(
        "{}a{}",
        "(".repeat(MAX_NESTING + 1),
        ")".repeat(MAX_NESTING + 1)
    );
    assert_eq!(failure(&deep).0, MAX_NESTING);
    assert_eq!(failure(&"not ".repeat(MAX_NESTING + 1)).0, MAX_NESTING * 4);
    assert_eq!(failure(&"-".repeat(MAX_NESTING + 1)).0, MAX_NESTING);
    assert!(
        parse(&format!(
            "{}a{}",
            "(".repeat(MAX_NESTING),
            ")".repeat(MAX_NESTING)
        ))
        .is_ok()
    );
}

#[test]
fn an_expression_past_its_token_limit_is_refused() {
    let long = vec!["1"; MAX_TOKENS].join("+");
    assert!(failure(&long).1.contains("tokens"));
    assert!(parse(&vec!["1"; MAX_TOKENS / 2 - 1].join("+")).is_ok());
}
