use super::*;
use crate::candles::support::copied;
use crate::whatif::days::READ_FOR_STUDY;
use crate::whatif::held::tests::{rows, what_if};
use crate::whatif::known::tests::known_on;
use crate::whatif::lock::Question;
use crate::whatif::made::weekdays;
use crate::whatif::openings::open;
use crate::whatif::openings::tests::asked;
use crate::whatif::played::tests::{by_the_second, open_of, seconds_day};
use time::Month;

const WEDNESDAY: Date = date!(2021 - 01 - 06);
const TUESDAY: Date = date!(2021 - 01 - 05);

#[test]
fn only_the_days_the_operator_named_are_open_to_look_at_beside_the_free_ones() {
    let may = |date| ToLookAt::day(Index::Nifty, date).is_some();
    assert!(may(date!(2026 - 08 - 31)) && may(date!(2023 - 12 - 29)));
    assert!(may(date!(2026 - 12 - 22)) && may(date!(2026 - 12 - 28)));
    assert!(may(date!(2026 - 10 - 27)));
    for shut in [
        date!(2026 - 10 - 26),
        date!(2024 - 06 - 04),
        date!(2026 - 09 - 01),
        date!(2026 - 12 - 21),
        date!(2026 - 12 - 24),
    ] {
        assert!(!may(shut), "{shut}");
    }
    assert!(ToLookAt::day(Index::Sensex, date!(2026 - 12 - 28)).is_none());
    let named = |index| {
        weekdays(date!(2026 - 08 - 03), 104)
            .into_iter()
            .filter(move |date| ToLookAt::is_named(index, *date))
    };
    let both = [date!(2026 - 10 - 27), date!(2026 - 12 - 22)];
    assert!(named(Index::Nifty).eq(both));
    assert_eq!(named(Index::Banknifty).count(), 0);
}

#[test]
fn of_the_week_before_the_index_and_india_vix_alone_are_lent() {
    let may = |date| IndexLent::of(Index::Nifty, date, Asks::ToLook).is_some();
    assert!(may(date!(2026 - 12 - 18)) && may(date!(2026 - 12 - 24)));
    assert!(!may(date!(2026 - 12 - 17)) && may(date!(2026 - 12 - 28)));
    assert!(may(date!(2026 - 08 - 31)));
    assert!(may(date!(2026 - 10 - 26)));
    assert!(!may(date!(2026 - 10 - 23)) && !may(date!(2026 - 10 - 28)));
    let judges = |date| IndexLent::of(Index::Nifty, date, Asks::ToJudge).is_some();
    assert!(judges(date!(2026 - 08 - 31)) && !judges(date!(2026 - 12 - 24)));
    assert!(IndexLent::of(Index::Banknifty, date!(2026 - 12 - 24), Asks::ToLook).is_none());
}

#[test]
fn a_day_after_the_lock_is_lent_the_index_of_its_last_week_and_nothing_else() {
    let of = |index, date| LaterDay::of(index, date);
    for shut in [
        date!(2026 - 12 - 24),
        date!(2026 - 09 - 01),
        date!(2026 - 08 - 28),
        date!(2024 - 06 - 04),
    ] {
        assert_eq!(of(Index::Nifty, shut), None, "{shut}");
    }
    let monday = date!(2026 - 12 - 28);
    for index in [Index::Sensex, Index::Banknifty, Index::Finnifty] {
        assert_eq!(of(index, monday), None, "{index:?}");
    }
    for later in [monday, date!(2026 - 12 - 31), date!(2027 - 01 - 04)] {
        let asks = Asks::ToStartLater(of(Index::Nifty, later).unwrap());
        assert!(asks.may_start(Index::Nifty, later));
        assert!(!asks.may_start(Index::Nifty, later.next_day().unwrap()));
        assert!(!asks.may_start(Index::Sensex, later));
        let lent = |index, date: Date| IndexLent::of(index, date, asks).is_some();
        let week =
            [18, 21, 22, 23, 24].map(|day| Date::from_calendar_date(2026, Month::December, day));
        assert!(week.iter().all(|date| lent(Index::Nifty, date.unwrap())));
        assert!(!lent(Index::Nifty, date!(2026 - 12 - 17)));
        assert!(!lent(Index::Nifty, date!(2026 - 10 - 26)));
        assert!(!lent(Index::Nifty, date!(2024 - 06 - 04)));
        assert!(!lent(Index::Sensex, date!(2026 - 12 - 24)));
        assert!(!lent(Index::Banknifty, date!(2026 - 12 - 24)));
    }
}

