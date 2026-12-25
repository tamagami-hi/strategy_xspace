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
    assert_eq!(found.underlying, Underlying::from_name("NIFTY"));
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
fn an_underlying_is_any_name_of_capital_letters_and_digits() {
    let given = |name: &str| parsed(&["check", "decode", "--archive", "a", "--underlying", name]);
    for name in ["NIFTYNXT50", "FOO", "SENSEX"] {
        let found = given(name).map(|command| match command {
            Command::CheckDecode(found) => found.underlying.map(|u| u.name().to_string()),
            _ => None,
        });
        assert_eq!(found, Ok(Some(name.to_string())), "{name}");
    }
    let refused = given("nifty").unwrap_err();
    assert_eq!(
        refused,
        UsageError::NotAnUnderlyingName("nifty".to_string())
    );
    assert_eq!(
        refused.to_string(),
        "nifty is not an underlying's name: capital letters and digits, 1 to 31 bytes"
    );
    for name in ["NIFTY-50", "M&M"] {
        assert_eq!(
            given(name),
            Err(UsageError::NotAnUnderlyingName(name.to_string()))
        );
    }
}

#[test]
fn the_usage_line_names_both_checks_and_every_flag() {
    for flag in [
        "check decode",
        "check scan",
        "--archive",
        "--underlying",
        "--from",
        "--to",
        "--candles",
    ] {
        assert!(USAGE.contains(flag), "{flag}");
    }
    assert!(!USAGE.contains("check register"));
}

fn scan(args: &[&str]) -> ScanArgs {
    match parsed(args).unwrap() {
        Command::CheckScan(scan) => scan,
        other => panic!("{other:?}"),
    }
}

#[test]
fn check_scan_takes_the_archive_and_a_candle_root_in_either_order() {
    let archive_only = ScanArgs {
        archive: PathBuf::from("a"),
        candles: None,
    };
    assert_eq!(scan(&["check", "scan", "--archive", "a"]), archive_only);
    let both = ScanArgs {
        archive: PathBuf::from("a"),
        candles: Some(PathBuf::from("c")),
    };
    assert_eq!(
        scan(&["check", "scan", "--archive", "a", "--candles", "c"]),
        both
    );
    assert_eq!(
        scan(&["check", "scan", "--candles", "c", "--archive", "a"]),
        both
    );
    assert!(USAGE.contains("check scan --archive <dir> [--candles <dir>]"));
}

#[test]
fn check_scan_needs_the_archive_and_each_flag_once_with_a_value() {
    let refused = |args: &[&str]| {
        let mut all = vec!["check", "scan"];
        all.extend_from_slice(args);
        parsed(&all).unwrap_err()
    };
    assert_eq!(refused(&[]), UsageError::MissingArchive("scan"));
    assert_eq!(
        refused(&["--candles", "c"]),
        UsageError::MissingArchive("scan")
    );
    assert_eq!(
        refused(&["--archive", "a", "--archive", "b"]),
        UsageError::Repeated("--archive")
    );
    assert_eq!(
        refused(&["--archive", "a", "--candles", "c", "--candles", "d"]),
        UsageError::Repeated("--candles")
    );
    assert_eq!(
        refused(&["--archive"]),
        UsageError::MissingValue("--archive")
    );
    assert_eq!(
        refused(&["--archive", "a", "--registry", "r"]),
        UsageError::UnknownFlag("--registry".to_string())
    );
    assert_eq!(
        UsageError::MissingArchive("scan").to_string(),
        "check scan needs --archive"
    );
}

#[test]
fn check_register_is_no_check_now() {
    let args = ["check", "register", "--archive", "a", "--registry", "r"];
    assert_eq!(
        parsed(&args),
        Err(UsageError::UnknownCheck("register".to_string()))
    );
}

#[test]
fn check_alone_names_every_check() {
    assert_eq!(
        UsageError::MissingCheck.to_string(),
        "check needs what to check: decode, scan, run, store, signature, span, candles, rates or whatif"
    );
}

#[test]
fn admin_reset_password_takes_no_argument_so_no_password_is_ever_one() {
    assert_eq!(
        parsed(&["admin", "reset-password"]),
        Ok(Command::AdminResetPassword)
    );
    let refused = parsed(&["admin", "reset-password", "hunter2hunter2"]).unwrap_err();
    assert_eq!(refused, UsageError::PasswordArgument);
    assert_eq!(
        refused.to_string(),
        "admin reset-password takes no argument: the password is typed at its prompt"
    );
}

#[test]
fn admin_set_email_is_no_action_since_no_account_holds_an_email() {
    assert_eq!(
        parsed(&["admin", "set-email", "ops@example.com"]),
        Err(UsageError::UnknownAdminAction("set-email".to_string()))
    );
    assert!(!USAGE.contains("set-email"));
}

#[test]
fn admin_alone_or_with_another_word_names_its_actions() {
    assert_eq!(parsed(&["admin"]), Err(UsageError::MissingAdminAction));
    assert_eq!(
        parsed(&["admin", "delete"]),
        Err(UsageError::UnknownAdminAction("delete".to_string()))
    );
    assert_eq!(
        UsageError::MissingAdminAction.to_string(),
        "admin needs what to do: reset-password, seed-stock-options or fresh-start"
    );
    assert!(USAGE.contains("admin reset-password"));
    assert!(USAGE.contains("admin seed-stock-options"));
    assert!(USAGE.contains("admin fresh-start"));
}

#[test]
fn admin_seed_stock_options_takes_no_argument() {
    assert_eq!(
        parsed(&["admin", "seed-stock-options"]),
        Ok(Command::AdminSeedStockOptions)
    );
    assert_eq!(
        parsed(&["admin", "seed-stock-options", "now"]),
        Err(UsageError::SeedArgument)
    );
}

#[test]
fn admin_fresh_start_takes_no_argument() {
    assert_eq!(
        parsed(&["admin", "fresh-start"]),
        Ok(Command::AdminFreshStart)
    );
    let refused = parsed(&["admin", "fresh-start", "x"]).unwrap_err();
    assert_eq!(refused, UsageError::FreshStartArgument);
    assert_eq!(refused.to_string(), "admin fresh-start takes no argument");
}
