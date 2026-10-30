use super::*;
use time::macros::date;

fn parsed(args: &[&str]) -> Result<Command, UsageError> {
    parse(args.iter().map(|arg| arg.to_string()))
}

fn decode(args: &[&str]) -> DecodeArgs {
    match parsed(args).unwrap() {
        Command::CheckDecode(decode) => decode,
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_arguments_serves() {
    assert_eq!(parsed(&[]), Ok(Command::Serve));
}

#[test]
fn check_decode_needs_only_the_archive() {
    let found = decode(&["check", "decode", "--archive", "/data/archive"]);
    assert_eq!(
        found,
        DecodeArgs {
            archive: PathBuf::from("/data/archive"),
            underlying: None,
            from: None,
            to: None,
        }
    );
}

#[test]
fn every_flag_parses_in_any_order() {
    let found = decode(&[
        "check",
        "decode",
        "--to",
        "2026-10-29",
        "--underlying",
        "NIFTY",
        "--archive",
        "tests/fixtures/archive",
        "--from",
        "2026-07-23",
    ]);
    assert_eq!(found.archive, PathBuf::from("tests/fixtures/archive"));
    assert_eq!(found.underlying, Some(Underlying::Nifty));
    assert_eq!(found.from, Some(date!(2026 - 07 - 23)));
    assert_eq!(found.to, Some(date!(2026 - 10 - 29)));
    let one_day = decode(&[
        "check",
        "decode",
        "--archive",
        "a",
        "--from",
        "2026-09-01",
        "--to",
        "2026-09-01",
    ]);
    assert_eq!(one_day.from, one_day.to);
}

#[test]
fn each_usage_error_is_refused_with_its_reason() {
    let refused = |args: &[&str]| parsed(args).unwrap_err();
    assert_eq!(
        refused(&["serve"]),
        UsageError::UnknownCommand("serve".to_string())
    );
    assert_eq!(refused(&["check"]), UsageError::MissingCheck);
    assert_eq!(
        refused(&["check", "frobnicate"]),
        UsageError::UnknownCheck("frobnicate".to_string())
    );
    assert_eq!(
        refused(&["check", "decode"]),
        UsageError::MissingArchive("decode")
    );
    assert_eq!(
        refused(&["check", "decode", "--archive", "a", "--verbose"]),
        UsageError::UnknownFlag("--verbose".to_string())
    );
    assert_eq!(
        refused(&["check", "decode", "--archive"]),
        UsageError::MissingValue("--archive")
    );
    assert_eq!(
        refused(&["check", "decode", "--archive", "--from", "2026-09-01"]),
        UsageError::MissingValue("--archive")
    );
    assert_eq!(
        refused(&["check", "decode", "--archive", "a", "--archive", "b"]),
        UsageError::Repeated("--archive")
    );
    for bad in ["2026-9-1", "2026-02-30", "yesterday"] {
        assert_eq!(
            refused(&["check", "decode", "--archive", "a", "--from", bad]),
            UsageError::BadDate {
                flag: "--from",
                value: bad.to_string()
            }
        );
    }
    let backwards = refused(&[
        "check",
        "decode",
        "--archive",
        "a",
        "--from",
        "2026-09-02",
        "--to",
        "2026-09-01",
    ]);
    assert_eq!(
        backwards,
        UsageError::FromAfterTo {
            from: date!(2026 - 09 - 02),
            to: date!(2026 - 09 - 01)
        }
    );
    assert_eq!(
        backwards.to_string(),
        "--from 2026-09-02 is after --to 2026-09-01"
    );
}

#[test]
fn an_underlying_that_is_none_of_the_six_is_refused_naming_them() {
    let refused = |name: &str| {
        parsed(&["check", "decode", "--archive", "a", "--underlying", name]).unwrap_err()
    };
    let unknown = refused("FOO");
    assert_eq!(unknown, UsageError::UnknownUnderlying("FOO".to_string()));
    assert_eq!(
        unknown.to_string(),
        "FOO is not one of the six underlyings: BANKEX, BANKNIFTY, FINNIFTY, MIDCPNIFTY, NIFTY, SENSEX"
    );
    assert_eq!(
        refused("nifty"),
        UsageError::UnknownUnderlying("nifty".to_string())
    );
}

#[test]
fn the_usage_line_names_both_checks_and_every_flag() {
    for flag in [
        "check decode",
        "check register",
        "--archive",
        "--underlying",
        "--from",
        "--to",
        "--registry",
    ] {
        assert!(USAGE.contains(flag), "{flag}");
    }
}

fn register(args: &[&str]) -> RegisterArgs {
    match parsed(args).unwrap() {
        Command::CheckRegister(register) => register,
        other => panic!("{other:?}"),
    }
}

#[test]
fn check_register_takes_the_archive_and_the_registry_in_either_order() {
    let expected = RegisterArgs {
        archive: PathBuf::from("a"),
        registry: PathBuf::from("r"),
    };
    assert_eq!(
        register(&["check", "register", "--archive", "a", "--registry", "r"]),
        expected
    );
    assert_eq!(
        register(&["check", "register", "--registry", "r", "--archive", "a"]),
        expected
    );
}

#[test]
fn check_register_needs_each_flag_once_with_a_value() {
    let refused = |args: &[&str]| {
        let mut all = vec!["check", "register"];
        all.extend_from_slice(args);
        parsed(&all).unwrap_err()
    };
    assert_eq!(refused(&["--archive", "a"]), UsageError::MissingRegistry);
    assert_eq!(
        refused(&["--registry", "r"]),
        UsageError::MissingArchive("register")
    );
    assert_eq!(refused(&[]), UsageError::MissingArchive("register"));
    assert_eq!(
        refused(&["--archive", "a", "--registry", "r", "--registry", "s"]),
        UsageError::Repeated("--registry")
    );
    assert_eq!(
        refused(&["--archive", "a", "--archive", "b", "--registry", "r"]),
        UsageError::Repeated("--archive")
    );
    assert_eq!(
        refused(&["--archive", "a", "--registry"]),
        UsageError::MissingValue("--registry")
    );
    assert_eq!(
        refused(&["--registry", "--archive", "a"]),
        UsageError::MissingValue("--registry")
    );
    assert_eq!(
        refused(&["--archive", "a", "--registry", "r", "--underlying", "NIFTY"]),
        UsageError::UnknownFlag("--underlying".to_string())
    );
    assert_eq!(
        UsageError::MissingRegistry.to_string(),
        "check register needs --registry"
    );
    assert_eq!(
        UsageError::MissingArchive("register").to_string(),
        "check register needs --archive"
    );
}

#[test]
fn check_alone_names_both_checks() {
    assert_eq!(
        UsageError::MissingCheck.to_string(),
        "check needs what to check: decode or register"
    );
}