#[test]
fn a_reader_that_judges_is_lent_no_shut_day_whatever_was_opened_to_look_at() {
    let first = date!(2026 - 09 - 01);
    let days = std::iter::successors(Some(first), |date| date.next_day()).take(115);
    let lent = days.filter(|date| IndexLent::of(Index::Nifty, *date, Asks::ToJudge).is_some());
    assert_eq!(lent.count(), 0);
}

#[test]
fn whatever_may_be_looked_at_is_read_by_no_test() {
    let shut = weekdays(date!(2026 - 09 - 01), 83);
    assert_eq!(shut.last(), Some(&date!(2026 - 12 - 24)));
    let seen = |date: &Date| {
        let whole = ToLookAt::day(Index::Nifty, *date).is_some();
        whole || IndexLent::of(Index::Nifty, *date, Asks::ToLook).is_some()
    };
    let seen: Vec<Date> = shut.iter().copied().filter(seen).collect();
    assert_eq!(seen, READ_FOR_STUDY);
    let nothing_passed = Answered::default();
    for asks in [Asks::ToJudge, Asks::ToStart(&nothing_passed)] {
        let lent = |date: &&Date| IndexLent::of(Index::Nifty, **date, asks).is_some();
        assert_eq!(shut.iter().filter(lent).count(), 0, "{asks:?}");
    }
}

#[test]
fn an_opening_lends_the_days_of_its_own_question_and_index_alone() {
    let folder = tempfile::tempdir().unwrap();
    let opened = |question: Question, name: &str| {
        let record = folder.path().join(name);
        std::fs::write(&record, "[]").unwrap();
        open(question, asked(), &record).unwrap()
    };
    let paths = opened(Question::Paths2024, "paths.json");
    let since = opened(Question::PathsSinceSep2026, "since.json");
    let may = |date, opened| IndexLent::of(Index::Nifty, date, Asks::Opened(opened)).is_some();
    let (year, autumn) = (date!(2024 - 06 - 04), date!(2026 - 10 - 05));
    assert_eq!((may(year, &paths), may(autumn, &paths)), (true, false));
    assert_eq!((may(year, &since), may(autumn, &since)), (false, true));
    assert!(may(date!(2023 - 12 - 29), &paths));
    let other = IndexLent::of(Index::Banknifty, year, Asks::Opened(&paths));
    assert!(other.is_none());
}

#[test]
fn a_day_to_look_at_is_read_by_the_minute_or_by_the_second_and_says_the_same() {
    let day = ToLookAt::day(Index::Nifty, WEDNESDAY).unwrap();
    assert_eq!(day.date(), WEDNESDAY);
    let day = day.by_the_minute(&what_if()).unwrap();
    let known = known_on(&day, open_of(WEDNESDAY) + 60 * 60).unwrap();
    assert!(known.cut().height > 0.0);
    let (root, _) = seconds_day(WEDNESDAY, day.expiry().unwrap(), &by_the_second(&day));
    let seconds = ToLookAt::day(Index::Nifty, WEDNESDAY).unwrap();
    let seconds = seconds.by_the_second(root.path()).unwrap();
    let second = open_of(WEDNESDAY) + 60 * 60;
    assert_eq!(known_on(&seconds, second).unwrap(), known);
    let other = ToLookAt::day(Index::Nifty, date!(2021 - 02 - 01)).unwrap();
    assert!(other.by_the_minute(&what_if()).is_err());
}

