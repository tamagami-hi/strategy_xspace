use super::*;
use crate::cli::{Command, parse};

const COMMIT: &str = "26f8afb0c1d2";

fn whatif(line: &str) -> Result<WhatIfArgs, UsageError> {
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckWhatIf(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

fn measure(more: &str) -> Result<WhatIfArgs, UsageError> {
    whatif(&format!(
        "check whatif measure --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
    ))
}

fn exam(more: &str) -> Result<WhatIfArgs, UsageError> {
    whatif(&format!(
        "check whatif exam --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
    ))
}

fn folders(threads: usize) -> Folders {
    Folders {
        candles: PathBuf::from("/c"),
        admin: PathBuf::from("/a.json"),
        out: PathBuf::from("/o"),
        commit: COMMIT.to_string(),
        threads,
    }
}

#[test]
fn a_measuring_names_its_folders_its_code_and_runs_on_one_thread_unless_told() {
    assert_eq!(
        measure("--underlying NIFTY"),
        Ok(WhatIfArgs::Measure(MeasureArgs {
            folders: folders(1),
            underlying: Index::Nifty,
            choose: false,
            without_settled: false,
        }))
    );
    assert_eq!(
        measure("--choose --underlying NIFTY --threads 3 --without-settled"),
        Ok(WhatIfArgs::Measure(MeasureArgs {
            folders: folders(3),
            underlying: Index::Nifty,
            choose: true,
            without_settled: true,
        }))
    );
}

#[test]
fn sensex_is_no_index_to_measure_on() {
    let refused = measure("--underlying SENSEX");
    assert_eq!(
        refused,
        Err(UsageError::NotMeasured("SENSEX".to_string())),
        "it is locked whole"
    );
    assert_eq!(
        measure("--underlying BANKNIFTY"),
        Err(UsageError::NotMeasured("BANKNIFTY".to_string()))
    );
}

#[test]
fn an_exam_names_its_question_and_its_rule_and_opens_only_when_told() {
    let expected = |open| {
        Ok(WhatIfArgs::Exam(ExamArgs {
            folders: folders(1),
            question: Question::Rule2024,
            rule: PathBuf::from("/r/rule.json"),
            open,
        }))
    };
    let line = "--question rule_2024 --rule /r/rule.json";
    assert_eq!(exam(line), expected(false));
    assert_eq!(exam(&format!("{line} --open")), expected(true));
    assert_eq!(
        exam("--question rule_2023 --rule /r/rule.json"),
        Err(UsageError::NotAQuestion("rule_2023".to_string()))
    );
    assert_eq!(
        exam("--question paths_2024 --rule /r/rule.json"),
        Err(UsageError::NotAQuestion("paths_2024".to_string())),
        "the paths are not built yet"
    );
}

#[test]
fn what_is_missing_or_unknown_is_named() {
    assert_eq!(whatif("check whatif"), Err(UsageError::MissingWhatIf));
    assert_eq!(
        whatif("check whatif guess"),
        Err(UsageError::UnknownWhatIf("guess".to_string()))
    );
    assert_eq!(
        measure(""),
        Err(UsageError::MissingWhatIfFlag("--underlying"))
    );
    assert_eq!(
        exam("--question rule_2024"),
        Err(UsageError::MissingWhatIfFlag("--rule"))
    );
    assert_eq!(
        whatif("check whatif measure --candles /c --admin /a --out /o --underlying NIFTY"),
        Err(UsageError::MissingWhatIfFlag("--commit"))
    );
    assert_eq!(
        measure("--underlying NIFTY --open"),
        Err(UsageError::UnknownFlag("--open".to_string()))
    );
    assert_eq!(
        measure("--underlying NIFTY --choose --choose"),
        Err(UsageError::Repeated("--choose"))
    );
    for (threads, commit) in [("0", COMMIT), ("many", COMMIT), ("1", "main")] {
        let line = format!(
            "check whatif measure --candles /c --admin /a --out /o --underlying NIFTY \
             --threads {threads} --commit {commit}"
        );
        let refused = whatif(&line).unwrap_err();
        assert!(
            matches!(refused, UsageError::BadWhatIfValue { .. }),
            "{refused:?}"
        );
    }
}
