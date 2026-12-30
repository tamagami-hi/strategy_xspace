use super::*;
use crate::whatif::handed::{CALL, PUT};

const FALLS: (Asked, Way) = (Asked::Put, Way::Fall);

fn mark(days_left: usize, minutes: u64, passed: bool) -> Mark {
    Mark {
        asked: Asked::Put,
        way: Way::Fall,
        days_left,
        minutes,
        passed,
    }
}

fn marks(marks: Vec<Mark>) -> Marks {
    Marks {
        rule_sha256: "one".to_string(),
        marks,
    }
}

#[test]
fn without_a_mark_no_level_is_told() {
    let none = Marks::default();
    assert_eq!(none.says(FALLS, 0, 60), Says::NotJudged);
    assert_eq!(Says::NotJudged.name(), Some("level_not_judged_yet"));
    assert_eq!(Says::NotPassed.name(), Some("level_not_good_enough"));
    assert_eq!(Says::Passed.name(), None);
}

#[test]
fn a_mark_speaks_for_its_own_option_its_way_and_its_days_left() {
    let marks = marks(vec![mark(0, 60, true), mark(2, 60, false)]);
    assert_eq!(marks.says(FALLS, 0, 60), Says::Passed);
    assert_eq!(marks.says(FALLS, 1, 60), Says::NotJudged);
    for days_left in [2, 3, 5] {
        assert_eq!(marks.says(FALLS, days_left, 60), Says::NotPassed);
    }
    assert_eq!(marks.says(FALLS, 6, 60), Says::NotJudged);
    assert_eq!(
        marks.says((Asked::Straddle, Way::Fall), 0, 60),
        Says::NotJudged
    );
    assert_eq!(marks.says((Asked::Put, Way::Rise), 0, 60), Says::NotJudged);
}

#[test]
fn the_first_hour_follows_the_mark_of_an_hour_and_the_second_that_of_two() {
    let marks = marks(vec![mark(0, 60, true), mark(0, 120, false)]);
    let says = |ahead: u64| marks.says(FALLS, 0, ahead);
    assert_eq!([0, 15, 30, 60].map(says), [Says::Passed; 4]);
    assert_eq!([90, 120].map(says), [Says::NotPassed; 2]);
    assert_eq!(says(121), Says::NotJudged);
}

#[test]
fn of_two_marks_for_one_question_the_worse_counts() {
    let marks = marks(vec![mark(0, 60, true), mark(0, 60, false)]);
    assert_eq!(marks.says(FALLS, 0, 60), Says::NotPassed);
}

#[test]
fn what_is_asked_is_read_from_the_options() {
    assert_eq!(Asked::of(&[PUT]), Some(Asked::Put));
    assert_eq!(Asked::of(&[CALL]), Some(Asked::Call));
    assert_eq!(Asked::of(&[CALL, PUT]), Some(Asked::Straddle));
    assert_eq!(Asked::of(&[]), None);
}

#[test]
fn the_file_beside_the_rule_counts_only_for_the_rule_that_it_judged() {
    let folder = tempfile::tempdir().unwrap();
    let read = |sha256: &str| Marks::read(folder.path(), sha256);
    assert_eq!(read("one"), Ok(Marks::default()));
    let held = marks(vec![mark(1, 120, true)]);
    let rising = Mark {
        way: Way::Rise,
        ..mark(0, 60, true)
    };
    let path = folder.path().join(MARKS_FILE);
    fs::write(&path, serde_json::to_vec(&held).unwrap()).unwrap();
    assert_eq!(read("one"), Ok(held));
    assert!(
        read("another")
            .unwrap_err()
            .contains("another file of the rule")
    );
    for unknown in [mark(3, 60, true), mark(0, 30, true), rising] {
        fs::write(&path, serde_json::to_vec(&marks(vec![unknown])).unwrap()).unwrap();
        let why = read("one").unwrap_err();
        assert!(why.contains("no such question: Mark"), "{why}");
    }
    let line = r#"{"asked":"put","way":"fall","days_left":0,"minutes":60,"passed":true,"by":1}"#;
    fs::write(
        &path,
        format!(r#"{{"rule_sha256":"one","marks":[{line}]}}"#),
    )
    .unwrap();
    assert!(read("one").unwrap_err().contains("levels.json"));
}
