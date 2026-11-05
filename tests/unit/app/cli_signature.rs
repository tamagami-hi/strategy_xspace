use crate::cli::{Command, DecodeArgs, UsageError, parse};
use ssp_core::archive::layout::Underlying;
use std::path::PathBuf;
use time::macros::date;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_whole_command_names_the_days_and_the_admin_rows() {
    let line = "check signature --archive /a --admin /rows.json --underlying NIFTY \
                --from 2026-08-01 --to 2026-09-01";
    assert_eq!(
        parse(words(line)).unwrap(),
        Command::CheckSignature(crate::cli::SignatureArgs {
            days: DecodeArgs {
                archive: PathBuf::from("/a"),
                underlying: Underlying::from_name("NIFTY"),
                from: Some(date!(2026 - 08 - 01)),
                to: Some(date!(2026 - 09 - 01)),
            },
            admin: PathBuf::from("/rows.json"),
        })
    );
}

#[test]
fn the_archive_and_the_admin_rows_alone_are_enough() {
    let Ok(Command::CheckSignature(args)) =
        parse(words("check signature --admin /rows.json --archive /a"))
    else {
        panic!("the command should parse");
    };
    assert_eq!(args.days.underlying, None);
    assert_eq!(args.days.from, None);
    assert_eq!(args.days.to, None);
}

#[test]
fn no_admin_rows_is_refused_because_a_day_needs_its_session() {
    assert_eq!(
        parse(words("check signature --archive /a")),
        Err(UsageError::MissingSignatureAdmin)
    );
}

#[test]
fn no_archive_names_this_check() {
    assert_eq!(
        parse(words("check signature --admin /rows.json")),
        Err(UsageError::MissingArchive("signature"))
    );
}

#[test]
fn the_admin_flag_given_twice_is_refused() {
    assert_eq!(
        parse(words("check signature --archive /a --admin /x --admin /y")),
        Err(UsageError::Repeated("--admin"))
    );
}

#[test]
fn a_range_that_runs_backwards_is_refused() {
    let line = "check signature --archive /a --admin /x --from 2026-09-02 --to 2026-09-01";
    assert!(matches!(
        parse(words(line)),
        Err(UsageError::FromAfterTo { .. })
    ));
}
