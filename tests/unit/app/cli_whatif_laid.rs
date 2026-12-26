use super::*;
use crate::cli::{Command, parse};
use crate::cli_whatif::WhatIfArgs;

const COMMIT: &str = "26f8afb0c1d2";

fn asked(command: &str, more: &str) -> Result<WhatIfArgs, UsageError> {
    let line = format!(
        "check whatif {command} --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
    );
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckWhatIf(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

fn laid(more: &str) -> Result<LaidArgs, UsageError> {
    match asked("laid", more)? {
        WhatIfArgs::Laid(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

const RULES: &str = "--rule /t/rule.json --new-rule /n/rule.json";

#[test]
fn the_rule_is_laid_on_banknifty_or_finnifty_with_both_rules_named() {
    for (name, on) in [
        ("BANKNIFTY", LaidOn::Banknifty),
        ("FINNIFTY", LaidOn::Finnifty),
    ] {
        let expected = LaidArgs {
            folders: Folders {
                candles: PathBuf::from("/c"),
                admin: PathBuf::from("/a.json"),
                out: PathBuf::from("/o"),
                commit: COMMIT.to_string(),
                threads: 1,
            },
            on,
            rule: PathBuf::from("/t/rule.json"),
            new_rule: PathBuf::from("/n/rule.json"),
            count: false,
        };
        assert_eq!(
            laid(&format!("--underlying {name} {RULES}")),
            Ok(expected.clone())
        );
        assert_eq!(
            laid(&format!("--count --underlying {name} {RULES}")),
            Ok(LaidArgs {
                count: true,
                ..expected
            })
        );
    }
    for name in ["NIFTY", "SENSEX", "MIDCPNIFTY"] {
        assert_eq!(
            laid(&format!("--underlying {name} {RULES}")),
            Err(bad("--underlying", name.to_string()))
        );
    }
}

#[test]
fn a_rule_that_is_not_named_or_named_twice_is_refused_and_no_flag_moves_the_judged_days() {
    let one = |more: &str| laid(&format!("--underlying FINNIFTY {more}")).unwrap_err();
    assert_eq!(
        one("--rule /t/rule.json"),
        UsageError::MissingWhatIfFlag("--new-rule")
    );
    assert_eq!(
        one("--new-rule /n/rule.json"),
        UsageError::MissingWhatIfFlag("--rule")
    );
    let twice = format!("{RULES} --new-rule /m/rule.json");
    assert_eq!(one(&twice), UsageError::Repeated("--new-rule"));
    assert_eq!(
        one("--rule /t/rule.json --new-rule --count"),
        UsageError::MissingValue("--new-rule")
    );
    assert_eq!(
        one(&format!("{RULES} --count --count")),
        UsageError::Repeated("--count")
    );
    for flag in ["--from", "--to", "--judges-from", "--choose", "--bends"] {
        assert_eq!(
            one(&format!("{RULES} {flag} 2021-01-01")),
            UsageError::UnknownFlag(flag.to_string())
        );
    }
}

#[test]
fn no_other_command_takes_finnifty_or_the_new_flags() {
    for command in ["measure", "time", "bend", "spreads --archive /x"] {
        let refused = asked(command, "--underlying FINNIFTY").unwrap_err();
        let expected = UsageError::NotMeasured("FINNIFTY".to_string());
        assert_eq!(refused, expected, "{command}");
    }
    for flag in ["--new-rule", "--count"] {
        let refused = asked("time", &format!("--underlying NIFTY {flag} /n")).unwrap_err();
        assert_eq!(refused, UsageError::UnknownFlag(flag.to_string()));
    }
}
