use super::*;
use crate::cli::{Command, parse};
use crate::cli_whatif::WhatIfArgs;

const COMMIT: &str = "26f8afb0c1d2";

fn early(more: &str) -> Result<EarlyArgs, UsageError> {
    let line = format!(
        "check whatif early --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
    );
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckWhatIf(WhatIfArgs::Early(args)) => Ok(args),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_first_half_hour_is_asked_of_the_past_that_is_named() {
    let asked = early("--past /p --threads 1").unwrap();
    let folders = Folders {
        candles: PathBuf::from("/c"),
        admin: PathBuf::from("/a.json"),
        out: PathBuf::from("/o"),
        commit: COMMIT.to_string(),
        threads: 1,
    };
    let past = PathBuf::from("/p");
    assert_eq!(asked, EarlyArgs { folders, past });
    assert_eq!(early(""), Err(UsageError::MissingWhatIfFlag("--past")));
    assert_eq!(
        early("--past /p --rule /r.json"),
        Err(UsageError::UnknownFlag("--rule".to_string()))
    );
}
