use super::tests::{COMMIT, folders, whatif};
use super::*;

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
        paths: 2_000,
        seed: 1,
    };
    let days = "--day 2026-12-28 --minutes 09:46,15:01";
    assert_eq!(redraw(days), Ok(WhatIfArgs::Redraw(asked.clone())));
    let all = format!("{days} --archive /q --recent /r --paths 500 --seed 7");
    let told = RedrawArgs {
        archive: Some(PathBuf::from("/q")),
        recent: Some(PathBuf::from("/r")),
        paths: 500,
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
