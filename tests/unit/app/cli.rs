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
        "check register",
        "--archive",
        "--underlying",
        "--from",
        "--to",
        "--registry",
        "--admin",
        "--data",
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
        admin: None,
        data: None,
        candles: None,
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
fn check_register_takes_the_admin_rows_and_a_data_folder_only_with_them() {
    let args = ["check", "register", "--archive", "a", "--registry", "r"];
    let with = |extra: &[&str]| {
        let mut all = args.to_vec();
        all.extend_from_slice(extra);
        parsed(&all)
    };
    let both = with(&["--data", "d", "--admin", "rows.json"]);
    assert_eq!(
        both,
        Ok(Command::CheckRegister(RegisterArgs {
            archive: PathBuf::from("a"),
            registry: PathBuf::from("r"),
            admin: Some(PathBuf::from("rows.json")),
            data: Some(PathBuf::from("d")),
            candles: None,
        }))
    );
    let admin = register(&[&args[..], &["--admin", "rows.json"]].concat());
    assert_eq!((admin.admin.is_some(), admin.data), (true, None));
    assert_eq!(with(&["--data", "d"]), Err(UsageError::DataWithoutAdmin));
    assert_eq!(
        with(&["--admin", "x", "--admin", "y"]),
        Err(UsageError::Repeated("--admin"))
    );
    assert_eq!(
        UsageError::DataWithoutAdmin.to_string(),
        "check register --data needs --admin: a market row needs the sessions and the rates"
    );
}

#[test]
fn check_register_takes_a_candle_root_once() {
    let args = ["check", "register", "--archive", "a", "--registry", "r"];
    let candles = register(&[&args[..], &["--candles", "c"]].concat());
    assert_eq!(candles.candles, Some(PathBuf::from("c")));
    assert_eq!((candles.admin, candles.data), (None, None));
    let twice = [&args[..], &["--candles", "c", "--candles", "d"]].concat();
    assert_eq!(parsed(&twice), Err(UsageError::Repeated("--candles")));
    assert!(USAGE.contains("[--admin <file>] [--data <dir>] [--candles <dir>]"));
}

#[test]
fn check_alone_names_every_check() {
    assert_eq!(
        UsageError::MissingCheck.to_string(),
        "check needs what to check: decode, register, run, store, signature, span, candles or rates"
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
        "admin needs what to do: reset-password or seed-stock-options"
    );
    assert!(USAGE.contains("admin reset-password"));
    assert!(USAGE.contains("admin seed-stock-options"));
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
