use super::*;
use crate::cli::{Command, parse};

pub(super) const COMMIT: &str = "26f8afb0c1d2";

pub(super) fn whatif(line: &str) -> Result<WhatIfArgs, UsageError> {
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

pub(super) fn folders(threads: usize) -> Folders {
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
            clock_all_alike: false,
            dials_remember: false,
            bent: None,
            finer: false,
            follow: false,
        }))
    );
    assert_eq!(
        measure("--choose --dials-remember --underlying NIFTY --threads 3"),
        Ok(WhatIfArgs::Measure(MeasureArgs {
            folders: folders(3),
            underlying: Index::Nifty,
            choose: true,
            clock_all_alike: false,
            dials_remember: true,
            bent: None,
            finer: false,
            follow: false,
        }))
    );
}

#[test]
fn a_measuring_with_the_bend_s_number_names_today_s_rule_beside_it_and_neither_goes_alone() {
    assert_eq!(
        measure("--underlying NIFTY --choose --bends /b/bend.json --rule /r/rule.json"),
        Ok(WhatIfArgs::Measure(MeasureArgs {
            folders: folders(1),
            underlying: Index::Nifty,
            choose: true,
            clock_all_alike: false,
            dials_remember: false,
            bent: Some(BentArgs {
                bends: PathBuf::from("/b/bend.json"),
                rule: PathBuf::from("/r/rule.json"),
            }),
            finer: false,
            follow: false,
        }))
    );
    assert_eq!(
        measure("--underlying NIFTY --bends /b/bend.json"),
        Err(UsageError::MissingWhatIfFlag("--rule"))
    );
    assert_eq!(
        measure("--underlying NIFTY --rule /r/rule.json"),
        Err(UsageError::MissingWhatIfFlag("--bends"))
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
    let expected = |openings: Option<&str>, open| {
        Ok(WhatIfArgs::Exam(ExamArgs {
            folders: folders(1),
            question: Question::Rule2024,
            rule: PathBuf::from("/r/rule.json"),
            archive: None,
            openings: openings.map(PathBuf::from),
            open,
        }))
    };
    let line = "--question rule_2024 --rule /r/rule.json";
    assert_eq!(exam(line), expected(None, false));
    let record = "/w/openings.json";
    let recorded = format!("{line} --openings {record}");
    assert_eq!(exam(&recorded), expected(Some(record), false));
    assert_eq!(
        exam(&format!("{recorded} --open")),
        expected(Some(record), true)
    );
    assert_eq!(
        exam(&format!("{line} --open")),
        Err(UsageError::MissingWhatIfFlag("--openings")),
        "a question is opened in one record, named"
    );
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
fn only_the_question_of_bid_and_ask_names_an_archive_and_it_must() {
    let line = "--question rule_quotes --rule /r/rule.json";
    assert_eq!(
        exam(&format!("{line} --archive /q")),
        Ok(WhatIfArgs::Exam(ExamArgs {
            folders: folders(1),
            question: Question::RuleQuotes,
            rule: PathBuf::from("/r/rule.json"),
            archive: Some(PathBuf::from("/q")),
            openings: None,
            open: false,
        }))
    );
    assert_eq!(exam(line), Err(UsageError::MissingWhatIfFlag("--archive")));
    assert_eq!(
        exam("--question rule_2024 --rule /r/rule.json --archive /q"),
        Err(UsageError::UnknownFlag("--archive".to_string()))
    );
}

#[test]
fn the_spreads_are_counted_in_nifty_s_archive_alone() {
    let spreads = |more: &str| {
        whatif(&format!(
            "check whatif spreads --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    assert_eq!(
        spreads("--archive /q --underlying NIFTY --threads 2"),
        Ok(WhatIfArgs::Spreads(SpreadsArgs {
            folders: folders(2),
            archive: PathBuf::from("/q"),
            underlying: Index::Nifty,
        }))
    );
    assert_eq!(
        spreads("--underlying NIFTY"),
        Err(UsageError::MissingWhatIfFlag("--archive"))
    );
    assert_eq!(
        spreads("--archive /q --underlying SENSEX"),
        Err(UsageError::NotMeasured("SENSEX".to_string()))
    );
    assert_eq!(
        spreads("--archive /q --underlying BANKNIFTY"),
        Err(UsageError::NotMeasured("BANKNIFTY".to_string()))
    );
    assert_eq!(
        spreads("--archive /q --underlying NIFTY --choose"),
        Err(UsageError::UnknownFlag("--choose".to_string()))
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
    let settled = "--without-settled".to_string();
    assert_eq!(
        measure("--underlying NIFTY --without-settled"),
        Err(UsageError::UnknownFlag(settled)),
        "the marks are one set"
    );
    assert_eq!(
        measure("--underlying NIFTY --open"),
        Err(UsageError::UnknownFlag("--open".to_string()))
    );
    assert_eq!(
        measure("--underlying NIFTY --archive /q"),
        Err(UsageError::UnknownFlag("--archive".to_string()))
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

#[test]
fn peak_names_its_folders_and_a_rule_and_nothing_else() {
    let peak = |more: &str| {
        whatif(&format!(
            "check whatif peak --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    assert_eq!(
        peak("--rule /r/rule.json --threads 2"),
        Ok(WhatIfArgs::Peak(PeakArgs {
            folders: folders(2),
            rule: PathBuf::from("/r/rule.json"),
        }))
    );
    assert_eq!(peak(""), Err(UsageError::MissingWhatIfFlag("--rule")));
    let flag = |name: &str| Err(UsageError::UnknownFlag(name.to_string()));
    let other = "--rule /r/rule.json --underlying NIFTY";
    assert_eq!(peak(other), flag("--underlying"));
}

#[test]
fn bend_is_made_on_nifty_alone_and_takes_nothing_else() {
    let bend = |more: &str| {
        whatif(&format!(
            "check whatif bend --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    assert_eq!(
        bend("--underlying NIFTY --threads 2"),
        Ok(WhatIfArgs::Bend(BendArgs {
            folders: folders(2),
            underlying: Index::Nifty,
            finer: false,
        }))
    );
    assert_eq!(bend(""), Err(UsageError::MissingWhatIfFlag("--underlying")));
    for name in ["BANKNIFTY", "SENSEX"] {
        let refused = Err(UsageError::NotMeasured(name.to_string()));
        assert_eq!(bend(&format!("--underlying {name}")), refused);
    }
    let flag = |name: &str| Err(UsageError::UnknownFlag(name.to_string()));
    assert_eq!(bend("--underlying NIFTY --choose"), flag("--choose"));
}

#[test]
fn past_names_its_folders_and_nothing_else() {
    let past = |more: &str| {
        whatif(&format!(
            "check whatif past --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    assert_eq!(past("--threads 2"), Ok(WhatIfArgs::Past(folders(2))));
    let refused = Err(UsageError::UnknownFlag("--underlying".to_string()));
    assert_eq!(past("--underlying NIFTY"), refused);
}

#[test]
fn time_names_its_folders_and_nifty_and_takes_no_switch_of_another_task() {
    let time = |more: &str| {
        whatif(&format!(
            "check whatif time --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    assert_eq!(
        time("--underlying NIFTY --threads 2"),
        Ok(WhatIfArgs::Time(TimeArgs {
            folders: folders(2),
            underlying: Index::Nifty,
            bends: None,
            finer: false,
        }))
    );
    let bent = time("--underlying NIFTY --bends /b/bend.json").map(|args| match args {
        WhatIfArgs::Time(args) => args.bends,
        _ => None,
    });
    assert_eq!(bent, Ok(Some(PathBuf::from("/b/bend.json"))));
    let bank = time("--underlying BANKNIFTY").map(|args| match args {
        WhatIfArgs::Time(args) => Some(args.underlying),
        _ => None,
    });
    assert_eq!(bank, Ok(Some(Index::Banknifty)));
    let flag = |name: &str| Err(UsageError::UnknownFlag(name.to_string()));
    assert_eq!(time("--underlying NIFTY --choose"), flag("--choose"));
    assert_eq!(time("--underlying NIFTY --open"), flag("--open"));
    assert_eq!(
        time("--underlying SENSEX"),
        Err(UsageError::NotMeasured("SENSEX".to_string()))
    );
}

#[test]
fn a_measuring_may_keep_the_old_clock_but_makes_no_rule_on_it() {
    let asked = |more: &str| match measure(more) {
        Ok(WhatIfArgs::Measure(args)) => Ok((args.clock_all_alike, args.dials_remember)),
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error),
    };
    assert_eq!(asked("--underlying NIFTY"), Ok((false, false)));
    assert_eq!(
        asked("--underlying NIFTY --clock-all-alike --dials-remember"),
        Ok((true, true))
    );
    let refused = asked("--underlying NIFTY --choose --clock-all-alike");
    assert_eq!(refused, Err(UsageError::NoRuleOnAnotherClock));
    let said = UsageError::NoRuleOnAnotherClock.to_string();
    assert!(said.contains("--clock-all-alike"), "{said}");
}

#[test]
fn finer_steps_are_asked_for_by_name_and_only_where_a_number_is_made() {
    let finer = |command: &str, more: &str| {
        whatif(&format!(
            "check whatif {command} --candles /c --admin /a.json --out /o --commit {COMMIT} \
             --finer {more}"
        ))
    };
    let of = |command: &str| match finer(command, "--underlying NIFTY") {
        Ok(WhatIfArgs::Measure(args)) => args.finer,
        Ok(WhatIfArgs::Time(args)) => args.finer,
        Ok(WhatIfArgs::Bend(args)) => args.finer,
        other => panic!("{other:?}"),
    };
    assert!(["measure", "time", "bend"].into_iter().all(of));
    let refused = finer("peak", "--rule /r/rule.json");
    assert!(
        matches!(refused, Err(UsageError::UnknownFlag(_))),
        "{refused:?}"
    );
}

#[test]
fn numbers_that_follow_the_days_are_asked_for_by_name_and_of_the_rule_alone() {
    let follow = |command: &str, more: &str| {
        whatif(&format!(
            "check whatif {command} --candles /c --admin /a.json --out /o --commit {COMMIT} \
             --underlying NIFTY {more}"
        ))
    };
    let of = |more: &str| match follow("measure", more) {
        Ok(WhatIfArgs::Measure(args)) => args.follow,
        other => panic!("{other:?}"),
    };
    assert!(of("--follow") && of("--follow --bends /b.json --rule /r.json") && !of("--finer"));
    for command in ["time", "bend"] {
        let refused = follow(command, "--follow");
        assert!(
            matches!(refused, Err(UsageError::UnknownFlag(_))),
            "{refused:?}"
        );
    }
}