#[test]
fn the_evening_before_and_the_days_before_it_are_the_index_s_own_minutes() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    let asked = (Index::Nifty, WEDNESDAY);
    let before = |root: &Path| {
        days_before(
            Folders::of_candles(root, Asks::ToLook),
            asked,
            held.trading(),
            rows.tables().sessions,
        )
    };
    let found = before(&what_if()).unwrap();
    let [spot, vix] = IndexLent::of(Index::Nifty, TUESDAY, Asks::ToJudge)
        .unwrap()
        .read(&what_if())
        .unwrap();
    let close = open_of(TUESDAY) + 375 * 60;
    let evening = (found.evening.index, found.evening.vix);
    assert_eq!(evening, (spot.at(close).unwrap(), vix.at(close).unwrap()));
    let last = found.week.last().unwrap();
    assert_eq!((last.date, last.last()), (TUESDAY, 375));
    assert!((last.logs()[375] - evening.0.ln()).abs() < 1e-12);
    assert_eq!(
        last.vix(200),
        Some(vix.at(close - 175 * 60).unwrap() / 100.0)
    );
    let days = held.trading().dates().iter();
    let days: Vec<Date> = days.copied().filter(|date| *date < WEDNESDAY).collect();
    let read: Vec<Date> = found.week.iter().map(|walk| walk.date).collect();
    assert!(days.ends_with(&read) && read.len() > 2, "{read:?}");
    let earlier = read[read.len() - 2];
    let evening = IndexLent::of(Index::Nifty, earlier, Asks::ToJudge).unwrap();
    let [_, vix] = evening.read(&what_if()).unwrap();
    let said = vix.at(open_of(earlier) + 375 * 60).unwrap() / 100.0;
    assert_eq!(last.vix(0), Some(said));
    let root = copied(&what_if());
    let empty = |date: Date| {
        let file = format!("1MIN/INDEX/NSE/NIFTY/{}/{date}.bin.zst", date.year());
        std::fs::write(root.path().join(file), b"").unwrap();
    };
    empty(earlier);
    let holed = before(root.path()).unwrap().week;
    assert_eq!(
        (holed.len(), holed.last().unwrap().vix(0)),
        (read.len() - 1, None)
    );
    empty(TUESDAY);
    let why = before(root.path()).unwrap_err();
    assert!(why.contains("2021-01-05"), "{why}");
}

type Told = (Date, Vec<f64>, Vec<Option<f64>>);

fn told_by(week: &[Walk]) -> Vec<Told> {
    let vix = |walk: &Walk| (0..=walk.last()).map(|at| walk.vix(at)).collect();
    let told = |walk: &Walk| (walk.date, walk.logs().to_vec(), vix(walk));
    week.iter().map(told).collect()
}

#[test]
fn the_last_evening_is_the_recorder_s_where_its_candles_are_not_there_and_no_other() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    let tuesday = ToLookAt::day(Index::Nifty, TUESDAY).unwrap();
    let tuesday = tuesday.by_the_minute(&what_if()).unwrap();
    let expiry = tuesday.expiry().unwrap();
    let (archive, _) = seconds_day(TUESDAY, expiry, &by_the_second(&tuesday));
    let before = |candles: &Path, recorder: Option<&Path>| {
        let folders = Folders {
            recorder,
            ..Folders::of_candles(candles, Asks::ToLook)
        };
        let asked = (Index::Nifty, WEDNESDAY);
        days_before(folders, asked, held.trading(), rows.tables().sessions)
    };
    let by_candles = before(&what_if(), Some(archive.path())).unwrap();
    assert_eq!(
        by_candles.recorded, None,
        "the candles win once they are there"
    );
    assert_eq!(by_candles, before(&what_if(), None).unwrap());
    for folder in ["NIFTY", "INDIAVIX"] {
        let root = copied(&what_if());
        let file = |date: Date| {
            let file = format!("1MIN/INDEX/NSE/{folder}/2021/{date}.bin.zst");
            root.path().join(file)
        };
        std::fs::remove_file(file(TUESDAY)).unwrap();
        assert!(before(root.path(), None).is_err());
        let found = before(root.path(), Some(archive.path())).unwrap();
        assert_eq!(found.evening, by_candles.evening);
        assert_eq!(told_by(&found.week), told_by(&by_candles.week));
        let recorded = found.recorded.unwrap();
        assert_eq!(
            (recorded.date, recorded.pivots.unwrap().session),
            (TUESDAY, TUESDAY)
        );
        let nowhere = tempfile::tempdir().unwrap();
        let why = before(root.path(), Some(nowhere.path())).unwrap_err();
        assert!(
            why.contains("2021-01-05") && why.contains("; the recorder's 2021-01-05: "),
            "{why}"
        );
    }
    let root = copied(&what_if());
    let monday = root
        .path()
        .join("1MIN/INDEX/NSE/NIFTY/2021/2021-01-04.bin.zst");
    std::fs::remove_file(monday).unwrap();
    let found = before(root.path(), Some(archive.path())).unwrap();
    assert_eq!(found.recorded, None);
    assert_eq!(found.week.len(), by_candles.week.len() - 1);
}
