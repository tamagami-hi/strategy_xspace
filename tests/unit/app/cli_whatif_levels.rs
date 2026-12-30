use super::*;
use crate::cli::{Command, parse};
use crate::cli_whatif::WhatIfArgs;

const COMMIT: &str = "26f8afb0c1d2";

fn levels(more: &str) -> Result<LevelsArgs, UsageError> {
    let line = format!(
        "check whatif levels --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
    );
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckWhatIf(WhatIfArgs::Levels(args)) => Ok(args),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_cases_the_rule_and_the_past_are_named() {
    let asked = levels("--past /p --rule /r.json --cases /cases.csv --threads 1").unwrap();
    let folders = Folders {
        candles: PathBuf::from("/c"),
        admin: PathBuf::from("/a.json"),
        out: PathBuf::from("/o"),
        commit: COMMIT.to_string(),
        threads: 1,
    };
    let named = LevelsArgs {
        folders,
        past: PathBuf::from("/p"),
        rule: PathBuf::from("/r.json"),
        cases: PathBuf::from("/cases.csv"),
    };
    assert_eq!(asked, named);
    let without = levels("--past /p --rule /r.json");
    assert_eq!(without, Err(UsageError::MissingWhatIfFlag("--cases")));
    assert_eq!(
        levels("--past /p --rule /r.json --cases /c.csv --seed 4"),
        Err(UsageError::UnknownFlag("--seed".to_string()))
    );
}
