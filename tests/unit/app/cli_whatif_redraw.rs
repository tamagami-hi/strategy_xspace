use super::tests::{COMMIT, folders, whatif};
use super::*;
use ssp_core::whatif::judging::VARIANTS;
use ssp_core::whatif::parts::Part;

fn redraw(more: &str) -> Result<WhatIfArgs, UsageError> {
    whatif(&format!(
        "check whatif redraw --candles /c --admin /a.json --out /o --commit {COMMIT} \
         --past /p --rule /rule.json {more}"
    ))
}

#[test]
fn a_redraw_names_its_day_and_its_minutes_and_draws_two_thousand_paths_unless_told() {
    let asked = RedrawArgs {
        folders: folders(1),
        past: PathBuf::from("/p"),
        rule: PathBuf::from("/rule.json"),
        day: time::macros::date!(2026 - 12 - 28),
        minutes: vec![time::macros::time!(09:46), time::macros::time!(15:01)],
        archive: None,
        recent: None,
        paths: None,
        seed: 1,
    };
    let days = "--day 2026-12-28 --minutes 09:46,15:01";
    assert_eq!(redraw(days), Ok(WhatIfArgs::Redraw(asked.clone())));
    let all = format!("{days} --archive /q --recent /r --paths 500 --seed 7");
    let told = RedrawArgs {
        archive: Some(PathBuf::from("/q")),
        recent: Some(PathBuf::from("/r")),
        paths: Some(500),
        seed: 7,
        ..asked
    };
    assert_eq!(redraw(&all), Ok(WhatIfArgs::Redraw(told)));
    let bad = |flag, value: &str| {
        let value = value.to_string();
        Err(UsageError::BadWhatIfValue { flag, value })
    };
    let of = |more: &str| redraw(&format!("--day 2026-12-28 {more}"));
    assert_eq!(of(""), Err(UsageError::MissingWhatIfFlag("--minutes")));
    assert_eq!(of("--minutes 9.46"), bad("--minutes", "9.46"));
    assert_eq!(of("--minutes 09:46, --paths 0"), bad("--paths", "0"));
    assert_eq!(of("--minutes 09:46,"), bad("--minutes", "09:46,"));
    assert_eq!(of("--minutes 09:46 --seed x"), bad("--seed", "x"));
}

fn paths(more: &str) -> Result<WhatIfArgs, UsageError> {
    whatif(&format!(
        "check whatif paths --candles /c --admin /a.json --out /o --commit {COMMIT} \
         --past /p --rule /rule.json {more}"
    ))
}

#[test]
fn the_judging_run_asks_every_part_and_a_part_or_a_variant_needs_named_days() {
    let asked = PathsArgs {
        folders: folders(1),
        past: PathBuf::from("/p"),
        rule: PathBuf::from("/rule.json"),
        days: vec![],
        parts: Part::ALL.to_vec(),
        variant: None,
        paths: 2_000,
        seed: 1,
        exam: None,
        events: None,
        shares: None,
    };
    assert_eq!(paths(""), Ok(WhatIfArgs::Paths(asked.clone())));
    let tried = PathsArgs {
        days: [6, 7]
            .map(|day| {
                time::macros::date!(2021 - 01 - 01)
                    .replace_day(day)
                    .unwrap()
            })
            .to_vec(),
        parts: vec![Part::Marks, Part::Pin],
        variant: Some(VARIANTS[2]),
        events: Some("events.json".into()),
        shares: Some("shares".into()),
        ..asked
    };
    let days = "--days 2021-01-06,2021-01-07";
    let named = format!(
        "{days} --parts marks,pin --variant whole_day --events events.json --shares shares"
    );
    assert_eq!(paths(&named), Ok(WhatIfArgs::Paths(tried)));
    let missing = Err(UsageError::MissingWhatIfFlag("--days"));
    assert_eq!(paths("--parts marks"), missing);
    assert_eq!(paths("--variant plain_60"), missing);
    let bad = |flag, value: &str| {
        let value = value.to_string();
        Err(UsageError::BadWhatIfValue { flag, value })
    };
    assert_eq!(paths("--days 2021-1-6"), bad("--days", "2021-1-6"));
    assert_eq!(paths(&format!("{days} --parts all")), bad("--parts", "all"));
    assert_eq!(
        paths(&format!("{days} --variant ours")),
        bad("--variant", "ours")
    );
}

#[test]
fn the_locked_year_is_asked_for_by_its_question_and_the_answer_of_the_free_days() {
    let exam = |more: &str| match paths(more) {
        Ok(WhatIfArgs::Paths(asked)) => Ok(asked.exam.unwrap()),
        Ok(_) => panic!("another check"),
        Err(why) => Err(why),
    };
    let named = "--question paths_2024 --answered /a.json";
    let shut = PathsExam {
        question: Question::Paths2024,
        answered: PathBuf::from("/a.json"),
        openings: None,
        open: false,
    };
    assert_eq!(exam(named), Ok(shut.clone()));
    let opened = PathsExam {
        openings: Some(PathBuf::from("/o.json")),
        open: true,
        ..shut
    };
    assert_eq!(
        exam(&format!("{named} --openings /o.json --open")),
        Ok(opened)
    );
    assert!(exam(&format!("{named} --open")).is_err());
    assert!(exam("--question paths_2024").is_err());
    let days = format!("{named} --days 2024-01-04");
    assert_eq!(
        exam(&days),
        Err(UsageError::UnknownFlag("--days".to_string()))
    );
    let other = "rule_2024".to_string();
    let asked = format!("--question {other} --answered /a.json");
    assert_eq!(exam(&asked), Err(UsageError::NotAQuestion(other)));
}

#[test]
fn the_shares_are_read_with_their_lists_and_their_members() {
    let asked = |more: &str| {
        whatif(&format!(
            "check whatif shares --candles /c --admin /a.json --out /o --commit {COMMIT} {more}"
        ))
    };
    let given = SharesArgs {
        folders: folders(1),
        weights: PathBuf::from("/w.csv"),
        members: PathBuf::from("/m.csv"),
    };
    let whole = asked("--weights /w.csv --members /m.csv");
    assert_eq!(whole, Ok(WhatIfArgs::Shares(given)));
    let missing = Err(UsageError::MissingWhatIfFlag("--members"));
    assert_eq!(asked("--weights /w.csv"), missing);
}
