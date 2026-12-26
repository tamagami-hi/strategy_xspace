use super::*;
use crate::whatif::rule::tests::inputs;
use std::process::Command;
use std::sync::Barrier;
use tempfile::TempDir;
use time::macros::datetime;

const HERE: &str = "SSP_TEST_OPENS_HERE";

pub(crate) fn asked() -> Asked {
    Asked {
        at: datetime!(2026-12-27 10:00 +5:30),
        commit: "26f8afb".to_string(),
        code_version: "1.11.0".to_string(),
        rule_sha256: "a1".to_string(),
        marks_sha256: "ab".to_string(),
        inputs: inputs(),
    }
}

pub(crate) fn record() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let record = folder.path().join("openings.json");
    fs::write(&record, b"[]").unwrap();
    (folder, record)
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[test]
fn an_opening_writes_its_time_its_code_its_rule_its_marks_and_its_inputs() {
    let (folder, record) = record();
    let opened = open(Question::Rule2024, asked(), &record).unwrap();
    let written = fs::read_to_string(&record).unwrap();
    assert!(written.contains("\"rule_2024\""), "{written}");
    let expected = Opening {
        question: Question::Rule2024,
        opened_at: asked().at,
        commit: asked().commit,
        code_version: asked().code_version,
        rule_sha256: asked().rule_sha256,
        marks_sha256: asked().marks_sha256,
        inputs: inputs(),
    };
    assert_eq!(opened.opening(), &expected);
    assert_eq!(openings(&record).unwrap(), [expected]);
    assert_eq!(names(folder.path()), ["openings.json"]);
}

#[test]
fn a_record_that_is_not_there_opens_nothing_and_is_not_made() {
    let folder = tempfile::tempdir().unwrap();
    let record = folder.path().join("openings.json");
    let refused = open(Question::Rule2024, asked(), &record).unwrap_err();
    assert!(refused.to_string().contains("by hand, as []"), "{refused}");
    let refused = may_open(Question::Rule2024, asked(), &record).unwrap_err();
    assert!(matches!(refused, LockError::NoRecord(_)), "{refused:?}");
    assert!(names(folder.path()).is_empty());
}

#[test]
fn the_same_question_is_asked_again_only_with_everything_as_it_was() {
    let (folder, record) = record();
    let question = Question::Rule2024;
    open(question, asked(), &record).unwrap();
    let later = Asked {
        at: datetime!(2026-12-28 10:00 +5:30),
        ..asked()
    };
    open(question, later, &record).unwrap();
    let held = openings(&record).unwrap();
    assert_eq!(held.len(), 2, "each attempt is written");
    assert!(held[0].opened_at < held[1].opened_at);
    let changed = |change: &dyn Fn(&mut Asked)| {
        let mut asked = asked();
        change(&mut asked);
        let seen = may_open(question, asked.clone(), &record).unwrap_err();
        let refused = open(question, asked, &record).unwrap_err();
        assert_eq!(seen.to_string(), refused.to_string());
        match refused {
            LockError::AlreadyOpened { changed, at, .. } => {
                assert_eq!(at, held[0].opened_at);
                changed
            }
            other => panic!("{other:?}"),
        }
    };
    let other = || "ff".to_string();
    assert_eq!(changed(&|asked| asked.commit = other()), "commit");
    assert_eq!(changed(&|asked| asked.code_version = other()), "build");
    assert_eq!(changed(&|asked| asked.rule_sha256 = other()), "rule");
    assert_eq!(changed(&|asked| asked.marks_sha256 = other()), "marks");
    assert_eq!(changed(&|asked| asked.inputs.sha256 = other()), "files");
    let both = changed(&|asked| {
        asked.inputs.admin_sha256 = other();
        asked.rule_sha256 = other();
    });
    assert_eq!(both, "rule, admin rows");
    assert_eq!(openings(&record).unwrap(), held);
    assert_eq!(names(folder.path()), ["openings.json"], "no lock is left");
    let sensex = Asked {
        rule_sha256: other(),
        ..asked()
    };
    open(Question::RuleSensex, sensex, &record).unwrap();
    assert_eq!(openings(&record).unwrap().len(), 3);
}

#[test]
fn a_record_that_cannot_be_read_opens_nothing_and_stays() {
    let (folder, record) = record();
    fs::write(&record, b"not a record").unwrap();
    let refused = open(Question::Rule2024, asked(), &record);
    let unreadable = matches!(refused, Err(LockError::Unreadable(_)));
    assert!(unreadable, "{refused:?}");
    assert_eq!(fs::read(&record).unwrap(), b"not a record");
    assert_eq!(names(folder.path()), ["openings.json"]);
}

#[test]
fn an_opening_that_was_cut_off_stops_the_next_one_and_names_what_to_remove() {
    let (folder, record) = record();
    let partial = folder.path().join(".openings.json.partial");
    fs::write(&partial, b"").unwrap();
    let refused = open(Question::Rule2024, asked(), &record).unwrap_err();
    let refused = refused.to_string();
    let named = partial.canonicalize().unwrap().display().to_string();
    assert!(refused.contains(&named), "{refused}");
    assert!(
        refused.contains("remove it once no exam is running"),
        "{refused}"
    );
    assert!(partial.exists(), "it is another's");
    fs::remove_file(&partial).unwrap();
    open(Question::Rule2024, asked(), &record).unwrap();
}

#[test]
fn of_two_exams_at_once_none_opens_what_the_other_changed_and_no_record_is_lost() {
    for round in 0..200 {
        let (_folder, record) = record();
        let gate = Barrier::new(2);
        let run = |question, rule: &str| {
            let asked = Asked {
                rule_sha256: rule.to_string(),
                ..asked()
            };
            gate.wait();
            open(question, asked, &record).is_ok()
        };
        let other = match round % 2 {
            0 => Question::Rule2024,
            _ => Question::RuleSensex,
        };
        let (one, two) = std::thread::scope(|scope| {
            let one = scope.spawn(|| run(Question::Rule2024, "a1"));
            let two = scope.spawn(|| run(other, "b2"));
            (one.join().unwrap(), two.join().unwrap())
        });
        assert!(!(one && two) || other == Question::RuleSensex, "{round}");
        let held = openings(&record).unwrap().len();
        assert_eq!(held, usize::from(one) + usize::from(two), "{round}");
    }
}

#[test]
fn a_record_named_without_its_folder_is_the_one_in_the_folder_one_stands_in() {
    if std::env::var_os(HERE).is_some() {
        open(Question::Rule2024, asked(), Path::new("openings.json")).unwrap();
        return;
    }
    let (folder, record) = record();
    let this = "whatif::openings::tests::\
                a_record_named_without_its_folder_is_the_one_in_the_folder_one_stands_in";
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", this])
        .current_dir(folder.path())
        .env(HERE, "1")
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(openings(&record).unwrap().len(), 1);
}

#[test]
fn a_link_to_the_record_opens_the_record_itself() {
    let (folder, record) = record();
    let link = folder.path().join("link.json");
    std::os::unix::fs::symlink(&record, &link).unwrap();
    open(Question::Rule2024, asked(), &link).unwrap();
    assert_eq!(openings(&record).unwrap().len(), 1);
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
}
