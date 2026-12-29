use super::*;
use crate::whatif::form::{Kind, Shape};
use crate::whatif::whatif_world::rule;
use time::macros::date;

const PATHS: behind::Form = behind::Form {
    remembers: true,
    ..behind::Form::plain(120)
};
const FORM: Form = Form {
    shape: Shape::Height,
    kind: Kind::One,
};
const JUNE: Date = date!(2024 - 06 - 04);
const DECEMBER: Date = date!(2026 - 12 - 23);
const AFTER_THE_END: Date = date!(2026 - 12 - 28);
const FREE: Date = date!(2023 - 03 - 15);

pub fn method() -> Method {
    Method::of(&rule(&[2026]), PATHS)
}

fn answer(question: Question, passed: bool) -> Answer {
    Answer {
        question,
        method: method(),
        rule_sha256: "a1".to_string(),
        passed,
    }
}

fn starts(answers: &[Answer], now: Method) -> [bool; 3] {
    let answered = Answered::of(answers, now);
    [FREE, JUNE, DECEMBER].map(|date| answered.may_start(Index::Nifty, date))
}

#[test]
fn without_a_record_only_a_free_day_may_start() {
    assert_eq!(starts(&[], method()), [true, false, false]);
    assert!(Answered::default().may_start(Index::Nifty, AFTER_THE_END));
    let folder = tempfile::tempdir().unwrap();
    let read = Answered::read(folder.path(), method(), "a1").unwrap();
    assert_eq!(read, Answered::default());
    assert!(!read.may_start(Index::Sensex, FREE));
}

#[test]
fn a_question_about_the_paths_that_passed_opens_the_days_its_lock_held() {
    let opened = [answer(Question::PathsSinceSep2026, true)];
    assert_eq!(starts(&opened, method()), [true, false, true]);
    let opened = [answer(Question::Paths2024, true)];
    assert_eq!(starts(&opened, method()), [true, true, false]);
    let answered = Answered::of(&opened, method());
    assert!(!answered.may_start(Index::Banknifty, JUNE));
    assert!(!answered.may_start(Index::Sensex, JUNE));
}

#[test]
fn a_question_that_failed_or_asked_the_rule_alone_opens_nothing() {
    let shut = [true, false, false];
    assert_eq!(
        starts(&[answer(Question::Paths2024, false)], method()),
        shut
    );
    let both = [
        answer(Question::Paths2024, true),
        answer(Question::Paths2024, false),
    ];
    assert_eq!(starts(&both, method()), shut);
    let rule_alone = [
        answer(Question::Rule2024, true),
        answer(Question::RuleQuotes, true),
        answer(Question::RuleSensex, true),
    ];
    assert_eq!(starts(&rule_alone, method()), shut);
}

#[test]
fn next_year_s_file_of_the_same_method_keeps_the_days_open_and_another_method_shuts_them() {
    let folder = tempfile::tempdir().unwrap();
    let answers = [answer(Question::PathsSinceSep2026, true)];
    let path = folder.path().join(ANSWERED_FILE);
    fs::write(&path, serde_json::to_vec(&answers).unwrap()).unwrap();
    let december = |now: Method, rule: &str| {
        let answered = Answered::read(folder.path(), now, rule).unwrap();
        answered.may_start(Index::Nifty, DECEMBER)
    };
    assert!(december(method(), "a1"));
    assert!(december(method(), "next year's"));
    let grows = Form {
        kind: Kind::GrowsWithTheMove,
        ..FORM
    };
    let of = |rule: &ChosenRule| Method::of(rule, PATHS);
    let with = |paths: behind::Form| Method::of(&rule(&[2026]), paths);
    let another_form = ChosenRule {
        form: grows,
        ..rule(&[2026])
    };
    let another_version = ChosenRule {
        version: 2,
        ..rule(&[2026])
    };
    let bent = ChosenRule {
        bends_sha256: Some("b2".to_string()),
        ..rule(&[2026])
    };
    let shorter = behind::Form { run: 60, ..PATHS };
    let forgets = behind::Form {
        remembers: false,
        ..PATHS
    };
    let keeps_its_size = behind::Form {
        one_size: true,
        ..PATHS
    };
    for other in [
        of(&another_form),
        of(&another_version),
        of(&bent),
        with(shorter),
        with(forgets),
        with(keeps_its_size),
    ] {
        assert!(!december(other, "a1"), "{other:?}");
    }
}

#[test]
fn a_record_that_cannot_be_read_is_said_and_never_taken_for_none() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(ANSWERED_FILE), b"{}").unwrap();
    let refused = Answered::read(folder.path(), method(), "a1").unwrap_err();
    assert!(refused.contains(ANSWERED_FILE), "{refused}");
}
