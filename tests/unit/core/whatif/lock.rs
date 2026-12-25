use super::*;
use crate::archive::source::opens;
use crate::candles::support::{copied, ohlc};
use crate::exchange::Exchange;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;
use time::macros::{date, datetime};

const SENSEX_CHAIN: &str = "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst";

trait IsPermit<A> {
    const HELD: () = ();
}

struct Permitted;

impl<T: ?Sized> IsPermit<()> for T {}
impl<T: ?Sized + Permit> IsPermit<Permitted> for T {}

const A_BARE_DAY_IS_NO_PERMIT: () = <Day as IsPermit<_>>::HELD;
const A_BARE_DATE_IS_NO_PERMIT: () = <Date as IsPermit<_>>::HELD;

fn asked() -> Asked {
    Asked {
        at: datetime!(2026-12-27 10:00 +5:30),
        commit: "26f8afb".to_string(),
        marks_sha256: "ab".to_string(),
    }
}

fn chosen() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(RULE_FILE), b"{\"rule\":1}").unwrap();
    folder
}

fn same_day(dates: &[Date]) -> BTreeMap<Date, Date> {
    dates.iter().map(|date| (*date, *date)).collect()
}

#[test]
fn an_opening_without_a_chosen_rule_is_refused_and_leaves_no_record() {
    let empty = tempfile::tempdir().unwrap();
    let refused = open(Question::Rule2024, asked(), empty.path());
    assert!(matches!(refused, Err(LockError::NoRule(_))), "{refused:?}");
    assert!(!empty.path().join(OPENINGS_FILE).exists());
}

#[test]
fn an_opening_writes_its_time_its_code_its_rule_and_its_marks() {
    let folder = chosen();
    open(Question::Rule2024, asked(), folder.path()).unwrap();
    let written = fs::read_to_string(folder.path().join(OPENINGS_FILE)).unwrap();
    assert!(written.contains("\"rule_2024\""), "{written}");
    assert_eq!(
        openings(folder.path()).unwrap(),
        [Opening {
            question: Question::Rule2024,
            opened_at: asked().at,
            commit: asked().commit,
            rule_sha256: sha256_hex(b"{\"rule\":1}"),
            marks_sha256: asked().marks_sha256,
        }]
    );
}

#[test]
fn a_question_is_opened_once_and_another_question_after_it() {
    let folder = chosen();
    open(Question::Rule2024, asked(), folder.path()).unwrap();
    let again = open(Question::Rule2024, asked(), folder.path());
    assert!(
        matches!(
            again,
            Err(LockError::AlreadyOpened {
                question: Question::Rule2024,
                ..
            })
        ),
        "{again:?}"
    );
    open(Question::RuleSensex, asked(), folder.path()).unwrap();
    let held: Vec<Question> = openings(folder.path())
        .unwrap()
        .iter()
        .map(|opening| opening.question)
        .collect();
    assert_eq!(held, [Question::Rule2024, Question::RuleSensex]);
}

#[test]
fn a_record_that_cannot_be_read_opens_nothing() {
    let folder = chosen();
    fs::write(folder.path().join(OPENINGS_FILE), b"not a record").unwrap();
    let refused = open(Question::Rule2024, asked(), folder.path());
    assert!(
        matches!(refused, Err(LockError::Unreadable(_))),
        "{refused:?}"
    );
}

#[test]
fn an_opening_left_half_written_stops_the_next_one() {
    let folder = chosen();
    fs::write(folder.path().join(".openings.json.partial"), b"[").unwrap();
    let refused = open(Question::Rule2024, asked(), folder.path());
    assert!(matches!(refused, Err(LockError::Write(_))), "{refused:?}");
}

#[test]
fn a_locked_day_is_read_through_its_opening_and_the_record_stands_before_its_first_byte() {
    let () = A_BARE_DAY_IS_NO_PERMIT;
    let () = A_BARE_DATE_IS_NO_PERMIT;
    let root = copied(&ohlc());
    let calendar = crate::candles::calendar::index_days(root.path(), "SENSEX").unwrap();
    let trading = TradingDays::held(&calendar, Exchange::Bse, &[]);
    let folder = chosen();
    let opened = open(Question::RuleSensex, asked(), folder.path()).unwrap();
    assert!(folder.path().join(OPENINGS_FILE).exists());
    assert!(opens::take(root.path()).is_empty());
    let listed = opened.days(&calendar, &trading, same_day);
    let day = listed.days.first().expect("the fixture's one SENSEX day");
    assert_eq!(day.date(), date!(2024 - 03 - 28));
    let chain = chain_of(root.path(), day).unwrap();
    assert_eq!(chain.header.underlying, "SENSEX");
    let read: Vec<PathBuf> = opens::take(root.path()).into_keys().collect();
    assert_eq!(read, [PathBuf::from(SENSEX_CHAIN)]);
}

#[test]
fn a_question_covers_its_own_locked_days_alone() {
    let june = date!(2024 - 06 - 04);
    let november = date!(2026 - 11 - 02);
    let free = date!(2025 - 01 - 01);
    let covered = |question: Question| {
        [june, november, free]
            .into_iter()
            .filter(|date| question.covers(*date))
            .collect::<Vec<Date>>()
    };
    assert_eq!(covered(Question::Rule2024), [june]);
    assert_eq!(covered(Question::Paths2024), [june]);
    assert_eq!(covered(Question::RuleQuotes), [november]);
    assert_eq!(covered(Question::PathsSinceSep2026), [november]);
    assert_eq!(covered(Question::RuleSensex), [june, november, free]);
    for question in Question::ALL {
        assert_eq!(Question::from_name(question.name()), Some(question));
    }
}
